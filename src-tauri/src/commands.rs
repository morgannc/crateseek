use crate::dto::{
    BackendEvent, Bootstrap, DownloadFileInput, GenreDto, ScanReportDto, SearchFiltersDto,
    SearchTabDto, SettingsInput, SettingsView, ShareFileDto, TransferDto,
};
use crate::logging::sanitize_logs;
use crate::login_error::{map_login_rejected, sanitize_reason};
use crate::{AppError, AppState};
use crateseek_core::{CoreError, Engine, resolve_server_addr};
use crateseek_metadata::MetadataService;
use crateseek_protocol::SharedFile;
use tauri::{AppHandle, Manager, State};

pub(crate) fn map_error(err: CoreError) -> AppError {
    let code = match &err {
        CoreError::Protocol(_) => "PROTOCOL",
        CoreError::Io(_) => "IO",
        CoreError::Database(_) => "DATABASE",
        CoreError::Migration(_) => "MIGRATION",
        CoreError::Json(_) => "JSON",
        CoreError::Timeout(_) => "TIMEOUT",
        CoreError::LoginRejected { reason, detail } => {
            tracing::warn!(reason = %sanitize_reason(reason), "login rejected");
            return map_login_rejected(reason, detail.as_deref());
        }
        CoreError::ServerClosed => "SERVER_CLOSED",
        CoreError::ConnectionClosed => "CONNECTION_CLOSED",
        CoreError::UnexpectedServerMessage(_) => "UNEXPECTED_SERVER",
        CoreError::LoggedInElsewhere => "LOGGED_IN_ELSEWHERE",
        CoreError::ChannelClosed => "CHANNEL_CLOSED",
        CoreError::NotConnected => "NOT_CONNECTED",
        CoreError::InvalidInput(_) => "INVALID_INPUT",
        CoreError::Transfer(_) => "TRANSFER",
        CoreError::NotFound(_) => "NOT_FOUND",
        CoreError::Join(_) => "JOIN",
    };
    AppError::new(code, err.to_string())
}

async fn build_bootstrap(
    engine: &Engine,
    metadata: &MetadataService,
) -> Result<Bootstrap, CoreError> {
    let settings = SettingsView::from_settings(
        engine.settings(),
        engine.password_saved(),
        engine.password_available().is_some(),
    );
    let searches = engine
        .search()
        .tabs()
        .iter()
        .cloned()
        .map(Into::into)
        .collect();
    let transfers = engine
        .list_transfers()
        .await?
        .into_iter()
        .map(Into::into)
        .collect();
    let shared_files = engine
        .list_shared_files()
        .await?
        .into_iter()
        .map(Into::into)
        .collect();
    let genres = metadata
        .taxonomy()
        .into_iter()
        .map(GenreDto::from)
        .collect();
    Ok(Bootstrap {
        settings,
        searches,
        transfers,
        shared_files,
        genres,
        connected: engine.is_connected(),
    })
}

async fn emit_transfers(engine: &Engine, state: &AppState) {
    if let Ok(transfers) = engine.list_transfers().await {
        let _ = state
            .event_tx
            .send(BackendEvent::transfers(
                transfers.into_iter().map(Into::into).collect(),
            ))
            .await;
    }
}

#[tauri::command]
pub async fn bootstrap(state: State<'_, AppState>) -> Result<Bootstrap, AppError> {
    let engine = state.engine.lock().await;
    build_bootstrap(&engine, &state.metadata)
        .await
        .map_err(map_error)
}

#[tauri::command]
pub async fn save_settings(
    state: State<'_, AppState>,
    input: SettingsInput,
) -> Result<Bootstrap, AppError> {
    let mut engine = state.engine.lock().await;
    engine
        .update_settings(input.to_settings(), input.password)
        .await
        .map_err(map_error)?;
    state
        .metadata
        .set_feed_urls(engine.settings().feed_urls.clone());
    engine.scan_shares().await.map_err(map_error)?;
    let bootstrap = build_bootstrap(&engine, &state.metadata)
        .await
        .map_err(map_error)?;
    emit_transfers(&engine, &state).await;
    Ok(bootstrap)
}

#[tauri::command]
pub async fn unlock_account(
    state: State<'_, AppState>,
    password: String,
) -> Result<bool, AppError> {
    let mut engine = state.engine.lock().await;
    Ok(engine.set_session_password(password))
}

#[tauri::command]
pub async fn connect(state: State<'_, AppState>) -> Result<(), AppError> {
    let addr = resolve_server_addr().await.map_err(map_error)?;
    {
        let mut engine = state.engine.lock().await;
        engine.connect_to(addr).await.map_err(map_error)?;
    }
    let _ = state.event_tx.send(BackendEvent::connection(true)).await;
    Ok(())
}

#[tauri::command]
pub async fn disconnect(state: State<'_, AppState>) -> Result<(), AppError> {
    {
        let mut engine = state.engine.lock().await;
        engine.disconnect().await;
    }
    let _ = state.event_tx.send(BackendEvent::connection(false)).await;
    Ok(())
}

#[tauri::command]
pub async fn start_search(
    state: State<'_, AppState>,
    filters: SearchFiltersDto,
) -> Result<SearchTabDto, AppError> {
    let mut engine = state.engine.lock().await;
    engine
        .search_start(filters.into())
        .await
        .map(SearchTabDto::from)
        .map_err(map_error)
}

#[tauri::command]
pub async fn stop_search(state: State<'_, AppState>, id: i64) -> Result<bool, AppError> {
    let mut engine = state.engine.lock().await;
    engine.search_stop(id).await.map_err(map_error)
}

#[tauri::command]
pub async fn list_searches(state: State<'_, AppState>) -> Result<Vec<SearchTabDto>, AppError> {
    let engine = state.engine.lock().await;
    Ok(engine
        .search()
        .tabs()
        .iter()
        .cloned()
        .map(Into::into)
        .collect())
}

#[tauri::command]
pub async fn enqueue_download(
    state: State<'_, AppState>,
    username: String,
    path: String,
    size: u64,
) -> Result<TransferDto, AppError> {
    let mut engine = state.engine.lock().await;
    let record = engine
        .enqueue_download(&username, &path, size)
        .await
        .map_err(map_error)?;
    emit_transfers(&engine, &state).await;
    Ok(record.into())
}

#[tauri::command]
pub async fn download_folder(
    state: State<'_, AppState>,
    username: String,
    files: Vec<DownloadFileInput>,
) -> Result<Vec<TransferDto>, AppError> {
    let mut engine = state.engine.lock().await;
    let files: Vec<SharedFile> = files
        .into_iter()
        .map(|file| SharedFile {
            path: file.path,
            size: file.size,
            extension: String::new(),
            attributes: Vec::new(),
        })
        .collect();
    let records = engine
        .download_folder(&username, &files)
        .await
        .map_err(map_error)?;
    emit_transfers(&engine, &state).await;
    Ok(records.into_iter().map(Into::into).collect())
}

#[tauri::command]
pub async fn list_transfers(state: State<'_, AppState>) -> Result<Vec<TransferDto>, AppError> {
    let engine = state.engine.lock().await;
    let transfers = engine.list_transfers().await.map_err(map_error)?;
    Ok(transfers.into_iter().map(Into::into).collect())
}

#[tauri::command]
pub async fn pause_transfer(
    state: State<'_, AppState>,
    id: i64,
) -> Result<Option<TransferDto>, AppError> {
    let mut engine = state.engine.lock().await;
    let record = engine.pause_transfer(id).await.map_err(map_error)?;
    emit_transfers(&engine, &state).await;
    Ok(record.map(Into::into))
}

#[tauri::command]
pub async fn resume_transfer(
    state: State<'_, AppState>,
    id: i64,
) -> Result<Option<TransferDto>, AppError> {
    let mut engine = state.engine.lock().await;
    let record = engine.retry_transfer(id).await.map_err(map_error)?;
    emit_transfers(&engine, &state).await;
    Ok(record.map(Into::into))
}

#[tauri::command]
pub async fn retry_transfer(
    state: State<'_, AppState>,
    id: i64,
) -> Result<Option<TransferDto>, AppError> {
    let mut engine = state.engine.lock().await;
    let record = engine.retry_transfer(id).await.map_err(map_error)?;
    emit_transfers(&engine, &state).await;
    Ok(record.map(Into::into))
}

#[tauri::command]
pub async fn cancel_transfer(
    state: State<'_, AppState>,
    id: i64,
) -> Result<Option<TransferDto>, AppError> {
    let mut engine = state.engine.lock().await;
    let record = engine.cancel_transfer(id).await.map_err(map_error)?;
    emit_transfers(&engine, &state).await;
    Ok(record.map(Into::into))
}

#[tauri::command]
pub async fn browse_user(state: State<'_, AppState>, username: String) -> Result<(), AppError> {
    let mut engine = state.engine.lock().await;
    engine.browse_user(&username).await.map_err(map_error)
}

#[tauri::command]
pub async fn browse_folder(
    state: State<'_, AppState>,
    username: String,
    folder: String,
) -> Result<u32, AppError> {
    let mut engine = state.engine.lock().await;
    engine
        .browse_folder(&username, &folder)
        .await
        .map_err(map_error)
}

#[tauri::command]
pub async fn scan_shares(state: State<'_, AppState>) -> Result<ScanReportDto, AppError> {
    let mut engine = state.engine.lock().await;
    let report = engine.scan_shares().await.map_err(map_error)?;
    emit_transfers(&engine, &state).await;
    Ok(report.into())
}

#[tauri::command]
pub async fn list_shared_files(state: State<'_, AppState>) -> Result<Vec<ShareFileDto>, AppError> {
    let engine = state.engine.lock().await;
    let rows = engine.list_shared_files().await.map_err(map_error)?;
    Ok(rows.into_iter().map(Into::into).collect())
}

#[tauri::command]
pub async fn export_logs(app: AppHandle, state: State<'_, AppState>) -> Result<String, AppError> {
    let log_error = || AppError::new("LOG_EXPORT", "could not export logs");
    let settings = {
        let engine = state.engine.lock().await;
        engine.settings().clone()
    };
    let mut sensitive = Vec::new();
    if !settings.username.trim().is_empty() {
        sensitive.push(settings.username.clone());
    }
    if !settings.download_dir.as_os_str().is_empty() {
        sensitive.push(settings.download_dir.to_string_lossy().into_owned());
    }
    for folder in &settings.share_folders {
        if !folder.as_os_str().is_empty() {
            sensitive.push(folder.to_string_lossy().into_owned());
        }
    }
    for dir in [
        app.path().app_data_dir(),
        app.path().app_cache_dir(),
        app.path().app_config_dir(),
        app.path().app_log_dir(),
    ]
    .into_iter()
    .flatten()
    {
        sensitive.push(dir.to_string_lossy().into_owned());
    }
    let log_dir = app.path().app_log_dir().map_err(|_| log_error())?;
    std::fs::create_dir_all(&log_dir).map_err(|_| log_error())?;
    let destination = log_dir.join("crateseek-logs.txt");
    let sanitized = sanitize_logs(&state.log_buffer.text(), &sensitive);
    std::fs::write(&destination, sanitized).map_err(|_| log_error())?;
    Ok(destination.to_string_lossy().into_owned())
}
