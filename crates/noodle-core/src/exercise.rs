//! The exercise library: `exercises.json`, checked entry by entry so that one bad entry never
//! costs the user the rest. The format is described in docs/EXERCISES.md.

use crate::text::{Lang, Lines, Text};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;

/// The exercises Noodle ships with.
pub const BUNDLED: &str = include_str!("../../../exercises.json");

/// Every pose of the rig in `ui/mascot/poses.js`; `tests/exercises.test.mjs` compares the two lists.
pub const POSES: [&str; 24] = [
    "idle",
    "wave",
    "walk",
    "rollBack",
    "rollForward",
    "celebrate",
    "sleepy",
    "peek",
    "neckRight",
    "neckLeft",
    "tuckStart",
    "tuckIn",
    "doorStart",
    "doorLean",
    "seatStart",
    "seatArch",
    "lookFar",
    "wristRight",
    "wristLeft",
    "trapLeft",
    "trapRight",
    "twistStart",
    "twistLeft",
    "twistRight",
];

/// Pose names from version 1, still accepted in the short form.
const OLD_POSES: [(&str, &str); 7] = [
    ("neck_side", "neckRight"),
    ("chin_tuck", "tuckIn"),
    ("shoulder_rolls", "rollBack"),
    ("thoracic", "seatArch"),
    ("doorway", "doorLean"),
    ("eyes", "lookFar"),
    ("wrist", "wristRight"),
];

const MAX_ENTRIES: usize = 100;
const MAX_PHASES: usize = 200;
const MAX_REPS: u32 = 50;
const MIN_MS: u64 = 5_000;
const MAX_MS: u64 = 15 * 60_000;

/// The part of the body an exercise is for. It sets the colour of the stage behind the mascot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Area {
    Neck,
    Shoulders,
    Chest,
    Back,
    Wrists,
    Eyes,
    Walk,
    #[default]
    Body,
}

/// The sound at the end of a phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Chime {
    Switch,
    End,
}

/// One entry of the timeline that drives the mascot, the cue, the countdown and the sound.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Phase {
    pub pose: String,
    /// Time to move into the pose.
    pub move_ms: u32,
    /// Time in the pose after the move.
    pub hold_ms: u32,
    pub cue: Text,
    pub chime: Option<Chime>,
    /// 1-based repetition and total, both 0 outside a repeated group.
    pub rep: u32,
    pub reps: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exercise {
    pub id: String,
    pub area: Area,
    pub title: Text,
    pub help: Text,
    pub how_to: Lines,
    /// Off until the user turns it on.
    pub optional: bool,
    pub phases: Vec<Phase>,
}

impl Exercise {
    pub fn total_ms(&self) -> u64 {
        self.phases.iter().map(|p| u64::from(p.move_ms) + u64::from(p.hold_ms)).sum()
    }

    /// The pose with the most time in it: the picture of the exercise in a list.
    pub fn main_pose(&self) -> &str {
        let time_in = |pose: &str| self.phases.iter().filter(|p| p.pose == pose).map(|p| p.hold_ms).sum::<u32>();
        self.phases.iter().max_by_key(|p| time_in(&p.pose)).map_or("idle", |p| &p.pose)
    }

    pub fn is_walk(&self) -> bool {
        self.area == Area::Walk
    }
}

/// An entry that was left out, and why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Problem {
    /// The entry's id, or its position in the file when it has none.
    pub entry: String,
    pub reason: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Library {
    pub exercises: Vec<Exercise>,
    pub problems: Vec<Problem>,
}

#[derive(Deserialize)]
struct RawExercise {
    id: String,
    title: Text,
    #[serde(default)]
    area: Option<Area>,
    #[serde(default, alias = "instruction")]
    help: Text,
    #[serde(default)]
    how_to: Lines,
    #[serde(default)]
    optional: bool,
    #[serde(default)]
    phases: Vec<Value>,
    // Short form: one pose held for a while.
    #[serde(default)]
    pose: Option<String>,
    #[serde(default)]
    duration_sec: Option<f64>,
}

/// Phases that are repeated, e.g. `{"reps": 10, "phases": [...]}`.
#[derive(Deserialize)]
struct RawGroup {
    reps: u32,
    phases: Vec<RawPhase>,
    /// Played after the last repetition.
    #[serde(default)]
    chime: Option<Chime>,
}

#[derive(Deserialize)]
struct RawPhase {
    pose: String,
    #[serde(default, rename = "move")]
    move_sec: f64,
    hold: f64,
    cue: Text,
    #[serde(default)]
    chime: Option<Chime>,
}

impl Library {
    pub fn bundled() -> Library {
        Library::parse(BUNDLED).unwrap_or_default()
    }

    /// Reads the file. The outer error is for a file that is not a JSON list at all.
    pub fn parse(json: &str) -> Result<Library, String> {
        let entries = match serde_json::from_str::<Value>(json) {
            Ok(Value::Array(entries)) => entries,
            Ok(_) => return Err("the file must contain a list of exercises".into()),
            Err(error) => return Err(format!("line {}, column {}: {}", error.line(), error.column(), plain(&error))),
        };
        let mut library = Library::default();
        let mut seen = HashSet::new();
        for (index, entry) in entries.into_iter().enumerate() {
            let name = match entry.get("id").and_then(Value::as_str) {
                Some(id) if !id.trim().is_empty() => id.trim().to_string(),
                _ => format!("entry {}", index + 1),
            };
            let result = if index >= MAX_ENTRIES {
                Err(format!("only the first {MAX_ENTRIES} exercises are used"))
            } else {
                serde_json::from_value::<RawExercise>(entry).map_err(|error| plain(&error)).and_then(build)
            };
            match result {
                Ok(exercise) if seen.insert(exercise.id.clone()) => library.exercises.push(exercise),
                Ok(_) => library.problems.push(Problem { entry: name, reason: "this id is used twice".into() }),
                Err(reason) => library.problems.push(Problem { entry: name, reason }),
            }
        }
        Ok(library)
    }

    pub fn titles(&self, lang: Lang) -> impl Iterator<Item = (&str, &str)> {
        self.exercises.iter().map(move |e| (e.id.as_str(), e.title.get(lang)))
    }
}

/// serde's message without the position it appends, which is meaningless for a single entry.
fn plain(error: &serde_json::Error) -> String {
    let text = error.to_string();
    match text.rfind(" at line ") {
        Some(cut) => text[..cut].to_string(),
        None => text,
    }
}

fn build(raw: RawExercise) -> Result<Exercise, String> {
    let id = raw.id.trim().to_string();
    if id.is_empty() || id.len() > 40 {
        return Err("the id must have 1 to 40 characters".into());
    }
    if raw.title.is_empty() || raw.title.len() > 60 {
        return Err("the title must have 1 to 60 characters".into());
    }
    if raw.help.len() > 160 {
        return Err("the help text is longer than 160 characters".into());
    }
    let mut flat = Vec::new();
    if raw.phases.is_empty() {
        let seconds = raw.duration_sec.ok_or("it needs either \"phases\" or \"duration_sec\"")?;
        let held = RawPhase {
            pose: raw.pose.unwrap_or_else(|| "idle".into()),
            move_sec: 1.0,
            hold: seconds - 1.0,
            cue: raw.title.clone(),
            chime: Some(Chime::End),
        };
        flat.push(phase(held, 0, 0)?);
    }
    for item in raw.phases {
        if item.get("phases").is_some() {
            let group: RawGroup = serde_json::from_value(item).map_err(|error| plain(&error))?;
            if group.reps == 0 || group.reps > MAX_REPS || group.phases.is_empty() {
                return Err(format!("a repeated group needs phases and 1 to {MAX_REPS} reps"));
            }
            let phases = group.phases.into_iter().map(|p| phase(p, 1, group.reps)).collect::<Result<Vec<_>, _>>()?;
            for rep in 1..=group.reps {
                flat.extend(phases.iter().cloned().map(|p| Phase { rep, ..p }));
            }
            if let (Some(chime), Some(last)) = (group.chime, flat.last_mut()) {
                last.chime = Some(chime);
            }
        } else {
            let item: RawPhase = serde_json::from_value(item).map_err(|error| plain(&error))?;
            flat.push(phase(item, 0, 0)?);
        }
        if flat.len() > MAX_PHASES {
            return Err(format!("it has more than {MAX_PHASES} phases"));
        }
    }
    let area = raw.area.unwrap_or(if flat.iter().all(|p| p.pose == "walk") { Area::Walk } else { Area::Body });
    let exercise =
        Exercise { id, area, title: raw.title, help: raw.help, how_to: raw.how_to, optional: raw.optional, phases: flat };
    match exercise.total_ms() {
        MIN_MS..=MAX_MS => Ok(exercise),
        _ => Err("it must take between 5 seconds and 15 minutes".into()),
    }
}

fn phase(raw: RawPhase, rep: u32, reps: u32) -> Result<Phase, String> {
    let pose = OLD_POSES.iter().find(|(old, _)| *old == raw.pose).map_or(raw.pose.as_str(), |(_, new)| new);
    if !POSES.contains(&pose) {
        return Err(format!("unknown pose \"{}\"; use one of {}", raw.pose, POSES.join(", ")));
    }
    if raw.cue.is_empty() || raw.cue.len() > 60 {
        return Err("every phase needs a cue of 1 to 60 characters".into());
    }
    let millis = |seconds: f64, what: &str| match seconds {
        s if (0.0..=900.0).contains(&s) => Ok((s * 1000.0).round() as u32),
        _ => Err(format!("\"{what}\" must be between 0 and 900 seconds")),
    };
    Ok(Phase {
        pose: pose.to_string(),
        move_ms: millis(raw.move_sec, "move")?,
        hold_ms: millis(raw.hold, "hold")?,
        cue: raw.cue,
        chime: raw.chime,
        rep,
        reps,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(json: &str) -> Library {
        Library::parse(&format!("[{json}]")).unwrap()
    }

    #[test]
    fn bundled_exercises_are_all_valid() {
        let library = Library::parse(BUNDLED).unwrap();
        assert_eq!(library.problems, []);
        assert_eq!(library.exercises.len(), 10);
        for exercise in &library.exercises {
            assert_ne!(exercise.title.en, exercise.title.ar, "{} has no Arabic title", exercise.id);
            assert_eq!(exercise.how_to.en.len(), exercise.how_to.ar.len(), "{}", exercise.id);
            assert!(exercise.phases.iter().all(|p| p.cue.en != p.cue.ar), "{} has a cue in one language", exercise.id);
            assert!(
                exercise.phases.iter().all(|p| p.cue.len() <= 24),
                "{} has a cue that is too long to read at a glance",
                exercise.id
            );
            assert_eq!(exercise.phases.last().unwrap().chime, Some(Chime::End), "{} ends without a sound", exercise.id);
        }
        assert!(library.exercises.iter().any(Exercise::is_walk));
    }

    #[test]
    fn repeated_groups_are_written_out() {
        let library = one(r#"{"id":"x","title":"X","phases":[
                {"pose":"idle","hold":3,"cue":"Ready"},
                {"reps":2,"chime":"end","phases":[{"pose":"tuckIn","move":1,"hold":4,"cue":"In"},{"pose":"idle","move":0.5,"hold":1.5,"cue":"Out"}]}]}"#);
        let phases = &library.exercises[0].phases;
        let brief: Vec<_> = phases.iter().map(|p| (p.cue.en.as_str(), p.rep, p.reps, p.chime)).collect();
        assert_eq!(
            brief,
            [("Ready", 0, 0, None), ("In", 1, 2, None), ("Out", 1, 2, None), ("In", 2, 2, None), ("Out", 2, 2, Some(Chime::End))]
        );
        assert_eq!(library.exercises[0].total_ms(), 17_000);
    }

    #[test]
    fn version_1_entries_still_load() {
        let library = one(
            r#"{"id":"mine","title":"Mine","instruction":"Do it.","duration_sec":40,"duration_label":"40 sec","pose":"neck_side","how_to":["One.","Two."]}"#,
        );
        assert_eq!(library.problems, []);
        let exercise = &library.exercises[0];
        assert_eq!((exercise.help.en.as_str(), exercise.phases.len(), exercise.total_ms()), ("Do it.", 1, 40_000));
        assert_eq!((exercise.phases[0].pose.as_str(), exercise.area), ("neckRight", Area::Body));
        assert_eq!(one(r#"{"id":"w","title":"W","duration_sec":60,"pose":"walk"}"#).exercises[0].area, Area::Walk);
    }

    #[test]
    fn bad_entries_are_skipped_with_a_reason() {
        let good = r#"{"id":"good","title":"Good","duration_sec":20,"pose":"idle"}"#;
        for (bad, expected) in [
            (r#"{"id":"a","title":"A","pose":"idle"}"#, "duration_sec"),
            (r#"{"id":"a","title":"A","pose":"fly","duration_sec":20}"#, "unknown pose \"fly\""),
            (r#"{"id":"a","title":"A","pose":"idle","duration_sec":"long"}"#, "invalid type"),
            (r#"{"id":"a","title":"A","pose":"idle","duration_sec":-4}"#, "between 0 and 900"),
            (r#"{"id":"a","title":"A","pose":"idle","duration_sec":2}"#, "between 5 seconds"),
            (r#"{"id":"a","title":"","pose":"idle","duration_sec":20}"#, "title"),
            (r#"{"title":"A","pose":"idle","duration_sec":20}"#, "missing field `id`"),
            (r#"{"id":"good","title":"Again","pose":"idle","duration_sec":20}"#, "used twice"),
            (r#"{"id":"a","title":"A","phases":[{"reps":0,"phases":[]}]}"#, "reps"),
            (r#"{"id":"a","title":"A","area":"tail","pose":"idle","duration_sec":20}"#, "tail"),
            (r#"{"id":"a","title":"A","phases":[{"pose":"idle","cue":"Go"}]}"#, "missing field `hold`"),
            (r#"7"#, "invalid type"),
        ] {
            let library = Library::parse(&format!("[{good},{bad}]")).unwrap();
            assert_eq!(library.exercises.len(), 1, "{bad}");
            assert_eq!(library.problems.len(), 1, "{bad}");
            let reason = &library.problems[0].reason;
            assert!(reason.contains(expected), "{bad} gave: {reason}");
            assert!(!reason.contains("at line"), "{reason}");
        }
    }

    #[test]
    fn the_examples_in_the_guide_work() {
        let guide = include_str!("../../../docs/EXERCISES.md").replace("\r\n", "\n");
        let examples: Vec<&str> = guide.split("```json\n").skip(1).filter_map(|rest| rest.split("```").next()).collect();
        assert_eq!(examples.len(), 2);
        assert_eq!(one(&examples.join(",")).problems, []);
        assert!(POSES.iter().all(|pose| guide.contains(&format!("`{pose}`"))));
    }

    #[test]
    fn a_typo_names_the_place() {
        let error = Library::parse("[\n  {\"id\": \"a\",}\n]").unwrap_err();
        assert!(error.starts_with("line 2, column"), "{error}");
        assert!(Library::parse("{}").is_err());
    }
}
