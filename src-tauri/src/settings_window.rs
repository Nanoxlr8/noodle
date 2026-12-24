//! The Settings window. It is created when it is opened and gone when it is closed.

use crate::host::Host;
use crate::win::webview;
use crate::{card, log};
use noodle_core::settings::Theme;
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub const LABEL: &str = "settings";
/// The window appears after this time even if its page has not reported that it is ready.
const PATIENCE: Duration = Duration::from_secs(3);

/// Opens Settings, or brings it to the front.
pub fn open(app: &AppHandle, host: &Host, theme: Theme) {
    let (app, host) = (app.clone(), host.clone());
    thread::spawn(move || {
        let open = app.get_webview_window(LABEL);
        let is_new = open.is_none();
        let window = open.map_or_else(|| build(&app, theme), Ok);
        host.post(|w| w.build_ended());
        match window {
            Ok(window) if !is_new => show(&window),
            Ok(window) => {
                thread::sleep(PATIENCE);
                if matches!(window.is_visible(), Ok(false)) {
                    show(&window);
                }
            }
            Err(error) => {
                log::write(format_args!("Settings could not be created: {error}"));
                webview::explain_if_missing();
            }
        }
    });
}

/// The title bar follows the page.
pub fn set_theme(app: &AppHandle, theme: Theme) {
    if let Some(window) = app.get_webview_window(LABEL) {
        let _ = window.set_theme(Some(native(theme)));
    }
}

fn native(theme: Theme) -> tauri::Theme {
    match theme {
        Theme::Light => tauri::Theme::Light,
        Theme::Dark => tauri::Theme::Dark,
    }
}

pub fn show(window: &WebviewWindow) {
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
}

fn build(app: &AppHandle, theme: Theme) -> tauri::Result<WebviewWindow> {
    WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("settings.html".into()))
        .title("Noodle")
        .inner_size(780.0, 640.0)
        .min_inner_size(560.0, 480.0)
        .prevent_overflow()
        .center()
        .theme(Some(native(theme)))
        .visible(false)
        .background_color(card::background(theme))
        .additional_browser_args(webview::ARGUMENTS)
        .general_autofill_enabled(false)
        .disable_drag_drop_handler()
        .on_navigation(webview::is_our_page)
        .build()
}
