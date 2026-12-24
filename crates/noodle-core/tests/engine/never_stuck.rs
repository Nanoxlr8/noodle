//! Throws random events at the engine and checks that it always finds its way back: at most one
//! window, never a window without a break, and a working next break whatever happened before.

use crate::support::{data, Desk, Page};
use noodle_core::engine::{ApiCall, PauseFor};
use noodle_core::protocol::{Action, Intent};
use noodle_core::scheduler::Busy;
use noodle_core::time::{MINUTE, SECOND};
use serde_json::json;

/// A small random number generator (SplitMix64), so that a failure can be repeated from its seed.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) % sides
    }

    fn pick<T: Copy>(&mut self, options: &[T]) -> T {
        options[self.roll(options.len() as u64) as usize]
    }
}

fn random_event(desk: &mut Desk, dice: &mut Dice) {
    let token = desk.windows.first().map_or(dice.roll(50), |w| w.token);
    match dice.roll(24) {
        0..=3 => desk.run(dice.pick(&[100, SECOND, 7 * SECOND, 40 * SECOND])),
        4 => desk.run(dice.pick(&[2, 12, 35]) * MINUTE),
        5 => desk.ms += dice.pick(&[SECOND, 11 * SECOND, 50 * SECOND, 6 * MINUTE, 9 * 60 * MINUTE]),
        6..=9 => {
            let action = dice.pick(&[
                Action::Start,
                Action::Snooze { minutes: 5 },
                Action::Snooze { minutes: 999 },
                Action::Pause,
                Action::Resume,
                Action::Next,
                Action::Previous,
                Action::Stop,
                Action::Engage,
            ]);
            // Some clicks fit the card, some are stale, some are nonsense.
            let shown = desk.windows.first().and_then(|w| w.snapshot.as_ref()).map(|s| (s.session_id, s.step_id));
            let (session_id, step_id) = match (dice.roll(4), shown) {
                (0, Some((session, step))) => (session, step.saturating_sub(1)),
                (1, _) | (_, None) => (dice.roll(40), dice.roll(9)),
                (_, Some(ids)) => ids,
            };
            desk.with(|e, now, w| e.intent(token, Intent { session_id, step_id, action }, now, w));
        }
        10 => desk.page = dice.pick(&[Page::Healthy, Page::Healthy, Page::Blank, Page::Dies]),
        11 => desk.with(|e, now, w| e.card_gone(token, now, w)),
        12 => desk.with(|e, now, w| e.card_close_requested(token, now, w)),
        13 => {
            let locked = dice.roll(2) == 0;
            desk.with(|e, now, w| e.set_locked(locked, now, w));
        }
        14 => desk.with(|e, now, w| e.suspend(now, w)),
        15 | 16 => desk.with(|e, now, w| e.take_break(now, w)),
        17 | 18 => {
            let call = dice.pick(&[ApiCall::Show, ApiCall::Start, ApiCall::Stop]);
            desk.with(|e, now, w| e.api(call, now, w));
        }
        19 => {
            let length = dice.pick(&[PauseFor::Hour, PauseFor::UntilTomorrow]);
            desk.with(|e, now, w| e.pause(length, now, w));
        }
        20 => desk.with(|e, now, w| e.resume(now, w)),
        21 => {
            desk.world.idle_ms = dice.pick(&[0, 0, 40 * SECOND, 20 * MINUTE]);
            desk.world.busy = dice.pick(&[None, None, Some(Busy::Fullscreen), Some(Busy::Call)]);
        }
        22 => {
            let change = [
                json!({"routineMin": dice.pick(&[1, 3, 5])}),
                json!({"walkEvery": dice.roll(4)}),
                json!({"intervalMin": 5}),
                json!({"reminders": dice.roll(2) == 0}),
                json!({"workHours": {"enabled": dice.roll(2) == 0}}),
                json!({"nonsense": 1}),
            ][dice.roll(6) as usize]
                .clone();
            let _ = desk.with(|e, now, w| e.change_settings(change.as_object().unwrap(), now, w));
        }
        _ => {
            desk.world.exercises =
                dice.pick(&[Some(noodle_core::exercise::BUNDLED), Some("[{"), Some("[]"), None]).map(str::to_string);
            let open = dice.roll(2) == 0;
            desk.with(|e, now, w| e.set_settings_open(open, now, w));
        }
    }
    let open = desk.engine.api_status()["open"] == json!(true);
    assert_eq!(desk.windows.len(), usize::from(open), "a window without a break, or a break without a window");
}

#[test]
fn whatever_happens_the_next_break_works() {
    for seed in 0..100 {
        let mut dice = Dice(seed);
        let mut desk = Desk::new(data());
        for _ in 0..250 {
            random_event(&mut desk, &mut dice);
        }
        // Everyone leaves: whatever is open must go away by itself.
        desk.world.idle_ms = 60 * MINUTE;
        desk.page = dice.pick(&[Page::Healthy, Page::Blank, Page::Dies]);
        let mut quiet = 0;
        while !desk.windows.is_empty() {
            desk.run(MINUTE);
            quiet += 1;
            assert!(quiet <= 20, "seed {seed}: the card is still open after {quiet} minutes");
        }
        // And the next break works.
        desk.world.exercises = Some(noodle_core::exercise::BUNDLED.into());
        (desk.world.idle_ms, desk.world.busy, desk.page) = (0, None, Page::Healthy);
        desk.with(|e, now, w| e.set_locked(false, now, w));
        desk.with(|e, now, w| e.api(ApiCall::Show, now, w));
        desk.until_card(5 * SECOND);
        desk.run(SECOND);
        desk.click(Action::Start);
        assert_eq!(desk.engine.api_status()["state"], json!("running"), "seed {seed}");
    }
}
