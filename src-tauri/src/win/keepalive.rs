//! Noodle must not vanish. Windows ends background programs for many reasons: an update, a crash, a cleaning tool, a lack
//! of memory. While "start with Windows" is on, a small task looks every five minutes and brings Noodle back when it is
//! gone or no longer answers. After Quit it stays away until the next sign-in or a start by hand.

use super::{autostart, instance, watch};
use crate::log;
use std::env;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use windows::core::{w, Result, BSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Recovery::{RegisterApplicationRestart, REGISTER_APPLICATION_RESTART_FLAGS};
use windows::Win32::System::TaskScheduler::{ITaskService, TaskScheduler, TASK_CREATE_OR_UPDATE, TASK_LOGON_INTERACTIVE_TOKEN};
use windows::Win32::System::Threading::CREATE_BREAKAWAY_FROM_JOB;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::WindowsAndMessaging::{SendMessageTimeoutW, SMTO_NORMAL};

/// How the task starts Noodle.
pub const CHECK: &str = "--keep-alive";
const TASK: &str = "Noodle keep-alive";
/// Longer than the time Noodle takes to find out that it is stuck itself.
const PATIENCE_MS: u32 = 12_000;

/// While this file exists the task leaves Noodle alone.
fn note(data: &Path) -> PathBuf {
    data.join("quit")
}

/// The user or the installer ended Noodle on purpose.
pub fn stay_away(data: &Path) {
    if let Err(error) = fs::write(note(data), b"") {
        log::write(format_args!("cannot remember that Noodle was closed: {error}"));
    }
}

/// The installer put Noodle on this computer. A reminder that is not running reminds nobody, so it starts with Windows from
/// the beginning; Settings has the switch.
pub fn installed(data: &Path) {
    let _ = fs::remove_file(note(data));
    let _ = autostart::set(true).join();
}

/// Noodle runs because someone, or Windows, started it.
pub fn started(data: &Path) {
    let _ = fs::remove_file(note(data));
    // After a crash, a hang, or an update that restarts the computer, Windows itself starts Noodle again.
    // SAFETY: a constant string.
    let registered = unsafe { RegisterApplicationRestart(w!("--quiet windows"), REGISTER_APPLICATION_RESTART_FLAGS(0)) };
    if let Err(error) = registered {
        log::write(format_args!("Windows will not restart Noodle after a crash: {error}"));
    }
    // Also after an update, so that the task points to the right program.
    if autostart::is_on() {
        thread::spawn(|| set(true));
    }
}

/// What `noodle.exe --keep-alive` does.
pub fn check(data: &Path) {
    // The user may have switched Noodle off in Task Manager.
    if note(data).exists() || !autostart::is_on() {
        return;
    }
    if let Some(window) = instance::running() {
        // Asked twice, so that a computer waking from sleep is not mistaken for a hang.
        if answers(window) || answers(window) {
            return;
        }
        log::ended("it did not answer; starting it again");
        instance::end(window);
    }
    let Ok(exe) = env::current_exe() else { return };
    let start = |flags: u32| Command::new(&exe).args([instance::QUIET, "keep-alive"]).creation_flags(flags).spawn();
    // Out of the task's own group, otherwise Windows may end it together with the task.
    if let Err(error) = start(CREATE_BREAKAWAY_FROM_JOB.0).or_else(|_| start(0)) {
        log::write(format_args!("could not start Noodle again: {error}"));
    }
}

fn answers(window: HWND) -> bool {
    let mut answer = 0;
    // SAFETY: a pointer to a local; a window that is gone makes the call fail.
    unsafe {
        SendMessageTimeoutW(window, watch::ARE_YOU_WELL, WPARAM(0), LPARAM(0), SMTO_NORMAL, PATIENCE_MS, Some(&mut answer));
    }
    answer == 1
}

/// Adds or removes the task. This talks to a Windows service and can take a moment.
pub fn set(on: bool) {
    // SAFETY: balanced below; everything made in between is dropped inside `register`.
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
    if let Err(error) = register(on) {
        log::write(format_args!("cannot change the keep-alive task: {error}"));
    }
    if com {
        // SAFETY: as above.
        unsafe { CoUninitialize() };
    }
}

fn register(on: bool) -> Result<()> {
    let nothing = VARIANT::default();
    // SAFETY: COM is initialised, and all arguments live until the calls return.
    unsafe {
        let service: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        service.Connect(&nothing, &nothing, &nothing, &nothing)?;
        let folder = service.GetFolder(&BSTR::from("\\"))?;
        if !on {
            // It is fine if there was none.
            let _ = folder.DeleteTask(&BSTR::from(TASK), 0);
            return Ok(());
        }
        let exe = env::current_exe().unwrap_or_default();
        folder.RegisterTask(
            &BSTR::from(TASK),
            &BSTR::from(description(&exe.to_string_lossy())),
            TASK_CREATE_OR_UPDATE.0,
            &nothing,
            &nothing,
            TASK_LOGON_INTERACTIVE_TOKEN,
            &nothing,
        )?;
    }
    Ok(())
}

/// By default Windows does not run tasks on battery and ends them after three days; both are switched off here.
fn description(exe: &str) -> String {
    let exe = exe.replace('&', "&amp;").replace('<', "&lt;");
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>Starts Noodle again if it stopped by itself. Switch it off in Noodle: Settings, Start with Windows.</Description></RegistrationInfo>
  <Triggers>
    <TimeTrigger>
      <Repetition><Interval>PT5M</Interval></Repetition>
      <StartBoundary>2026-01-01T00:00:00</StartBoundary>
    </TimeTrigger>
  </Triggers>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <StartWhenAvailable>true</StartWhenAvailable>
    <IdleSettings><StopOnIdleEnd>false</StopOnIdleEnd></IdleSettings>
    <ExecutionTimeLimit>PT2M</ExecutionTimeLimit>
    <Priority>6</Priority>
  </Settings>
  <Actions><Exec><Command>{exe}</Command><Arguments>{CHECK}</Arguments></Exec></Actions>
</Task>"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_task_can_be_added_and_removed() {
        // SAFETY: a test thread of its own.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap() };
        register(true).unwrap();
        register(true).unwrap();
        register(false).unwrap();
        register(false).unwrap();
    }
}
