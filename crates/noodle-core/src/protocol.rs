//! The JSON that travels between the host and its pages. docs/PROTOCOL.md describes it, and
//! docs/protocol/ holds one example of each message, checked by `tests/engine/protocol.rs`.

use crate::card::Size;
use crate::exercise::{Area, Chime, Problem};
use crate::history::{Day, DayRow};
use crate::scheduler::Busy;
use crate::session::{Kind, Mark, PausedBy};
use crate::settings::{Corner, Mascot, Settings, Theme};
use crate::text::Lang;
use serde::{Deserialize, Serialize};

/// What the user did on the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Action {
    Start,
    Snooze {
        minutes: u32,
    },
    Pause,
    Resume,
    Next,
    Previous,
    /// The close button, in every state.
    Stop,
    /// The pointer is on the reminder, so it should not vanish yet.
    Engage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Intent {
    pub session_id: u64,
    pub step_id: u64,
    #[serde(flatten)]
    pub action: Action,
}

/// How a page should look.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Look {
    pub lang: Lang,
    pub dir: &'static str,
    pub theme: Theme,
    pub mascot: Mascot,
}

/// Everything the card needs to draw itself. Each snapshot replaces the one before.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// Rises with every snapshot.
    pub rev: u64,
    /// The host's clock in milliseconds, at the moment this was made.
    pub now: u64,
    pub session_id: u64,
    pub step_id: u64,
    pub kind: Kind,
    pub look: Look,
    pub sound: bool,
    pub corner: Corner,
    pub size: Size,
    pub steps: Vec<StepBrief>,
    #[serde(flatten)]
    pub view: View,
}

/// The part that depends on the state.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "lowercase", rename_all_fields = "camelCase")]
pub enum View {
    Nudge {
        /// Active minutes at the computer.
        screen_min: u32,
        routine_sec: u32,
        snooze_min: u32,
        snooze_options: [u32; 3],
    },
    Running {
        step: Step,
    },
    Paused {
        by: PausedBy,
        step: Step,
    },
    Done {
        seconds: u32,
        exercises: u32,
        today: u32,
        streak: u32,
    },
}

/// One segment of the progress bar.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StepBrief {
    pub id: String,
    pub title: String,
    pub area: Area,
    pub seconds: u32,
    pub mark: Mark,
}

/// The current exercise.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    /// Position in `steps`.
    pub index: usize,
    pub id: String,
    pub area: Area,
    pub title: String,
    pub help: String,
    pub how_to: Vec<String>,
    /// Position on the timeline at `now`.
    pub elapsed_ms: u64,
    pub total_ms: u64,
    /// Whether the timeline is moving. False while paused.
    pub ticking: bool,
    pub phases: Vec<PhaseView>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PhaseView {
    pub pose: String,
    pub move_ms: u32,
    pub hold_ms: u32,
    pub cue: String,
    /// Played when the phase ends.
    pub chime: Option<Chime>,
    pub rep: u32,
    pub reps: u32,
}

/// What Noodle is doing right now, for the tray and the Settings window.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Status {
    /// A card is open.
    Break,
    /// `until` is local time, "2026-03-02T14:30".
    Paused {
        until: String,
    },
    /// Reminders are switched off.
    Off,
    /// Every exercise is switched off.
    Empty,
    OutsideHours {
        until: String,
    },
    /// A reminder is due but held back.
    Waiting {
        reason: Busy,
    },
    Snoozed {
        minutes: u32,
    },
    Counting {
        minutes: u32,
    },
}

/// Something the user should know about, shown at the top of Settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Notice {
    /// A saved file could not be read; it was set aside under the name in `kept`.
    FileReset { file: String, kept: String },
    /// These settings had impossible values and went back to their defaults.
    SettingsReset { keys: Vec<String> },
    /// `exercises.json` is not valid JSON, so the bundled exercises are used.
    ExercisesUnreadable { reason: String },
    /// Entries of `exercises.json` that were left out.
    ExercisesSkipped { problems: Vec<Problem> },
    /// The card could not be drawn, twice in a row.
    CardFailed,
    /// Noodle could not save a file.
    SaveFailed { file: String, reason: String },
    /// Another program uses the port of the local API.
    PortInUse { port: u16 },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ExerciseRow {
    pub id: String,
    pub title: String,
    pub area: Area,
    /// The pose to picture it with.
    pub pose: String,
    pub seconds: u32,
    pub on: bool,
}

/// Everything the Settings window needs.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    pub rev: u64,
    pub version: &'static str,
    pub look: Look,
    pub settings: Settings,
    pub start_with_windows: bool,
    /// True until the user has seen Settings once.
    pub first_run: bool,
    pub exercises: Vec<ExerciseRow>,
    pub status: Status,
    pub notices: Vec<Notice>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct HistoryView {
    pub streak: u32,
    pub today: Day,
    /// Oldest first; the last one is today.
    pub days: Vec<DayRow>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intents_are_read() {
        let read = |json: &str| serde_json::from_str::<Intent>(json);
        let intent = read(r#"{"sessionId":3,"stepId":9,"type":"snooze","minutes":10}"#).unwrap();
        assert_eq!(intent, Intent { session_id: 3, step_id: 9, action: Action::Snooze { minutes: 10 } });
        assert_eq!(read(r#"{"sessionId":3,"stepId":9,"type":"next"}"#).unwrap().action, Action::Next);
        assert!(read(r#"{"sessionId":3,"type":"next"}"#).is_err());
        assert!(read(r#"{"sessionId":3,"stepId":9,"type":"explode"}"#).is_err());
    }
}
