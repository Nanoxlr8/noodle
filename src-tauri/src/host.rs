//! The host's own thread. It owns the engine, so everything that happens is handled one after the
//! other: other threads post jobs to it and never touch its state. It never waits for the main
//! thread, so a window that is slow or stuck cannot stop the clock. If a window never finishes
//! opening, the main thread is lost for good and Noodle starts itself again.

use crate::card::{self, CardWindow};
use crate::machine::Machine;
use crate::win::{autostart, instance, keepalive, memory, watch, webview};
use crate::{log, settings_window, tray};
use noodle_core::api::Route;
use noodle_core::data::{self, fingerprint};
use noodle_core::engine::{Effect, Engine, World};
use noodle_core::exercise::BUNDLED;
use noodle_core::server::Server;
use noodle_core::settings::Theme;
use noodle_core::store::{Store, EXERCISES};
use noodle_core::time::Now;
use serde_json::{Map, Value};
use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tokio::sync::oneshot;

/// How often a busy port is tried again.
const PORT_RETRY: Duration = Duration::from_secs(30);
/// Memory is handed back to Windows this long after the last window closed.
const TRIM_AFTER: Duration = Duration::from_secs(5);
/// The keep-alive task gets its answer within this time, or Noodle counts as stuck.
const ANSWER_WITHIN: Duration = Duration::from_secs(8);
/// A window that is not there after this time will never come. Slow computers need a few seconds.
const STUCK_AFTER: Duration = Duration::from_secs(60);

type Job = Box<dyn FnOnce(&mut Worker) + Send>;

/// A handle to the host's thread.
#[derive(Clone)]
pub struct Host {
    jobs: Sender<Job>,
}

impl Host {
    pub fn post(&self, job: impl FnOnce(&mut Worker) + Send + 'static) {
        // The thread only ends together with the program.
        let _ = self.jobs.send(Box::new(job));
    }

    /// Runs a job and waits for its answer without blocking a thread.
    pub async fn ask<T: Send + 'static>(&self, job: impl FnOnce(&mut Worker) -> T + Send + 'static) -> Result<T, String> {
        let (answer, wait) = oneshot::channel();
        self.post(move |worker| {
            let _ = answer.send(job(worker));
        });
        wait.await.map_err(|_| "Noodle is closing".into())
    }

    /// Whether the clock and the main thread both still work. A main thread that is busy creating a window has its own limit.
    fn is_well(&self) -> bool {
        let (answer, wait) = mpsc::channel();
        self.post(move |worker| {
            if worker.building.is_some() {
                let _ = answer.send(());
            } else {
                let _ = worker.app.run_on_main_thread(move || {
                    let _ = answer.send(());
                });
            }
        });
        wait.recv_timeout(ANSWER_WITHIN).is_ok()
    }

    /// For threads that may block, such as those of the local API.
    fn ask_blocking<T: Send + 'static>(&self, job: impl FnOnce(&mut Worker) -> T + Send + 'static) -> Option<T> {
        let (answer, wait) = mpsc::channel();
        self.post(move |worker| {
            let _ = answer.send(job(worker));
        });
        wait.recv().ok()
    }
}

/// Loads the user's data and starts the thread.
pub fn start(app: &AppHandle, folder: PathBuf) -> std::io::Result<Host> {
    let (jobs, inbox) = mpsc::channel::<Job>();
    let host = Host { jobs };
    let machine = Machine::new(Store::new(folder)?);

    let old = autostart::find_version_1();
    let data = data::load(&machine.store, old.as_ref().map(|old| old.folder.as_path()));
    let first_run = data.first_run;
    if first_run {
        // Version 1 must not start next to this one. A reminder that is not running reminds nobody, so
        // Noodle starts with Windows from the beginning; Settings opens now and has the switch.
        if let Some(old) = old {
            old.remove();
        }
        autostart::set(true);
    }

    let engine = Engine::new(data, machine.now(), &machine);
    let mut worker = Worker {
        app: app.clone(),
        host: host.clone(),
        engine,
        machine,
        card: None,
        api: Api { port: None, server: None, retry_at: None },
        building: None,
        trim_at: Some(Instant::now() + TRIM_AFTER),
    };
    thread::Builder::new().name("host".into()).spawn(move || {
        if first_run {
            worker.open_settings();
        }
        worker.finish();
        loop {
            match inbox.recv_timeout(worker.patience()) {
                Ok(job) => job(&mut worker),
                Err(RecvTimeoutError::Timeout) => worker.with_engine(|e, now, m| e.tick(now, m)),
                Err(RecvTimeoutError::Disconnected) => return,
            }
            worker.finish();
        }
    })?;

    let events = host.clone();
    watch::start(move |event| {
        match event {
            watch::Event::AreYouWell => return events.is_well(),
            // Windows does not wait for another thread to write this down.
            watch::Event::SessionEnds { for_update: false } => log::ended("sign-out or shutdown"),
            watch::Event::SessionEnds { for_update: true } => log::ended("closed by Windows for an update"),
            _ => {}
        }
        events.post(move |w| match event {
            watch::Event::AreYouWell | watch::Event::SessionEnds { .. } => {}
            watch::Event::Close => w.exit("replaced or removed by the installer"),
            watch::Event::Locked => w.with_engine(|e, now, m| e.set_locked(true, now, m)),
            watch::Event::Unlocked => w.with_engine(|e, now, m| e.set_locked(false, now, m)),
            watch::Event::Suspending => w.with_engine(|e, now, m| e.suspend(now, m)),
            watch::Event::Resumed => {
                // The time asleep does not count against a window that was just opening.
                if let Some(building) = &mut w.building {
                    building.since = Instant::now();
                }
                w.with_engine(|e, now, m| e.tick(now, m));
            }
            watch::Event::ScreenChanged => w.place_card(),
            watch::Event::LookChanged => w.look_changed(),
            watch::Event::OpenSettings => w.open_settings(),
        });
        true
    })?;
    Ok(host)
}

struct Api {
    /// The port the user wants, once it has been tried.
    port: Option<u16>,
    server: Option<Server>,
    retry_at: Option<Instant>,
}

/// Windows that are being created. That happens on the main thread, one after the other.
struct Building {
    count: u32,
    since: Instant,
}

pub struct Worker {
    app: AppHandle,
    host: Host,
    engine: Engine,
    machine: Machine,
    card: Option<CardWindow>,
    api: Api,
    building: Option<Building>,
    trim_at: Option<Instant>,
}

impl Worker {
    pub fn with_engine<T>(&mut self, call: impl FnOnce(&mut Engine, Now, &Machine) -> T) -> T {
        call(&mut self.engine, self.machine.now(), &self.machine)
    }

    /// How long the thread may sleep.
    fn patience(&self) -> Duration {
        let engine = Duration::from_millis(self.engine.next_tick(self.machine.now()));
        let left = |at: Option<Instant>| at.map(|at| at.saturating_duration_since(Instant::now()));
        let stuck_at = self.building.as_ref().map(|building| building.since + STUCK_AFTER);
        [left(self.api.retry_at), left(self.trim_at), left(stuck_at)].into_iter().flatten().fold(engine, Duration::min)
    }

    /// Runs after every job.
    fn finish(&mut self) {
        self.keep_api_open();
        for effect in self.engine.take_effects() {
            self.carry_out(effect);
        }
        if self.trim_at.is_some_and(|at| Instant::now() >= at) {
            self.trim_at = None;
            memory::trim();
        }
        if self.building.as_ref().is_some_and(|building| building.since.elapsed() >= STUCK_AFTER) {
            log::ended("a window did not open for a minute; starting again");
            instance::restart();
        }
    }

    fn build_started(&mut self) {
        self.trim_at = None;
        self.building.get_or_insert(Building { count: 0, since: Instant::now() }).count += 1;
    }

    /// A window was created, or Windows said that it cannot be.
    pub fn build_ended(&mut self) {
        self.building =
            self.building.take().filter(|b| b.count > 1).map(|b| Building { count: b.count - 1, since: Instant::now() });
    }

    fn carry_out(&mut self, effect: Effect) {
        match effect {
            Effect::OpenCard { token, size, theme } => {
                log::write(format_args!("card {token} opens"));
                self.build_started();
                self.card = Some(CardWindow::open(&self.app, &self.host, token, size, theme));
            }
            Effect::RevealCard { token, size } => {
                log::write(format_args!("card {token} shows"));
                let corner = self.engine.settings().corner;
                if let Some(card) = self.card_with(token) {
                    card.reveal(size, corner);
                }
            }
            Effect::ResizeCard { token, size } => {
                let corner = self.engine.settings().corner;
                if let Some(card) = self.card_with(token) {
                    card.resize(size, corner);
                }
            }
            Effect::CloseCard { token } => {
                log::write(format_args!("card {token} closes"));
                if let Some(card) = self.card.take_if(|card| card.token == token) {
                    card.close();
                }
                self.trim_at = Some(Instant::now() + TRIM_AFTER);
            }
            Effect::Snapshot { token, snapshot } => self.emit(&card::label(token), "snapshot", &*snapshot),
            Effect::Settings(view) => self.emit(settings_window::LABEL, "settings", &*view),
            Effect::Tray(view) => tray::update(&self.app, view),
            Effect::Save { file, text } => {
                if let Err(error) = self.machine.store.write(file, &text) {
                    self.save_failed(file, &error);
                }
            }
        }
    }

    fn emit<T: serde::Serialize + Clone>(&self, label: &str, event: &str, payload: &T) {
        if let Err(error) = self.app.emit_to(label, event, payload) {
            log::write(format_args!("cannot send {event} to {label}: {error}"));
        }
    }

    fn save_failed(&mut self, file: &str, error: &std::io::Error) {
        log::write(format_args!("cannot save {file}: {error}"));
        let (now, reason) = (self.machine.now(), error.to_string());
        self.engine.save_failed(file, reason, now, &self.machine);
    }

    fn card_with(&mut self, token: u64) -> Option<&mut CardWindow> {
        self.card.as_mut().filter(|card| card.token == token)
    }

    /// The card's window exists, or could not be created.
    pub fn card_built(&mut self, token: u64, built: Result<card::Built, String>) {
        self.build_ended();
        let corner = self.engine.settings().corner;
        match (built, self.card_with(token)) {
            (Ok(window), Some(card)) => card.prepare(window, corner),
            // The break ended while the window was being created.
            (Ok(window), None) => window.discard(),
            (Err(error), _) => {
                log::write(format_args!("card {token} could not be created: {error}"));
                webview::explain_if_missing();
                self.with_engine(|e, now, m| e.card_gone(token, now, m));
            }
        }
    }

    /// A card window is gone. It is only news if the engine did not ask for it.
    pub fn card_destroyed(&mut self, token: u64) {
        if self.card_with(token).is_some() {
            log::write(format_args!("card {token} disappeared"));
            self.card = None;
            self.with_engine(|e, now, m| e.card_gone(token, now, m));
        }
    }

    fn place_card(&mut self) {
        let corner = self.engine.settings().corner;
        if let Some(card) = &mut self.card {
            card.place_again(corner);
        }
    }

    pub fn open_settings(&mut self) {
        self.build_started();
        let theme = self.theme();
        settings_window::open(&self.app, &self.host, theme);
    }

    /// The user wants Noodle gone, so nothing brings it back before the next sign-in or start by hand.
    pub fn quit(&self) {
        keepalive::stay_away(self.machine.store.dir());
        self.exit("quit from the tray");
    }

    fn exit(&self, reason: &str) {
        log::ended(reason);
        self.app.exit(0);
    }

    pub fn settings_closed(&mut self) {
        self.with_engine(|e, now, m| e.set_settings_open(false, now, m));
        self.trim_at = Some(Instant::now() + TRIM_AFTER);
    }

    fn theme(&self) -> Theme {
        self.engine.settings().theme(self.machine.is_dark())
    }

    pub fn change_settings(&mut self, patch: &Map<String, Value>) -> Result<(), String> {
        let before = self.theme();
        self.with_engine(|e, now, m| e.change_settings(patch, now, m))?;
        if self.theme() != before {
            settings_window::set_theme(&self.app, self.theme());
        }
        Ok(())
    }

    /// The colours of Windows changed.
    fn look_changed(&mut self) {
        settings_window::set_theme(&self.app, self.theme());
        self.with_engine(|e, now, m| e.refresh(now, m));
    }

    pub fn open_folder(&self) {
        crate::win::shell::open_folder(self.machine.store.dir());
    }

    /// Puts the bundled exercises back and keeps the user's file as a backup.
    pub fn restore_exercises(&mut self) {
        let store = &self.machine.store;
        let backup = store
            .read(EXERCISES)
            .filter(|text| text != BUNDLED)
            .map_or(Ok(()), |text| store.write("exercises.backup.json", &text));
        match backup.and_then(|()| store.write(EXERCISES, BUNDLED)) {
            Ok(()) => self.with_engine(|e, now, m| e.exercises_written(fingerprint(BUNDLED), now, m)),
            Err(error) => self.save_failed(EXERCISES, &error),
        }
    }

    /// Runs the local API on the port from the settings, and keeps trying while another program has it.
    fn keep_api_open(&mut self) {
        let port = self.engine.settings().api.port;
        let retry = self.api.retry_at.is_some_and(|at| Instant::now() >= at);
        if self.api.port == Some(port) && !retry {
            return;
        }
        self.api.server = None;
        let host = self.host.clone();
        let started = Server::start(port, move |route| {
            let answer = host.ask_blocking(move |w| match route {
                Route::Call(call) => {
                    w.with_engine(|e, now, m| e.api(call, now, m));
                    "ok".to_string()
                }
                Route::Status => w.engine.api_status().to_string(),
            });
            answer.unwrap_or_default()
        });
        if let (Err(error), false) = (&started, retry) {
            log::write(format_args!("the local API cannot use port {port}: {error}"));
        }
        let in_use = started.is_err();
        self.api = Api { port: Some(port), server: started.ok(), retry_at: in_use.then(|| Instant::now() + PORT_RETRY) };
        self.with_engine(|e, now, m| e.set_port_in_use(in_use, now, m));
    }
}
