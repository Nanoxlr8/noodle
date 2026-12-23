//! Decides when Noodle reminds you by itself: after enough active time, when a snooze runs out, or
//! after a `/start` from a script. A reminder that is due waits until you are at the computer and
//! no full-screen app, presentation or call is running.

use crate::settings::Settings;
use crate::time::{Now, MINUTE, SECOND};
use serde::Serialize;

/// How often active time is measured.
pub const TICK_MS: u64 = 15 * SECOND;
/// How often a waiting reminder checks whether it may show.
const WAIT_TICK_MS: u64 = 5 * SECOND;
/// A longer gap between two ticks means the computer was asleep.
const MAX_TICK_MS: u64 = 2 * TICK_MS;
/// You count as present if you touched the mouse or keyboard this recently.
const PRESENT_MS: u64 = 30 * SECOND;
/// Quiet time after a full-screen app or a call before a waiting reminder shows.
const CALM_MS: u64 = 30 * SECOND;

/// Why a reminder should wait.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Busy {
    Fullscreen,
    Presentation,
    Call,
}

/// What the scheduler needs to know at each tick.
pub struct Scene<'a> {
    pub now: Now,
    pub settings: &'a Settings,
    /// Milliseconds since the last input.
    pub idle_ms: u64,
    pub locked: bool,
    pub paused: bool,
    /// Milliseconds since the last break ended, if there was one.
    pub since_break_ms: Option<u64>,
    /// Only asked when a reminder is due.
    pub busy: &'a dyn Fn() -> Option<Busy>,
}

#[derive(Debug, Default)]
pub struct Scheduler {
    active_ms: u64,
    last_tick: Option<u64>,
    snooze_until: Option<u64>,
    /// When a `/start` request becomes due.
    script_at: Option<u64>,
    waiting: Option<Waiting>,
}

#[derive(Debug, Clone, Copy)]
struct Waiting {
    /// What the reminder waited for last.
    busy: Option<Busy>,
    calm_since: Option<u64>,
}

impl Scheduler {
    pub fn active_ms(&self) -> u64 {
        self.active_ms
    }

    /// The reason a due reminder is held back, for the tray and Settings.
    pub fn waiting_for(&self) -> Option<Busy> {
        self.waiting.and_then(|w| w.busy)
    }

    pub fn snooze_left(&self, at: u64) -> Option<u64> {
        self.snooze_until.map(|until| until.saturating_sub(at))
    }

    pub fn has_script_request(&self) -> bool {
        self.script_at.is_some()
    }

    pub fn request(&mut self, at: u64, delay_ms: u64) {
        self.script_at = Some(at + delay_ms);
    }

    pub fn cancel_request(&mut self) {
        self.script_at = None;
    }

    pub fn snooze(&mut self, at: u64, minutes: u32) {
        *self = Scheduler { snooze_until: Some(at + u64::from(minutes) * MINUTE), last_tick: Some(at), ..Default::default() };
    }

    /// Starts over, after a break or when reminders are paused or switched.
    pub fn restart(&mut self, at: u64) {
        *self = Scheduler { last_tick: Some(at), ..Default::default() };
    }

    /// Measures time and returns true when a reminder should show now.
    pub fn tick(&mut self, scene: &Scene) -> bool {
        let at = scene.now.mono;
        let passed = at.saturating_sub(self.last_tick.replace(at).unwrap_or(at)).min(MAX_TICK_MS);
        let settings = scene.settings;
        let allowed = settings.work_hours.allow(scene.now.local);

        if scene.idle_ms >= u64::from(settings.idle_reset_min) * MINUTE {
            // A natural break: the user was away long enough.
            self.active_ms = 0;
            self.snooze_until = None;
        } else if settings.reminders && allowed && !scene.locked && !scene.paused {
            self.active_ms += passed;
        }

        if self.script_at.is_some_and(|due| at >= due) {
            let cooldown = u64::from(settings.api.cooldown_min) * MINUTE;
            if scene.paused || !allowed || scene.since_break_ms.is_some_and(|since| since < cooldown) {
                self.script_at = None;
            }
        }
        if !self.is_due(at, settings) || scene.paused || !allowed {
            self.waiting = None;
            return false;
        }
        if scene.locked || scene.idle_ms >= PRESENT_MS {
            self.waiting.get_or_insert(Waiting { busy: None, calm_since: Some(at) });
            return false;
        }
        match (scene.busy)().filter(|_| settings.smart_pause) {
            Some(busy) => {
                self.waiting = Some(Waiting { busy: Some(busy), calm_since: None });
                false
            }
            None => match &mut self.waiting {
                Some(Waiting { busy: Some(_), calm_since }) => at.saturating_sub(*calm_since.get_or_insert(at)) >= CALM_MS,
                _ => true,
            },
        }
    }

    fn is_due(&self, at: u64, settings: &Settings) -> bool {
        match self.snooze_until {
            Some(until) if at >= until => true,
            Some(_) => self.script_at.is_some_and(|due| at >= due),
            None => {
                (settings.reminders && self.active_ms >= u64::from(settings.interval_min) * MINUTE)
                    || self.script_at.is_some_and(|due| at >= due)
            }
        }
    }

    /// Milliseconds until the next tick is needed. It counts from the last tick, so other calls in
    /// between do not push the next one back.
    pub fn next_tick(&self, at: u64) -> u64 {
        let rhythm = if self.waiting.is_some() { WAIT_TICK_MS } else { TICK_MS };
        let last = self.last_tick.unwrap_or(at);
        [Some(last + rhythm), self.snooze_until.filter(|due| *due > last), self.script_at.filter(|due| *due > last)]
            .into_iter()
            .flatten()
            .fold(at + rhythm, u64::min)
            .saturating_sub(at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::testing;
    use std::cell::Cell;

    struct Desk {
        at: u64,
        settings: Settings,
        idle_ms: u64,
        locked: bool,
        paused: bool,
        since_break_ms: Option<u64>,
        busy: Cell<Option<Busy>>,
        scheduler: Scheduler,
    }

    impl Desk {
        fn new() -> Desk {
            Desk {
                at: 0,
                settings: Settings::default(),
                idle_ms: 0,
                locked: false,
                paused: false,
                since_break_ms: None,
                busy: Cell::new(None),
                scheduler: Scheduler::default(),
            }
        }

        fn tick(&mut self) -> bool {
            let busy = || self.busy.get();
            self.scheduler.tick(&Scene {
                now: testing::at(self.at),
                settings: &self.settings,
                idle_ms: self.idle_ms,
                locked: self.locked,
                paused: self.paused,
                since_break_ms: self.since_break_ms,
                busy: &busy,
            })
        }

        /// Runs for this long and returns the time of the first reminder, in milliseconds from the start.
        fn run(&mut self, ms: u64) -> Option<u64> {
            let end = self.at + ms;
            while self.at < end {
                if self.tick() {
                    return Some(self.at);
                }
                self.at += self.scheduler.next_tick(self.at);
            }
            None
        }
    }

    #[test]
    fn reminds_after_the_interval() {
        assert_eq!(Desk::new().run(60 * MINUTE), Some(30 * MINUTE));
    }

    #[test]
    fn stepping_away_counts_as_a_break() {
        let mut desk = Desk::new();
        assert_eq!(desk.run(29 * MINUTE), None);
        desk.idle_ms = 5 * MINUTE;
        desk.run(MINUTE);
        desk.idle_ms = 0;
        assert_eq!(desk.scheduler.active_ms(), 0);
        assert_eq!(desk.run(29 * MINUTE), None);
    }

    #[test]
    fn a_pause_adds_no_active_time() {
        let mut desk = Desk::new();
        desk.run(10 * MINUTE);
        let before = desk.scheduler.active_ms();
        desk.paused = true;
        assert_eq!(desk.run(30 * MINUTE), None);
        desk.paused = false;
        assert!(desk.scheduler.active_ms() - before <= TICK_MS);
        assert_eq!(desk.run(19 * MINUTE), None);
        assert!(desk.run(2 * MINUTE).is_some());
    }

    #[test]
    fn sleep_adds_no_active_time() {
        let mut desk = Desk::new();
        desk.tick();
        desk.at += 8 * 60 * MINUTE;
        assert!(!desk.tick());
        assert!(desk.scheduler.active_ms() <= MAX_TICK_MS);
    }

    #[test]
    fn nobody_is_reminded_while_away_from_the_desk() {
        let mut desk = Desk::new();
        desk.run(30 * MINUTE - TICK_MS);
        desk.idle_ms = 2 * MINUTE;
        assert_eq!(desk.run(2 * MINUTE), None);
        desk.idle_ms = 0;
        assert!(desk.tick(), "it shows as soon as they are back");
    }

    #[test]
    fn a_call_holds_the_reminder_until_30_seconds_after_it() {
        let mut desk = Desk::new();
        desk.busy.set(Some(Busy::Call));
        assert_eq!(desk.run(50 * MINUTE), None);
        assert_eq!(desk.scheduler.waiting_for(), Some(Busy::Call));
        desk.busy.set(None);
        let end = desk.at;
        assert_eq!(desk.run(25 * SECOND), None);
        // A second call right after the first starts the wait again.
        desk.busy.set(Some(Busy::Call));
        desk.run(MINUTE);
        desk.busy.set(None);
        let shown = desk.run(5 * MINUTE).unwrap();
        assert!((MINUTE + 30 * SECOND..=2 * MINUTE).contains(&(shown - end)), "{}", shown - end);
        desk.settings.smart_pause = false;
        desk.busy.set(Some(Busy::Fullscreen));
        assert!(desk.tick(), "smart pause can be switched off");
    }

    #[test]
    fn snooze_replaces_the_interval() {
        let mut desk = Desk::new();
        desk.scheduler.snooze(0, 10);
        assert_eq!(desk.run(60 * MINUTE), Some(10 * MINUTE));
        desk.scheduler.restart(desk.at);
        let start = desk.at;
        assert_eq!(desk.run(60 * MINUTE).map(|at| at - start), Some(30 * MINUTE));
    }

    #[test]
    fn a_break_away_from_the_desk_cancels_a_snooze() {
        let mut desk = Desk::new();
        desk.scheduler.snooze(0, 10);
        desk.idle_ms = 6 * MINUTE;
        desk.run(MINUTE);
        desk.idle_ms = 0;
        assert_eq!(desk.run(20 * MINUTE), None);
    }

    #[test]
    fn work_hours_and_the_main_switch() {
        let mut desk = Desk::new();
        desk.settings.work_hours.enabled = true;
        desk.settings.work_hours.end = "10:20".into(); // the clock starts at 10:00
        assert_eq!(desk.run(3 * 60 * MINUTE), None);
        let mut desk = Desk::new();
        desk.settings.reminders = false;
        assert_eq!(desk.run(3 * 60 * MINUTE), None);
        assert_eq!(desk.scheduler.active_ms(), 0);
    }

    #[test]
    fn a_script_request_waits_for_its_delay_and_respects_the_cooldown() {
        let mut desk = Desk::new();
        desk.settings.reminders = false;
        desk.scheduler.request(0, 20 * SECOND);
        assert_eq!(desk.run(MINUTE), Some(20 * SECOND));

        desk.scheduler.restart(desk.at);
        desk.since_break_ms = Some(24 * MINUTE);
        desk.scheduler.request(desk.at, 20 * SECOND);
        assert_eq!(desk.run(MINUTE), None);
        assert!(!desk.scheduler.has_script_request(), "it is dropped, not postponed");

        desk.since_break_ms = Some(26 * MINUTE);
        desk.scheduler.request(desk.at, 20 * SECOND);
        desk.scheduler.cancel_request();
        assert_eq!(desk.run(MINUTE), None);
    }
}
