//! Brings the data of version 1 over: `config.json` and `exercises.json` from its program folder,
//! `log.json` and `state.json` from `%APPDATA%\noodle`.

use crate::exercise::BUNDLED;
use crate::history::{Day, History};
use chrono::NaiveDate;
use serde_json::{json, Map, Value};

/// The exercises version 1 shipped with, over all its releases: id, seconds and instruction. An
/// entry that still matches was never edited, so the new version of that exercise replaces it.
const OLD_DEFAULTS: [(&str, f64, &str); 8] = [
    ("neck_side", 40.0, "Ear toward shoulder, other shoulder stays down."),
    ("chin_tuck", 30.0, "Pull your chin straight back to make a double chin."),
    ("doorway", 30.0, "Forearms on the frame, lean gently forward."),
    ("shoulder_rolls", 20.0, "Roll shoulders back slowly, then forward."),
    ("wrist", 30.0, "Arm out, palm down, gently pull fingers back."),
    ("thoracic", 40.0, "Hands behind your head, arch back over your chair."),
    ("eyes", 20.0, "Look at something about 6 metres away."),
    ("walk", 120.0, "Get up and walk. Refill your water, rest your eyes."),
];

/// Turns a version 1 `config.json` into a change to the default settings. `walk_after_min` is left
/// out on purpose: it made nearly every break a walk.
pub fn config(old: &Value) -> Map<String, Value> {
    let number =
        |key: &str, low: f64, high: f64| old.get(key).and_then(Value::as_f64).map(|v| json!(v.round().clamp(low, high) as u32));
    let mut api = Map::new();
    let mut new = Map::new();
    let put = |map: &mut Map<String, Value>, key: &str, value: Option<Value>| {
        if let Some(value) = value {
            map.insert(key.into(), value);
        }
    };
    put(&mut new, "reminders", old.get("screen_time").filter(|v| v.is_boolean()).cloned());
    put(&mut new, "intervalMin", number("screen_time_min", 5.0, 240.0));
    put(&mut new, "idleResetMin", number("idle_reset_min", 1.0, 60.0));
    put(&mut new, "walkEvery", number("walk_every_sessions", 1.0, 20.0));
    put(&mut api, "port", number("port", 1024.0, 65535.0));
    put(&mut api, "startDelaySec", number("start_delay_sec", 0.0, 3600.0));
    put(&mut api, "cooldownMin", number("cooldown_min", 0.0, 1440.0));
    put(&mut new, "api", Some(api.into()));
    new
}

/// Turns the breaks per day of `log.json` into history.
pub fn log(old: &Value) -> History {
    let mut history = History::default();
    for (date, count) in old.as_object().into_iter().flatten() {
        if let (Ok(date), Some(count @ 1..)) = (date.parse::<NaiveDate>(), count.as_u64()) {
            history.days.insert(date, Day { completed: count.min(1000) as u32, ..Day::default() });
        }
    }
    history
}

/// The bundled exercises plus the ones the user added or edited in version 1. `None` if there are none.
pub fn exercises(old: &str) -> Option<String> {
    let untouched = |entry: &Value| {
        OLD_DEFAULTS.iter().any(|(id, seconds, instruction)| {
            entry["id"] == *id && entry["duration_sec"].as_f64() == Some(*seconds) && entry["instruction"] == *instruction
        })
    };
    let own: Vec<Value> = serde_json::from_str::<Vec<Value>>(old).ok()?.into_iter().filter(|e| !untouched(e)).collect();
    if own.is_empty() {
        return None;
    }
    let mut all: Vec<Value> = serde_json::from_str(BUNDLED).ok()?;
    all.retain(|entry| own.iter().all(|mine| mine["id"] != entry["id"]));
    all.extend(own);
    serde_json::to_string_pretty(&all).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercise::Library;
    use crate::settings::Settings;

    #[test]
    fn config_json() {
        let old = json!({
            "cooldown_min": 25, "start_delay_sec": 30, "port": 5000, "walk_every_sessions": 4, "walk_after_min": 10,
            "screen_time": false, "screen_time_min": 2, "idle_reset_min": 7
        });
        let settings = Settings::default().with(&config(&old)).unwrap();
        assert_eq!((settings.reminders, settings.interval_min, settings.idle_reset_min), (false, 5, 7));
        assert_eq!((settings.api.port, settings.api.start_delay_sec, settings.walk_every), (5000, 30, 4));
        assert_eq!(Settings::default().with(&config(&json!({"port": "x"}))).unwrap(), Settings::default());
    }

    #[test]
    fn log_json() {
        let history = log(&json!({"2026-02-27": 3, "2026-02-28": 0, "junk": 4, "2026-03-01": "x"}));
        assert_eq!(history.days.len(), 1);
        assert_eq!(history.day("2026-02-27".parse().unwrap()).completed, 3);
    }

    #[test]
    fn only_the_users_own_exercises_are_kept() {
        let default = |(id, seconds, instruction): (&str, f64, &str)| json!({"id": id, "title": id, "duration_sec": seconds, "instruction": instruction, "pose": "idle"});
        let mut old: Vec<Value> = OLD_DEFAULTS.into_iter().map(default).collect();
        assert_eq!(exercises(&json!(old).to_string()), None);
        old[1]["duration_sec"] = json!(60);
        old.push(json!({"id": "calf", "title": "Calf stretch", "duration_sec": 30, "instruction": "Push the wall.", "pose": "doorway"}));
        let library = Library::parse(&exercises(&json!(old).to_string()).unwrap()).unwrap();
        assert_eq!(library.problems, []);
        assert_eq!(library.exercises.len(), 11);
        let chin = library.exercises.iter().find(|e| e.id == "chin_tuck").unwrap();
        assert_eq!(chin.total_ms(), 60_000);
        assert_eq!(exercises("not json"), None);
    }
}
