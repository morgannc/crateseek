//! Thin Tauri command and event layer. No business logic lives here.

mod commands;
mod dto;

use crateseek_core::{Database, Engine, KeyringStore};
use dto::BackendEvent;
use serde::Serialize;
use std::sync::Arc;
use std::time::Duration;
use tauri::{Emitter, Manager};
use tokio::sync::{Mutex, mpsc};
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

pub struct AppState {
    pub(crate) engine: Arc<Mutex<Engine>>,
    pub(crate) event_tx: mpsc::Sender<BackendEvent>,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let result = tauri::Builder::default()
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let db =
                tauri::async_runtime::block_on(Database::open(&data_dir.join("crateseek.db")))?;
            let engine = tauri::async_runtime::block_on(Engine::new(db, Arc::new(KeyringStore)))?;
            let engine = Arc::new(Mutex::new(engine));
            let (event_tx, mut event_rx) = mpsc::channel::<BackendEvent>(256);
            app.manage(AppState {
                engine: engine.clone(),
                event_tx: event_tx.clone(),
            });

            let engine_loop = engine.clone();
            let tx = event_tx.clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    let result = {
                        let mut guard = engine_loop.lock().await;
                        guard.next_event(Duration::from_millis(100)).await
                    };
                    match result {
                        Ok(Some(event)) => {
                            if tx.send(BackendEvent::from_engine(event)).await.is_err() {
                                break;
                            }
                        }
                        Ok(None) => {}
                        Err(err) => {
                            let _ = tx.send(BackendEvent::error(err.to_string())).await;
                            tokio::time::sleep(Duration::from_millis(100)).await;
                        }
                    }
                }
            });

            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let mut interval = tokio::time::interval(Duration::from_millis(100));
                interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
                let mut pending: Vec<BackendEvent> = Vec::new();
                loop {
                    tokio::select! {
                        _ = interval.tick() => {
                            if !pending.is_empty() {
                                let batch = std::mem::take(&mut pending);
                                let _ = handle.emit("crateseek://events", batch);
                            }
                        }
                        Some(event) = event_rx.recv() => pending.push(event),
                        else => break,
                    }
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::bootstrap,
            commands::save_settings,
            commands::unlock_account,
            commands::connect,
            commands::disconnect,
            commands::start_search,
            commands::stop_search,
            commands::list_searches,
            commands::enqueue_download,
            commands::download_folder,
            commands::list_transfers,
            commands::pause_transfer,
            commands::resume_transfer,
            commands::retry_transfer,
            commands::cancel_transfer,
            commands::browse_user,
            commands::browse_folder,
            commands::scan_shares,
            commands::list_shared_files,
        ])
        .run(tauri::generate_context!());
    if let Err(error) = result {
        eprintln!("Crateseek failed to start: {error}");
        std::process::exit(1);
    }
}
