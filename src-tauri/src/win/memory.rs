//! Memory in use while nothing is open.

use windows::Win32::System::ProcessStatus::EmptyWorkingSet;
use windows::Win32::System::Threading::GetCurrentProcess;

/// Gives pages that are not in use back to Windows. Creating a window touches a lot of memory that
/// an idle Noodle never needs again.
pub fn trim() {
    // SAFETY: the pseudo handle of this process is always valid.
    unsafe {
        let _ = EmptyWorkingSet(GetCurrentProcess());
    }
}
