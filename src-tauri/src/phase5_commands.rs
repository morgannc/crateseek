use crate::commands::map_error;
use crate::dto::{AnalysisStatusDto, BackendEvent, SharedTrackAnalysisDto, TrackAnalysisDto};
use crate::{AppError, AppState};
use crateseek_audio::{camelot_notation, normalize_musical_key};
use crateseek_core::{CoreError, Engine};
use std::sync::atomic::Ordering;
use tauri::State;

const MAX_ANALYSIS_PATH_CHARS: usize = 4096;
const MAX_KEY_CHARS: usize = 64;
const STATUS_PENDING_LIMIT: usize = 1000;

struct TrackAnalysisInput {
    path: String,
    bpm: Option<f64>,
    key_name: Option<String>,
    key_camelot: Option<String>,
}

fn invalid_input(message: &str) -> AppError {
    AppError::new("INVALID_INPUT", message)
}

fn validate_track_analysis(
    path: &str,
    bpm: Option<f64>,
    key: Option<String>,
) -> Result<TrackAnalysisInput, AppError> {
    if path.chars().any(char::is_control) {
        return Err(invalid_input("invalid shared path"));
    }
    let path = path.trim();
    if path.is_empty() || path.chars().count() > MAX_ANALYSIS_PATH_CHARS {
        return Err(invalid_input("invalid shared path"));
    }
    if let Some(value) = bpm
        && (!value.is_finite() || !(20.0..=400.0).contains(&value))
    {
        return Err(invalid_input("bpm must be between 20 and 400"));
    }
    let mut key_name = None;
    let mut key_camelot = None;
    if let Some(raw) = key {
        if raw.chars().any(char::is_control) {
            return Err(invalid_input("invalid musical key"));
        }
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            if trimmed.chars().count() > MAX_KEY_CHARS {
                return Err(invalid_input("invalid musical key"));
            }
            let normalized = normalize_musical_key(trimmed)
                .ok_or_else(|| invalid_input("invalid musical key"))?;
            let camelot = camelot_notation(&normalized)
                .ok_or_else(|| invalid_input("invalid musical key"))?;
            key_name = Some(normalized);
            key_camelot = Some(camelot);
        }
    }
    Ok(TrackAnalysisInput {
        path: path.to_owned(),
        bpm,
        key_name,
        key_camelot,
    })
}

pub(crate) async fn shared_analysis_list(
    engine: &Engine,
) -> Result<Vec<SharedTrackAnalysisDto>, CoreError> {
    let rows = engine.list_shared_files().await?;
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let analysis = engine.analysis().get_by_path(&row.local_path).await?;
        out.push(SharedTrackAnalysisDto {
            path: row.path,
            analysis: analysis.map(Into::into),
        });
    }
    Ok(out)
}

#[tauri::command]
pub async fn list_shared_analysis(
    state: State<'_, AppState>,
) -> Result<Vec<SharedTrackAnalysisDto>, AppError> {
    let engine = state.engine.lock().await;
    shared_analysis_list(&engine).await.map_err(map_error)
}

#[tauri::command]
pub async fn set_track_analysis(
    state: State<'_, AppState>,
    path: String,
    bpm: Option<f64>,
    key: Option<String>,
) -> Result<SharedTrackAnalysisDto, AppError> {
    let input = validate_track_analysis(&path, bpm, key)?;
    let engine = state.engine.lock().await;
    let row = engine
        .list_shared_files()
        .await
        .map_err(map_error)?
        .into_iter()
        .find(|row| row.path == input.path)
        .ok_or_else(|| AppError::new("NOT_FOUND", "shared file not found"))?;
    let analysis = engine
        .analysis()
        .set_manual(
            &row.local_path,
            input.bpm,
            input.key_name,
            input.key_camelot,
        )
        .await
        .map_err(map_error)?;
    let updated = SharedTrackAnalysisDto {
        path: row.path,
        analysis: Some(TrackAnalysisDto::from(analysis)),
    };
    let event_list = shared_analysis_list(&engine).await.ok();
    drop(engine);
    if let Some(list) = event_list {
        let _ = state
            .event_tx
            .send(BackendEvent::analysis_updated(list))
            .await;
    }
    Ok(updated)
}

#[tauri::command]
pub async fn analysis_status(state: State<'_, AppState>) -> Result<AnalysisStatusDto, AppError> {
    let engine = state.engine.lock().await;
    let pending = engine
        .analysis()
        .pending_shared_files(STATUS_PENDING_LIMIT)
        .await
        .map_err(map_error)?
        .len();
    Ok(AnalysisStatusDto {
        pending: u32::try_from(pending).unwrap_or(u32::MAX),
        canceled: state.analysis_cancel.load(Ordering::Relaxed),
    })
}

#[tauri::command]
pub async fn start_analysis(state: State<'_, AppState>) -> Result<(), AppError> {
    state.analysis_cancel.store(false, Ordering::Relaxed);
    Ok(())
}

#[tauri::command]
pub async fn cancel_analysis(state: State<'_, AppState>) -> Result<(), AppError> {
    state.analysis_cancel.store(true, Ordering::Relaxed);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_track_analysis_input() {
        let valid =
            validate_track_analysis("  Music/track.flac ", Some(128.0), Some(" Am ".into()))
                .expect("valid");
        assert_eq!(valid.path, "Music/track.flac");
        assert_eq!(valid.bpm, Some(128.0));
        assert_eq!(valid.key_name.as_deref(), Some("A minor"));
        assert_eq!(valid.key_camelot.as_deref(), Some("8A"));
        let min = validate_track_analysis("a.mp3", Some(20.0), None).expect("min bpm");
        assert_eq!(min.bpm, Some(20.0));
        let max =
            validate_track_analysis("a.mp3", Some(400.0), Some("8B".into())).expect("max bpm");
        assert_eq!(max.key_name.as_deref(), Some("C major"));
        let empty_key =
            validate_track_analysis("a.mp3", None, Some("   ".into())).expect("empty key");
        assert!(empty_key.key_name.is_none());
        assert!(empty_key.key_camelot.is_none());
    }

    #[test]
    fn rejects_invalid_track_analysis_input() {
        for bpm in [19.99, 400.01, f64::NAN, f64::INFINITY, -1.0] {
            assert!(validate_track_analysis("a.mp3", Some(bpm), None).is_err());
        }
        assert!(validate_track_analysis("", None, None).is_err());
        assert!(validate_track_analysis("bad\npath", None, None).is_err());
        assert!(validate_track_analysis(&"a".repeat(4097), None, None).is_err());
        assert!(validate_track_analysis("a.mp3", None, Some("H major".into())).is_err());
        assert!(validate_track_analysis("a.mp3", None, Some("bad\u{0007}".into())).is_err());
        assert!(validate_track_analysis("a.mp3", None, Some("A".repeat(65))).is_err());
        assert!(validate_track_analysis(&"a".repeat(4096), None, None).is_ok());
    }
}
