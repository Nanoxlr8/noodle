//! One Noodle at a time. Starting it again opens the settings of the one that runs.

use super::{keepalive, watch};
use std::env;
use std::ffi::c_void;
use std::path::Path;
use std::process::{self, Command};
use std::sync::atomic::{AtomicPtr, Ordering};
use std::thread;
use std::time::Duration;
use windows::core::w;
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, LPARAM, WAIT_OBJECT_0, WPARAM};
use windows::Win32::System::Threading::{
    CreateMutexW, OpenProcess, TerminateProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, FindWindowW, GetWindowThreadProcessId, PostMessageW, ASFW_ANY,
};

/// A start that nobody clicked for, followed by who did it: nothing opens if Noodle already runs.
pub const QUIET: &str = "--quiet";
/// How long Noodle may take to close when the installer asks.
const CLOSING_MS: u32 = 8_000;

/// The mutex that says that this Noodle is the one. It stays open until the program ends.
static CLAIM: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());

/// Returns false when another Noodle runs.
pub fn claim() -> bool {
    // SAFETY: plain calls with constant arguments.
    unsafe {
        let mutex = CreateMutexW(None, false, w!("Local\\NoodleStretchBreaks"));
        if mutex.is_ok() && GetLastError() == ERROR_ALREADY_EXISTS {
            return false;
        }
        CLAIM.store(mutex.unwrap_or_default().0, Ordering::Relaxed);
    }
    true
}

/// The invisible window of the Noodle that runs.
pub fn running() -> Option<HWND> {
    // SAFETY: the class name is a constant.
    unsafe { FindWindowW(watch::CLASS, None).ok() }
}

/// Asks the Noodle that runs to open its settings.
pub fn open_settings() {
    // It may itself have just started, so its window can take a moment to appear.
    for _ in 0..30 {
        if let Some(window) = running() {
            // SAFETY: posting to a window that has just closed only fails.
            unsafe {
                let _ = AllowSetForegroundWindow(ASFW_ANY);
                let _ = PostMessageW(Some(window), watch::OPEN_SETTINGS, WPARAM(0), LPARAM(0));
            }
            return;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

/// Closes the Noodle that runs, so that the installer can replace or remove it. Returns whether there was one.
pub fn close(data: &Path) -> bool {
    let Some(window) = running() else { return false };
    keepalive::stay_away(data);
    // SAFETY: posting to a window that has just closed only fails.
    unsafe {
        let _ = PostMessageW(Some(window), watch::CLOSE, WPARAM(0), LPARAM(0));
    }
    wait_or_end(window, CLOSING_MS);
    true
}

/// Ends a Noodle that no longer answers.
pub fn end(window: HWND) {
    wait_or_end(window, 0);
}

fn wait_or_end(window: HWND, patience_ms: u32) {
    let mut id = 0;
    // SAFETY: the handle is ours and closed here. The window's class is Noodle's own, so the process is Noodle.
    unsafe {
        GetWindowThreadProcessId(window, Some(&mut id));
        if let Ok(process) = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, id) {
            if WaitForSingleObject(process, patience_ms) != WAIT_OBJECT_0 {
                let _ = TerminateProcess(process, 1);
                WaitForSingleObject(process, 3_000);
            }
            let _ = CloseHandle(process);
        }
    }
}

/// Starts Noodle again in a new process and ends this one at once, without the help of the main thread.
pub fn restart() -> ! {
    // SAFETY: the handle came from `CreateMutexW` and is not used again.
    unsafe {
        let _ = CloseHandle(HANDLE(CLAIM.load(Ordering::Relaxed)));
    }
    if let Ok(exe) = env::current_exe() {
        let _ = Command::new(exe).args([QUIET, "itself"]).spawn();
    }
    process::exit(0)
}
