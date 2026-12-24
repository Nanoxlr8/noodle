//! Noodle for Windows. With no break open this process is a tray icon and a timer; the WebView2
//! window exists only while a card or the Settings window is on screen.

#![windows_subsystem = "windows"]

#[cfg(not(windows))]
compile_error!("Noodle's host runs on Windows. On other systems work on `noodle-core` (cargo test -p noodle-core) and `ui/`.");

mod card;
mod commands;
mod host;
mod log;
mod machine;
mod settings_window;
mod tray;
mod win;

use host::Host;
use std::path::PathBuf;
use tauri::{Manager, RunEvent, WindowEvent};
use win::{instance, keepalive};

fn main() {
    let data = data_folder();
    log::start(&data);
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments.first().map(String::as_str) {
        Some(keepalive::CHECK) => return keepalive::check(&data),
        // For the installer, which learns from the exit code whether Noodle was running.
        Some("--close") => std::process::exit(instance::close(&data).into()),
        Some("--installed") => return keepalive::installed(&data),
        Some("--remove-task") => return keepalive::set(false),
        _ => {}
    }
    let quiet = arguments.first().is_some_and(|first| first == instance::QUIET);
    if !instance::claim() {
        if !quiet {
            instance::open_settings();
        }
        return;
    }
    log::started(arguments.get(1).filter(|_| quiet).map_or("the user", String::as_str));
    keepalive::started(&data);

    // Tauri would start one thread per processor core for its few short jobs.
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(1).build().expect("cannot start the runtime");
    tauri::async_runtime::set(runtime.handle().clone());

    let app = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            commands::card_connect,
            commands::card_painted,
            commands::card_beat,
            commands::card_intent,
            commands::settings_get,
            commands::settings_painted,
            commands::settings_set,
            commands::settings_start_with_windows,
            commands::settings_do,
            commands::history_get,
            commands::page_error,
        ])
        .on_window_event(|window, event| {
            let host = window.state::<Host>();
            match (card::token(window.label()), event) {
                (Some(token), WindowEvent::CloseRequested { api, .. }) => {
                    api.prevent_close();
                    host.post(move |w| w.with_engine(|e, now, m| e.card_close_requested(token, now, m)));
                }
                (Some(token), WindowEvent::Destroyed) => host.post(move |w| w.card_destroyed(token)),
                (None, WindowEvent::Destroyed) => {
                    host.post(|w| w.settings_closed());
                }
                _ => {}
            }
        })
        .setup(move |app| {
            tray::create(app.handle())?;
            app.manage(host::start(app.handle(), data)?);
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("cannot start Noodle");

    app.run(|_, event| match event {
        // Closing the last window is the normal idle state. Only Quit in the tray ends the program.
        RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
        RunEvent::Exit => log::ended("sign-out, shutdown or an update"),
        _ => {}
    });
}

/// `%APPDATA%\noodle`, or the folder named in `NOODLE_DATA`.
fn data_folder() -> PathBuf {
    let folder = |name: &str| std::env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
    folder("NOODLE_DATA")
        .or_else(|| Some(folder("APPDATA")?.join("noodle")))
        .unwrap_or_else(|| std::env::temp_dir().join("noodle"))
}
