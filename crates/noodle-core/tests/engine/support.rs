//! A pretend computer for the engine: a clock, sensors, and a host that keeps track of the card window.

use chrono::{Duration, NaiveDate, NaiveDateTime};
use noodle_core::data::{Data, State};
use noodle_core::engine::{Effect, Engine, World};
use noodle_core::exercise::BUNDLED;
use noodle_core::history::History;
use noodle_core::protocol::{Action, Intent, SettingsView, Snapshot, Status};
use noodle_core::scheduler::Busy;
use noodle_core::settings::Settings;
use noodle_core::text::Lang;
use noodle_core::time::Now;
use noodle_core::tray::TrayView;

pub struct Computer {
    pub idle_ms: u64,
    pub busy: Option<Busy>,
    pub exercises: Option<String>,
    pub lang: Lang,
}

impl World for Computer {
    fn idle_ms(&self) -> u64 {
        self.idle_ms
    }
    fn busy(&self) -> Option<Busy> {
        self.busy
    }
    fn is_dark(&self) -> bool {
        false
    }
    fn lang(&self) -> Lang {
        self.lang
    }
    fn exercises(&self) -> Option<String> {
        self.exercises.clone()
    }
    fn starts_with_windows(&self) -> bool {
        false
    }
}

/// What the card's page does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Healthy,
    /// It never draws, like a page whose scripts are broken.
    Blank,
    /// It draws and then hangs or crashes.
    Dies,
}

pub struct Window {
    pub token: u64,
    pub visible: bool,
    pub size: noodle_core::card::Size,
    pub snapshot: Option<Snapshot>,
}

pub struct Desk {
    pub engine: Engine,
    pub world: Computer,
    pub ms: u64,
    pub start: NaiveDateTime,
    pub page: Page,
    /// Every window that exists. The engine must never keep more than one.
    pub windows: Vec<Window>,
    pub opened: usize,
    pub tray: Option<TrayView>,
    pub settings: Option<SettingsView>,
    pub saves: usize,
}

pub fn data() -> Data {
    Data {
        settings: Settings::default(),
        state: State::default(),
        history: History::default(),
        notices: vec![],
        first_run: false,
    }
}

impl Desk {
    pub fn new(data: Data) -> Desk {
        // A Monday, at 10:00.
        let start = NaiveDate::from_ymd_opt(2026, 3, 2).unwrap().and_hms_opt(10, 0, 0).unwrap();
        let world = Computer { idle_ms: 0, busy: None, exercises: Some(BUNDLED.into()), lang: Lang::En };
        let engine = Engine::new(data, clock(start, 0), &world);
        let mut desk = Desk {
            engine,
            world,
            ms: 0,
            start,
            page: Page::Healthy,
            windows: vec![],
            opened: 0,
            tray: None,
            settings: None,
            saves: 0,
        };
        desk.carry_out();
        desk
    }

    pub fn now(&self) -> Now {
        clock(self.start, self.ms)
    }

    /// Calls the engine and carries out what it asks for.
    pub fn with<T>(&mut self, call: impl FnOnce(&mut Engine, Now, &Computer) -> T) -> T {
        let now = self.now();
        let result = call(&mut self.engine, now, &self.world);
        self.carry_out();
        result
    }

    fn carry_out(&mut self) {
        for effect in self.engine.take_effects() {
            match effect {
                Effect::OpenCard { token, size, .. } => {
                    self.opened += 1;
                    self.windows.push(Window { token, visible: false, size, snapshot: None });
                    assert_eq!(self.windows.len(), 1, "two card windows at once");
                }
                Effect::RevealCard { token, size } => {
                    let window = self.window(token);
                    assert!(!window.visible);
                    (window.visible, window.size) = (true, size);
                }
                Effect::ResizeCard { token, size } => self.window(token).size = size,
                Effect::Snapshot { token, snapshot } => {
                    let window = self.window(token);
                    assert!(window.snapshot.as_ref().is_none_or(|old| old.rev < snapshot.rev));
                    window.snapshot = Some(*snapshot);
                }
                Effect::CloseCard { token } => {
                    self.window(token);
                    self.windows.retain(|w| w.token != token);
                }
                Effect::Settings(view) => self.settings = Some(*view),
                Effect::Tray(view) => self.tray = Some(view),
                Effect::Save { text, .. } => {
                    serde_json::from_str::<serde_json::Value>(&text).unwrap();
                    self.saves += 1;
                }
            }
        }
    }

    fn window(&mut self, token: u64) -> &mut Window {
        self.windows.iter_mut().find(|w| w.token == token).expect("the engine named a window that is not open")
    }

    /// Lets time pass the way the host does: it runs the engine when asked to, and the page loads,
    /// draws and reports.
    pub fn run(&mut self, ms: u64) {
        let end = self.ms + ms;
        while self.ms < end {
            let wait = self.engine.next_tick(self.now());
            assert!((1..=15_000).contains(&wait), "the engine asked to sleep {wait} ms");
            self.ms = (self.ms + wait.min(1000)).min(end);
            self.live();
            self.with(|e, now, w| e.tick(now, w));
        }
    }

    /// One round of the page's own work.
    pub fn live(&mut self) {
        let Some((token, visible)) = self.windows.first().map(|w| (w.token, w.visible)) else { return };
        match self.page {
            Page::Blank => {}
            _ if !visible => {
                let snapshot = self.with(|e, now, w| e.snapshot(token, now, w));
                self.window(token).snapshot = snapshot;
                self.with(|e, now, w| e.card_painted(token, now, w));
            }
            Page::Healthy => self.with(|e, now, _| e.card_beat(token, now)),
            Page::Dies => {}
        }
    }

    pub fn snapshot(&self) -> &Snapshot {
        self.windows[0].snapshot.as_ref().expect("the page has a snapshot")
    }

    /// Clicks on the card as it looks now.
    pub fn click(&mut self, action: Action) {
        let (token, session_id, step_id) = {
            let snapshot = self.snapshot();
            (self.windows[0].token, snapshot.session_id, snapshot.step_id)
        };
        self.with(|e, now, w| e.intent(token, Intent { session_id, step_id, action }, now, w));
    }

    /// Runs until a card is on screen and returns how long it took.
    pub fn until_card(&mut self, limit_ms: u64) -> u64 {
        let start = self.ms;
        while !self.windows.first().is_some_and(|w| w.visible) {
            assert!(self.ms - start < limit_ms, "no card within {limit_ms} ms; {:?}", self.status());
            self.run(1000);
        }
        self.ms - start
    }

    pub fn status(&mut self) -> Status {
        self.with(|e, now, w| e.settings_view(now, w)).status
    }
}

pub fn clock(start: NaiveDateTime, ms: u64) -> Now {
    Now { mono: ms, unix: start.and_utc().timestamp_millis() + ms as i64, local: start + Duration::milliseconds(ms as i64) }
}
