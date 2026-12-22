use super::{
    MAX_PROVIDER_CHARS, MAX_TEXT_CHARS, clean_optional_text, local_track_text, map_audio_error,
    map_core_error, map_metadata_error, validate_existing_audio_path, validate_id, validate_text,
};
use crate::dto::PlayerStateDto;
use crate::{AppError, AppState};
use crateseek_audio::{PlayerTrack, TrackSource, probe_audio};
use tauri::State;

pub(crate) async fn load_and_play(
    state: &AppState,
    tracks: Vec<PlayerTrack>,
) -> Result<PlayerStateDto, AppError> {
    let mut player = state.player.lock().await;
    player.set_queue(tracks).map_err(map_audio_error)?;
    player.play().map_err(map_audio_error)?;
    Ok(player.state().into())
}

#[tauri::command]
pub async fn player_state(state: State<'_, AppState>) -> Result<PlayerStateDto, AppError> {
    let mut player = state.player.lock().await;
    Ok(player.state().into())
}

#[tauri::command]
pub async fn player_play_playlist(
    state: State<'_, AppState>,
    playlist_id: i64,
) -> Result<PlayerStateDto, AppError> {
    let playlist_id = validate_id(playlist_id, "playlist")?;
    let playlist = {
        let engine = state.engine.lock().await;
        engine
            .playlists()
            .get(playlist_id)
            .await
            .map_err(map_core_error)?
            .ok_or_else(|| AppError::new("NOT_FOUND", "playlist not found"))?
    };
    let mut tracks = Vec::new();
    for item in playlist.items {
        let Some(local_path) = item.local_path.as_deref() else {
            continue;
        };
        let path = std::path::PathBuf::from(local_path.trim());
        if !super::is_audio_path(&path) || !path.is_file() {
            continue;
        }
        let probe = probe_audio(&path);
        let (title, artist) =
            local_track_text(Some(&item.title), item.artist.as_deref(), &probe, &path);
        tracks.push(PlayerTrack {
            id: format!("playlist-item-{}", item.id),
            title,
            artist,
            source: TrackSource::Local(path),
            duration_ms: item.duration_ms.or(probe.duration_ms),
            is_preview: false,
        });
    }
    if tracks.is_empty() {
        return Err(AppError::new(
            "INVALID_INPUT",
            "playlist has no local audio files",
        ));
    }
    load_and_play(state.inner(), tracks).await
}

#[tauri::command]
pub async fn player_play_local(
    state: State<'_, AppState>,
    path: String,
    title: Option<String>,
    artist: Option<String>,
) -> Result<PlayerStateDto, AppError> {
    let path = validate_existing_audio_path(&path, "audio file")?;
    let title = clean_optional_text(title, MAX_TEXT_CHARS, "track title")?;
    let artist = clean_optional_text(artist, MAX_TEXT_CHARS, "track artist")?;
    let probe = probe_audio(&path);
    let (title, artist) = local_track_text(title.as_deref(), artist.as_deref(), &probe, &path);
    let track = PlayerTrack {
        id: "local".into(),
        title,
        artist,
        source: TrackSource::Local(path),
        duration_ms: probe.duration_ms,
        is_preview: false,
    };
    load_and_play(state.inner(), vec![track]).await
}

#[tauri::command]
pub async fn player_play_preview(
    state: State<'_, AppState>,
    provider: String,
    url: String,
    title: String,
    artist: String,
) -> Result<PlayerStateDto, AppError> {
    let provider = validate_text(&provider, MAX_PROVIDER_CHARS, "preview provider")?;
    let title = validate_text(&title, MAX_TEXT_CHARS, "track title")?;
    let artist =
        clean_optional_text(Some(artist), MAX_TEXT_CHARS, "track artist")?.unwrap_or_default();
    let bytes = state
        .metadata
        .fetch_preview(&provider, &url)
        .await
        .map_err(map_metadata_error)?;
    let track = PlayerTrack {
        id: "preview".into(),
        title,
        artist,
        source: TrackSource::Bytes(bytes),
        duration_ms: None,
        is_preview: true,
    };
    load_and_play(state.inner(), vec![track]).await
}

#[tauri::command]
pub async fn player_pause(state: State<'_, AppState>) -> Result<PlayerStateDto, AppError> {
    let mut player = state.player.lock().await;
    player.pause().map_err(map_audio_error)?;
    Ok(player.state().into())
}

#[tauri::command]
pub async fn player_resume(state: State<'_, AppState>) -> Result<PlayerStateDto, AppError> {
    let mut player = state.player.lock().await;
    player.resume().map_err(map_audio_error)?;
    Ok(player.state().into())
}

#[tauri::command]
pub async fn player_toggle(state: State<'_, AppState>) -> Result<PlayerStateDto, AppError> {
    let mut player = state.player.lock().await;
    player.toggle().map_err(map_audio_error)?;
    Ok(player.state().into())
}

#[tauri::command]
pub async fn player_next(state: State<'_, AppState>) -> Result<PlayerStateDto, AppError> {
    let mut player = state.player.lock().await;
    player.next().map_err(map_audio_error)?;
    Ok(player.state().into())
}

#[tauri::command]
pub async fn player_previous(state: State<'_, AppState>) -> Result<PlayerStateDto, AppError> {
    let mut player = state.player.lock().await;
    player.previous().map_err(map_audio_error)?;
    Ok(player.state().into())
}

#[tauri::command]
pub async fn player_stop(state: State<'_, AppState>) -> Result<PlayerStateDto, AppError> {
    let mut player = state.player.lock().await;
    player.stop().map_err(map_audio_error)?;
    Ok(player.state().into())
}

#[tauri::command]
pub async fn player_seek(
    state: State<'_, AppState>,
    position_ms: u64,
) -> Result<PlayerStateDto, AppError> {
    let mut player = state.player.lock().await;
    player.seek(position_ms).map_err(map_audio_error)?;
    Ok(player.state().into())
}

#[tauri::command]
pub async fn player_set_volume(
    state: State<'_, AppState>,
    volume: f32,
) -> Result<PlayerStateDto, AppError> {
    if !volume.is_finite() || !(0.0..=1.0).contains(&volume) {
        return Err(AppError::new("INVALID_INPUT", "invalid volume"));
    }
    let mut player = state.player.lock().await;
    player.set_volume(volume);
    Ok(player.state().into())
}
