//! "Start with Windows", kept in the registry like Windows itself expects it. The registry is the
//! only place it is stored, so the switch is always true to what will happen.

use super::instance::QUIET;
use super::keepalive;
use crate::log;
use std::env;
use std::path::PathBuf;
use std::thread::{self, JoinHandle};
use windows_registry::CURRENT_USER;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Where Task Manager and Windows Settings note that the user switched an entry off.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
/// The installer's uninstaller removes the value with the product's name.
const NAME: &str = "Noodle";

fn command() -> String {
    env::current_exe().map(|exe| format!("\"{}\" {QUIET} sign-in", exe.display())).unwrap_or_default()
}

pub fn is_on() -> bool {
    let registered = CURRENT_USER.open(RUN).and_then(|key| key.get_string(NAME));
    if registered.ok().is_none_or(|found| !found.eq_ignore_ascii_case(&command())) {
        return false;
    }
    // The first byte is odd when the entry is switched off.
    let approved = CURRENT_USER.open(APPROVED).and_then(|key| key.get_value(NAME));
    approved.ok().and_then(|value| value.first().copied()).is_none_or(|first| first % 2 == 0)
}

/// Also switches the task that brings Noodle back when it is gone. The thread returned here does that, because it can take a moment.
pub fn set(on: bool) -> JoinHandle<()> {
    let result = if on {
        let _ = CURRENT_USER.create(APPROVED).and_then(|key| key.remove_value(NAME));
        CURRENT_USER.create(RUN).and_then(|key| key.set_string(NAME, command()))
    } else if is_on() {
        CURRENT_USER.create(RUN).and_then(|key| key.remove_value(NAME))
    } else {
        Ok(())
    };
    if let Err(error) = result {
        log::write(format_args!("cannot change \"start with Windows\": {error}"));
    }
    thread::spawn(move || keepalive::set(on))
}

/// Version 1, found through its own entry: `"...\electron.exe" "C:\folder\noodle"`.
pub struct Version1 {
    name: String,
    pub folder: PathBuf,
}

pub fn find_version_1() -> Option<Version1> {
    let key = CURRENT_USER.open(RUN).ok()?;
    let found = key.values().ok()?.find_map(|(name, value)| {
        let line = String::try_from(value).ok()?;
        let folder = PathBuf::from(line.trim_end_matches(['"', '\\', ' ']).rsplit('"').next()?);
        let is_noodle =
            name.starts_with("electron.app.") && folder.join("main.js").is_file() && folder.join("exercises.json").is_file();
        is_noodle.then_some(Version1 { name, folder })
    });
    found
}

impl Version1 {
    /// Takes the entry out, so that version 1 no longer starts with Windows.
    pub fn remove(&self) {
        if let Err(error) = CURRENT_USER.create(RUN).and_then(|key| key.remove_value(&self.name)) {
            log::write(format_args!("cannot remove the start entry of version 1: {error}"));
        }
    }
}
