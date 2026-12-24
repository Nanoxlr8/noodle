//! An invisible window that hears from Windows when the computer is locked, sleeps, or changes its
//! screens or colours, and from a second Noodle that was started.

use std::sync::OnceLock;
use std::thread;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::RemoteDesktop::{WTSRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW, ENDSESSION_CLOSEAPP, MSG,
    PBT_APMRESUMEAUTOMATIC, PBT_APMSUSPEND, SPI_SETWORKAREA, WINDOW_EX_STYLE, WM_APP, WM_DISPLAYCHANGE, WM_ENDSESSION,
    WM_POWERBROADCAST, WM_SETTINGCHANGE, WM_WTSSESSION_CHANGE, WNDCLASSW, WS_OVERLAPPED, WTS_CONSOLE_CONNECT,
    WTS_CONSOLE_DISCONNECT, WTS_REMOTE_CONNECT, WTS_REMOTE_DISCONNECT, WTS_SESSION_LOCK, WTS_SESSION_UNLOCK,
};

pub const CLASS: PCWSTR = w!("NoodleWatch");
/// Sent by a second Noodle.
pub const OPEN_SETTINGS: u32 = WM_APP + 1;
/// Sent by the installer, through `noodle.exe --close`.
pub const CLOSE: u32 = WM_APP + 2;
/// Sent by the keep-alive task. The answer is 1 if everything works.
pub const ARE_YOU_WELL: u32 = WM_APP + 3;

pub enum Event {
    Locked,
    Unlocked,
    Suspending,
    Resumed,
    ScreenChanged,
    LookChanged,
    OpenSettings,
    Close,
    /// Windows ends Noodle: `for_update` when only programs in the way of an update are closed.
    SessionEnds {
        for_update: bool,
    },
    AreYouWell,
}

/// Hears every event. Its answer only matters for `AreYouWell`.
type Listener = Box<dyn Fn(Event) -> bool + Send + Sync>;
static LISTENER: OnceLock<Listener> = OnceLock::new();

pub fn start(listener: impl Fn(Event) -> bool + Send + Sync + 'static) -> std::io::Result<()> {
    let _ = LISTENER.set(Box::new(listener));
    thread::Builder::new().name("watch".into()).spawn(|| {
        if let Err(error) = listen() {
            crate::log::write(format_args!("cannot watch for locking and sleep: {error}"));
        }
    })?;
    Ok(())
}

fn listen() -> windows::core::Result<()> {
    // SAFETY: the class and its procedure live as long as the program, and the window belongs to this thread.
    unsafe {
        let instance = GetModuleHandleW(None)?.into();
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            lpszClassName: CLASS,
            ..Default::default()
        });
        // A normal, never shown window: message-only windows do not get the broadcasts.
        let window = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            CLASS,
            CLASS,
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )?;
        if let Err(error) = WTSRegisterSessionNotification(window, NOTIFY_FOR_THIS_SESSION) {
            crate::log::write(format_args!("cannot notice when the computer is locked: {error}"));
        }
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            DispatchMessageW(&message);
        }
    }
    Ok(())
}

unsafe extern "system" fn procedure(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let detail = wparam.0 as u32;
    let event = match message {
        OPEN_SETTINGS => Some(Event::OpenSettings),
        CLOSE => Some(Event::Close),
        WM_ENDSESSION if wparam.0 != 0 => Some(Event::SessionEnds { for_update: lparam.0 as u32 & ENDSESSION_CLOSEAPP != 0 }),
        ARE_YOU_WELL => {
            let is_well = LISTENER.get().is_some_and(|listener| listener(Event::AreYouWell));
            return LRESULT(is_well.into());
        }
        WM_WTSSESSION_CHANGE => match detail {
            WTS_SESSION_LOCK | WTS_CONSOLE_DISCONNECT | WTS_REMOTE_DISCONNECT => Some(Event::Locked),
            WTS_SESSION_UNLOCK | WTS_CONSOLE_CONNECT | WTS_REMOTE_CONNECT => Some(Event::Unlocked),
            _ => None,
        },
        WM_POWERBROADCAST => match detail {
            PBT_APMSUSPEND => Some(Event::Suspending),
            PBT_APMRESUMEAUTOMATIC => Some(Event::Resumed),
            _ => None,
        },
        WM_DISPLAYCHANGE => Some(Event::ScreenChanged),
        WM_SETTINGCHANGE if detail == SPI_SETWORKAREA.0 => Some(Event::ScreenChanged),
        // SAFETY: Windows passes either null or a string that lives during the call.
        WM_SETTINGCHANGE
            if lparam.0 != 0 && unsafe { PCWSTR(lparam.0 as *const u16).as_wide() } == w!("ImmersiveColorSet").as_wide() =>
        {
            Some(Event::LookChanged)
        }
        _ => None,
    };
    if let (Some(event), Some(listener)) = (event, LISTENER.get()) {
        listener(event);
    }
    // SAFETY: passes on exactly what came in.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}
