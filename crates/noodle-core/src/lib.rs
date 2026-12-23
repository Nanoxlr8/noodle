//! Everything Noodle decides, without any Windows or Tauri code: when a break is due, what the
//! break contains, which state it is in, and what gets saved. The host (`src-tauri`) feeds
//! [`engine::Engine`] with events and the current time, and carries out the effects it returns.

pub mod api;
pub mod card;
pub mod data;
pub mod engine;
pub mod exercise;
pub mod history;
pub mod migrate;
pub mod protocol;
pub mod routine;
pub mod scheduler;
pub mod server;
pub mod session;
pub mod settings;
pub mod store;
pub mod text;
pub mod time;
pub mod tray;
