//! One break, from the reminder to the closing screen:
//! `Nudge -> Running <-> Paused -> Done`, then over.
//!
//! The session owns its clock. The page only draws; it cannot end a step. Every state has a limited
//! life, so a session always ends, whatever the page or the user does.

use crate::exercise::Exercise;
use crate::history::Outcome;
use crate::protocol::Action;
use crate::time::{Stopwatch, MINUTE, SECOND};
use serde::Serialize;

/// How long a reminder waits for a click.
pub const NUDGE_MS: u64 = 25 * SECOND;
/// Extra time once the pointer is on the card, and the most a reminder can stay.
const ENGAGED_MS: u64 = 15 * SECOND;
const NUDGE_MAX_MS: u64 = 90 * SECOND;
/// How long the closing screen stays.
pub const DONE_MS: u64 = 4 * SECOND;
/// A pause longer than this ends the break.
const PAUSE_MAX_MS: u64 = 10 * MINUTE;
const AWAY_MAX_MS: u64 = 5 * MINUTE;
/// Clicks this soon after the card changed were meant for what was there before.
pub const SETTLE_MS: u64 = 400;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Stretch,
    Walk,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PausedBy {
    User,
    /// The computer was locked or asleep.
    Away,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Nudge,
    Running,
    Paused(PausedBy),
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mark {
    Todo,
    Done,
    Skipped,
}

/// What a call to the session led to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// Nothing to redraw.
    Nothing,
    /// The card must be redrawn.
    Changed,
    /// The last exercise is over and the closing screen is up.
    Finished(Outcome),
    /// The break is over and the card must go. `None` means there is nothing to record.
    Ended(Option<Outcome>),
    /// The user asked to be reminded again in this many minutes.
    Snoozed(u32),
}

#[derive(Debug)]
pub struct Session {
    pub id: u64,
    pub kind: Kind,
    steps: Vec<Exercise>,
    marks: Vec<Mark>,
    index: usize,
    step_id: u64,
    state: State,
    /// Time spent in the reminder, the current step or the closing screen. It only runs while the
    /// card is on screen and not paused.
    clock: Stopwatch,
    visible: bool,
    nudge_limit: u64,
    /// When the card last changed under the pointer.
    changed_at: u64,
    paused_at: u64,
    exercised_ms: u64,
}

impl Session {
    /// `steps` must not be empty. With `start`, the reminder is skipped because the user already asked for the break.
    pub fn new(id: u64, kind: Kind, steps: Vec<Exercise>, start: bool, at: u64) -> Session {
        debug_assert!(!steps.is_empty());
        Session {
            id,
            kind,
            marks: vec![Mark::Todo; steps.len()],
            steps,
            index: 0,
            step_id: 0,
            state: if start { State::Running } else { State::Nudge },
            clock: Stopwatch::default(),
            visible: false,
            nudge_limit: NUDGE_MS,
            changed_at: at,
            paused_at: at,
            exercised_ms: 0,
        }
    }

    pub fn state(&self) -> State {
        self.state
    }

    /// Changes with every step, so an intent aimed at an earlier step can be told apart.
    pub fn step_id(&self) -> u64 {
        self.step_id
    }

    pub fn index(&self) -> usize {
        self.index
    }

    pub fn step(&self) -> &Exercise {
        &self.steps[self.index]
    }

    pub fn steps(&self) -> impl Iterator<Item = (&Exercise, Mark)> {
        self.steps.iter().zip(self.marks.iter().copied())
    }

    pub fn total_ms(&self) -> u64 {
        self.steps.iter().map(Exercise::total_ms).sum()
    }

    pub fn elapsed(&self, at: u64) -> u64 {
        self.clock.elapsed(at).min(self.limit())
    }

    pub fn is_ticking(&self) -> bool {
        self.clock.is_running()
    }

    pub fn exercised_ms(&self) -> u64 {
        self.exercised_ms
    }

    pub fn done_steps(&self) -> impl Iterator<Item = &Exercise> {
        self.steps().filter(|(_, mark)| *mark == Mark::Done).map(|(step, _)| step)
    }

    /// How long the current state may last on [`Self::clock`].
    fn limit(&self) -> u64 {
        match self.state {
            State::Nudge => self.nudge_limit,
            State::Running | State::Paused(_) => self.step().total_ms(),
            State::Done => DONE_MS,
        }
    }

    /// Milliseconds until the session changes by itself.
    pub fn next_change(&self, at: u64) -> Option<u64> {
        match self.state {
            State::Paused(by) => Some((self.paused_at + pause_limit(by)).saturating_sub(at)),
            _ if self.clock.is_running() => Some(self.limit().saturating_sub(self.clock.elapsed(at))),
            _ => None,
        }
    }

    /// The card appeared on screen or was lost.
    pub fn set_visible(&mut self, visible: bool, at: u64) {
        if visible != self.visible {
            self.visible = visible;
            self.changed_at = at;
        }
        self.sync_clock(at);
    }

    fn sync_clock(&mut self, at: u64) {
        if self.visible && !matches!(self.state, State::Paused(_)) {
            self.clock.run(at);
        } else {
            self.clock.stop(at);
        }
    }

    fn enter(&mut self, state: State, at: u64) {
        self.state = state;
        self.changed_at = at;
        self.sync_clock(at);
    }

    /// Leaves the current step and starts another state or step with a fresh clock.
    fn turn(&mut self, state: State, index: usize, at: u64) {
        if matches!(self.state, State::Running | State::Paused(_)) {
            self.exercised_ms += self.elapsed(at);
        }
        self.index = index;
        self.step_id += 1;
        self.clock = Stopwatch::default();
        self.enter(state, at);
    }

    fn mark_and_go_on(&mut self, mark: Mark, at: u64) -> Event {
        self.marks[self.index] = mark;
        if self.index + 1 < self.steps.len() {
            self.turn(State::Running, self.index + 1, at);
            return Event::Changed;
        }
        self.turn(State::Done, self.index, at);
        match self.done_steps().next() {
            Some(_) => Event::Finished(Outcome::Completed),
            None => Event::Ended(Some(Outcome::Skipped)),
        }
    }

    /// The outcome of a break that stops before its end.
    fn stopped(&mut self, at: u64, nothing_done: Option<Outcome>) -> Event {
        if self.state == State::Done {
            return Event::Ended(None);
        }
        if self.state != State::Nudge && self.is_step_mostly_done(at) {
            self.marks[self.index] = Mark::Done;
        }
        let outcome = self.done_steps().next().map(|_| Outcome::Partial).or(nothing_done);
        self.turn(State::Done, self.index, at);
        Event::Ended(outcome)
    }

    fn is_step_mostly_done(&self, at: u64) -> bool {
        self.elapsed(at) * 2 >= self.step().total_ms()
    }

    /// Applies what the user clicked. Anything aimed at an earlier step or card is ignored.
    pub fn act(&mut self, session_id: u64, step_id: u64, action: Action, at: u64) -> Event {
        if session_id != self.id || step_id != self.step_id {
            return Event::Nothing;
        }
        if action == Action::Engage {
            if self.state == State::Nudge {
                self.nudge_limit = self.nudge_limit.max(self.elapsed(at) + ENGAGED_MS).min(NUDGE_MAX_MS);
            }
            return Event::Nothing;
        }
        if !self.visible || at.saturating_sub(self.changed_at) < SETTLE_MS {
            return Event::Nothing;
        }
        self.apply(action, at)
    }

    /// Applies an action that needs no protection against stale clicks, such as one from the tray.
    pub fn apply(&mut self, action: Action, at: u64) -> Event {
        match (self.state, action) {
            (State::Nudge, Action::Start) => {
                self.turn(State::Running, 0, at);
                Event::Changed
            }
            (State::Nudge, Action::Snooze { minutes }) => Event::Snoozed(minutes),
            (State::Running, Action::Pause) => self.pause(PausedBy::User, at),
            (State::Paused(_), Action::Resume | Action::Start) => {
                self.enter(State::Running, at);
                Event::Changed
            }
            (State::Running | State::Paused(_), Action::Next) => {
                let mark = if self.is_step_mostly_done(at) { Mark::Done } else { Mark::Skipped };
                self.mark_and_go_on(mark, at)
            }
            (State::Running | State::Paused(_), Action::Previous) => {
                let index = self.index.saturating_sub(1);
                self.marks[self.index] = Mark::Todo;
                self.marks[index] = Mark::Todo;
                self.turn(State::Running, index, at);
                Event::Changed
            }
            (_, Action::Stop) => self.stopped(at, Some(Outcome::Skipped)),
            _ => Event::Nothing,
        }
    }

    fn pause(&mut self, by: PausedBy, at: u64) -> Event {
        self.paused_at = at;
        self.enter(State::Paused(by), at);
        Event::Changed
    }

    /// The computer was locked, went to sleep or stood still at `at`. A walk goes on, because
    /// leaving the desk is the point of it; everything else waits.
    pub fn away(&mut self, at: u64) -> Event {
        match self.state {
            State::Running if !self.step().is_walk() => self.pause(PausedBy::Away, at),
            State::Nudge => self.stopped(at, None),
            _ => Event::Nothing,
        }
    }

    /// Moves on when the current state has run out.
    pub fn advance(&mut self, at: u64) -> Event {
        if self.next_change(at) != Some(0) {
            return Event::Nothing;
        }
        match self.state {
            State::Nudge => self.stopped(at, Some(Outcome::Missed)),
            State::Running => self.mark_and_go_on(Mark::Done, at),
            State::Paused(_) => self.stopped(at, None),
            State::Done => Event::Ended(None),
        }
    }

    /// Ends the break because its card cannot be shown.
    pub fn abandon(&mut self, at: u64) -> Event {
        self.stopped(at, None)
    }
}

fn pause_limit(by: PausedBy) -> u64 {
    match by {
        PausedBy::User => PAUSE_MAX_MS,
        PausedBy::Away => AWAY_MAX_MS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exercise::Library;

    fn steps(ids: &[&str]) -> Vec<Exercise> {
        let library = Library::bundled();
        ids.iter().map(|id| library.exercises.iter().find(|e| e.id == *id).unwrap().clone()).collect()
    }

    /// A visible reminder with two exercises: eyes (21 s) and neck (47 s).
    fn nudge() -> Session {
        let mut session = Session::new(7, Kind::Stretch, steps(&["eyes", "neck_side"]), false, 0);
        session.set_visible(true, 0);
        session
    }

    fn running() -> Session {
        let mut session = nudge();
        assert_eq!(session.act(7, 0, Action::Start, 1000), Event::Changed);
        session
    }

    #[test]
    fn nothing_starts_without_a_click() {
        let mut session = nudge();
        assert_eq!(session.advance(NUDGE_MS - 1), Event::Nothing);
        assert_eq!(session.state(), State::Nudge);
        assert_eq!(session.advance(NUDGE_MS), Event::Ended(Some(Outcome::Missed)));
    }

    #[test]
    fn a_pointer_on_the_reminder_keeps_it_open_for_a_while() {
        let mut session = nudge();
        let mut at = 0;
        while session.advance(at) == Event::Nothing {
            session.act(7, 0, Action::Engage, at);
            at += 1000;
        }
        assert_eq!(at, NUDGE_MAX_MS);
    }

    #[test]
    fn a_routine_runs_to_its_end() {
        let mut session = running();
        assert_eq!((session.state(), session.step_id(), session.index()), (State::Running, 1, 0));
        assert_eq!(session.next_change(1000), Some(21_000));
        assert_eq!(session.advance(21_999), Event::Nothing);
        assert_eq!(session.advance(22_000), Event::Changed);
        assert_eq!((session.step_id(), session.index()), (2, 1));
        assert_eq!(session.advance(22_000 + 47_000), Event::Finished(Outcome::Completed));
        assert_eq!((session.state(), session.exercised_ms()), (State::Done, 68_000));
        assert_eq!(session.advance(69_000 + DONE_MS), Event::Ended(None));
    }

    #[test]
    fn a_double_click_moves_one_step() {
        let mut session = running();
        assert_eq!(session.act(7, 1, Action::Next, 5000), Event::Changed);
        assert_eq!(session.act(7, 1, Action::Next, 5100), Event::Nothing, "aimed at the previous step");
        assert_eq!(session.act(7, 2, Action::Next, 5200), Event::Nothing, "too soon after the step changed");
        assert_eq!(session.index(), 1);
        assert_eq!(session.act(6, 2, Action::Next, 9000), Event::Nothing, "another break");
        assert_eq!(session.act(7, 2, Action::Next, 9000), Event::Ended(Some(Outcome::Skipped)));
    }

    #[test]
    fn clicks_are_ignored_until_the_card_is_on_screen() {
        let mut session = Session::new(1, Kind::Stretch, steps(&["eyes"]), false, 0);
        assert_eq!(session.act(1, 0, Action::Start, 5000), Event::Nothing);
        session.set_visible(true, 6000);
        assert_eq!(session.act(1, 0, Action::Start, 6100), Event::Nothing);
        assert_eq!(session.act(1, 0, Action::Start, 6500), Event::Changed);
    }

    #[test]
    fn pausing_stops_the_clock() {
        let mut session = running();
        assert_eq!(session.act(7, 1, Action::Pause, 6000), Event::Changed);
        assert_eq!((session.elapsed(300_000), session.is_ticking()), (5000, false));
        assert_eq!(session.advance(300_000), Event::Nothing);
        assert_eq!(session.act(7, 1, Action::Resume, 300_000), Event::Changed);
        assert_eq!(session.next_change(300_000), Some(16_000));
    }

    #[test]
    fn a_forgotten_pause_ends_the_break() {
        let mut session = running();
        session.apply(Action::Pause, 2000);
        assert_eq!(session.advance(2000 + PAUSE_MAX_MS), Event::Ended(None));
        let mut session = running();
        session.apply(Action::Next, 20_000);
        session.apply(Action::Pause, 21_000);
        assert_eq!(session.advance(21_000 + PAUSE_MAX_MS), Event::Ended(Some(Outcome::Partial)));
    }

    #[test]
    fn being_away_pauses_an_exercise_but_not_a_walk() {
        let mut session = running();
        assert_eq!(session.away(6000), Event::Changed);
        assert_eq!(session.state(), State::Paused(PausedBy::Away));
        assert_eq!(session.elapsed(56_000), 5000, "after 50 s away it is still the same step at the same place");
        assert_eq!(session.advance(6000 + AWAY_MAX_MS), Event::Ended(None));

        let mut walk = Session::new(8, Kind::Walk, steps(&["walk"]), true, 0);
        walk.set_visible(true, 0);
        assert_eq!(walk.away(10_000), Event::Nothing);
        assert_eq!(walk.advance(600_000), Event::Finished(Outcome::Completed));
        assert_eq!(walk.exercised_ms(), 120_000, "time beyond the walk does not count");

        assert_eq!(nudge().away(3000), Event::Ended(None), "an unanswered reminder leaves quietly");
    }

    #[test]
    fn previous_goes_back_or_starts_over() {
        let mut session = running();
        session.apply(Action::Next, 15_000);
        assert_eq!(session.apply(Action::Previous, 20_000), Event::Changed);
        assert_eq!((session.index(), session.elapsed(20_000)), (0, 0));
        assert!(session.steps().all(|(_, mark)| mark == Mark::Todo));
        assert_eq!(session.apply(Action::Previous, 25_000), Event::Changed);
        assert_eq!((session.index(), session.elapsed(25_000)), (0, 0));
    }

    #[test]
    fn skipping_late_counts_as_done() {
        let mut session = running();
        session.apply(Action::Next, 1000 + 11_000);
        assert_eq!(session.steps().next().unwrap().1, Mark::Done);
        assert_eq!(session.apply(Action::Stop, 13_000), Event::Ended(Some(Outcome::Partial)));
    }

    #[test]
    fn losing_the_card_holds_the_step() {
        let mut session = running();
        session.set_visible(false, 5000);
        assert_eq!((session.elapsed(60_000), session.next_change(60_000)), (4000, None));
        session.set_visible(true, 60_000);
        assert_eq!(session.next_change(60_000), Some(17_000));
    }
}
