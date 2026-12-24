//! The card's window: opaque, without a frame, in a corner of the screen the pointer is on, and
//! never active, so the program you type in keeps the keyboard.
//!
//! Creating a WebView2 window can take a while, so it happens on a thread of its own. The window is
//! put on screen fully transparent as soon as it exists, because a hidden page does not draw, and
//! it fades in once the page has reported its first frame.

use crate::host::Host;
use crate::win::frame::{Frame, Screen};
use crate::win::webview;
use noodle_core::card::Size;
use noodle_core::settings::{Corner, Theme};
use std::thread;
use tauri::webview::Color;
use tauri::{AppHandle, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

const PREFIX: &str = "card-";

/// Each card has its own label, so messages from an old window cannot be mistaken for the current one.
pub fn label(token: u64) -> String {
    format!("{PREFIX}{token}")
}

pub fn token(label: &str) -> Option<u64> {
    label.strip_prefix(PREFIX)?.parse().ok()
}

/// The colour behind the page, the same as the card's own, so nothing flashes while it draws.
pub fn background(theme: Theme) -> Color {
    match theme {
        Theme::Light => Color(0xFF, 0xFD, 0xFA, 0xFF),
        Theme::Dark => Color(0x21, 0x1C, 0x1A, 0xFF),
    }
}

/// A window that exists but is not on screen yet.
pub struct Built {
    window: WebviewWindow,
    frame: Frame,
}

impl Built {
    pub fn discard(self) {
        let _ = self.window.destroy();
    }
}

pub struct CardWindow {
    pub token: u64,
    size: Size,
    theme: Theme,
    app: AppHandle,
    built: Option<Built>,
    visible: bool,
}

impl CardWindow {
    pub fn open(app: &AppHandle, host: &Host, token: u64, size: Size, theme: Theme) -> CardWindow {
        let (handle, host) = (app.clone(), host.clone());
        thread::spawn(move || {
            let built = build(&handle, token, size, theme).map_err(|error| error.to_string());
            host.post(move |worker| worker.card_built(token, built));
        });
        CardWindow { token, size, theme, app: app.clone(), built: None, visible: false }
    }

    /// Puts the new window on screen, still transparent, so that its page draws.
    pub fn prepare(&mut self, built: Built, corner: Corner) {
        let (frame, size, theme) = (built.frame, self.size, self.theme);
        self.built = Some(built);
        self.on_main_thread(move || {
            frame.dress(theme);
            frame.place(Screen::WithPointer, size, corner);
        });
    }

    pub fn reveal(&mut self, size: Size, corner: Corner) {
        self.size = size;
        self.visible = true;
        let Some(frame) = self.built.as_ref().map(|built| built.frame) else { return };
        self.on_main_thread(move || {
            frame.accept_clicks();
            frame.place(Screen::WithPointer, size, corner);
            thread::spawn(move || frame.fade_in());
        });
    }

    pub fn resize(&mut self, size: Size, corner: Corner) {
        self.size = size;
        self.place_again(corner);
    }

    /// Back into its corner, for example after the screen or the taskbar changed.
    pub fn place_again(&mut self, corner: Corner) {
        let size = self.size;
        if let Some(frame) = self.built.as_ref().map(|built| built.frame) {
            self.on_main_thread(move || frame.place(Screen::Current, size, corner));
        }
    }

    pub fn close(self) {
        let Some(built) = self.built else { return };
        if self.visible {
            thread::spawn(move || {
                built.frame.fade_out();
                built.discard();
            });
        } else {
            built.discard();
        }
    }

    fn on_main_thread(&self, work: impl FnOnce() + Send + 'static) {
        // This only fails while the program is closing.
        let _ = self.app.run_on_main_thread(work);
    }
}

fn build(app: &AppHandle, token: u64, size: Size, theme: Theme) -> tauri::Result<Built> {
    let window = WebviewWindowBuilder::new(app, label(token), WebviewUrl::App("card.html".into()))
        .title("Noodle")
        .inner_size(size.width.into(), size.height.into())
        .decorations(false)
        .shadow(true)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false)
        .visible(false)
        .background_color(background(theme))
        .additional_browser_args(webview::ARGUMENTS)
        .browser_accelerator_keys(false)
        .general_autofill_enabled(false)
        .disable_drag_drop_handler()
        .on_navigation(webview::is_our_page)
        .build()?;
    let frame = Frame::of(&window)?;
    Ok(Built { window, frame })
}
