//! SQLite persistence. Every mutation is committed immediately so the app can
//! be closed at any time without losing data.

use crate::models::{Frequency, Habit, TimeBlock};
use chrono::{Local, NaiveDate};
use rusqlite::{Connection, OptionalExtension, Row, params};
use std::collections::{HashMap, HashSet};
use std::env;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub struct Database {
    conn: Connection,
}

pub fn data_dir() -> PathBuf {
    if let Some(base) = env::var_os("XDG_DATA_HOME") {
        PathBuf::from(base).join(crate::config::APP_DIR)
    } else {
        crate::config::home_dir()
            .join(".local/share")
            .join(crate::config::APP_DIR)
    }
}

pub fn default_db_path() -> PathBuf {
    data_dir().join("omabits.db")
}

impl Database {
    pub fn open_default() -> Result<Self, Box<dyn Error>> {
        let dir = data_dir();
        fs::create_dir_all(&dir)?;
        Ok(Self::open(dir.join("omabits.db"))?)
    }

    pub fn open(path: impl AsRef<Path>) -> rusqlite::Result<Self> {
        let conn = Connection::open(path)?;
        let database = Self { conn };
        database.initialize()?;
        Ok(database)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> rusqlite::Result<Self> {
        let database = Self {
            conn: Connection::open_in_memory()?,
        };
        database.initialize()?;
        Ok(database)
    }

    fn initialize(&self) -> rusqlite::Result<()> {
        self.conn.busy_timeout(Duration::from_secs(5))?;
        self.conn.execute_batch(
            "
            PRAGMA foreign_keys = ON;
            PRAGMA synchronous = NORMAL;

            CREATE TABLE IF NOT EXISTS habits (
                id               INTEGER PRIMARY KEY AUTOINCREMENT,
                name             TEXT NOT NULL,
                description      TEXT NOT NULL DEFAULT '',
                color            TEXT NOT NULL,
                frequency        TEXT NOT NULL DEFAULT 'daily',
                start_minute     INTEGER NOT NULL DEFAULT 540,
                duration_minutes INTEGER NOT NULL DEFAULT 60,
                created_at       TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS completions (
                habit_id     INTEGER NOT NULL REFERENCES habits(id) ON DELETE CASCADE,
                date         TEXT NOT NULL,
                completed_at TEXT NOT NULL,
                PRIMARY KEY (habit_id, date)
            );

            CREATE TABLE IF NOT EXISTS time_blocks (
                id               INTEGER PRIMARY KEY AUTOINCREMENT,
                title            TEXT NOT NULL,
                date             TEXT NOT NULL,
                start_minute     INTEGER NOT NULL,
                duration_minutes INTEGER NOT NULL,
                color            TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS meta (
                key   TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS sent_reminders (
                key     TEXT PRIMARY KEY,
                day     TEXT NOT NULL,
                sent_at TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_completions_date ON completions(date);
            CREATE INDEX IF NOT EXISTS idx_blocks_date ON time_blocks(date);
            CREATE INDEX IF NOT EXISTS idx_sent_reminders_day ON sent_reminders(day);
            ",
        )
    }

    pub fn list_habits(&self) -> rusqlite::Result<Vec<Habit>> {
        let mut statement = self.conn.prepare(
            "SELECT id, name, description, color, frequency, start_minute,
                    duration_minutes, created_at
             FROM habits
             ORDER BY start_minute, name COLLATE NOCASE",
        )?;
        let rows = statement.query_map([], map_habit)?;
        rows.collect()
    }

    pub fn insert_habit(&self, habit: &Habit) -> rusqlite::Result<i64> {
        self.conn.execute(
            "INSERT INTO habits
                (name, description, color, frequency, start_minute, duration_minutes, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                habit.name,
                habit.description,
                habit.color,
                habit.frequency.encode(),
                habit.start_minute,
                habit.duration_minutes,
                habit.created_at,
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn update_habit(&self, habit: &Habit) -> rusqlite::Result<()> {
        self.conn.execute(
            "UPDATE habits
             SET name = ?1, description = ?2, color = ?3, frequency = ?4,
                 start_minute = ?5, duration_minutes = ?6
             WHERE id = ?7",
            params![
                habit.name,
                habit.description,
                habit.color,
                habit.frequency.encode(),
                habit.start_minute,
                habit.duration_minutes,
                habit.id,
            ],
        )?;
        Ok(())
    }

    pub fn delete_habit(&self, id: i64) -> rusqlite::Result<()> {
        self.conn
            .execute("DELETE FROM habits WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn all_completions(&self) -> rusqlite::Result<HashMap<i64, HashSet<NaiveDate>>> {
        let mut statement = self
            .conn
            .prepare("SELECT habit_id, date FROM completions")?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
        })?;

        let mut completions: HashMap<i64, HashSet<NaiveDate>> = HashMap::new();
        for row in rows {
            let (habit_id, raw_date) = row?;
            if let Ok(date) = NaiveDate::parse_from_str(&raw_date, "%Y-%m-%d") {
                completions.entry(habit_id).or_default().insert(date);
            }
        }
        Ok(completions)
    }

    /// Toggles completion and returns the new state (`true` = completed).
    pub fn toggle_completion(&self, habit_id: i64, date: NaiveDate) -> rusqlite::Result<bool> {
        let key = date.format("%Y-%m-%d").to_string();
        let exists = self
            .conn
            .query_row(
                "SELECT 1 FROM completions WHERE habit_id = ?1 AND date = ?2",
                params![habit_id, key],
                |_| Ok(()),
            )
            .optional()?
            .is_some();

        if exists {
            self.conn.execute(
                "DELETE FROM completions WHERE habit_id = ?1 AND date = ?2",
                params![habit_id, key],
            )?;
            Ok(false)
        } else {
            let now = Local::now().to_rfc3339();
            self.conn.execute(
                "INSERT INTO completions (habit_id, date, completed_at) VALUES (?1, ?2, ?3)",
                params![habit_id, key, now],
            )?;
            Ok(true)
        }
    }

    pub fn list_blocks(&self) -> rusqlite::Result<Vec<TimeBlock>> {
        let mut statement = self.conn.prepare(
            "SELECT id, title, date, start_minute, duration_minutes, color
             FROM time_blocks
             ORDER BY date, start_minute",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, i32>(3)?,
                row.get::<_, i32>(4)?,
                row.get::<_, String>(5)?,
            ))
        })?;

        let mut blocks = Vec::new();
        for row in rows {
            let (id, title, raw_date, start_minute, duration_minutes, color) = row?;
            if let Ok(date) = NaiveDate::parse_from_str(&raw_date, "%Y-%m-%d") {
                blocks.push(TimeBlock {
                    id,
                    title,
                    date,
                    start_minute,
                    duration_minutes,
                    color,
                });
            }
        }
        Ok(blocks)
    }

    pub fn insert_block(&self, block: &TimeBlock) -> rusqlite::Result<i64> {
        self.conn.execute(
            "INSERT INTO time_blocks
                (title, date, start_minute, duration_minutes, color)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                block.title,
                block.date.format("%Y-%m-%d").to_string(),
                block.start_minute,
                block.duration_minutes,
                block.color,
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn update_block(&self, block: &TimeBlock) -> rusqlite::Result<()> {
        self.conn.execute(
            "UPDATE time_blocks
             SET title = ?1, date = ?2, start_minute = ?3,
                 duration_minutes = ?4, color = ?5
             WHERE id = ?6",
            params![
                block.title,
                block.date.format("%Y-%m-%d").to_string(),
                block.start_minute,
                block.duration_minutes,
                block.color,
                block.id,
            ],
        )?;
        Ok(())
    }

    pub fn delete_block(&self, id: i64) -> rusqlite::Result<()> {
        self.conn
            .execute("DELETE FROM time_blocks WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn get_meta(&self, key: &str) -> rusqlite::Result<Option<String>> {
        self.conn
            .query_row(
                "SELECT value FROM meta WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()
    }

    pub fn set_meta(&self, key: &str, value: &str) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO meta (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    /// Atomically claims a reminder; `true` means this caller must deliver it.
    ///
    /// The window and the systemd timer can run at the same instant, so the
    /// unique key decides which one sends the notification and the chime.
    pub fn claim_reminder(&self, key: &str, day: NaiveDate) -> rusqlite::Result<bool> {
        let changed = self.conn.execute(
            "INSERT OR IGNORE INTO sent_reminders (key, day, sent_at)
             VALUES (?1, ?2, ?3)",
            params![
                key,
                day.format("%Y-%m-%d").to_string(),
                Local::now().to_rfc3339()
            ],
        )?;
        Ok(changed > 0)
    }

    /// Drops claim records older than `before` so the table stays small.
    pub fn prune_reminders(&self, before: NaiveDate) -> rusqlite::Result<usize> {
        self.conn.execute(
            "DELETE FROM sent_reminders WHERE day < ?1",
            params![before.format("%Y-%m-%d").to_string()],
        )
    }
}

fn map_habit(row: &Row<'_>) -> rusqlite::Result<Habit> {
    Ok(Habit {
        id: row.get(0)?,
        name: row.get(1)?,
        description: row.get(2)?,
        color: row.get(3)?,
        frequency: Frequency::decode(&row.get::<_, String>(4)?),
        start_minute: row.get(5)?,
        duration_minutes: row.get(6)?,
        created_at: row.get(7)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Frequency;

    fn habit(name: &str) -> Habit {
        Habit {
            id: 0,
            name: name.to_owned(),
            description: "desc".to_owned(),
            color: "#39d353".to_owned(),
            frequency: Frequency::Daily,
            start_minute: 540,
            duration_minutes: 45,
            created_at: "2026-12-01T00:00:00+00:00".to_owned(),
        }
    }

    #[test]
    fn habit_crud_and_completions() {
        let db = Database::open_in_memory().unwrap();
        let id = db.insert_habit(&habit("Stretch")).unwrap();
        let habits = db.list_habits().unwrap();
        assert_eq!(habits.len(), 1);
        assert_eq!(habits[0].name, "Stretch");

        let date = NaiveDate::from_ymd_opt(2026, 12, 6).unwrap();
        assert!(db.toggle_completion(id, date).unwrap());
        assert!(!db.toggle_completion(id, date).unwrap());
        assert!(db.toggle_completion(id, date).unwrap());

        let completions = db.all_completions().unwrap();
        assert!(completions[&id].contains(&date));

        let mut edited = habits[0].clone();
        edited.name = "Stretch daily".to_owned();
        db.update_habit(&edited).unwrap();
        assert_eq!(db.list_habits().unwrap()[0].name, "Stretch daily");

        db.delete_habit(id).unwrap();
        assert!(db.list_habits().unwrap().is_empty());
        assert!(db.all_completions().unwrap().is_empty());
    }

    #[test]
    fn block_crud() {
        let db = Database::open_in_memory().unwrap();
        let block = TimeBlock {
            id: 0,
            title: "Deep work".to_owned(),
            date: NaiveDate::from_ymd_opt(2026, 12, 6).unwrap(),
            start_minute: 600,
            duration_minutes: 90,
            color: "#58a6ff".to_owned(),
        };
        let id = db.insert_block(&block).unwrap();
        let mut blocks = db.list_blocks().unwrap();
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].title, "Deep work");

        blocks[0].start_minute = 630;
        db.update_block(&blocks[0]).unwrap();
        assert_eq!(db.list_blocks().unwrap()[0].start_minute, 630);

        db.delete_block(id).unwrap();
        assert!(db.list_blocks().unwrap().is_empty());
    }

    #[test]
    fn meta_round_trip() {
        let db = Database::open_in_memory().unwrap();
        assert_eq!(db.get_meta("user_name").unwrap(), None);

        db.set_meta("user_name", "Ezer").unwrap();
        assert_eq!(db.get_meta("user_name").unwrap().as_deref(), Some("Ezer"));

        db.set_meta("user_name", "").unwrap();
        assert_eq!(db.get_meta("user_name").unwrap().as_deref(), Some(""));
    }

    #[test]
    fn reminders_are_claimed_once_and_pruned() {
        let db = Database::open_in_memory().unwrap();
        let day = NaiveDate::from_ymd_opt(2026, 12, 6).unwrap();
        let key = "block:1:2026-12-06:540";

        assert!(db.claim_reminder(key, day).unwrap());
        assert!(!db.claim_reminder(key, day).unwrap());

        let old = day - chrono::Duration::days(30);
        assert!(db.claim_reminder("old", old).unwrap());
        assert_eq!(
            db.prune_reminders(day - chrono::Duration::days(14))
                .unwrap(),
            1
        );
        assert!(!db.claim_reminder(key, day).unwrap());
    }
}
