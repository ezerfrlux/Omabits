//! Core domain types and date/time helpers.
//!
//! The model layer is intentionally free of UI and SQLite concerns so it can be
//! unit tested and reused by the database and interface modules.

use chrono::{Datelike, Duration, NaiveDate, Weekday};
use std::collections::HashSet;

pub const MINUTES_PER_DAY: i32 = 24 * 60;

/// How often a habit is expected to be completed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Frequency {
    Daily,
    /// A non-empty list of weekdays. The list is kept sorted, Monday first.
    Weekdays(Vec<Weekday>),
}

impl Frequency {
    pub fn is_due(&self, date: NaiveDate) -> bool {
        match self {
            Self::Daily => true,
            Self::Weekdays(days) => days.contains(&date.weekday()),
        }
    }

    /// Stable representation stored in SQLite: `daily` or `weekdays:1,3,5`.
    pub fn encode(&self) -> String {
        match self {
            Self::Daily => "daily".to_owned(),
            Self::Weekdays(days) => {
                let mut days = days.clone();
                days.sort_by_key(|day| day.num_days_from_monday());
                days.dedup();
                if days.len() == 7 {
                    return "daily".to_owned();
                }
                let values = days
                    .iter()
                    .map(|day| (day.num_days_from_monday() + 1).to_string())
                    .collect::<Vec<_>>()
                    .join(",");
                format!("weekdays:{values}")
            }
        }
    }

    pub fn decode(raw: &str) -> Self {
        let raw = raw.trim();
        if raw.eq_ignore_ascii_case("daily") || raw.is_empty() {
            return Self::Daily;
        }

        if raw.eq_ignore_ascii_case("weekdays") {
            return Self::Weekdays(vec![
                Weekday::Mon,
                Weekday::Tue,
                Weekday::Wed,
                Weekday::Thu,
                Weekday::Fri,
            ]);
        }

        let values = raw.strip_prefix("weekdays:").unwrap_or(raw);
        let mut days = values
            .split(',')
            .filter_map(|part| part.trim().parse::<u8>().ok())
            .filter_map(weekday_from_iso)
            .collect::<Vec<_>>();
        days.sort_by_key(|day| day.num_days_from_monday());
        days.dedup();

        if days.is_empty() || days.len() == 7 {
            Self::Daily
        } else {
            Self::Weekdays(days)
        }
    }

    pub fn summary(&self) -> String {
        match self {
            Self::Daily => "Every day".to_owned(),
            Self::Weekdays(days) => {
                let days = sorted_unique(days);
                if days.len() == 7 {
                    return "Every day".to_owned();
                }
                if days.len() == 5 && days == weekdays_mon_to_fri() {
                    return "Weekdays".to_owned();
                }
                if days.len() == 2 && days == vec![Weekday::Sat, Weekday::Sun] {
                    return "Weekends".to_owned();
                }
                days.iter()
                    .map(|day| short_weekday(*day))
                    .collect::<Vec<_>>()
                    .join(", ")
            }
        }
    }
}

/// A habit and its recurring schedule.
#[derive(Clone, Debug)]
pub struct Habit {
    pub id: i64,
    pub name: String,
    pub description: String,
    /// Normalized `#rrggbb` accent colour.
    pub color: String,
    pub frequency: Frequency,
    /// Minutes from midnight, 0..=1439.
    pub start_minute: i32,
    /// Duration in minutes, at least 5.
    pub duration_minutes: i32,
    /// ISO-8601 creation timestamp; the first ten bytes are the start date.
    pub created_at: String,
}

impl Habit {
    pub fn end_minute(&self) -> i32 {
        (self.start_minute + self.duration_minutes).min(MINUTES_PER_DAY)
    }

    pub fn time_range(&self) -> String {
        format_time_range(self.start_minute, self.duration_minutes)
    }

    pub fn created_date(&self, fallback: NaiveDate) -> NaiveDate {
        self.created_at
            .get(..10)
            .and_then(|date| NaiveDate::parse_from_str(date, "%Y-%m-%d").ok())
            .unwrap_or_else(|| fallback - Duration::days(365))
    }

    /// Returns `(current, longest)` streaks.
    ///
    /// A scheduled day that has not been completed yet does not break the
    /// current streak until the day is over: today's incomplete habit still
    /// shows the run earned through yesterday.
    pub fn streaks(&self, completed: &HashSet<NaiveDate>, today: NaiveDate) -> (u32, u32) {
        let start = self.created_date(today);

        let mut current = 0;
        let mut cursor = if completed.contains(&today) {
            today
        } else {
            today - Duration::days(1)
        };
        let mut guard = 0;
        while cursor >= start && guard < 3660 {
            guard += 1;
            if self.frequency.is_due(cursor) {
                if completed.contains(&cursor) {
                    current += 1;
                } else {
                    break;
                }
            }
            cursor -= Duration::days(1);
        }

        let mut longest = 0;
        let mut run = 0;
        let mut day = start;
        while day <= today {
            if self.frequency.is_due(day) {
                if completed.contains(&day) {
                    run += 1;
                    longest = longest.max(run);
                } else {
                    run = 0;
                }
            }
            day += Duration::days(1);
        }

        (current, longest)
    }
}

/// A one-off calendar block, independent of the habit schedule.
#[derive(Clone, Debug)]
pub struct TimeBlock {
    pub id: i64,
    pub title: String,
    pub date: NaiveDate,
    pub start_minute: i32,
    pub duration_minutes: i32,
    /// Normalized `#rrggbb` colour.
    pub color: String,
}

impl TimeBlock {
    pub fn end_minute(&self) -> i32 {
        (self.start_minute + self.duration_minutes).min(MINUTES_PER_DAY)
    }

    pub fn time_range(&self) -> String {
        format_time_range(self.start_minute, self.duration_minutes)
    }
}

pub fn weekdays_mon_to_fri() -> Vec<Weekday> {
    vec![
        Weekday::Mon,
        Weekday::Tue,
        Weekday::Wed,
        Weekday::Thu,
        Weekday::Fri,
    ]
}

pub fn sorted_unique(days: &[Weekday]) -> Vec<Weekday> {
    let mut days = days.to_vec();
    days.sort_by_key(|day| day.num_days_from_monday());
    days.dedup();
    days
}

pub fn weekday_from_iso(value: u8) -> Option<Weekday> {
    match value {
        1 => Some(Weekday::Mon),
        2 => Some(Weekday::Tue),
        3 => Some(Weekday::Wed),
        4 => Some(Weekday::Thu),
        5 => Some(Weekday::Fri),
        6 => Some(Weekday::Sat),
        7 => Some(Weekday::Sun),
        _ => None,
    }
}

pub fn short_weekday(day: Weekday) -> &'static str {
    match day {
        Weekday::Mon => "Mon",
        Weekday::Tue => "Tue",
        Weekday::Wed => "Wed",
        Weekday::Thu => "Thu",
        Weekday::Fri => "Fri",
        Weekday::Sat => "Sat",
        Weekday::Sun => "Sun",
    }
}

/// `HH:MM` with 24-hour time, clamped to a real day.
pub fn format_time(minute: i32) -> String {
    let minute = minute.rem_euclid(MINUTES_PER_DAY);
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

pub fn format_time_range(start: i32, duration: i32) -> String {
    format!(
        "{}–{}",
        format_time(start),
        format_time((start + duration.max(0)).min(MINUTES_PER_DAY))
    )
}

/// Accepts `9:00`, `09:00`, `9.00`, or `0900`.
pub fn parse_time(value: &str) -> Option<i32> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }

    let (hour, minute) = if let Some((hour, minute)) = value.split_once(':') {
        (hour.trim(), minute.trim())
    } else if let Some((hour, minute)) = value.split_once('.') {
        (hour.trim(), minute.trim())
    } else if value.len() == 4 && value.chars().all(|c| c.is_ascii_digit()) {
        (&value[..2], &value[2..])
    } else {
        return None;
    };

    let hour = hour.parse::<i32>().ok()?;
    let minute = minute.parse::<i32>().ok()?;
    if !(0..24).contains(&hour) || !(0..60).contains(&minute) {
        return None;
    }
    Some(hour * 60 + minute)
}

pub fn snap_minute(minute: i32, step: i32) -> i32 {
    let step = step.max(1);
    (minute as f32 / step as f32).round() as i32 * step
}

/// Week start with Monday or Sunday as the first day.
pub fn week_start(date: NaiveDate, monday_first: bool) -> NaiveDate {
    let offset = if monday_first {
        date.weekday().num_days_from_monday()
    } else {
        date.weekday().num_days_from_sunday()
    } as i64;
    date - Duration::days(offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(value: &str) -> NaiveDate {
        NaiveDate::parse_from_str(value, "%Y-%m-%d").unwrap()
    }

    fn habit(frequency: Frequency, created: &str) -> Habit {
        Habit {
            id: 1,
            name: "Test".to_owned(),
            description: String::new(),
            color: "#39d353".to_owned(),
            frequency,
            start_minute: 9 * 60,
            duration_minutes: 60,
            created_at: format!("{created}T00:00:00+00:00"),
        }
    }

    #[test]
    fn frequency_round_trips() {
        let frequency = Frequency::Weekdays(vec![Weekday::Mon, Weekday::Wed, Weekday::Fri]);
        assert_eq!(frequency.encode(), "weekdays:1,3,5");
        assert_eq!(Frequency::decode("weekdays:1,3,5"), frequency);
        assert_eq!(Frequency::decode("daily"), Frequency::Daily);
        assert_eq!(
            Frequency::decode("weekdays:1,2,3,4,5,6,7"),
            Frequency::Daily
        );
        assert_eq!(Frequency::decode(""), Frequency::Daily);
    }

    #[test]
    fn frequency_is_due_on_expected_days() {
        let frequency = Frequency::Weekdays(vec![Weekday::Mon, Weekday::Fri]);
        assert!(frequency.is_due(date("2026-12-07"))); // Monday
        assert!(!frequency.is_due(date("2026-12-08"))); // Tuesday
        assert!(Frequency::Daily.is_due(date("2026-12-08")));
    }

    #[test]
    fn parses_times() {
        assert_eq!(parse_time("09:30"), Some(570));
        assert_eq!(parse_time("9:05"), Some(545));
        assert_eq!(parse_time("0900"), Some(540));
        assert_eq!(parse_time("23:59"), Some(1439));
        assert_eq!(parse_time("24:00"), None);
        assert_eq!(parse_time("9:60"), None);
        assert_eq!(parse_time("nope"), None);
    }

    #[test]
    fn formats_times_and_ranges() {
        assert_eq!(format_time(0), "00:00");
        assert_eq!(format_time(570), "09:30");
        assert_eq!(format_time_range(570, 45), "09:30–10:15");
        assert_eq!(format_time_range(23 * 60 + 30, 60), "23:30–00:00");
    }

    #[test]
    fn daily_streaks_continue_through_today() {
        let habit = habit(Frequency::Daily, "2026-12-01");
        let mut done = HashSet::new();
        done.insert(date("2026-12-04"));
        done.insert(date("2026-12-05"));
        done.insert(date("2026-12-06"));
        assert_eq!(habit.streaks(&done, date("2026-12-06")), (3, 3));

        // Today has not been completed yet, so the run through yesterday holds.
        assert_eq!(habit.streaks(&done, date("2026-12-07")), (3, 3));

        done.insert(date("2026-12-08"));
        done.insert(date("2026-12-09"));
        assert_eq!(habit.streaks(&done, date("2026-12-09")), (2, 3));
    }

    #[test]
    fn streaks_skip_unscheduled_days() {
        let habit = habit(
            Frequency::Weekdays(vec![Weekday::Fri, Weekday::Mon]),
            "2026-12-01",
        );
        let mut done = HashSet::new();
        done.insert(date("2026-12-04")); // Friday
        done.insert(date("2026-12-07")); // Monday
        assert_eq!(habit.streaks(&done, date("2026-12-07")), (2, 2));
    }

    #[test]
    fn week_starts_follow_configuration() {
        let wednesday = date("2026-12-09");
        assert_eq!(week_start(wednesday, true), date("2026-12-07"));
        assert_eq!(week_start(wednesday, false), date("2026-12-06"));
    }
}
