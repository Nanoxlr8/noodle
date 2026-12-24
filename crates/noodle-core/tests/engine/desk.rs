//! The engine as the user meets it, on a pretend computer.

use crate::support::{data, Desk, Page};
use noodle_core::engine::{ApiCall, PauseFor};
use noodle_core::protocol::{Action, Notice, Status, View};
use noodle_core::scheduler::Busy;
use noodle_core::session::Mark;
use noodle_core::time::{MINUTE, SECOND};
use serde_json::json;

fn desk() -> Desk {
    Desk::new(data())
}

fn patch(desk: &mut Desk, change: serde_json::Value) {
    desk.with(|e, now, w| e.change_settings(change.as_object().unwrap(), now, w)).unwrap();
}

#[test]
fn a_whole_day_at_the_desk() {
    let mut desk = desk();
    desk.run(29 * MINUTE);
    assert!(desk.windows.is_empty());
    assert_eq!(desk.tray.as_ref().unwrap().status, "Next break in 1 min");
    desk.until_card(2 * MINUTE);
    assert!(matches!(desk.snapshot().view, View::Nudge { screen_min: 30, .. }));
    let small = desk.windows[0].size;
    desk.run(SECOND);
    desk.click(Action::Start);
    assert!(desk.windows[0].size.height > small.height);
    let View::Running { step } = &desk.snapshot().view else { panic!("{:?}", desk.snapshot()) };
    assert_eq!((step.index, step.elapsed_ms, step.ticking), (0, 0, true));
    desk.run(200 * SECOND);
    assert!(desk.windows.is_empty(), "the card closes itself after the last exercise");
    let history = desk.engine.history_view(7, desk.now());
    assert_eq!((history.today.completed, history.streak), (1, 1));
    assert!((120..=180).contains(&history.today.seconds), "{}", history.today.seconds);
    assert!(desk.until_card(40 * MINUTE) >= 28 * MINUTE);
}

#[test]
fn the_closing_screen_shows_the_day() {
    let mut desk = desk();
    patch(&mut desk, json!({"routineMin": 1}));
    desk.with(|e, now, w| e.take_break(now, w));
    desk.run(SECOND);
    assert!(matches!(desk.snapshot().view, View::Running { .. }), "asking for a break starts it");
    let count = desk.snapshot().steps.len();
    for _ in 0..count {
        desk.run(40 * SECOND);
        if !matches!(desk.snapshot().view, View::Done { .. }) {
            desk.click(Action::Next);
        }
    }
    let View::Done { exercises, today, streak, .. } = desk.snapshot().view else { panic!() };
    assert_eq!((exercises as usize, today, streak), (count, 1, 1));
    desk.run(5 * SECOND);
    assert!(desk.windows.is_empty());
}

#[test]
fn a_page_that_never_draws_is_never_shown_and_does_not_block_the_next_break() {
    let mut desk = desk();
    desk.page = Page::Blank;
    desk.with(|e, now, w| e.api(ApiCall::Show, now, w));
    for _ in 0..70 {
        desk.run(SECOND);
        assert!(desk.windows.iter().all(|w| !w.visible));
    }
    assert!(desk.windows.is_empty());
    assert_eq!(desk.opened, 2, "one replacement, then it gives up");
    let notices = desk.with(|e, now, w| e.settings_view(now, w)).notices;
    assert_eq!(notices, [Notice::CardFailed]);
    assert_eq!(desk.engine.history_view(1, desk.now()).today.missed, 0);
    desk.page = Page::Healthy;
    assert!(desk.until_card(11 * MINUTE) > 8 * MINUTE, "the reminder comes back");
}

#[test]
fn a_crash_during_an_exercise_continues_on_a_new_card() {
    let mut desk = desk();
    desk.with(|e, now, w| e.take_break(now, w));
    desk.run(10 * SECOND);
    let first = desk.windows[0].token;
    let before = desk.snapshot().step_id;
    desk.page = Page::Dies;
    desk.run(5 * SECOND);
    desk.page = Page::Healthy;
    desk.run(2 * SECOND);
    assert_ne!(desk.windows[0].token, first);
    assert!(desk.windows[0].visible);
    let snapshot = desk.snapshot();
    assert_eq!(snapshot.step_id, before);
    let View::Running { step } = &snapshot.view else { panic!() };
    assert!((9_000..17_000).contains(&step.elapsed_ms), "{}", step.elapsed_ms);
    // The replacement crashes as well.
    desk.page = Page::Dies;
    desk.run(10 * SECOND);
    assert!(desk.windows.is_empty());
    desk.page = Page::Healthy;
    desk.with(|e, now, w| e.api(ApiCall::Show, now, w));
    desk.until_card(5 * SECOND);
}

#[test]
fn a_window_that_disappears_is_replaced_and_one_that_is_closed_is_not() {
    let mut desk = desk();
    desk.with(|e, now, w| e.api(ApiCall::Show, now, w));
    desk.until_card(5 * SECOND);
    let token = desk.windows[0].token;
    // The effect that closes the lost window is harmless.
    desk.with(|e, now, w| e.card_gone(token, now, w));
    assert_ne!(desk.windows[0].token, token);
    desk.until_card(5 * SECOND);
    let token = desk.windows[0].token;
    desk.with(|e, now, w| e.card_close_requested(token, now, w));
    assert!(desk.windows.is_empty());
    assert_eq!(desk.engine.history_view(1, desk.now()).today.skipped, 1);
}

#[test]
fn a_broken_exercise_file_does_not_stop_breaks() {
    let mut desk = desk();
    for (text, notice) in [("[{\"id\":", "unreadable"), ("[{\"id\":\"a\",\"title\":\"A\"}]", "skipped")] {
        desk.world.exercises = Some(text.into());
        desk.with(|e, now, w| e.set_settings_open(true, now, w));
        let view = desk.with(|e, now, w| e.settings_view(now, w));
        match (&view.notices[..], notice) {
            ([Notice::ExercisesUnreadable { .. }], "unreadable") => assert_eq!(view.exercises.len(), 10),
            ([Notice::ExercisesSkipped { problems }], "skipped") => {
                assert_eq!(problems[0].entry, "a");
                assert_eq!(view.status, Status::Empty);
            }
            other => panic!("{other:?}"),
        }
    }
    desk.with(|e, now, w| e.take_break(now, w));
    desk.run(MINUTE);
    assert!(desk.windows.is_empty(), "there is nothing to do, so nothing opens");
    desk.world.exercises = Some("[oops".into());
    desk.with(|e, now, w| e.take_break(now, w));
    desk.until_card(5 * SECOND);
}

#[test]
fn freezing_or_locking_keeps_the_same_exercise() {
    let mut desk = desk();
    desk.with(|e, now, w| e.take_break(now, w));
    desk.run(10 * SECOND);
    let step = desk.snapshot().step_id;
    desk.ms += 50 * SECOND; // nothing runs at all
    desk.live();
    desk.with(|e, now, w| e.tick(now, w));
    let snapshot = desk.snapshot();
    assert_eq!(snapshot.step_id, step);
    assert!(matches!(&snapshot.view, View::Paused { step, .. } if (8_000..=10_000).contains(&step.elapsed_ms)), "{snapshot:?}");
    desk.run(SECOND);
    desk.click(Action::Resume);
    desk.run(SECOND);
    assert!(matches!(desk.snapshot().view, View::Running { .. }));

    desk.with(|e, now, w| e.set_locked(true, now, w));
    assert!(matches!(desk.snapshot().view, View::Paused { .. }));
    desk.page = Page::Dies; // a locked computer may stop the page's timers
    desk.run(4 * MINUTE);
    assert_eq!(desk.windows.len(), 1);
    desk.run(MINUTE + SECOND);
    assert!(desk.windows.is_empty(), "after five minutes it leaves quietly");
}

#[test]
fn walking_away_with_the_computer_locked_completes_the_walk() {
    let mut desk = desk();
    let rows = desk.with(|e, now, w| e.settings_view(now, w)).exercises;
    let only_walk = rows.into_iter().map(|row| (row.id.clone(), json!(row.id == "walk")));
    patch(&mut desk, json!({"exercises": serde_json::Map::from_iter(only_walk)}));
    desk.with(|e, now, w| e.take_break(now, w));
    desk.run(5 * SECOND);
    desk.with(|e, now, w| e.set_locked(true, now, w));
    desk.page = Page::Dies;
    desk.run(3 * MINUTE);
    assert!(desk.windows.is_empty());
    assert_eq!(desk.engine.history_view(1, desk.now()).today.completed, 1);
}

#[test]
fn every_fourth_break_is_a_walk() {
    let mut desk = desk();
    let kinds: Vec<String> = (0..8)
        .map(|_| {
            desk.with(|e, now, w| e.api(ApiCall::Show, now, w));
            desk.until_card(5 * SECOND);
            desk.run(SECOND);
            let kind = serde_json::to_value(desk.snapshot().kind).unwrap();
            desk.click(Action::Stop);
            kind.as_str().unwrap().to_string()
        })
        .collect();
    assert_eq!(kinds, ["stretch", "stretch", "stretch", "walk", "stretch", "stretch", "stretch", "walk"]);
}

#[test]
fn snoozing_and_pausing() {
    let mut desk = desk();
    desk.with(|e, now, w| e.api(ApiCall::Show, now, w));
    desk.until_card(5 * SECOND);
    desk.run(SECOND);
    desk.click(Action::Snooze { minutes: 5 });
    assert_eq!(desk.status(), Status::Snoozed { minutes: 5 });
    let waited = desk.until_card(6 * MINUTE);
    assert!((5 * MINUTE..5 * MINUTE + 5 * SECOND).contains(&waited), "{waited}");
    desk.run(SECOND);
    desk.click(Action::Stop);

    desk.with(|e, now, w| e.pause(PauseFor::Hour, now, w));
    assert!(matches!(desk.status(), Status::Paused { .. }));
    desk.run(59 * MINUTE);
    assert!(desk.windows.is_empty() && desk.tray.as_ref().unwrap().can_resume);
    desk.run(2 * MINUTE);
    assert_eq!(desk.status(), Status::Counting { minutes: 29 });

    desk.with(|e, now, w| e.pause(PauseFor::UntilTomorrow, now, w));
    assert_eq!(desk.status(), Status::Paused { until: "2026-03-03T05:00".into() });
    desk.with(|e, now, w| e.resume(now, w));
    assert_eq!(desk.status(), Status::Counting { minutes: 30 });
}

#[test]
fn pausing_answers_an_open_reminder_but_does_not_end_exercises() {
    let mut desk = desk();
    desk.with(|e, now, w| e.api(ApiCall::Show, now, w));
    desk.until_card(5 * SECOND);
    desk.with(|e, now, w| e.pause(PauseFor::Hour, now, w));
    assert!(desk.windows.is_empty() && matches!(desk.status(), Status::Paused { .. }));

    desk.with(|e, now, w| e.take_break(now, w));
    desk.until_card(5 * SECOND);
    desk.with(|e, now, w| e.pause(PauseFor::UntilTomorrow, now, w));
    assert_eq!(desk.engine.api_status()["state"], json!("running"));
}

#[test]
fn a_pause_survives_a_restart() {
    let mut saved = data();
    saved.state.paused_until = Some(crate::support::clock(desk().start, 20 * MINUTE).unix);
    let mut desk = Desk::new(saved);
    assert_eq!(desk.status(), Status::Paused { until: "2026-03-02T10:20".into() });
    desk.run(21 * MINUTE);
    assert!(matches!(desk.status(), Status::Counting { .. }));
    // A clock that jumped back by years does not pause for years.
    let mut saved = data();
    saved.state.paused_until = Some(crate::support::clock(desk.start, 900 * 24 * 60 * MINUTE).unix);
    let mut desk = Desk::new(saved);
    desk.run(SECOND);
    assert!(matches!(desk.status(), Status::Counting { .. }));
}

#[test]
fn a_call_holds_the_reminder_and_the_tray_says_so() {
    let mut desk = desk();
    desk.world.busy = Some(Busy::Call);
    desk.run(45 * MINUTE);
    assert!(desk.windows.is_empty());
    assert_eq!(desk.tray.as_ref().unwrap().status, "Waiting for your call to end");
    desk.world.busy = None;
    let waited = desk.until_card(2 * MINUTE);
    assert!((30 * SECOND..45 * SECOND).contains(&waited), "{waited}");
}

#[test]
fn the_local_api_behaves_like_version_1() {
    let mut desk = desk();
    let status = |desk: &Desk| desk.engine.api_status();
    desk.with(|e, now, w| e.api(ApiCall::Start, now, w));
    assert_eq!((status(&desk)["pending"].clone(), status(&desk)["open"].clone()), (json!(true), json!(false)));
    desk.with(|e, now, w| e.api(ApiCall::Stop, now, w));
    assert_eq!(status(&desk)["pending"], json!(false));
    desk.run(MINUTE);
    assert!(desk.windows.is_empty());
    desk.with(|e, now, w| e.api(ApiCall::Start, now, w));
    let waited = desk.until_card(MINUTE);
    assert!((20 * SECOND..25 * SECOND).contains(&waited), "{waited}");
    let open = status(&desk);
    assert_eq!((&open["open"], &open["kind"], &open["state"]), (&json!(true), &json!("session"), &json!("nudge")));
    desk.run(SECOND);
    desk.click(Action::Stop);
    // The cooldown keeps `/start` quiet, but `/show` always works.
    desk.with(|e, now, w| e.api(ApiCall::Start, now, w));
    desk.run(MINUTE);
    assert!(desk.windows.is_empty());
    desk.with(|e, now, w| e.api(ApiCall::Show, now, w));
    desk.until_card(5 * SECOND);
}

#[test]
fn a_script_that_asks_all_the_time_does_not_stop_the_clock() {
    let mut desk = desk();
    for _ in 0..12 {
        desk.with(|e, now, w| e.api(ApiCall::Stop, now, w));
        let wait = desk.engine.next_tick(desk.now());
        desk.ms += 7 * SECOND;
        if wait <= 7 * SECOND {
            desk.with(|e, now, w| e.tick(now, w));
        }
    }
    assert!(desk.engine.api_status()["activeMin"].as_f64().unwrap() >= 1.0);
}

#[test]
fn an_ignored_reminder_is_missed_once() {
    let mut desk = desk();
    desk.until_card(31 * MINUTE);
    desk.run(26 * SECOND);
    assert!(desk.windows.is_empty());
    assert_eq!(desk.engine.history_view(1, desk.now()).today.missed, 1);
    desk.run(28 * MINUTE);
    assert!(desk.windows.is_empty());
}

#[test]
fn the_day_is_the_local_day() {
    let mut desk = desk();
    // 01:00 local time on the next day, whatever the date is in UTC.
    desk.ms = 15 * 60 * MINUTE;
    desk.with(|e, now, w| e.api(ApiCall::Show, now, w));
    desk.until_card(5 * SECOND);
    desk.run(30 * SECOND);
    assert_eq!(desk.engine.history_view(1, desk.now()).days[0].date.to_string(), "2026-03-03");
    assert_eq!(desk.engine.history_view(1, desk.now()).today.missed, 1);
}

#[test]
fn settings_changes_reach_an_open_card() {
    let mut desk = desk();
    desk.with(|e, now, w| e.take_break(now, w));
    desk.run(2 * SECOND);
    patch(&mut desk, json!({"language": "ar", "mascot": "sammy", "theme": "dark"}));
    let look = serde_json::to_value(desk.snapshot().look).unwrap();
    assert_eq!(look, json!({"lang": "ar", "dir": "rtl", "theme": "dark", "mascot": "sammy"}));
    assert_eq!(desk.tray.as_ref().unwrap().status, "الاستراحة جارية");
    let bad = json!({"intervalMin": 0});
    assert!(desk.with(|e, now, w| e.change_settings(bad.as_object().unwrap(), now, w)).is_err());
}

#[test]
fn skipping_everything_counts_as_skipped() {
    let mut desk = desk();
    desk.with(|e, now, w| e.take_break(now, w));
    desk.run(2 * SECOND);
    while !desk.windows.is_empty() {
        assert!(desk.snapshot().steps.iter().all(|s| s.mark != Mark::Done));
        desk.click(Action::Next);
        desk.run(SECOND);
    }
    let today = desk.engine.history_view(1, desk.now()).today;
    assert_eq!((today.completed, today.skipped), (0, 1));
}

#[test]
fn a_thousand_breaks_leave_nothing_behind() {
    let mut desk = desk();
    for _ in 0..1000 {
        desk.with(|e, now, w| e.api(ApiCall::Show, now, w));
        desk.until_card(5 * SECOND);
        desk.run(SECOND);
        desk.click(Action::Stop);
        assert!(desk.windows.is_empty());
    }
    assert_eq!(desk.opened, 1000);
}
