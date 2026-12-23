//! What the engine wants to know about the computer. A check that fails means "nothing special",
//! so a problem here can never keep reminders away.

use noodle_core::scheduler::Busy;
use noodle_core::text::Lang;
use std::mem::size_of;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::SystemInformation::{GetSystemTimeAsFileTime, GetTickCount, GetTickCount64};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SystemParametersInfoW, SM_CXSMICON, SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
};
use windows_registry::{Key, CURRENT_USER};

const LANG_ARABIC: u16 = 0x01;
const MICROPHONE: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";
/// An app that has listened for longer than this is not in a call; it always listens.
const LONGEST_CALL: u64 = 4 * 60 * 60 * TICKS_PER_SECOND;
const TICKS_PER_SECOND: u64 = 10_000_000;

/// Milliseconds since the last mouse or keyboard input.
pub fn idle_ms() -> u64 {
    let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY: `info` has the size it says. Both clocks wrap around after 49 days, and so does the subtraction.
    unsafe {
        if GetLastInputInfo(&mut info).as_bool() {
            GetTickCount().wrapping_sub(info.dwTime).into()
        } else {
            0
        }
    }
}

pub fn busy() -> Option<Busy> {
    // SAFETY: no arguments.
    let state = unsafe { SHQueryUserNotificationState() };
    match state {
        Ok(QUNS_PRESENTATION_MODE) => Some(Busy::Presentation),
        Ok(QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN) => Some(Busy::Fullscreen),
        _ => is_microphone_in_use().then_some(Busy::Call),
    }
}

pub fn is_dark() -> bool {
    CURRENT_USER
        .open(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .and_then(|key| key.get_u32("AppsUseLightTheme"))
        .is_ok_and(|light| light == 0)
}

pub fn language() -> Lang {
    // SAFETY: no arguments. The low ten bits are the primary language.
    match unsafe { GetUserDefaultUILanguage() } & 0x3FF {
        LANG_ARABIC => Lang::Ar,
        _ => Lang::En,
    }
}

/// Whether the user wants windows to be animated.
pub fn are_animations_on() -> bool {
    let mut on = 1_i32;
    // SAFETY: this action writes one BOOL to the pointer.
    let asked = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut on).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS::default(),
        )
    };
    asked.is_err() || on != 0
}

/// Width of a tray icon in pixels at the current scaling.
pub fn small_icon_size() -> i32 {
    // SAFETY: no pointers.
    unsafe { GetSystemMetrics(SM_CXSMICON) }
}

/// Windows notes for each app when it started and stopped using the microphone. While it is in use
/// the stop time is 0. Packaged apps have a key of their own, others are listed by their path.
fn is_microphone_in_use() -> bool {
    let Ok(store) = CURRENT_USER.open(MICROPHONE) else { return false };
    let is_open = |parent: &Key, name: &str| {
        let Ok(app) = parent.open(name) else { return false };
        let (Ok(start), Ok(stop)) = (app.get_u64("LastUsedTimeStart"), app.get_u64("LastUsedTimeStop")) else { return false };
        stop == 0 && is_recent(start)
    };
    if store.keys().is_ok_and(|mut apps| apps.any(|app| app != "NonPackaged" && is_open(&store, &app))) {
        return true;
    }
    let Ok(others) = store.open("NonPackaged") else { return false };
    // An app that crashed never gets a stop time, so check that it still runs.
    let result = others.keys().is_ok_and(|mut apps| apps.any(|path| is_open(&others, &path) && is_running(&path)));
    result
}

/// Whether this time, in the format of the registry, lies after the last start of Windows and
/// within the length of a call.
fn is_recent(start: u64) -> bool {
    // SAFETY: no pointers.
    let (now, uptime_ms) = unsafe { (GetSystemTimeAsFileTime(), GetTickCount64()) };
    let now = (u64::from(now.dwHighDateTime) << 32) | u64::from(now.dwLowDateTime);
    let age = now.saturating_sub(start);
    age <= LONGEST_CALL.min(uptime_ms * (TICKS_PER_SECOND / 1000))
}

/// `path` is written the way the registry does it: `C:#Program Files#App#app.exe`.
fn is_running(path: &str) -> bool {
    let name = path.rsplit('#').next().unwrap_or(path);
    let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
    // SAFETY: `entry` has the size it says, and the snapshot is closed exactly once.
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return true };
        let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
        let mut found = false;
        while more && !found {
            let length = entry.szExeFile.iter().position(|unit| *unit == 0).unwrap_or(entry.szExeFile.len());
            found = String::from_utf16_lossy(&entry.szExeFile[..length]).eq_ignore_ascii_case(name);
            more = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
        found
    }
}
