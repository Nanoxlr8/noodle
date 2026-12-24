//! Opening things in Explorer.

use super::wide;
use std::path::Path;
use windows::core::w;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

pub fn open_folder(folder: &Path) {
    let folder = wide(&folder.to_string_lossy());
    // SAFETY: all strings outlive the call.
    unsafe {
        ShellExecuteW(None, w!("open"), &folder, None, None, SW_SHOWNORMAL);
    }
}
