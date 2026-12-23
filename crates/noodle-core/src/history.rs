//! What happened on each day: `history.json`. Days are local dates.

use crate::settings::WorkHours;
use chrono::{Datelike, Days, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// How a break ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    /// The routine reached its end with at least one exercise done.
    Completed,
    /// Stopped early, but at least one exercise was done.
    Partial,
    /// Closed or skipped without doing an exercise.
    Skipped,
    /// Nobody touched the reminder.
    Missed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Day {
    pub completed: u32,
    pub partial: u32,
    pub skipped: u32,
    pub missed: u32,
    /// Seconds spent exercising.
    pub seconds: u32,
}

impl Day {
    /// Breaks in which something was done.
    pub fn taken(&self) -> u32 {
        self.completed + self.partial
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct History {
    pub version: u32,
    pub days: BTreeMap<NaiveDate, Day>,
}

impl Default for History {
    fn default() -> Self {
        History { version: 2, days: BTreeMap::new() }
    }
}

/// About three years; older days are dropped.
const KEEP_DAYS: u64 = 1100;

impl History {
    pub fn record(&mut self, date: NaiveDate, outcome: Outcome, seconds: u32) {
        let day = self.days.entry(date).or_default();
        *match outcome {
            Outcome::Completed => &mut day.completed,
            Outcome::Partial => &mut day.partial,
            Outcome::Skipped => &mut day.skipped,
            Outcome::Missed => &mut day.missed,
        } += 1;
        day.seconds += seconds;
        if let Some(oldest) = date.checked_sub_days(Days::new(KEEP_DAYS)) {
            self.days = self.days.split_off(&oldest);
        }
    }

    pub fn day(&self, date: NaiveDate) -> Day {
        self.days.get(&date).copied().unwrap_or_default()
    }

    /// Days in a row with a break taken, up to today. Today does not break the streak while it is
    /// still empty, and neither do the user's days off.
    pub fn streak(&self, today: NaiveDate, hours: &WorkHours) -> u32 {
        let mut streak = 0;
        let mut date = today;
        loop {
            if self.day(date).taken() > 0 {
                streak += 1;
            } else if date != today && (!hours.enabled || hours.is_day(date.into())) {
                return streak;
            }
            match date.pred_opt() {
                Some(previous) if self.days.first_key_value().is_some_and(|(first, _)| previous >= *first) => date = previous,
                _ => return streak,
            }
        }
    }

    /// The last `count` days, oldest first, ending today.
    pub fn recent(&self, today: NaiveDate, count: u32) -> Vec<DayRow> {
        (0..u64::from(count))
            .rev()
            .filter_map(|back| today.checked_sub_days(Days::new(back)))
            .map(|date| DayRow { date, weekday: date.weekday().num_days_from_sunday() as u8, day: self.day(date) })
            .collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct DayRow {
    pub date: NaiveDate,
    /// 0 is Sunday.
    pub weekday: u8,
    #[serde(flatten)]
    pub day: Day,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    fn day(text: &str) -> NaiveDate {
        text.parse().unwrap()
    }

    #[test]
    fn counts_and_reads_back() {
        let mut history = History::default();
        history.record(day("2026-03-02"), Outcome::Completed, 180);
        history.record(day("2026-03-02"), Outcome::Missed, 0);
        history.record(day("2026-03-02"), Outcome::Partial, 40);
        let today = history.day(day("2026-03-02"));
        assert_eq!((today.taken(), today.missed, today.seconds), (2, 1, 220));
        let json = serde_json::to_string(&history).unwrap();
        assert!(json.contains(r#""2026-03-02":{"completed":1"#), "{json}");
        assert_eq!(serde_json::from_str::<History>(&json).unwrap(), history);
        let week = history.recent(day("2026-03-03"), 7);
        assert_eq!((week.len(), week[5].day, week[6].weekday), (7, today, 2));
    }

    #[test]
    fn streak_ignores_an_empty_today_and_days_off() {
        let mut history = History::default();
        let mut hours = Settings::default().work_hours;
        assert_eq!(history.streak(day("2026-03-09"), &hours), 0);
        // Wednesday, Thursday, then Sunday.
        for date in ["2026-03-04", "2026-03-05", "2026-03-08"] {
            history.record(day(date), Outcome::Completed, 60);
        }
        assert_eq!(history.streak(day("2026-03-09"), &hours), 1);
        hours.enabled = true;
        hours.days = vec![0, 1, 2, 3, 4];
        assert_eq!(history.streak(day("2026-03-09"), &hours), 3);
        history.record(day("2026-03-09"), Outcome::Completed, 60);
        assert_eq!(history.streak(day("2026-03-09"), &hours), 4);
        assert_eq!(history.streak(day("2026-03-12"), &hours), 0, "two empty work days end it");
    }

    #[test]
    fn a_missed_reminder_is_not_a_streak() {
        let mut history = History::default();
        history.record(day("2026-03-02"), Outcome::Missed, 0);
        history.record(day("2026-03-02"), Outcome::Skipped, 0);
        assert_eq!(history.streak(day("2026-03-02"), &Settings::default().work_hours), 0);
    }

    #[test]
    fn very_old_days_are_dropped() {
        let mut history = History::default();
        history.record(day("2020-01-01"), Outcome::Completed, 1);
        history.record(day("2026-03-02"), Outcome::Completed, 1);
        assert_eq!(history.days.len(), 1);
    }
}
