//! Thin Tauri command and event layer. No business logic lives here.

mod analysis_worker;
mod commands;
mod dto;
mod follows_runner;
mod local_commands;
mod logging;
mod login_error;
mod metadata_commands;
mod phase4_commands;
mod phase5_commands;

use crateseek_audio::Player;
use crateseek_core::{Database, Engine, FOLLOW_CHECK_INTERVAL_SECS, KeyringStore};
use crateseek_metadata::{MetadataConfig, MetadataService};
use dto::BackendEvent;
use serde::Serialize;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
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
    pub(crate) metadata: Arc<MetadataService>,
    pub(crate) event_tx: mpsc::Sender<BackendEvent>,
    pub(crate) player: Arc<Mutex<Player>>,
    pub(crate) analysis_cancel: Arc<AtomicBool>,
    pub(crate) log_buffer: logging::LogBuffer,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let log_buffer = logging::init();
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .setup(move |app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let db =
                tauri::async_runtime::block_on(Database::open(&data_dir.join("crateseek.db")))?;
            let engine = tauri::async_runtime::block_on(Engine::new(db, Arc::new(KeyringStore)))?;
            let feed_urls = engine.settings().feed_urls.clone();
            let engine = Arc::new(Mutex::new(engine));
            let cache_dir = app.path().app_cache_dir()?.join("metadata");
            std::fs::create_dir_all(&cache_dir)?;
            let metadata = Arc::new(MetadataService::new(MetadataConfig {
                cache_dir,
                feed_urls,
            })?);
            let (event_tx, mut event_rx) = mpsc::channel::<BackendEvent>(256);
            let player = Arc::new(Mutex::new(Player::new()));
            let analysis_cancel = Arc::new(AtomicBool::new(false));
            app.manage(AppState {
                engine: engine.clone(),
                metadata: metadata.clone(),
                event_tx: event_tx.clone(),
                player,
                analysis_cancel: analysis_cancel.clone(),
                log_buffer: log_buffer.clone(),
            });
            analysis_worker::spawn(
                engine.clone(),
                metadata.clone(),
                event_tx.clone(),
                analysis_cancel,
            );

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
                            tracing::warn!(error = %err, "engine loop error");
                            if !engine_loop.lock().await.is_connected() {
                                let _ = tx.send(BackendEvent::connection(false)).await;
                            }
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
            let follow_app = app.handle().clone();
            let follow_engine = engine.clone();
            let follow_metadata = metadata.clone();
            let follow_tx = event_tx.clone();
            tauri::async_runtime::spawn(async move {
                let interval_secs = u64::try_from(FOLLOW_CHECK_INTERVAL_SECS).unwrap_or(43_200);
                let mut interval = tokio::time::interval(Duration::from_secs(interval_secs));
                interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
                loop {
                    interval.tick().await;
                    if let Err(error) = follows_runner::check_follows_once(
                        &follow_app,
                        &follow_engine,
                        &follow_metadata,
                        &follow_tx,
                        follows_runner::unix_now(),
                    )
                    .await
                    {
                        tracing::warn!(%error, "follow check failed");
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
            commands::export_logs,
            metadata_commands::get_news,
            metadata_commands::fetch_cover_image,
            metadata_commands::resolve_release_preview,
            metadata_commands::resolve_genre,
            metadata_commands::open_external,
            phase4_commands::list_playlists,
            phase4_commands::create_playlist,
            phase4_commands::rename_playlist,
            phase4_commands::delete_playlist,
            phase4_commands::get_playlist,
            phase4_commands::add_playlist_item,
            phase4_commands::add_playlist_local_file,
            phase4_commands::remove_playlist_item,
            phase4_commands::reorder_playlist_items,
            phase4_commands::export_playlist_m3u8,
            phase4_commands::list_wishlist,
            phase4_commands::add_wishlist_item,
            phase4_commands::add_wishlist_from_search,
            phase4_commands::delete_wishlist_item,
            phase4_commands::list_follows,
            phase4_commands::add_follow,
            phase4_commands::remove_follow,
            phase4_commands::list_follow_releases,
            phase4_commands::mark_follow_seen,
            phase4_commands::mark_all_follows_seen,
            phase4_commands::follow_providers,
            phase4_commands::check_follows,
            phase4_commands::player_state,
            phase4_commands::player_play_playlist,
            phase4_commands::player_play_local,
            phase4_commands::player_play_preview,
            phase4_commands::player_pause,
            phase4_commands::player_resume,
            phase4_commands::player_toggle,
            phase4_commands::player_next,
            phase4_commands::player_previous,
            phase4_commands::player_stop,
            phase4_commands::player_seek,
            phase4_commands::player_set_volume,
            local_commands::open_transfer_file,
            local_commands::reveal_transfer_file,
            local_commands::player_play_transfer,
            phase5_commands::list_shared_analysis,
            phase5_commands::set_track_analysis,
            phase5_commands::analysis_status,
            phase5_commands::start_analysis,
            phase5_commands::cancel_analysis,
        ])
        .run(tauri::generate_context!());
    if let Err(error) = result {
        eprintln!("Crateseek failed to start: {error}");
        std::process::exit(1);
    }
}
