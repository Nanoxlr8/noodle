//! `noodle.log` in the data folder: when and why Noodle started and ended, when cards opened, and what went wrong.
//! Never anything about the user.

use std::fmt::Display;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

const MAX_BYTES: u64 = 256 * 1024;

/// Begins the line that says why Noodle ended.
const ENDED: &str = "ended:";
const STARTED: &str = "started:";

static FILE: OnceLock<PathBuf> = OnceLock::new();

pub fn start(folder: &Path) {
    let _ = fs::create_dir_all(folder);
    let _ = FILE.set(folder.join("noodle.log"));
    std::panic::set_hook(Box::new(|panic| ended(format_args!("crash: {panic}"))));
}

/// Notes why Noodle ends. Only the first reason counts.
pub fn ended(why: impl Display) {
    static NOTED: AtomicBool = AtomicBool::new(false);
    if !NOTED.swap(true, Ordering::Relaxed) {
        write(format_args!("{ENDED} {why}"));
    }
}

/// Notes who started Noodle. If the run before left no reason for its end, something else ended it, and that is noted first.
pub fn started(by: &str) {
    let log = FILE.get().and_then(|path| fs::read(path).ok()).unwrap_or_default();
    let log = String::from_utf8_lossy(&log);
    let last = |word: &str| log.rfind(&format!(" {word}"));
    if last(STARTED) > last(ENDED) {
        write(format_args!("{ENDED} from outside, by a crash or with the power; the last run left no reason"));
    }
    write(format_args!("{STARTED} Noodle {} by {by}", env!("CARGO_PKG_VERSION")));
}

/// Adds a line. A log that cannot be written must not get in the way, so errors are ignored.
pub fn write(text: impl Display) {
    let Some(path) = FILE.get() else { return };
    if fs::metadata(path).is_ok_and(|file| file.len() > MAX_BYTES) {
        let _ = fs::rename(path, path.with_extension("old.log"));
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{} {text}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f"));
    }
}
