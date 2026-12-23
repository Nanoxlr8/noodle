//! The tray icon and its menu. The entries stay the same; their texts follow the engine.

use crate::host::Host;
use crate::win::sensors;
use noodle_core::engine::PauseFor;
use noodle_core::tray::TrayView;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{TrayIcon, TrayIconBuilder};
use tauri::{include_image, AppHandle, Manager, Wry};

const ICONS: [(i32, Image<'static>); 6] = [
    (16, include_image!("icons/tray-16.png")),
    (20, include_image!("icons/tray-20.png")),
    (24, include_image!("icons/tray-24.png")),
    (32, include_image!("icons/tray-32.png")),
    (40, include_image!("icons/tray-40.png")),
    (48, include_image!("icons/tray-48.png")),
];

struct Tray {
    icon: TrayIcon,
    status: MenuItem<Wry>,
    take_break: MenuItem<Wry>,
    pause_hour: MenuItem<Wry>,
    pause_day: MenuItem<Wry>,
    resume: MenuItem<Wry>,
    settings: MenuItem<Wry>,
    quit: MenuItem<Wry>,
}

/// Creates the icon. The engine sends the texts right after it starts.
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let item = |id: &str, enabled: bool| MenuItem::with_id(app, id, "Noodle", enabled, None::<&str>);
    let line = || PredefinedMenuItem::separator(app);
    let status = item("status", false)?;
    let take_break = item("take_break", true)?;
    let pause_hour = item("pause_hour", true)?;
    let pause_day = item("pause_day", true)?;
    let resume = item("resume", false)?;
    let settings = item("settings", true)?;
    let quit = item("quit", true)?;
    let menu = Menu::with_items(
        app,
        &[&status, &take_break, &line()?, &pause_hour, &pause_day, &resume, &line()?, &settings, &line()?, &quit],
    )?;
    let size = sensors::small_icon_size();
    let image = ICONS.into_iter().find(|(width, _)| *width >= size).unwrap_or(ICONS[ICONS.len() - 1].clone()).1;
    let icon = TrayIconBuilder::with_id("noodle")
        .icon(image)
        .tooltip("Noodle")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| chosen(app, event.id().as_ref()))
        .build(app)?;
    app.manage(Tray { icon, status, take_break, pause_hour, pause_day, resume, settings, quit });
    Ok(())
}

fn chosen(app: &AppHandle, id: &str) {
    let host = app.state::<Host>();
    match id {
        "take_break" => host.post(|w| w.with_engine(|e, now, m| e.take_break(now, m))),
        "pause_hour" => host.post(|w| w.with_engine(|e, now, m| e.pause(PauseFor::Hour, now, m))),
        "pause_day" => host.post(|w| w.with_engine(|e, now, m| e.pause(PauseFor::UntilTomorrow, now, m))),
        "resume" => host.post(|w| w.with_engine(|e, now, m| e.resume(now, m))),
        "settings" => host.post(|w| w.open_settings()),
        "quit" => host.post(|w| w.quit()),
        _ => {}
    }
}

pub fn update(app: &AppHandle, view: TrayView) {
    let handle = app.clone();
    // Fails only while the program is closing.
    let _ = app.run_on_main_thread(move || {
        let tray = handle.state::<Tray>();
        let _ = tray.icon.set_tooltip(Some(&view.tooltip));
        for (item, text, enabled) in [
            (&tray.status, view.status.as_str(), false),
            (&tray.take_break, view.take_break, view.can_take_break),
            (&tray.pause_hour, view.pause_hour, view.can_pause),
            (&tray.pause_day, view.pause_day, view.can_pause),
            (&tray.resume, view.resume, view.can_resume),
            (&tray.settings, view.settings, true),
            (&tray.quit, view.quit, true),
        ] {
            let _ = item.set_text(text);
            let _ = item.set_enabled(enabled);
        }
    });
}
