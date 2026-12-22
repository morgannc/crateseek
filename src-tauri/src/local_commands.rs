use crate::dto::PlayerStateDto;
use crate::phase4_commands::player::load_and_play;
use crate::phase4_commands::{is_audio_path, local_track_text, map_core_error, validate_id};
use crate::{AppError, AppState};
use crateseek_audio::{PlayerTrack, TrackSource, probe_audio};
use crateseek_core::{
    TransferDirection, TransferRecord, TransferState, expand_tilde, resolve_existing_path,
};
use std::path::{Path, PathBuf};
use tauri::State;

fn validate_completed_download(record: &TransferRecord) -> Result<(), AppError> {
    if record.direction != TransferDirection::Download {
        return Err(AppError::new("INVALID_INPUT", "transfer is not a download"));
    }
    if record.state != TransferState::Completed {
        return Err(AppError::new("INVALID_INPUT", "transfer is not completed"));
    }
    Ok(())
}

pub(crate) fn resolve_transfer_path(record: &TransferRecord) -> Result<PathBuf, AppError> {
    validate_completed_download(record)?;
    resolve_existing_path(&record.local_path)
        .ok_or_else(|| AppError::new("NOT_FOUND", "transfer file not found"))
}

fn resolve_transfer_parent(record: &TransferRecord) -> Result<PathBuf, AppError> {
    validate_completed_download(record)?;
    let path = resolve_existing_path(&record.local_path)
        .unwrap_or_else(|| expand_tilde(Path::new(&record.local_path)));
    let parent = path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .ok_or_else(|| AppError::new("NOT_FOUND", "transfer folder not found"))?;
    if !parent.is_dir() {
        return Err(AppError::new("NOT_FOUND", "transfer folder not found"));
    }
    Ok(parent.to_path_buf())
}

async fn fetch_transfer(state: &AppState, id: i64) -> Result<TransferRecord, AppError> {
    let id = validate_id(id, "transfer")?;
    let engine = state.engine.lock().await;
    engine
        .transfers()
        .get(id)
        .await
        .map_err(map_core_error)?
        .ok_or_else(|| AppError::new("NOT_FOUND", "transfer not found"))
}

#[tauri::command]
pub async fn open_transfer_file(state: State<'_, AppState>, id: i64) -> Result<(), AppError> {
    let record = fetch_transfer(state.inner(), id).await?;
    let path = resolve_transfer_path(&record)?;
    if !path.is_file() {
        return Err(AppError::new("NOT_FOUND", "transfer file not found"));
    }
    open::that_detached(&path).map_err(|err| AppError::new("OPEN_FILE", err.to_string()))
}

#[tauri::command]
pub async fn reveal_transfer_file(state: State<'_, AppState>, id: i64) -> Result<(), AppError> {
    let record = fetch_transfer(state.inner(), id).await?;
    let parent = resolve_transfer_parent(&record)?;
    open::that_detached(parent).map_err(|err| AppError::new("OPEN_FILE", err.to_string()))
}

#[tauri::command]
pub async fn player_play_transfer(
    state: State<'_, AppState>,
    id: i64,
) -> Result<PlayerStateDto, AppError> {
    let record = fetch_transfer(state.inner(), id).await?;
    let path = resolve_transfer_path(&record)?;
    if !is_audio_path(&path) {
        return Err(AppError::new(
            "INVALID_INPUT",
            "transfer is not an audio file",
        ));
    }
    let probe = probe_audio(&path);
    let (title, artist) = local_track_text(None, Some(&record.username), &probe, &path);
    let track = PlayerTrack {
        id: format!("transfer-{}", record.id),
        title,
        artist,
        source: TrackSource::Local(path),
        duration_ms: probe.duration_ms,
        is_preview: false,
    };
    load_and_play(state.inner(), vec![track]).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(
        local_path: &str,
        direction: TransferDirection,
        state: TransferState,
    ) -> TransferRecord {
        TransferRecord {
            id: 1,
            direction,
            username: "alice".into(),
            remote_path: "Music/track.mp3".into(),
            local_path: local_path.to_owned(),
            size: 10,
            offset: 10,
            state,
            token: None,
            queue_order: 0,
            created_at: 0,
            updated_at: 0,
        }
    }

    #[test]
    fn rejects_upload_or_incomplete_transfers() {
        let completed = record(
            "/tmp/a.mp3",
            TransferDirection::Download,
            TransferState::Completed,
        );
        assert!(validate_completed_download(&completed).is_ok());

        let upload = record(
            "/tmp/a.mp3",
            TransferDirection::Upload,
            TransferState::Completed,
        );
        assert!(validate_completed_download(&upload).is_err());
        assert_eq!(
            validate_completed_download(&upload)
                .expect_err("upload")
                .code,
            "INVALID_INPUT"
        );

        for state in [
            TransferState::Queued,
            TransferState::Connecting,
            TransferState::Transferring,
            TransferState::Paused,
            TransferState::Failed { reason: "x".into() },
        ] {
            let pending = record("/tmp/a.mp3", TransferDirection::Download, state);
            assert!(validate_completed_download(&pending).is_err());
        }
    }

    #[test]
    fn resolves_existing_transfer_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let file = dir.path().join("track.mp3");
        std::fs::write(&file, b"x").expect("write");
        let local = file.to_string_lossy().to_string();
        let completed = record(
            &local,
            TransferDirection::Download,
            TransferState::Completed,
        );
        assert_eq!(resolve_transfer_path(&completed).expect("resolved"), file);

        let missing = record(
            &dir.path().join("missing.mp3").to_string_lossy(),
            TransferDirection::Download,
            TransferState::Completed,
        );
        assert_eq!(
            resolve_transfer_path(&missing).expect_err("missing").code,
            "NOT_FOUND"
        );
    }

    #[test]
    fn resolves_parent_for_reveal() {
        let dir = tempfile::tempdir().expect("tempdir");
        let file = dir.path().join("track.mp3");
        std::fs::write(&file, b"x").expect("write");
        let local = file.to_string_lossy().to_string();
        let completed = record(
            &local,
            TransferDirection::Download,
            TransferState::Completed,
        );
        assert_eq!(
            resolve_transfer_parent(&completed).expect("parent"),
            dir.path()
        );
    }
}
