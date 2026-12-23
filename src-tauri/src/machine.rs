//! Answers the engine's questions about this computer.

use crate::win::{autostart, sensors};
use noodle_core::engine::World;
use noodle_core::exercise::BUNDLED;
use noodle_core::scheduler::Busy;
use noodle_core::store::{Store, EXERCISES};
use noodle_core::text::Lang;
use noodle_core::time::Now;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub struct Machine {
    pub store: Store,
    started: Instant,
    lang: Lang,
}

impl Machine {
    pub fn new(store: Store) -> Machine {
        Machine { store, started: Instant::now(), lang: sensors::language() }
    }

    pub fn now(&self) -> Now {
        Now {
            mono: self.started.elapsed().as_millis() as u64,
            unix: SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_millis() as i64),
            local: chrono::Local::now().naive_local(),
        }
    }
}

impl World for Machine {
    fn idle_ms(&self) -> u64 {
        sensors::idle_ms()
    }

    fn busy(&self) -> Option<Busy> {
        sensors::busy()
    }

    fn is_dark(&self) -> bool {
        sensors::is_dark()
    }

    fn lang(&self) -> Lang {
        self.lang
    }

    /// A file the user deleted comes back with the bundled exercises.
    fn exercises(&self) -> Option<String> {
        self.store.read(EXERCISES).or_else(|| {
            self.store.write(EXERCISES, BUNDLED).ok()?;
            Some(BUNDLED.into())
        })
    }

    fn starts_with_windows(&self) -> bool {
        autostart::is_on()
    }
}
