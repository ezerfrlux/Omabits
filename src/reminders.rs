//! Start-time reminders shared by the window and the headless timer.
//!
//! The identity of a reminder includes its date and start minute, so moving a
//! habit or block to another time re-arms it. Both the live interface and the
//! systemd timer claim each reminder in SQLite before delivering it: the
//! primary key makes the claim atomic, so a notification and its chime happen
//! exactly once even if the app and the timer run at the same moment.

use crate::config::{AppConfig, NotificationConfig};
use crate::db::Database;
use crate::models::{Habit, TimeBlock};
use crate::notifications;
use chrono::{Duration, Local, NaiveDate, Timelike};
use std::collections::{HashMap, HashSet};
use std::error::Error;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reminder {
    /// Stable identity stored in SQLite; includes the date and start minute.
    pub key: String,
    pub title: String,
    pub body: String,
}

/// Habits and blocks that start at `minute` on `date`.
pub fn due(
    habits: &[Habit],
    blocks: &[TimeBlock],
    completions: &HashMap<i64, HashSet<NaiveDate>>,
    date: NaiveDate,
    minute: i32,
    notify_habits: bool,
    notify_blocks: bool,
) -> Vec<Reminder> {
    let mut reminders = Vec::new();

    if notify_habits {
        for habit in habits {
            if habit.start_minute != minute
                || !habit.frequency.is_due(date)
                || date < habit.created_date(date)
                || completions
                    .get(&habit.id)
                    .is_some_and(|set| set.contains(&date))
            {
                continue;
            }
            reminders.push(Reminder {
                key: format!("habit:{}:{}:{}", habit.id, date, habit.start_minute),
                title: habit.name.clone(),
                body: format!("Habit starting now · {}", habit.time_range()),
            });
        }
    }

    if notify_blocks {
        for block in blocks {
            if block.date != date || block.start_minute != minute {
                continue;
            }
            reminders.push(Reminder {
                key: format!("block:{}:{}:{}", block.id, date, block.start_minute),
                title: block.title.clone(),
                body: format!("Block starting now · {}", block.time_range()),
            });
        }
    }

    reminders.sort_by(|a, b| a.title.cmp(&b.title));
    reminders
}

/// Sends a reminder over the desktop's notification service, with its chime.
pub fn deliver(config: &NotificationConfig, title: &str, body: &str) {
    notifications::notify(title, body);
    if config.sound {
        notifications::play_sound(&config.sound_file);
    }
}

/// One headless pass: deliver whatever starts now and return how many fired.
///
/// Used by `omabits --notify` under a systemd timer, so reminders arrive even
/// when the window has never been opened.
pub fn run_once(db: &Database, config: &AppConfig) -> Result<usize, Box<dyn Error>> {
    if !config.notifications.enabled {
        return Ok(0);
    }

    let now = Local::now();
    let date = now.date_naive();
    let minute = now.hour() as i32 * 60 + now.minute() as i32;

    let habits = db.list_habits()?;
    let completions = db.all_completions()?;
    let blocks = db.list_blocks()?;

    let mut sent = 0;
    for reminder in due(
        &habits,
        &blocks,
        &completions,
        date,
        minute,
        config.notifications.habits,
        config.notifications.blocks,
    ) {
        if db.claim_reminder(&reminder.key, date)? {
            deliver(&config.notifications, &reminder.title, &reminder.body);
            sent += 1;
        }
    }

    db.prune_reminders(date - Duration::days(14))?;
    Ok(sent)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Frequency;

    fn habit() -> Habit {
        Habit {
            id: 7,
            name: "Read".to_owned(),
            description: String::new(),
            color: "#39d353".to_owned(),
            frequency: Frequency::Daily,
            start_minute: 9 * 60,
            duration_minutes: 30,
            created_at: "2026-12-01T08:00:00+00:00".to_owned(),
        }
    }

    fn block() -> TimeBlock {
        TimeBlock {
            id: 3,
            title: "Focus".to_owned(),
            date: NaiveDate::from_ymd_opt(2026, 12, 6).unwrap(),
            start_minute: 9 * 60,
            duration_minutes: 60,
            color: "#58a6ff".to_owned(),
        }
    }

    #[test]
    fn only_the_start_minute_matches() {
        let date = block().date;
        let reminders = due(
            &[habit()],
            &[block()],
            &HashMap::new(),
            date,
            9 * 60,
            true,
            true,
        );
        assert_eq!(reminders.len(), 2);
        assert!(reminders.iter().any(|item| item.title == "Read"));
        assert!(reminders.iter().any(|item| item.title == "Focus"));

        assert!(
            due(
                &[habit()],
                &[block()],
                &HashMap::new(),
                date,
                9 * 60 + 1,
                true,
                true,
            )
            .is_empty()
        );
    }

    #[test]
    fn completed_and_disabled_items_are_skipped() {
        let date = block().date;
        let mut completions = HashMap::new();
        completions.insert(7, HashSet::from([date]));

        let reminders = due(
            &[habit()],
            &[block()],
            &completions,
            date,
            9 * 60,
            true,
            true,
        );
        assert_eq!(reminders.len(), 1);
        assert_eq!(reminders[0].title, "Focus");

        assert!(
            due(
                &[habit()],
                &[block()],
                &HashMap::new(),
                date,
                9 * 60,
                false,
                false,
            )
            .is_empty()
        );
    }

    #[test]
    fn keys_include_the_date_and_start_minute() {
        let date = block().date;
        let reminders = due(&[], &[block()], &HashMap::new(), date, 9 * 60, true, true);
        assert_eq!(reminders[0].key, "block:3:2026-12-06:540");
    }
}
