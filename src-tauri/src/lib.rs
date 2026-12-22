//! Thin Tauri command and event layer. No business logic lives here.

use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Serialize, thiserror::Error, TS)]
#[error("{message}")]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct AppError {
    pub code: String,
    pub message: String,
}

impl AppError {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_owned(),
            message: message.into(),
        }
    }
}

#[tauri::command]
fn ping() -> Result<String, AppError> {
    Ok("pong".to_owned())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let result = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![ping])
        .run(tauri::generate_context!());
    if let Err(error) = result {
        eprintln!("Crateseek failed to start: {error}");
        std::process::exit(1);
    }
}
