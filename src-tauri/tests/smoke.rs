//! Drives the real program on a real desktop: the parts that only Windows can show. It needs an
//! interactive session with WebView2 and takes about a minute.
//! Run it alone: `cargo test -p noodle --test smoke -- --nocapture`.

#![cfg(windows)]

use std::fs;
use std::io::{Read, Write};
use std::mem::size_of;
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::thread;
use std::time::{Duration, Instant};
use windows::core::BOOL;
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE};
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::Input::KeyboardAndMouse::{mouse_event, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClientRect, GetForegroundWindow, GetLayeredWindowAttributes, GetSystemMetrics, GetWindowLongPtrW,
    GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, SetCursorPos, SystemParametersInfoW, GWL_EXSTYLE,
    SM_CXSCREEN, SPI_GETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WM_CLOSE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_EX_TOPMOST,
};

const PORT: u16 = 47399;
const CYCLES: usize = 10;

struct Noodle {
    process: Child,
    data: PathBuf,
}

impl Drop for Noodle {
    fn drop(&mut self) {
        if thread::panicking() {
            eprintln!("--- noodle.log\n{}", fs::read_to_string(self.data.join("noodle.log")).unwrap_or_default());
        }
        let _ = self.process.kill();
        let _ = self.process.wait();
        let _ = fs::remove_dir_all(&self.data);
    }
}

fn start(data: &PathBuf) -> Child {
    Command::new(env!("CARGO_BIN_EXE_noodle")).env("NOODLE_DATA", data).spawn().expect("noodle.exe starts")
}

fn ask(method: &str, path: &str, extra: &str) -> Option<String> {
    let mut stream = TcpStream::connect(("127.0.0.1", PORT)).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    write!(stream, "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{PORT}\r\n{extra}\r\n").ok()?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer).ok()?;
    Some(answer)
}

fn show() {
    assert!(ask("POST", "/show", "").unwrap().ends_with("ok"));
}

fn is_open() -> bool {
    ask("GET", "/status", "").unwrap().contains(r#""open":true"#)
}

/// Waits until `check` gives something and reports how long it took.
fn wait_for<T>(what: &str, seconds: u64, mut check: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(found) = check() {
            eprintln!("{what}: {} ms", start.elapsed().as_millis());
            return found;
        }
        assert!(start.elapsed() < Duration::from_secs(seconds), "{what}: not within {seconds} s");
        thread::sleep(Duration::from_millis(20));
    }
}

/// The visible windows of a process that have Noodle's title.
fn windows_of(process: u32) -> Vec<HWND> {
    unsafe extern "system" fn collect(window: HWND, found: LPARAM) -> BOOL {
        // SAFETY: `found` points to the vector below, which outlives the call to `EnumWindows`.
        unsafe { (*(found.0 as *mut Vec<HWND>)).push(window) };
        true.into()
    }
    let mut all: Vec<HWND> = Vec::new();
    // SAFETY: the callback only runs during this call.
    unsafe { EnumWindows(Some(collect), LPARAM(&raw mut all as isize)).unwrap() };
    all.retain(|window| {
        let (mut owner, mut title) = (0, [0; 32]);
        // SAFETY: pointers to locals; a window that is gone only makes the calls fail.
        unsafe {
            GetWindowThreadProcessId(*window, Some(&mut owner));
            let length = GetWindowTextW(*window, &mut title) as usize;
            owner == process && IsWindowVisible(*window).as_bool() && String::from_utf16_lossy(&title[..length]) == "Noodle"
        }
    });
    all
}

fn is_card(window: HWND) -> bool {
    // SAFETY: plain values.
    unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 }
}

/// The card once it has faded in completely.
fn card(process: u32) -> Option<HWND> {
    let cards: Vec<HWND> = windows_of(process).into_iter().filter(|window| is_card(*window)).collect();
    assert!(cards.len() <= 2, "{} cards at once", cards.len()); // one may still be fading out
    cards.into_iter().find(|window| {
        let mut alpha = 0;
        // SAFETY: pointer to a local.
        unsafe { GetLayeredWindowAttributes(*window, None, Some(&mut alpha), None) }.is_ok() && alpha == 255
    })
}

fn no_window(process: u32) -> Option<()> {
    windows_of(process).is_empty().then_some(())
}

/// The content of a window on the screen, in pixels.
fn content(window: HWND) -> RECT {
    let (mut size, mut origin) = (RECT::default(), POINT::default());
    // SAFETY: pointers to locals.
    unsafe {
        GetClientRect(window, &mut size).unwrap();
        assert!(ClientToScreen(window, &mut origin).as_bool());
    }
    RECT { left: origin.x, top: origin.y, right: origin.x + size.right, bottom: origin.y + size.bottom }
}

/// Private memory in KB.
fn memory(process: u32) -> usize {
    let mut counters = PROCESS_MEMORY_COUNTERS_EX::default();
    let size = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    // SAFETY: the pointer and the size describe `counters`, and the handle is closed once.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).unwrap();
        GetProcessMemoryInfo(handle, (&raw mut counters).cast::<PROCESS_MEMORY_COUNTERS>(), size).unwrap();
        CloseHandle(handle).unwrap();
    }
    counters.PrivateUsage / 1024
}

/// Processes started by this one, such as WebView2's.
fn children(process: u32) -> Vec<u32> {
    let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
    let mut found = Vec::new();
    // SAFETY: `entry` has the size it says, and the snapshot is closed once.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).unwrap();
        let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
        while more {
            if entry.th32ParentProcessID == process {
                found.push(entry.th32ProcessID);
            }
            more = Process32NextW(snapshot, &mut entry).is_ok();
        }
        CloseHandle(snapshot).unwrap();
    }
    found
}

fn close(window: HWND) {
    // SAFETY: posting to a window that is gone only fails.
    let _ = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
}

fn foreground() -> HWND {
    // SAFETY: no arguments.
    unsafe { GetForegroundWindow() }
}

#[test]
fn noodle_on_a_real_desktop() {
    // SAFETY: called before this process has any window.
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let data = std::env::temp_dir().join(format!("noodle-smoke-{}", std::process::id()));
    fs::create_dir_all(&data).unwrap();
    let settings =
        format!(r#"{{"version": 2, "reminders": false, "language": "en", "smartPause": false, "api": {{"port": {PORT}}}}}"#);
    fs::write(data.join("settings.json"), settings).unwrap();
    let noodle = Noodle { process: start(&data), data: data.clone() };
    let id = noodle.process.id();

    // Idle: a tray icon and nothing else.
    wait_for("the program answers", 30, || ask("GET", "/status", ""));
    thread::sleep(Duration::from_secs(7));
    assert!(windows_of(id).is_empty() && children(id).is_empty(), "nothing runs before the first break");
    let idle = memory(id);
    eprintln!("idle before the first card: {idle} KB private");
    assert!(idle < 25_000, "{idle} KB");
    assert!(ask("POST", "/show", "Origin: https://example.com\r\n").unwrap().starts_with("HTTP/1.1 403 "));
    assert!(!is_open());

    // The card appears in its corner and leaves the active window alone.
    let active = foreground();
    show();
    let window = wait_for("the first card", 70, || card(id));
    let mut work = RECT::default();
    // SAFETY: this action writes one RECT to the pointer.
    let screen = unsafe {
        SystemParametersInfoW(SPI_GETWORKAREA, 0, Some((&raw mut work).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS::default())
            .unwrap();
        GetSystemMetrics(SM_CXSCREEN)
    };
    let place = content(window);
    eprintln!("card at {place:?}, work area {work:?}, screen {screen} px wide");
    let (right, bottom) = (work.right - place.right, work.bottom - place.bottom);
    assert!((14..=34).contains(&right) && right == bottom, "margins {right} and {bottom}");
    // SAFETY: plain values.
    let style = unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) } as u32;
    assert_eq!(style & (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0), WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0);
    assert_eq!(foreground(), active, "the card took the focus");
    // SAFETY: plain values.
    unsafe {
        SetCursorPos(place.left + 30, (place.top + place.bottom) / 2).unwrap();
        thread::sleep(Duration::from_millis(500));
        mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
        mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
    }
    thread::sleep(Duration::from_millis(500));
    assert_eq!(foreground(), active, "a click on the card took the focus");

    // WebView2 dies: the same break goes on in a new window.
    for child in children(id) {
        // SAFETY: the handle is closed once.
        unsafe {
            if let Ok(handle) = OpenProcess(PROCESS_TERMINATE, false, child) {
                let _ = TerminateProcess(handle, 1);
                let _ = CloseHandle(handle);
            }
        }
    }
    let second = wait_for("a new card after a crash", 45, || card(id).filter(|new| *new != window));
    assert!(is_open());
    close(second);
    wait_for("the card closes", 5, || no_window(id));
    assert!(!is_open());

    // Many breaks leave nothing behind.
    let mut after = Vec::new();
    for _ in 0..CYCLES {
        show();
        close(wait_for("another card", 45, || card(id)));
        wait_for("it closes", 5, || no_window(id));
        after.push(memory(id));
    }
    eprintln!("private KB after each card: {after:?}");
    assert!(after[CYCLES - 1] < after[2] + 4_000, "memory grows");
    wait_for("WebView2 is gone", 20, || children(id).is_empty().then_some(()));
    thread::sleep(Duration::from_secs(6));
    eprintln!("idle after {CYCLES} cards: {} KB private", memory(id));

    // Starting Noodle again shows the settings of the one that runs.
    let mut again = start(&data);
    wait_for("the second Noodle ends", 10, || again.try_wait().unwrap());
    let settings = wait_for("Settings", 30, || windows_of(id).into_iter().find(|window| !is_card(*window)));
    close(settings);
    wait_for("Settings closes", 5, || no_window(id));
    assert!(ask("GET", "/status", "").is_some(), "Noodle stays in the tray");
}
