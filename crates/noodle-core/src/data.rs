//! Loads everything Noodle keeps on disk, and brings it up to date.

use crate::exercise::BUNDLED;
use crate::history::History;
use crate::migrate;
use crate::protocol::Notice;
use crate::settings::Settings;
use crate::store::{decode, Loaded, Store, EXERCISES, HISTORY, SETTINGS, STATE};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// What the engine remembers between runs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct State {
    pub version: u32,
    /// When the last break ended, in milliseconds since 1970.
    pub last_break_end: Option<i64>,
    /// Reminders are paused until then, in milliseconds since 1970.
    pub paused_until: Option<i64>,
    /// Stretch breaks since the last walk.
    pub since_walk: u32,
    /// Counts breaks; `last_used` holds the count at which each exercise was last done.
    pub breaks: u64,
    pub last_used: BTreeMap<String, u64>,
    /// Fingerprint of the `exercises.json` Noodle last wrote. While the file still matches, the user
    /// has not edited it and an update may replace it.
    pub exercises_written: String,
}

impl Default for State {
    fn default() -> Self {
        State {
            version: 2,
            last_break_end: None,
            paused_until: None,
            since_walk: 0,
            breaks: 0,
            last_used: BTreeMap::new(),
            exercises_written: String::new(),
        }
    }
}

pub struct Data {
    pub settings: Settings,
    pub state: State,
    pub history: History,
    pub notices: Vec<Notice>,
    /// There were no settings yet.
    pub first_run: bool,
}

/// Loads all files. `old_app` is the program folder of version 1, if it was found.
pub fn load(store: &Store, old_app: Option<&Path>) -> Data {
    let mut notices = Vec::new();
    let old_file = |name: &str| fs::read(old_app?.join(name)).ok().map(|bytes| decode(&bytes));

    let mut first_run = false;
    let settings = match store.load::<Value>(SETTINGS) {
        Loaded::Ok(saved) => {
            let (settings, keys) = Settings::from_saved(&saved);
            if !keys.is_empty() {
                notices.push(Notice::SettingsReset { keys });
            }
            settings
        }
        Loaded::Reset(kept) => {
            notices.push(Notice::FileReset { file: SETTINGS.into(), kept });
            Settings::default()
        }
        Loaded::Missing => {
            first_run = true;
            let old = old_file("config.json").and_then(|text| serde_json::from_str::<Value>(&text).ok());
            old.and_then(|old| Settings::default().with(&migrate::config(&old)).ok()).unwrap_or_default()
        }
    };

    let mut state = match store.load::<Value>(STATE) {
        // Version 1 used the same file name without a version.
        Loaded::Ok(saved) if saved.get("version").is_none() => {
            State { last_break_end: saved["lastEnd"].as_i64().filter(|end| *end > 0), ..State::default() }
        }
        Loaded::Ok(saved) => serde_json::from_value(saved).unwrap_or_default(),
        Loaded::Missing | Loaded::Reset(_) => State::default(),
    };

    let history = match store.load::<History>(HISTORY) {
        Loaded::Ok(history) => history,
        Loaded::Reset(kept) => {
            notices.push(Notice::FileReset { file: HISTORY.into(), kept });
            History::default()
        }
        Loaded::Missing => store
            .read("log.json")
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .map(|old| migrate::log(&old))
            .unwrap_or_default(),
    };

    let current = store.read(EXERCISES);
    let fresh = match &current {
        None => Some(old_file(EXERCISES).and_then(|old| migrate::exercises(&old)).unwrap_or_else(|| BUNDLED.into())),
        Some(text) if fingerprint(text) == state.exercises_written && text != BUNDLED => Some(BUNDLED.into()),
        Some(_) => None,
    };
    if let Some(text) = fresh {
        match store.write(EXERCISES, &text) {
            // A file with the user's own exercises must never be replaced by an update.
            Ok(()) if text == BUNDLED => state.exercises_written = fingerprint(BUNDLED),
            Ok(()) => {}
            Err(error) => notices.push(Notice::SaveFailed { file: EXERCISES.into(), reason: error.to_string() }),
        }
    }

    Data { settings, state, history, notices, first_run }
}

/// FNV-1a, to notice edits. It does not protect against anything.
pub fn fingerprint(text: &str) -> String {
    let hash = text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3));
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::testing::TempStore;

    #[test]
    fn a_first_run_starts_with_defaults() {
        let temp = TempStore::create();
        let data = load(&temp.0, None);
        assert!(data.first_run && data.notices.is_empty());
        assert_eq!((data.settings, data.history), (Settings::default(), History::default()));
        assert_eq!(temp.0.read(EXERCISES).unwrap(), BUNDLED);
    }

    #[test]
    fn version_1_is_brought_over() {
        let temp = TempStore::create();
        temp.0.write("state.json", r#"{"lastEnd":1772445000000,"lastWalk":1,"sessions":9}"#).unwrap();
        temp.0.write("log.json", r#"{"2026-03-01":4}"#).unwrap();
        let app = TempStore::create();
        app.0.write("config.json", r#"{"screen_time_min":50}"#).unwrap();
        app.0.write("exercises.json", r#"[{"id":"calf","title":"Calf","duration_sec":30,"pose":"idle"}]"#).unwrap();
        let data = load(&temp.0, Some(app.0.dir()));
        assert_eq!(data.settings.interval_min, 50);
        assert_eq!(data.state, State { last_break_end: Some(1772445000000), ..State::default() });
        assert_eq!(data.history.day("2026-03-01".parse().unwrap()).completed, 4);
        assert!(temp.0.read(EXERCISES).unwrap().contains("calf"));
        assert!(temp.0.read(EXERCISES).unwrap().contains("neck_side"));
    }

    #[test]
    fn an_update_replaces_only_an_unedited_exercise_file() {
        let temp = TempStore::create();
        temp.0.write(EXERCISES, "[]").unwrap();
        let state =
            |written: &str| serde_json::to_string(&State { exercises_written: written.into(), ..State::default() }).unwrap();
        temp.0.write(STATE, &state("")).unwrap();
        load(&temp.0, None);
        assert_eq!(temp.0.read(EXERCISES).unwrap(), "[]", "the user wrote this file");
        temp.0.write(STATE, &state(&fingerprint("[]"))).unwrap();
        let data = load(&temp.0, None);
        assert_eq!(temp.0.read(EXERCISES).unwrap(), BUNDLED);
        assert_eq!(data.state.exercises_written, fingerprint(BUNDLED));
    }

    #[test]
    fn damaged_files_are_reported_and_kept() {
        let temp = TempStore::create();
        for name in [SETTINGS, HISTORY, STATE] {
            temp.0.write(name, "{oops").unwrap();
        }
        let data = load(&temp.0, None);
        assert_eq!(data.notices.len(), 2);
        assert!(!data.first_run);
        assert_eq!(temp.0.read("settings.json.damaged").unwrap(), "{oops");
        temp.0.write(SETTINGS, r#"{"version":2,"intervalMin":-3}"#).unwrap();
        assert_eq!(load(&temp.0, None).notices, [Notice::SettingsReset { keys: vec!["intervalMin".into()] }]);
    }
}
