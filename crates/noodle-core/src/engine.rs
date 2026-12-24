//! Ties everything together. The host tells the engine what happened and when; the engine answers
//! with effects for the host to carry out. It holds all state, so the host and the pages have none.

use crate::card::{size_for, Card, Health, Size};
use crate::data::{Data, State as Saved};
use crate::exercise::{Exercise, Library};
use crate::history::{History, Outcome};
use crate::protocol::{
    Action, ExerciseRow, HistoryView, Intent, Look, Notice, PhaseView, SettingsView, Snapshot, Status, Step, StepBrief, View,
};
use crate::routine;
use crate::scheduler::{Busy, Scene, Scheduler};
use crate::session::{Event, Kind, Session, State};
use crate::settings::{Settings, Theme, SNOOZE_MINUTES};
use crate::store::{HISTORY, SETTINGS, STATE};
use crate::text::Lang;
use crate::time::{minutes_up, Now, MINUTE, SECOND};
use crate::tray::TrayView;
use chrono::{Duration, NaiveDateTime, NaiveTime};
use serde::Serialize;
use serde_json::{json, Map, Value};

/// With a card open the engine runs at least this often.
const CARD_TICK_MS: u64 = SECOND;
/// The engine never asks to run again sooner than this.
const MIN_WAIT_MS: u64 = 10;
/// A gap this long with a card open means the computer slept or was frozen.
const GAP_MS: u64 = 10 * SECOND;
/// When the card could not be shown, the reminder comes back after this many minutes.
const RETRY_MIN: u32 = 10;
/// "Until tomorrow" ends at 5 in the morning, so it also works after midnight.
const MORNING_HOUR: u32 = 5;

/// What the engine asks the host about the computer. Each method is called only when it is needed.
pub trait World {
    /// Milliseconds since the last mouse or keyboard input.
    fn idle_ms(&self) -> u64;
    fn busy(&self) -> Option<Busy>;
    fn is_dark(&self) -> bool;
    fn lang(&self) -> Lang;
    /// The text of `exercises.json`, or `None` if it cannot be read.
    fn exercises(&self) -> Option<String>;
    fn starts_with_windows(&self) -> bool;
}

/// What the host must do, in this order.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// Create the card window with this token, hidden, and load its page.
    OpenCard {
        token: u64,
        size: Size,
        theme: Theme,
    },
    /// The page has drawn: put the window on screen without taking the focus.
    RevealCard {
        token: u64,
        size: Size,
    },
    /// Change the size of the visible window, keeping it in its corner.
    ResizeCard {
        token: u64,
        size: Size,
    },
    /// Destroy the window.
    CloseCard {
        token: u64,
    },
    Snapshot {
        token: u64,
        snapshot: Box<Snapshot>,
    },
    /// Send this to the Settings window if it is open.
    Settings(Box<SettingsView>),
    Tray(TrayView),
    Save {
        file: &'static str,
        text: String,
    },
}

/// The calls of the local HTTP API that change something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApiCall {
    Show,
    Start,
    Stop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PauseFor {
    Hour,
    UntilTomorrow,
}

pub struct Engine {
    settings: Settings,
    saved: Saved,
    history: History,
    library: Library,
    /// Notices from loading and saving, which stay until the next start.
    notices: Vec<Notice>,
    exercises_error: Option<String>,
    card_failed: bool,
    port_in_use: bool,
    first_run: bool,

    scheduler: Scheduler,
    session: Option<Session>,
    card: Option<Card>,
    locked: bool,
    settings_open: bool,

    next_id: u64,
    rev: u64,
    last_run: Option<u64>,
    screen_ms: u64,
    redraw: bool,
    tray: Option<TrayView>,
    status: Option<Status>,
    effects: Vec<Effect>,
}

impl Engine {
    pub fn new(data: Data, now: Now, world: &dyn World) -> Engine {
        let mut engine = Engine {
            settings: data.settings,
            saved: data.state,
            history: data.history,
            library: Library::default(),
            exercises_error: None,
            card_failed: false,
            port_in_use: false,
            first_run: data.first_run,
            scheduler: Scheduler::default(),
            session: None,
            card: None,
            locked: false,
            settings_open: false,
            next_id: 1,
            rev: 0,
            last_run: None,
            screen_ms: 0,
            redraw: false,
            tray: None,
            status: None,
            effects: Vec::new(),
            notices: data.notices,
        };
        engine.load_exercises(world);
        if engine.first_run || !engine.notices.is_empty() {
            engine.save_settings();
            engine.save_history();
        }
        engine.save_state();
        engine.scheduler.restart(now.mono);
        engine.settle(now, world);
        engine
    }

    /// The effects since the last call.
    pub fn take_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Milliseconds until [`Self::tick`] must run again.
    pub fn next_tick(&self, now: Now) -> u64 {
        let mut wait = match &self.session {
            Some(session) => {
                let rhythm = (self.last_run.unwrap_or(now.mono) + CARD_TICK_MS).saturating_sub(now.mono);
                session.next_change(now.mono).map_or(rhythm, |left| left.min(rhythm))
            }
            None => self.scheduler.next_tick(now.mono),
        };
        if let Some(until) = self.saved.paused_until {
            wait = wait.min(u64::try_from(until - now.unix).unwrap_or(0));
        }
        wait.max(MIN_WAIT_MS)
    }

    // ---- What the host reports ----

    /// Runs everything that depends on time.
    pub fn tick(&mut self, now: Now, world: &dyn World) {
        self.catch_up(now, world);
        self.settle(now, world);
    }

    /// The card page with this token has drawn its first frame.
    pub fn card_painted(&mut self, token: u64, now: Now, world: &dyn World) {
        self.catch_up(now, world);
        if let Some(card) = self.card.as_mut().filter(|card| card.token == token) {
            if card.painted(now.mono) {
                if let Some(session) = &mut self.session {
                    session.set_visible(true, now.mono);
                    self.effects.push(Effect::RevealCard { token, size: card.size });
                    self.redraw = true;
                }
            }
        }
        self.settle(now, world);
    }

    /// The page is alive.
    pub fn card_beat(&mut self, token: u64, now: Now) {
        if let Some(card) = self.card.as_mut().filter(|card| card.token == token) {
            card.heard(now.mono);
        }
    }

    /// The window disappeared without the engine asking for it.
    pub fn card_gone(&mut self, token: u64, now: Now, world: &dyn World) {
        if self.card.is_some_and(|card| card.token == token) {
            self.replace_card(now, world);
        }
        self.settle(now, world);
    }

    /// Something asked the window to close, for example Alt+F4. It counts as the close button.
    pub fn card_close_requested(&mut self, token: u64, now: Now, world: &dyn World) {
        if self.card.is_some_and(|card| card.token == token) {
            self.act(Action::Stop, now);
        }
        self.settle(now, world);
    }

    pub fn intent(&mut self, token: u64, intent: Intent, now: Now, world: &dyn World) {
        self.catch_up(now, world);
        if self.card.is_some_and(|card| card.token == token) {
            if let Some(session) = &mut self.session {
                let event = session.act(intent.session_id, intent.step_id, intent.action, now.mono);
                self.follow(event, now);
            }
        }
        self.settle(now, world);
    }

    /// The computer was locked (or its user switched), or unlocked.
    pub fn set_locked(&mut self, locked: bool, now: Now, world: &dyn World) {
        self.catch_up(now, world);
        self.locked = locked;
        if let Some(card) = &mut self.card {
            card.forgive(now.mono);
        }
        if locked {
            self.leave(now.mono, now);
        }
        self.settle(now, world);
    }

    /// The computer is about to sleep.
    pub fn suspend(&mut self, now: Now, world: &dyn World) {
        self.leave(now.mono, now);
        self.settle(now, world);
    }

    /// The user asks for a break now, from the tray or Settings. That is the click that starts it.
    pub fn take_break(&mut self, now: Now, world: &dyn World) {
        self.catch_up(now, world);
        if self.session.is_some() {
            self.act(Action::Start, now);
        } else {
            self.open(true, now, world);
        }
        self.settle(now, world);
    }

    pub fn pause(&mut self, length: PauseFor, now: Now, world: &dyn World) {
        let until = match length {
            PauseFor::Hour => now.unix + 60 * MINUTE as i64,
            PauseFor::UntilTomorrow => now.unix + (next_morning(now.local) - now.local).num_milliseconds(),
        };
        self.saved.paused_until = Some(until);
        self.scheduler.restart(now.mono);
        // An open question has its answer; exercises that already run go on.
        if self.session.as_ref().is_some_and(|session| session.state() == State::Nudge) {
            self.leave(now.mono, now);
        }
        self.save_state();
        self.settle(now, world);
    }

    pub fn resume(&mut self, now: Now, world: &dyn World) {
        if self.saved.paused_until.take().is_some() {
            self.scheduler.restart(now.mono);
            self.save_state();
        }
        self.settle(now, world);
    }

    pub fn api(&mut self, call: ApiCall, now: Now, world: &dyn World) {
        self.catch_up(now, world);
        match call {
            ApiCall::Show if self.session.is_none() => self.open(false, now, world),
            ApiCall::Start if self.session.is_none() => {
                self.scheduler.request(now.mono, u64::from(self.settings.api.start_delay_sec) * SECOND);
            }
            ApiCall::Stop => self.scheduler.cancel_request(),
            ApiCall::Show | ApiCall::Start => {}
        }
        self.settle(now, world);
    }

    /// The answer to `GET /status`, with the fields version 1 had and `state`.
    pub fn api_status(&self) -> Value {
        json!({
            "open": self.session.is_some(),
            "pending": self.scheduler.has_script_request(),
            "kind": self.session.as_ref().map(|s| if s.kind == Kind::Walk { "walk" } else { "session" }),
            "screenTime": self.settings.reminders,
            "activeMin": (self.scheduler.active_ms() as f64 / 6000.0).round() / 10.0,
            "state": self.session.as_ref().map(|s| match s.state() {
                State::Nudge => "nudge",
                State::Running => "running",
                State::Paused(_) => "paused",
                State::Done => "done",
            }),
        })
    }

    pub fn change_settings(&mut self, patch: &Map<String, Value>, now: Now, world: &dyn World) -> Result<(), String> {
        let next = self.settings.with(patch)?;
        if next.reminders != self.settings.reminders {
            self.scheduler.restart(now.mono);
        }
        self.settings = next;
        self.save_settings();
        self.refresh(now, world);
        Ok(())
    }

    /// Something outside the engine changed how things look, such as the Windows theme: draw everything again.
    pub fn refresh(&mut self, now: Now, world: &dyn World) {
        self.redraw = true;
        self.status = None;
        self.settle(now, world);
    }

    /// The Settings window opened or closed. Opening it reads `exercises.json` again.
    pub fn set_settings_open(&mut self, open: bool, now: Now, world: &dyn World) {
        self.settings_open = open;
        if open {
            self.load_exercises(world);
        } else {
            self.first_run = false;
        }
        self.settle(now, world);
    }

    /// `exercises.json` was replaced by the host, for example with the bundled one.
    pub fn exercises_written(&mut self, fingerprint: String, now: Now, world: &dyn World) {
        self.saved.exercises_written = fingerprint;
        self.save_state();
        self.load_exercises(world);
        self.refresh(now, world);
    }

    pub fn set_port_in_use(&mut self, in_use: bool, now: Now, world: &dyn World) {
        if self.port_in_use != in_use {
            self.port_in_use = in_use;
            self.refresh(now, world);
        }
    }

    pub fn save_failed(&mut self, file: &str, reason: String, now: Now, world: &dyn World) {
        self.notices.retain(|n| !matches!(n, Notice::SaveFailed { file: old, .. } if old == file));
        self.notices.push(Notice::SaveFailed { file: file.into(), reason });
        self.refresh(now, world);
    }

    // ---- What pages read ----

    /// The current card, for a page that has just loaded.
    pub fn snapshot(&mut self, token: u64, now: Now, world: &dyn World) -> Option<Snapshot> {
        self.card.filter(|card| card.token == token)?;
        self.draw(now, world)
    }

    pub fn settings_view(&mut self, now: Now, world: &dyn World) -> SettingsView {
        let look = self.look(world);
        self.rev += 1;
        SettingsView {
            rev: self.rev,
            version: env!("CARGO_PKG_VERSION"),
            look,
            settings: self.settings.clone(),
            start_with_windows: world.starts_with_windows(),
            first_run: self.first_run,
            exercises: self
                .settings
                .in_order(&self.library)
                .into_iter()
                .map(|e| ExerciseRow {
                    id: e.id.clone(),
                    title: e.title.get(look.lang).to_string(),
                    area: e.area,
                    pose: e.main_pose().to_string(),
                    seconds: seconds(e.total_ms()),
                    on: self.settings.is_on(e),
                })
                .collect(),
            status: self.current_status(now),
            notices: self.current_notices(),
        }
    }

    pub fn history_view(&self, days: u32, now: Now) -> HistoryView {
        let today = now.local.date();
        HistoryView {
            streak: self.history.streak(today, &self.settings.work_hours),
            today: self.history.day(today),
            days: self.history.recent(today, days.clamp(1, 366)),
        }
    }

    // ---- Inside ----

    /// Brings the session and the scheduler up to `now`.
    fn catch_up(&mut self, now: Now, world: &dyn World) {
        let last = self.last_run.replace(now.mono).unwrap_or(now.mono);
        if self.saved.paused_until.is_some_and(|until| now.unix >= until || until - now.unix > 48 * 60 * MINUTE as i64) {
            // The second condition covers a clock that was set back.
            self.saved.paused_until = None;
            self.scheduler.restart(now.mono);
            self.save_state();
        }
        if self.session.is_some() {
            if now.mono.saturating_sub(last) >= GAP_MS {
                self.leave(last, now);
                if let Some(card) = &mut self.card {
                    card.forgive(now.mono);
                }
            }
            if self.locked {
                // Windows may stop the timers of a page nobody can see.
                if let Some(card) = &mut self.card {
                    card.heard(now.mono);
                }
            }
            if self.card.is_some_and(|card| card.health(now.mono) == Health::Lost) {
                self.replace_card(now, world);
            }
            if let Some(event) = self.session.as_mut().map(|s| s.advance(now.mono)) {
                self.follow(event, now);
            }
        } else {
            let since_break_ms = self.saved.last_break_end.and_then(|end| u64::try_from(now.unix - end).ok());
            let due = self.scheduler.tick(&Scene {
                now,
                settings: &self.settings,
                idle_ms: world.idle_ms(),
                locked: self.locked,
                paused: self.saved.paused_until.is_some(),
                since_break_ms,
                busy: &|| world.busy(),
            });
            if due {
                self.open(false, now, world);
            }
        }
    }

    /// Nobody is at the computer since `at`.
    fn leave(&mut self, at: u64, now: Now) {
        if let Some(event) = self.session.as_mut().map(|s| s.away(at)) {
            self.follow(event, now);
        }
    }

    fn act(&mut self, action: Action, now: Now) {
        if let Some(event) = self.session.as_mut().map(|s| s.apply(action, now.mono)) {
            self.follow(event, now);
        }
    }

    /// Opens a card with a new break. With `start`, the exercises begin at once.
    fn open(&mut self, start: bool, now: Now, world: &dyn World) {
        self.load_exercises(world);
        let Some((kind, steps)) = self.choose() else {
            self.scheduler.restart(now.mono);
            return;
        };
        self.screen_ms = self.scheduler.active_ms();
        let id = self.new_id();
        let session = Session::new(id, kind, steps, start, now.mono);
        let card = Card::open(self.new_id(), size_for(session.state()), now.mono);
        self.session = Some(session);
        self.show(card, world);
        self.scheduler.restart(now.mono);
    }

    fn show(&mut self, card: Card, world: &dyn World) {
        self.card = Some(card);
        self.effects.push(Effect::OpenCard { token: card.token, size: card.size, theme: self.look(world).theme });
    }

    fn choose(&self) -> Option<(Kind, Vec<Exercise>)> {
        let walk = || routine::walk(&self.library, &self.settings).map(|walk| (Kind::Walk, vec![walk]));
        let every = self.settings.walk_every;
        if every > 0 && self.saved.since_walk + 1 >= every {
            if let Some(walk) = walk() {
                return Some(walk);
            }
        }
        match routine::stretch(&self.library, &self.settings, &self.saved.last_used) {
            steps if steps.is_empty() => walk(),
            steps => Some((Kind::Stretch, steps)),
        }
    }

    /// The card crashed, hangs or was closed: open one more, then give up.
    fn replace_card(&mut self, now: Now, world: &dyn World) {
        let Some(card) = self.card.take() else { return };
        self.effects.push(Effect::CloseCard { token: card.token });
        let Some(session) = &mut self.session else { return };
        session.set_visible(false, now.mono);
        let state = session.state();
        let token = self.new_id();
        match card.replacement(token, now.mono).filter(|_| state != State::Done) {
            Some(next) => self.show(next, world),
            None => {
                self.card_failed |= state != State::Done;
                if let Some(event) = self.session.as_mut().map(|s| s.abandon(now.mono)) {
                    self.follow(event, now);
                }
                if state == State::Nudge {
                    self.scheduler.snooze(now.mono, RETRY_MIN);
                }
            }
        }
    }

    /// Carries out what a session event means for the card, the history and the next reminder.
    fn follow(&mut self, event: Event, now: Now) {
        match event {
            Event::Nothing => {}
            Event::Changed => self.redraw = true,
            Event::Finished(outcome) => {
                self.record(outcome, now);
                self.redraw = true;
            }
            Event::Ended(outcome) => {
                if let Some(outcome) = outcome {
                    self.record(outcome, now);
                }
                self.close(now);
            }
            Event::Snoozed(minutes) => {
                self.close(now);
                self.scheduler
                    .snooze(now.mono, if SNOOZE_MINUTES.contains(&minutes) { minutes } else { self.settings.snooze_min });
            }
        }
    }

    fn record(&mut self, outcome: Outcome, now: Now) {
        let Some(session) = &self.session else { return };
        self.history.record(now.local.date(), outcome, seconds(session.exercised_ms()));
        self.saved.breaks += 1;
        for step in session.done_steps() {
            self.saved.last_used.insert(step.id.clone(), self.saved.breaks);
        }
        // A reminder nobody saw does not use up the walk.
        if outcome != Outcome::Missed {
            self.saved.since_walk = if session.kind == Kind::Walk { 0 } else { self.saved.since_walk + 1 };
        }
        self.saved.last_break_end = Some(now.unix);
        self.card_failed = false;
        self.save_history();
        self.save_state();
    }

    fn close(&mut self, now: Now) {
        self.session = None;
        self.redraw = false;
        if let Some(card) = self.card.take() {
            self.effects.push(Effect::CloseCard { token: card.token });
        }
        self.scheduler.restart(now.mono);
    }

    /// Sends what changed: the card, the tray and the Settings window.
    fn settle(&mut self, now: Now, world: &dyn World) {
        if std::mem::take(&mut self.redraw) {
            let snapshot = self.draw(now, world);
            if let (Some(card), Some(snapshot)) = (&mut self.card, snapshot) {
                if card.size != snapshot.size {
                    card.size = snapshot.size;
                    self.effects.push(Effect::ResizeCard { token: card.token, size: card.size });
                }
                self.effects.push(Effect::Snapshot { token: card.token, snapshot: Box::new(snapshot) });
            }
        }
        let status = self.current_status(now);
        let changed = self.status.as_ref() != Some(&status);
        let view = TrayView::new(&status, self.settings.lang(world.lang()));
        if self.tray.as_ref() != Some(&view) {
            self.effects.push(Effect::Tray(view.clone()));
            self.tray = Some(view);
        }
        if changed {
            self.status = Some(status);
            if self.settings_open {
                let view = self.settings_view(now, world);
                self.effects.push(Effect::Settings(Box::new(view)));
            }
        }
    }

    fn look(&self, world: &dyn World) -> Look {
        let lang = self.settings.lang(world.lang());
        Look { lang, dir: lang.dir(), theme: self.settings.theme(world.is_dark()), mascot: self.settings.mascot }
    }

    fn draw(&mut self, now: Now, world: &dyn World) -> Option<Snapshot> {
        let look = self.look(world);
        let session = self.session.as_ref()?;
        self.rev += 1;
        let state = session.state();
        let step = || {
            let step = session.step();
            Step {
                index: session.index(),
                id: step.id.clone(),
                area: step.area,
                title: step.title.get(look.lang).into(),
                help: step.help.get(look.lang).into(),
                how_to: step.how_to.get(look.lang).to_vec(),
                elapsed_ms: session.elapsed(now.mono),
                total_ms: step.total_ms(),
                ticking: session.is_ticking(),
                phases: step
                    .phases
                    .iter()
                    .map(|p| PhaseView {
                        pose: p.pose.clone(),
                        move_ms: p.move_ms,
                        hold_ms: p.hold_ms,
                        cue: p.cue.get(look.lang).into(),
                        chime: p.chime,
                        rep: p.rep,
                        reps: p.reps,
                    })
                    .collect(),
            }
        };
        let view = match state {
            State::Nudge => View::Nudge {
                screen_min: (self.screen_ms / MINUTE) as u32,
                routine_sec: seconds(session.total_ms()),
                snooze_min: self.settings.snooze_min,
                snooze_options: SNOOZE_MINUTES,
            },
            State::Running => View::Running { step: step() },
            State::Paused(by) => View::Paused { by, step: step() },
            State::Done => View::Done {
                seconds: seconds(session.exercised_ms()),
                exercises: session.done_steps().count() as u32,
                today: self.history.day(now.local.date()).taken(),
                streak: self.history.streak(now.local.date(), &self.settings.work_hours),
            },
        };
        Some(Snapshot {
            rev: self.rev,
            now: now.mono,
            session_id: session.id,
            step_id: session.step_id(),
            kind: session.kind,
            look,
            sound: self.settings.sound,
            corner: self.settings.corner,
            size: size_for(state),
            steps: session
                .steps()
                .map(|(step, mark)| StepBrief {
                    id: step.id.clone(),
                    title: step.title.get(look.lang).into(),
                    area: step.area,
                    seconds: seconds(step.total_ms()),
                    mark,
                })
                .collect(),
            view,
        })
    }

    fn current_status(&self, now: Now) -> Status {
        let stamp = |at: NaiveDateTime| at.format("%Y-%m-%dT%H:%M").to_string();
        if self.session.is_some() {
            return Status::Break;
        }
        if let Some(until) = self.saved.paused_until {
            return Status::Paused { until: stamp(now.local + Duration::milliseconds(until - now.unix)) };
        }
        if self.library.exercises.iter().all(|e| !self.settings.is_on(e)) {
            return Status::Empty;
        }
        if let Some(reason) = self.scheduler.waiting_for() {
            return Status::Waiting { reason };
        }
        if let Some(left) = self.scheduler.snooze_left(now.mono) {
            return Status::Snoozed { minutes: minutes_up(left).max(1) };
        }
        if !self.settings.reminders {
            return Status::Off;
        }
        if !self.settings.work_hours.allow(now.local) {
            return Status::OutsideHours { until: stamp(self.settings.work_hours.next_start(now.local)) };
        }
        let left = (u64::from(self.settings.interval_min) * MINUTE).saturating_sub(self.scheduler.active_ms());
        Status::Counting { minutes: minutes_up(left).max(1) }
    }

    fn current_notices(&self) -> Vec<Notice> {
        let mut notices = self.notices.clone();
        if let Some(reason) = &self.exercises_error {
            notices.push(Notice::ExercisesUnreadable { reason: reason.clone() });
        } else if !self.library.problems.is_empty() {
            notices.push(Notice::ExercisesSkipped { problems: self.library.problems.clone() });
        }
        if self.card_failed {
            notices.push(Notice::CardFailed);
        }
        if self.port_in_use {
            notices.push(Notice::PortInUse { port: self.settings.api.port });
        }
        notices
    }

    /// Reads `exercises.json`, so edits count from the next break on. An unreadable file means the bundled exercises.
    fn load_exercises(&mut self, world: &dyn World) {
        let parsed = world.exercises().map_or_else(|| Ok(Library::bundled()), |text| Library::parse(&text));
        self.exercises_error = parsed.as_ref().err().cloned();
        self.library = parsed.unwrap_or_else(|_| Library::bundled());
    }

    fn new_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    fn save<T: Serialize>(&mut self, file: &'static str, value: &T) {
        if let Ok(text) = serde_json::to_string_pretty(value) {
            self.effects.push(Effect::Save { file, text });
        }
    }

    fn save_settings(&mut self) {
        self.save(SETTINGS, &self.settings.clone());
    }

    fn save_history(&mut self) {
        self.save(HISTORY, &self.history.clone());
    }

    fn save_state(&mut self) {
        self.save(STATE, &self.saved.clone());
    }
}

fn seconds(ms: u64) -> u32 {
    (ms / 1000) as u32
}

fn next_morning(now: NaiveDateTime) -> NaiveDateTime {
    let morning = NaiveTime::from_hms_opt(MORNING_HOUR, 0, 0).unwrap_or_default();
    let today = now.date().and_time(morning);
    if today > now {
        today
    } else {
        today + Duration::days(1)
    }
}
