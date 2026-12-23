//! docs/protocol/ holds one real example of each message. The page's tests read the same files, so
//! the two sides cannot drift apart. After a deliberate change, run with NOODLE_UPDATE_EXAMPLES=1.

use crate::support::{data, Desk};
use noodle_core::protocol::{Action, View};
use noodle_core::time::{MINUTE, SECOND};
use serde_json::json;
use std::path::Path;

fn check(name: &str, value: serde_json::Value) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/protocol").join(name);
    let text = serde_json::to_string_pretty(&value).unwrap() + "\n";
    if std::env::var_os("NOODLE_UPDATE_EXAMPLES").is_some() {
        std::fs::write(&path, &text).unwrap();
    }
    let saved = std::fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
    assert!(saved == text, "docs/protocol/{name} is out of date; run the test with NOODLE_UPDATE_EXAMPLES=1");
}

#[test]
fn examples_match_the_engine() {
    let mut desk = Desk::new(data());
    desk.until_card(31 * MINUTE);
    check("nudge.json", json!(desk.snapshot()));
    desk.run(SECOND);
    desk.click(Action::Start);
    while !matches!(&desk.snapshot().view, View::Running { step } if step.id == "thoracic") {
        desk.run(SECOND);
    }
    check("running.json", json!(desk.snapshot()));
    desk.run(12 * SECOND);
    desk.click(Action::Pause);
    check("paused.json", json!(desk.snapshot()));
    desk.with(|e, now, w| e.change_settings(json!({"language": "ar"}).as_object().unwrap(), now, w)).unwrap();
    check("paused-arabic.json", json!(desk.snapshot()));
    desk.with(|e, now, w| e.change_settings(json!({"language": "system"}).as_object().unwrap(), now, w)).unwrap();
    desk.run(SECOND);
    desk.click(Action::Resume);
    while !matches!(desk.snapshot().view, View::Done { .. }) {
        desk.run(SECOND);
    }
    check("done.json", json!(desk.snapshot()));
    desk.run(5 * SECOND);
    let mut settings = desk.with(|e, now, w| e.settings_view(now, w));
    settings.version = "2.0.0";
    check("settings.json", json!(settings));
    check("history.json", json!(desk.engine.history_view(7, desk.now())));
}
