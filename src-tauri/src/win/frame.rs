//! The native side of the card's window: where it goes and how it appears.

use super::sensors::are_animations_on;
use noodle_core::card::{place, Rect, Size};
use noodle_core::settings::{Corner, Theme};
use std::ffi::c_void;
use std::mem::{size_of, size_of_val};
use std::thread;
use std::time::Duration;
use tauri::WebviewWindow;
use windows::Win32::Foundation::{COLORREF, HWND, POINT, RECT};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DWMWINDOWATTRIBUTE,
};
use windows::Win32::Graphics::Gdi::{
    ClientToScreen, GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetCursorPos, GetWindowLongPtrW, GetWindowRect, SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos,
    GWL_EXSTYLE, HWND_TOPMOST, LWA_ALPHA, SWP_NOACTIVATE, SWP_SHOWWINDOW, WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
};

const FRAME_TIME: Duration = Duration::from_millis(15);
const FADE_IN_FRAMES: u32 = 12;
const FADE_OUT_FRAMES: u32 = 9;

/// Which screen the card goes to.
#[derive(Clone, Copy)]
pub enum Screen {
    WithPointer,
    /// The one it is on.
    Current,
}

/// The card's window handle. Calls on a window that is already gone fail without harm.
#[derive(Clone, Copy)]
pub struct Frame(isize);

impl Frame {
    pub fn of(window: &WebviewWindow) -> tauri::Result<Frame> {
        Ok(Frame(window.hwnd()?.0 as isize))
    }

    fn hwnd(self) -> HWND {
        HWND(self.0 as *mut c_void)
    }

    /// Sets the window up before it is first shown: too transparent to be seen or clicked, not in
    /// Alt+Tab or the taskbar, never activated by a click, with the round corners and border of Windows 11.
    pub fn dress(self, theme: Theme) {
        let hwnd = self.hwnd();
        // SAFETY: only plain values are passed.
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            let add = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, (style & !(WS_EX_APPWINDOW.0 as isize)) | add.0 as isize);
        }
        // Windows may skip drawing a window with no opacity at all.
        self.set_opacity(1);
        self.set_attribute(DWMWA_WINDOW_CORNER_PREFERENCE, &DWMWCP_ROUND);
        self.set_attribute(
            DWMWA_BORDER_COLOR,
            // 0x00BBGGRR, the line colours of the card.
            &match theme {
                Theme::Light => COLORREF(0x00DA_E4ED),
                Theme::Dark => COLORREF(0x002B_2F38),
            },
        );
    }

    /// Until now clicks went to whatever is behind the invisible window.
    pub fn accept_clicks(self) {
        // SAFETY: only plain values are passed.
        unsafe {
            let style = GetWindowLongPtrW(self.hwnd(), GWL_EXSTYLE);
            SetWindowLongPtrW(self.hwnd(), GWL_EXSTYLE, style & !(WS_EX_TRANSPARENT.0 as isize));
        }
    }

    /// Windows 10 does not know these attributes and shows a plain rectangle instead.
    fn set_attribute<T>(self, attribute: DWMWINDOWATTRIBUTE, value: &T) {
        // SAFETY: the pointer and the size describe `value`.
        unsafe {
            let _ = DwmSetWindowAttribute(self.hwnd(), attribute, (&raw const *value).cast(), size_of_val(value) as u32);
        }
    }

    /// Moves the window to its corner, above everything else and without activating it.
    pub fn place(self, screen: Screen, size: Size, corner: Corner) {
        // SAFETY: plain values and pointers to locals.
        let monitor = unsafe {
            match screen {
                Screen::WithPointer => {
                    let mut pointer = POINT::default();
                    let _ = GetCursorPos(&mut pointer);
                    MonitorFromPoint(pointer, MONITOR_DEFAULTTONEAREST)
                }
                Screen::Current => MonitorFromWindow(self.hwnd(), MONITOR_DEFAULTTONEAREST),
            }
        };
        let Some((work, scale)) = measure(monitor) else { return };
        let card = place(work, scale, size, corner);
        // Moving to a screen with another scale factor changes the size of the invisible border, so
        // the second round uses the border as it is there.
        for _ in 0..2 {
            let border = self.border();
            // SAFETY: plain values.
            unsafe {
                let _ = SetWindowPos(
                    self.hwnd(),
                    Some(HWND_TOPMOST),
                    card.x - border.left,
                    card.y - border.top,
                    card.width + border.left + border.right,
                    card.height + border.top + border.bottom,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
        }
    }

    /// The window is a little larger than its content: Windows keeps an invisible border around it for the shadow.
    fn border(self) -> RECT {
        let (mut outer, mut inner, mut origin) = (RECT::default(), RECT::default(), POINT::default());
        // SAFETY: pointers to locals.
        unsafe {
            let _ = GetWindowRect(self.hwnd(), &mut outer);
            let _ = GetClientRect(self.hwnd(), &mut inner);
            let _ = ClientToScreen(self.hwnd(), &mut origin);
        }
        RECT {
            left: origin.x - outer.left,
            top: origin.y - outer.top,
            right: outer.right - origin.x - inner.right,
            bottom: outer.bottom - origin.y - inner.bottom,
        }
    }

    pub fn fade_in(self) {
        self.fade(FADE_IN_FRAMES, |part| part);
    }

    pub fn fade_out(self) {
        self.fade(FADE_OUT_FRAMES, |part| 1.0 - part);
    }

    fn fade(self, frames: u32, opacity: impl Fn(f32) -> f32) {
        let first = if are_animations_on() { 1 } else { frames };
        for frame in first..=frames {
            let part = frame as f32 / frames as f32;
            let eased = 1.0 - (1.0 - part).powi(2);
            self.set_opacity((opacity(eased) * 255.0).round() as u8);
            if frame < frames {
                thread::sleep(FRAME_TIME);
            }
        }
    }

    fn set_opacity(self, alpha: u8) {
        // SAFETY: plain values.
        unsafe {
            let _ = SetLayeredWindowAttributes(self.hwnd(), COLORREF(0), alpha, LWA_ALPHA);
        }
    }
}

/// The part of a screen that is free of the taskbar, in pixels, and its scale factor.
fn measure(monitor: HMONITOR) -> Option<(Rect, f64)> {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let (mut dpi, mut unused) = (96, 96);
    // SAFETY: `info` has the size it says, the others are locals.
    unsafe {
        GetMonitorInfoW(monitor, &mut info).ok().ok()?;
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut unused);
    }
    let RECT { left, top, right, bottom } = info.rcWork;
    Some((Rect { x: left, y: top, width: right - left, height: bottom - top }, f64::from(dpi) / 96.0))
}
