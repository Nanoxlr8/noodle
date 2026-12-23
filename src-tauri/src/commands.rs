//! What the pages can ask for. docs/PROTOCOL.md describes each command. Every command checks which
//! window it came from, so a card that was replaced has no say any more.

use crate::host::Host;
use crate::{card, log, settings_window};
use noodle_core::engine::PauseFor;
use noodle_core::protocol::{HistoryView, Intent, SettingsView, Snapshot};
use serde::Deserialize;
use serde_json::{Map, Value};
use tauri::{State, WebviewWindow};

type Answer<T> = Result<T, String>;

fn card_token(window: &WebviewWindow) -> Answer<u64> {
    card::token(window.label()).ok_or_else(|| "only the card may do this".into())
}

fn from_settings(window: &WebviewWindow) -> Answer<()> {
    (window.label() == settings_window::LABEL).then_some(()).ok_or_else(|| "only Settings may do this".into())
}

#[tauri::command]
pub async fn card_connect(window: WebviewWindow, host: State<'_, Host>) -> Answer<Option<Snapshot>> {
    let token = card_token(&window)?;
    host.ask(move |w| w.with_engine(|e, now, m| e.snapshot(token, now, m))).await
}

#[tauri::command]
pub fn card_painted(window: WebviewWindow, host: State<'_, Host>) -> Answer<()> {
    let token = card_token(&window)?;
    host.post(move |w| w.with_engine(|e, now, m| e.card_painted(token, now, m)));
    Ok(())
}

#[tauri::command]
pub fn card_beat(window: WebviewWindow, host: State<'_, Host>) -> Answer<()> {
    let token = card_token(&window)?;
    host.post(move |w| w.with_engine(|e, now, _| e.card_beat(token, now)));
    Ok(())
}

#[tauri::command]
pub fn card_intent(window: WebviewWindow, host: State<'_, Host>, intent: Intent) -> Answer<()> {
    let token = card_token(&window)?;
    host.post(move |w| w.with_engine(|e, now, m| e.intent(token, intent, now, m)));
    Ok(())
}

#[tauri::command]
pub async fn settings_get(window: WebviewWindow, host: State<'_, Host>) -> Answer<SettingsView> {
    from_settings(&window)?;
    host.ask(|w| {
        w.with_engine(|e, now, m| {
            e.set_settings_open(true, now, m);
            e.settings_view(now, m)
        })
    })
    .await
}

#[tauri::command]
pub fn settings_painted(window: WebviewWindow) -> Answer<()> {
    from_settings(&window)?;
    settings_window::show(&window);
    Ok(())
}

#[tauri::command]
pub async fn settings_set(window: WebviewWindow, host: State<'_, Host>, patch: Map<String, Value>) -> Answer<()> {
    from_settings(&window)?;
    host.ask(move |w| w.change_settings(&patch)).await?
}

#[tauri::command]
pub async fn settings_start_with_windows(window: WebviewWindow, host: State<'_, Host>, on: bool) -> Answer<()> {
    from_settings(&window)?;
    host.ask(move |w| {
        crate::win::autostart::set(on);
        w.with_engine(|e, now, m| e.refresh(now, m));
    })
    .await
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Task {
    TakeBreak,
    PauseHour,
    PauseUntilTomorrow,
    Resume,
    OpenFolder,
    RestoreExercises,
}

#[tauri::command]
pub async fn settings_do(window: WebviewWindow, host: State<'_, Host>, task: Task) -> Answer<()> {
    from_settings(&window)?;
    host.ask(move |w| match task {
        Task::TakeBreak => w.with_engine(|e, now, m| e.take_break(now, m)),
        Task::PauseHour => w.with_engine(|e, now, m| e.pause(PauseFor::Hour, now, m)),
        Task::PauseUntilTomorrow => w.with_engine(|e, now, m| e.pause(PauseFor::UntilTomorrow, now, m)),
        Task::Resume => w.with_engine(|e, now, m| e.resume(now, m)),
        Task::OpenFolder => w.open_folder(),
        Task::RestoreExercises => w.restore_exercises(),
    })
    .await
}

#[tauri::command]
pub async fn history_get(window: WebviewWindow, host: State<'_, Host>, days: u32) -> Answer<HistoryView> {
    from_settings(&window)?;
    host.ask(move |w| w.with_engine(|e, now, _| e.history_view(days, now))).await
}

/// A page reports an error in its own code.
#[tauri::command]
pub fn page_error(window: WebviewWindow, message: String) {
    let short: String = message.chars().take(500).collect();
    log::write(format_args!("{}: {short}", window.label()));
}
