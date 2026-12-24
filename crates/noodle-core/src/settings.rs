//! User settings: `settings.json`. Reading is forgiving (a bad value falls back to its default and
//! is reported), changing is strict (a bad value is refused).

use crate::exercise::{Exercise, Library};
use crate::text::Lang;
use crate::time::parse_hhmm;
use chrono::{Datelike, Duration, NaiveDateTime, NaiveTime};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

pub const DEFAULT_PORT: u16 = 47321;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LanguageChoice {
    System,
    En,
    Ar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeChoice {
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mascot {
    Toni,
    Sammy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Corner {
    BottomRight,
    BottomLeft,
    TopRight,
    TopLeft,
}

/// The hours in which Noodle may remind you by itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkHours {
    pub enabled: bool,
    pub start: String,
    pub end: String,
    /// 0 is Sunday, 6 is Saturday.
    pub days: Vec<u8>,
}

/// The local HTTP API used by scripts and the Claude Code hooks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiSettings {
    pub port: u16,
    /// Seconds between `/start` and the reminder.
    pub start_delay_sec: u32,
    /// Minutes after a break in which `/start` stays quiet.
    pub cooldown_min: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub version: u32,
    /// Remind after `interval_min` active minutes.
    pub reminders: bool,
    pub interval_min: u32,
    /// Minutes away from the computer that count as a break.
    pub idle_reset_min: u32,
    /// Length of a stretch routine: 1, 3 or 5 minutes.
    pub routine_min: u32,
    /// Every Nth break is a walk; 0 means never.
    pub walk_every: u32,
    /// What the snooze button does; the menu offers the other lengths.
    pub snooze_min: u32,
    pub language: LanguageChoice,
    pub theme: ThemeChoice,
    pub mascot: Mascot,
    pub corner: Corner,
    pub sound: bool,
    /// Wait while a full-screen app, a presentation or a call is running.
    pub smart_pause: bool,
    pub work_hours: WorkHours,
    /// Exercises the user switched on or off. Others follow their own default.
    pub exercises: BTreeMap<String, bool>,
    /// Exercise ids in the user's order. Others follow in the order of the file.
    pub exercise_order: Vec<String>,
    pub api: ApiSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            version: 2,
            reminders: true,
            interval_min: 30,
            idle_reset_min: 5,
            routine_min: 3,
            walk_every: 4,
            snooze_min: 10,
            language: LanguageChoice::System,
            theme: ThemeChoice::System,
            mascot: Mascot::Toni,
            corner: Corner::BottomRight,
            sound: true,
            smart_pause: true,
            work_hours: WorkHours { enabled: false, start: "09:00".into(), end: "18:00".into(), days: (0..7).collect() },
            exercises: BTreeMap::new(),
            exercise_order: Vec::new(),
            api: ApiSettings { port: DEFAULT_PORT, start_delay_sec: 20, cooldown_min: 25 },
        }
    }
}

pub const ROUTINE_MINUTES: [u32; 3] = [1, 3, 5];
pub const SNOOZE_MINUTES: [u32; 3] = [5, 10, 30];

impl Settings {
    /// Reads saved settings, keeping every value that makes sense. Returns the names of the ones that did not.
    pub fn from_saved(saved: &Value) -> (Settings, Vec<String>) {
        let mut settings = Settings::default();
        let mut ignored = Vec::new();
        for (key, value) in saved.as_object().into_iter().flatten() {
            if key == "version" {
                continue;
            }
            match settings.with(&Map::from_iter([(key.clone(), value.clone())])) {
                Ok(next) => settings = next,
                Err(_) => ignored.push(key.clone()),
            }
        }
        (settings, ignored)
    }

    /// Applies a partial change such as `{"intervalMin": 45, "workHours": {"enabled": true}}`.
    pub fn with(&self, patch: &Map<String, Value>) -> Result<Settings, String> {
        let mut merged = serde_json::to_value(self).map_err(|e| e.to_string())?;
        for (key, value) in patch {
            let slot = merged.get_mut(key).filter(|_| key != "version").ok_or(format!("unknown setting \"{key}\""))?;
            match (slot.as_object_mut(), value.as_object()) {
                (Some(old), Some(new)) => old.extend(new.clone()),
                _ => *slot = value.clone(),
            }
        }
        let next: Settings = serde_json::from_value(merged).map_err(|e| e.to_string())?;
        next.check()?;
        Ok(next)
    }

    fn check(&self) -> Result<(), String> {
        let range = |name: &str, value: u32, low: u32, high: u32| match value {
            v if (low..=high).contains(&v) => Ok(()),
            _ => Err(format!("{name} must be between {low} and {high}")),
        };
        range("intervalMin", self.interval_min, 5, 240)?;
        range("idleResetMin", self.idle_reset_min, 1, 60)?;
        range("walkEvery", self.walk_every, 0, 20)?;
        range("api.startDelaySec", self.api.start_delay_sec, 0, 3600)?;
        range("api.cooldownMin", self.api.cooldown_min, 0, 1440)?;
        range("api.port", self.api.port.into(), 1024, 65535)?;
        if !ROUTINE_MINUTES.contains(&self.routine_min) {
            return Err("routineMin must be 1, 3 or 5".into());
        }
        if !SNOOZE_MINUTES.contains(&self.snooze_min) {
            return Err("snoozeMin must be 5, 10 or 30".into());
        }
        let hours = &self.work_hours;
        if parse_hhmm(&hours.start).is_none() || parse_hhmm(&hours.end).is_none() || hours.start == hours.end {
            return Err("workHours needs two different times such as \"09:00\"".into());
        }
        if hours.days.is_empty() || hours.days.iter().any(|day| *day > 6) {
            return Err("workHours.days needs at least one day from 0 (Sunday) to 6".into());
        }
        Ok(())
    }

    pub fn is_on(&self, exercise: &Exercise) -> bool {
        self.exercises.get(&exercise.id).copied().unwrap_or(!exercise.optional)
    }

    /// All exercises in the order the user gave them.
    pub fn in_order<'a>(&self, library: &'a Library) -> Vec<&'a Exercise> {
        let place = |e: &&Exercise| self.exercise_order.iter().position(|id| *id == e.id).unwrap_or(usize::MAX);
        let mut exercises: Vec<&Exercise> = library.exercises.iter().collect();
        exercises.sort_by_key(place);
        exercises
    }

    pub fn lang(&self, system: Lang) -> Lang {
        match self.language {
            LanguageChoice::System => system,
            LanguageChoice::En => Lang::En,
            LanguageChoice::Ar => Lang::Ar,
        }
    }

    pub fn theme(&self, system_is_dark: bool) -> Theme {
        match self.theme {
            ThemeChoice::Light => Theme::Light,
            ThemeChoice::Dark => Theme::Dark,
            ThemeChoice::System if system_is_dark => Theme::Dark,
            ThemeChoice::System => Theme::Light,
        }
    }
}

impl WorkHours {
    fn times(&self) -> (NaiveTime, NaiveTime) {
        (parse_hhmm(&self.start).unwrap_or(NaiveTime::MIN), parse_hhmm(&self.end).unwrap_or(NaiveTime::MIN))
    }

    /// Whether reminders are allowed now. A shift past midnight belongs to the day it started on.
    pub fn allow(&self, now: NaiveDateTime) -> bool {
        if !self.enabled {
            return true;
        }
        let (start, end) = self.times();
        let time = now.time();
        if start < end {
            self.is_day(now) && start <= time && time < end
        } else {
            (self.is_day(now) && time >= start) || (self.is_day(now - Duration::days(1)) && time < end)
        }
    }

    /// When the next shift starts, as a local time.
    pub fn next_start(&self, now: NaiveDateTime) -> NaiveDateTime {
        let start = self.times().0;
        (0..=7)
            .map(|days| (now.date() + Duration::days(days)).and_time(start))
            .find(|at| *at > now && self.is_day(*at))
            .unwrap_or(now)
    }

    pub fn is_day(&self, at: NaiveDateTime) -> bool {
        self.days.contains(&(at.weekday().num_days_from_sunday() as u8))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn local(text: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M").unwrap()
    }

    #[test]
    fn saved_settings_keep_every_good_value() {
        let (settings, ignored) = Settings::from_saved(&json!({
            "version": 2, "intervalMin": 45, "routineMin": 7, "sound": "loud", "mascot": "sammy",
            "workHours": {"enabled": true}, "future": 1, "exercises": {"doorway": true}
        }));
        assert_eq!((settings.interval_min, settings.routine_min, settings.sound), (45, 3, true));
        assert_eq!(settings.mascot, Mascot::Sammy);
        assert!(settings.work_hours.enabled && settings.work_hours.start == "09:00");
        assert_eq!(settings.exercises.get("doorway"), Some(&true));
        assert_eq!(ignored, ["future", "routineMin", "sound"]);
    }

    #[test]
    fn saved_settings_round_trip() {
        let mut settings = Settings { interval_min: 50, ..Settings::default() };
        settings.exercises.insert("walk".into(), false);
        let (read, ignored) = Settings::from_saved(&serde_json::to_value(&settings).unwrap());
        assert_eq!((read, ignored), (settings, vec![]));
    }

    #[test]
    fn changes_are_checked() {
        let settings = Settings::default();
        let patch = |value: Value| settings.with(value.as_object().unwrap());
        assert_eq!(patch(json!({"intervalMin": 60})).unwrap().interval_min, 60);
        assert_eq!(patch(json!({"exercises": {"eyes": false}})).unwrap().exercises.len(), 1);
        for bad in [
            json!({"intervalMin": 1}),
            json!({"intervalMin": "60"}),
            json!({"nope": 1}),
            json!({"version": 9}),
            json!({"api": {"port": 80}}),
            json!({"workHours": {"start": "25:00"}}),
            json!({"workHours": {"days": []}}),
            json!({"corner": "middle"}),
        ] {
            assert!(patch(bad.clone()).is_err(), "{bad}");
        }
    }

    #[test]
    fn work_hours() {
        let mut hours = Settings::default().work_hours;
        assert!(hours.allow(local("2026-03-02 03:00")), "off means always allowed");
        hours.enabled = true;
        hours.days = vec![0, 1, 2, 3, 4]; // Sunday to Thursday
        assert!(hours.allow(local("2026-03-02 09:00")));
        assert!(!hours.allow(local("2026-03-02 18:00")));
        assert!(!hours.allow(local("2026-03-06 12:00")), "Friday is off");
        assert_eq!(hours.next_start(local("2026-03-05 18:30")), local("2026-03-08 09:00"));
        assert_eq!(hours.next_start(local("2026-03-02 08:00")), local("2026-03-02 09:00"));
        // A night shift that starts on Thursday still counts early on Friday.
        (hours.start, hours.end) = ("22:00".into(), "06:00".into());
        assert!(hours.allow(local("2026-03-06 05:59")));
        assert!(!hours.allow(local("2026-03-06 22:30")));
        assert!(!hours.allow(local("2026-03-07 05:00")));
    }
}
