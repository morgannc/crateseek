use super::{
    MAX_NAME_CHARS, MAX_PATH_CHARS, MAX_PROVIDER_CHARS, MAX_PROVIDER_ID_CHARS, MAX_REORDER_ITEMS,
    MAX_TEXT_CHARS, clean_optional_text, local_track_text, map_core_error, sanitize_free_text,
    validate_existing_audio_path, validate_id, validate_name, validate_optional_path,
    validate_text,
};
use crate::dto::{PlaylistDto, PlaylistItemDto, PlaylistItemInput};
use crate::{AppError, AppState};
use crateseek_audio::probe_audio;
use crateseek_core::{NewPlaylistItem, render_m3u8};
use std::path::PathBuf;
use tauri::State;

#[tauri::command]
pub async fn list_playlists(state: State<'_, AppState>) -> Result<Vec<PlaylistDto>, AppError> {
    let engine = state.engine.lock().await;
    let playlists = engine.playlists().list().await.map_err(map_core_error)?;
    Ok(playlists.into_iter().map(Into::into).collect())
}

#[tauri::command]
pub async fn create_playlist(
    state: State<'_, AppState>,
    name: String,
) -> Result<PlaylistDto, AppError> {
    let name = validate_name(&name, "playlist name")?;
    let engine = state.engine.lock().await;
    let playlist = engine
        .playlists()
        .create(&name)
        .await
        .map_err(map_core_error)?;
    Ok(playlist.into())
}

#[tauri::command]
pub async fn rename_playlist(
    state: State<'_, AppState>,
    id: i64,
    name: String,
) -> Result<PlaylistDto, AppError> {
    let id = validate_id(id, "playlist")?;
    let name = validate_name(&name, "playlist name")?;
    let engine = state.engine.lock().await;
    let playlist = engine
        .playlists()
        .rename(id, &name)
        .await
        .map_err(map_core_error)?;
    Ok(playlist.into())
}

#[tauri::command]
pub async fn delete_playlist(state: State<'_, AppState>, id: i64) -> Result<bool, AppError> {
    let id = validate_id(id, "playlist")?;
    let engine = state.engine.lock().await;
    engine.playlists().delete(id).await.map_err(map_core_error)
}

#[tauri::command]
pub async fn get_playlist(state: State<'_, AppState>, id: i64) -> Result<PlaylistDto, AppError> {
    let id = validate_id(id, "playlist")?;
    let engine = state.engine.lock().await;
    let playlist = engine
        .playlists()
        .get(id)
        .await
        .map_err(map_core_error)?
        .ok_or_else(|| AppError::new("NOT_FOUND", "playlist not found"))?;
    Ok(playlist.into())
}

fn validate_item_input(input: PlaylistItemInput) -> Result<NewPlaylistItem, AppError> {
    let title = validate_text(&input.title, MAX_TEXT_CHARS, "playlist item title")?;
    let artist = clean_optional_text(input.artist, MAX_TEXT_CHARS, "playlist item artist")?;
    let album = clean_optional_text(input.album, MAX_TEXT_CHARS, "playlist item album")?;
    let local_path = validate_optional_path(input.local_path, "playlist item path")?;
    let remote_username = clean_optional_text(
        input.remote_username,
        MAX_NAME_CHARS,
        "playlist item username",
    )?;
    let remote_path = validate_optional_path(input.remote_path, "playlist item remote path")?;
    let provider =
        clean_optional_text(input.provider, MAX_PROVIDER_CHARS, "playlist item provider")?;
    let provider_id = clean_optional_text(
        input.provider_id,
        MAX_PROVIDER_ID_CHARS,
        "playlist item provider id",
    )?;
    Ok(NewPlaylistItem {
        title,
        artist,
        album,
        local_path,
        remote_username,
        remote_path,
        provider,
        provider_id,
        duration_ms: input.duration_ms,
    })
}

#[tauri::command]
pub async fn add_playlist_item(
    state: State<'_, AppState>,
    id: i64,
    input: PlaylistItemInput,
) -> Result<PlaylistItemDto, AppError> {
    let id = validate_id(id, "playlist")?;
    let item = validate_item_input(input)?;
    let engine = state.engine.lock().await;
    let added = engine
        .playlists()
        .add_item(id, &item)
        .await
        .map_err(map_core_error)?;
    Ok(added.into())
}

#[tauri::command]
pub async fn add_playlist_local_file(
    state: State<'_, AppState>,
    id: i64,
    path: String,
    title: Option<String>,
    artist: Option<String>,
) -> Result<PlaylistItemDto, AppError> {
    let id = validate_id(id, "playlist")?;
    let path = validate_existing_audio_path(&path, "audio file")?;
    let title = clean_optional_text(title, MAX_TEXT_CHARS, "playlist item title")?;
    let artist = clean_optional_text(artist, MAX_TEXT_CHARS, "playlist item artist")?;
    let probe = probe_audio(&path);
    let (title, artist) = local_track_text(title.as_deref(), artist.as_deref(), &probe, &path);
    let album = probe
        .album
        .as_deref()
        .map(|value| sanitize_free_text(value, MAX_TEXT_CHARS))
        .filter(|value| !value.is_empty());
    let item = NewPlaylistItem {
        title,
        artist: (!artist.is_empty()).then_some(artist),
        album,
        local_path: Some(path.to_string_lossy().to_string()),
        duration_ms: probe.duration_ms,
        ..NewPlaylistItem::default()
    };
    let engine = state.engine.lock().await;
    let added = engine
        .playlists()
        .add_item(id, &item)
        .await
        .map_err(map_core_error)?;
    Ok(added.into())
}

#[tauri::command]
pub async fn remove_playlist_item(
    state: State<'_, AppState>,
    playlist_id: i64,
    item_id: i64,
) -> Result<bool, AppError> {
    let playlist_id = validate_id(playlist_id, "playlist")?;
    let item_id = validate_id(item_id, "playlist item")?;
    let engine = state.engine.lock().await;
    let playlist = engine
        .playlists()
        .get(playlist_id)
        .await
        .map_err(map_core_error)?
        .ok_or_else(|| AppError::new("NOT_FOUND", "playlist not found"))?;
    if !playlist.items.iter().any(|item| item.id == item_id) {
        return Err(AppError::new("NOT_FOUND", "playlist item not found"));
    }
    engine
        .playlists()
        .remove_item(item_id)
        .await
        .map_err(map_core_error)
}

#[tauri::command]
pub async fn reorder_playlist_items(
    state: State<'_, AppState>,
    playlist_id: i64,
    item_ids: Vec<i64>,
) -> Result<PlaylistDto, AppError> {
    let playlist_id = validate_id(playlist_id, "playlist")?;
    if item_ids.len() > MAX_REORDER_ITEMS {
        return Err(AppError::new("INVALID_INPUT", "too many playlist items"));
    }
    for item_id in &item_ids {
        validate_id(*item_id, "playlist item")?;
    }
    let engine = state.engine.lock().await;
    engine
        .playlists()
        .reorder(playlist_id, &item_ids)
        .await
        .map_err(map_core_error)?;
    let playlist = engine
        .playlists()
        .get(playlist_id)
        .await
        .map_err(map_core_error)?
        .ok_or_else(|| AppError::new("NOT_FOUND", "playlist not found"))?;
    Ok(playlist.into())
}

fn sanitize_playlist_filename(name: &str, id: i64) -> String {
    let mapped: String = name
        .trim()
        .chars()
        .map(|ch| {
            if ch.is_alphanumeric() || matches!(ch, ' ' | '-' | '_' | '.' | '(' | ')') {
                ch
            } else {
                '_'
            }
        })
        .collect();
    let joined = mapped.split_whitespace().collect::<Vec<_>>().join("_");
    let trimmed = joined.trim_matches(['.', '_', ' ']);
    let base = if trimmed.is_empty() {
        format!("playlist-{id}")
    } else {
        trimmed.to_string()
    };
    let capped: String = base.chars().take(120).collect();
    let cleaned = capped.trim_end_matches(['.', '_', ' ']);
    if cleaned.is_empty() {
        format!("playlist-{id}")
    } else {
        cleaned.to_string()
    }
}

fn resolve_destination_dir(
    destination_dir: Option<String>,
    default: &std::path::Path,
) -> Result<PathBuf, AppError> {
    let raw = match destination_dir {
        Some(value) if !value.trim().is_empty() => value,
        _ => {
            if default.as_os_str().is_empty() {
                return Err(AppError::new(
                    "INVALID_INPUT",
                    "download directory is not configured",
                ));
            }
            default.to_string_lossy().to_string()
        }
    };
    let trimmed = raw.trim();
    if trimmed.chars().count() > MAX_PATH_CHARS || trimmed.chars().any(char::is_control) {
        return Err(AppError::new(
            "INVALID_INPUT",
            "invalid destination directory",
        ));
    }
    let dir = PathBuf::from(trimmed);
    if dir.exists() {
        if !dir.is_dir() {
            return Err(AppError::new(
                "INVALID_INPUT",
                "invalid destination directory",
            ));
        }
    } else {
        std::fs::create_dir_all(&dir)
            .map_err(|_| AppError::new("IO", "failed to create destination directory"))?;
    }
    Ok(dir)
}

#[tauri::command]
pub async fn export_playlist_m3u8(
    state: State<'_, AppState>,
    playlist_id: i64,
    destination_dir: Option<String>,
) -> Result<String, AppError> {
    let playlist_id = validate_id(playlist_id, "playlist")?;
    let (playlist, default_dir) = {
        let engine = state.engine.lock().await;
        let playlist = engine
            .playlists()
            .get(playlist_id)
            .await
            .map_err(map_core_error)?
            .ok_or_else(|| AppError::new("NOT_FOUND", "playlist not found"))?;
        (playlist, engine.settings().download_dir.clone())
    };
    let dir = resolve_destination_dir(destination_dir, &default_dir)?;
    let filename = format!(
        "{}.m3u8",
        sanitize_playlist_filename(&playlist.name, playlist.id)
    );
    let path = dir.join(filename);
    let content = render_m3u8(&playlist.items, &dir);
    std::fs::write(&path, content)
        .map_err(|_| AppError::new("IO", "failed to write playlist file"))?;
    Ok(path.to_string_lossy().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playlist_filename_is_sanitized() {
        let name = sanitize_playlist_filename("../../etc/passwd", 9);
        assert!(!name.contains('/'));
        assert!(!name.contains('\\'));
        assert!(!name.starts_with('.'));
        assert!(name.chars().count() <= 120);
        assert_eq!(sanitize_playlist_filename("  ...  ", 9), "playlist-9");
        assert_eq!(sanitize_playlist_filename("My Mix 2", 9), "My_Mix_2");
        let long = sanitize_playlist_filename(&"a".repeat(300), 9);
        assert_eq!(long.chars().count(), 120);
    }

    #[test]
    fn rejects_oversized_reorder_and_bad_inputs() {
        assert!(
            validate_item_input(PlaylistItemInput {
                title: " ".into(),
                ..PlaylistItemInput::default()
            })
            .is_err()
        );
        assert!(
            validate_item_input(PlaylistItemInput {
                title: "a".repeat(MAX_TEXT_CHARS + 1),
                ..PlaylistItemInput::default()
            })
            .is_err()
        );
    }
}
