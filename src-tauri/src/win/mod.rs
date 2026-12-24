//! Everything that talks to Windows directly.

pub mod autostart;
pub mod frame;
pub mod instance;
pub mod keepalive;
pub mod memory;
pub mod sensors;
pub mod shell;
pub mod watch;
pub mod webview;

use windows::core::HSTRING;

/// Text for a Windows call.
fn wide(text: &str) -> HSTRING {
    HSTRING::from(text)
}
