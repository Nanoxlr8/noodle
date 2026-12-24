//! Settings shared by Noodle's WebView2 windows.

use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use tauri::Url;
use windows::core::w;
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONWARNING, MB_OK, MB_SETFOREGROUND};

/// Browser switches. Both windows must use the same ones, or WebView2 refuses to open the second.
/// * The first three features are the ones wry switches off by default.
/// * A card that is covered or still transparent must keep drawing, and its timers must keep running.
/// * The chimes play without a click, because the user has looked away.
pub const ARGUMENTS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,CalculateNativeWinOcclusion \
     --disable-background-timer-throttling --autoplay-policy=no-user-gesture-required";

/// Pages may only move within the files that ship with Noodle.
pub fn is_our_page(url: &Url) -> bool {
    url.scheme() == "tauri" || url.host_str() == Some("tauri.localhost")
}

/// Tells the user once if the reason a window failed is that WebView2 is not installed.
pub fn explain_if_missing() {
    static TOLD: AtomicBool = AtomicBool::new(false);
    if tauri::webview_version().is_ok() || TOLD.swap(true, Ordering::Relaxed) {
        return;
    }
    thread::spawn(|| {
        // SAFETY: both strings are constants.
        unsafe {
            MessageBoxW(
                None,
                w!("Noodle needs the Microsoft Edge WebView2 Runtime to show its cards, and it is missing on this computer.\n\nRun the Noodle installer again, or install \"WebView2 Runtime\" from Microsoft."),
                w!("Noodle"),
                MB_OK | MB_ICONWARNING | MB_SETFOREGROUND,
            );
        }
    });
}
