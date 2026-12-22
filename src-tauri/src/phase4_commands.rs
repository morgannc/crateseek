mod follows;
pub(crate) mod player;
mod playlists;
mod wishlist;

pub use follows::*;
pub use player::*;
pub use playlists::*;
pub use wishlist::*;

use crate::AppError;
use crateseek_audio::AudioError;
use crateseek_core::CoreError;
use std::path::{Path, PathBuf};

pub(crate) const MAX_NAME_CHARS: usize = 200;
pub(crate) const MAX_TEXT_CHARS: usize = 500;
pub(crate) const MAX_PATH_CHARS: usize = 4096;
pub(crate) const MAX_PROVIDER_CHARS: usize = 64;
pub(crate) const MAX_PROVIDER_ID_CHARS: usize = 512;
pub(crate) const MAX_REORDER_ITEMS: usize = 10_000;
pub(crate) const MAX_NOTE_CHARS: usize = 2000;

const AUDIO_EXTENSIONS: &[&str] = &[
    "mp3", "flac", "wav", "ogg", "oga", "m4a", "m4b", "m4p", "aac", "opus", "wma", "aiff", "aif",
    "aifc", "ape", "wv", "mp4", "mka", "mid", "midi", "alac", "dsf", "dff", "ra", "rm", "ac3",
    "amr", "au", "caf", "tak", "tta", "mpc", "wavpack",
];

pub(crate) fn map_core_error(err: CoreError) -> AppError {
    crate::commands::map_error(err)
}

pub(crate) fn map_metadata_error(err: crateseek_metadata::MetadataError) -> AppError {
    crate::metadata_commands::map_metadata_error(err)
}

pub(crate) fn map_audio_error(err: AudioError) -> AppError {
    AppError::new("AUDIO", err.to_string())
}

pub(crate) fn validate_id(id: i64, label: &str) -> Result<i64, AppError> {
    if id <= 0 {
        return Err(AppError::new(
            "INVALID_INPUT",
            format!("invalid {label} id"),
        ));
    }
    Ok(id)
}

pub(crate) fn validate_name(raw: &str, label: &str) -> Result<String, AppError> {
    validate_text(raw, MAX_NAME_CHARS, label)
}

pub(crate) fn validate_text(raw: &str, max: usize, label: &str) -> Result<String, AppError> {
    let value = raw.trim();
    if value.is_empty() || value.chars().count() > max || value.chars().any(char::is_control) {
        return Err(AppError::new("INVALID_INPUT", format!("invalid {label}")));
    }
    Ok(value.to_owned())
}

pub(crate) fn clean_optional_text(
    raw: Option<String>,
    max: usize,
    label: &str,
) -> Result<Option<String>, AppError> {
    let Some(text) = raw else {
        return Ok(None);
    };
    let value = text.trim();
    if value.is_empty() {
        return Ok(None);
    }
    if value.chars().count() > max || value.chars().any(char::is_control) {
        return Err(AppError::new("INVALID_INPUT", format!("invalid {label}")));
    }
    Ok(Some(value.to_owned()))
}

pub(crate) fn validate_optional_path(
    raw: Option<String>,
    label: &str,
) -> Result<Option<String>, AppError> {
    let Some(text) = raw else {
        return Ok(None);
    };
    let value = text.trim();
    if value.is_empty() {
        return Ok(None);
    }
    if value.chars().count() > MAX_PATH_CHARS || value.chars().any(char::is_control) {
        return Err(AppError::new("INVALID_INPUT", format!("invalid {label}")));
    }
    Ok(Some(value.to_owned()))
}

pub(crate) fn validate_path(raw: &str, label: &str) -> Result<PathBuf, AppError> {
    let value = raw.trim();
    if value.is_empty()
        || value.chars().count() > MAX_PATH_CHARS
        || value.chars().any(char::is_control)
    {
        return Err(AppError::new("INVALID_INPUT", format!("invalid {label}")));
    }
    Ok(PathBuf::from(value))
}

pub(crate) fn is_audio_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(str::to_ascii_lowercase)
        .is_some_and(|ext| AUDIO_EXTENSIONS.contains(&ext.as_str()))
}

pub(crate) fn validate_existing_audio_path(raw: &str, label: &str) -> Result<PathBuf, AppError> {
    let path = validate_path(raw, label)?;
    if !is_audio_path(&path) || !path.is_file() {
        return Err(AppError::new("INVALID_INPUT", format!("invalid {label}")));
    }
    Ok(path)
}

pub(crate) fn sanitize_free_text(raw: &str, max: usize) -> String {
    raw.chars()
        .filter(|ch| !ch.is_control())
        .take(max)
        .collect::<String>()
        .trim()
        .to_string()
}

fn clean_track_value(raw: Option<&str>) -> Option<String> {
    raw.map(|value| sanitize_free_text(value, MAX_TEXT_CHARS))
        .filter(|value| !value.is_empty())
}

pub(crate) fn local_track_text(
    preferred_title: Option<&str>,
    preferred_artist: Option<&str>,
    probe: &crateseek_audio::AudioMetadata,
    path: &Path,
) -> (String, String) {
    let title = clean_track_value(preferred_title)
        .or_else(|| clean_track_value(probe.title.as_deref()))
        .or_else(|| {
            path.file_stem()
                .and_then(|stem| stem.to_str())
                .map(|stem| sanitize_free_text(stem, MAX_TEXT_CHARS))
        })
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "Unknown title".to_string());
    let artist = clean_track_value(preferred_artist)
        .or_else(|| clean_track_value(probe.artist.as_deref()))
        .unwrap_or_default();
    (title, artist)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_ids_names_and_caps() {
        assert_eq!(validate_id(1, "playlist").expect("id"), 1);
        assert!(validate_id(0, "playlist").is_err());
        assert!(validate_id(-5, "item").is_err());
        assert!(validate_name(&"a".repeat(MAX_NAME_CHARS), "name").is_ok());
        assert!(validate_name(&"a".repeat(MAX_NAME_CHARS + 1), "name").is_err());
        assert!(validate_name("bad\nname", "name").is_err());
    }

    #[test]
    fn validates_audio_extensions() {
        for path in ["/music/a.mp3", "/music/a.FLAC", "/music/a.m4a"] {
            assert!(is_audio_path(Path::new(path)));
        }
        for path in ["/music/a.txt", "/music/a", "/music/a.mp3.exe"] {
            assert!(!is_audio_path(Path::new(path)));
        }
    }

    #[test]
    fn sanitizes_free_text() {
        assert_eq!(sanitize_free_text("  A\u{0000}B\nC  ", 10), "ABC");
        assert_eq!(sanitize_free_text("abcdef", 3), "abc");
    }
}
