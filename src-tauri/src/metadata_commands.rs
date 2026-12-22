use crate::dto::{CoverImageDto, ReleaseDto};
use crate::phase4_commands::{MAX_PROVIDER_CHARS, MAX_PROVIDER_ID_CHARS, validate_text};
use crate::{AppError, AppState};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use crateseek_metadata::MetadataError;
use tauri::State;
use url::Url;

const MAX_URL_CHARS: usize = 2048;
const MAX_FILENAME_CHARS: usize = 2048;

pub(crate) fn map_metadata_error(err: MetadataError) -> AppError {
    let code = match &err {
        MetadataError::InvalidInput(_) => "INVALID_INPUT",
        MetadataError::Timeout => "TIMEOUT",
        MetadataError::Http(_) => "NETWORK",
        MetadataError::Json(_) => "JSON",
        MetadataError::Io(_) => "IO",
        MetadataError::Cache(_) => "CACHE",
        MetadataError::Unsupported { .. } => "UNSUPPORTED",
    };
    AppError::new(code, err.to_string())
}

#[tauri::command]
pub async fn get_news(state: State<'_, AppState>) -> Result<Vec<ReleaseDto>, AppError> {
    let releases = state.metadata.news().await;
    Ok(releases.into_iter().map(Into::into).collect())
}

#[tauri::command]
pub async fn fetch_cover_image(
    state: State<'_, AppState>,
    provider: String,
    release_id: String,
) -> Result<CoverImageDto, AppError> {
    let image = state
        .metadata
        .fetch_cover_image(&provider, &release_id)
        .await
        .map_err(map_metadata_error)?;
    let encoded = STANDARD.encode(&image.bytes);
    Ok(CoverImageDto::from_image(image, encoded))
}

#[tauri::command]
pub async fn resolve_release_preview(
    state: State<'_, AppState>,
    provider: String,
    release_id: String,
) -> Result<Option<String>, AppError> {
    let provider = validate_text(&provider, MAX_PROVIDER_CHARS, "preview provider")?;
    let release_id = validate_text(&release_id, MAX_PROVIDER_ID_CHARS, "release id")?;
    state
        .metadata
        .release_preview_url(&provider, &release_id)
        .await
        .map_err(map_metadata_error)
}

#[tauri::command]
pub async fn resolve_genre(
    state: State<'_, AppState>,
    filename: String,
) -> Result<String, AppError> {
    if filename.trim().is_empty() || filename.chars().count() > MAX_FILENAME_CHARS {
        return Err(AppError::new("INVALID_INPUT", "invalid filename"));
    }
    Ok(state.metadata.resolve_genre_for_filename(&filename).await)
}

#[tauri::command]
pub fn open_external(url: String) -> Result<(), AppError> {
    let url = validate_external_url(&url)?;
    open::that_detached(url).map_err(|err| AppError::new("OPEN_EXTERNAL", err.to_string()))
}

pub fn validate_external_url(raw: &str) -> Result<String, AppError> {
    if raw.is_empty()
        || raw.chars().count() > MAX_URL_CHARS
        || raw.chars().any(|ch| ch.is_control() || ch.is_whitespace())
    {
        return Err(AppError::new("INVALID_INPUT", "invalid url"));
    }
    let parsed = Url::parse(raw).map_err(|_| AppError::new("INVALID_INPUT", "invalid url"))?;
    if parsed.scheme() != "https" || !raw.to_ascii_lowercase().starts_with("https://") {
        return Err(AppError::new("INVALID_INPUT", "url must use https"));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(AppError::new(
            "INVALID_INPUT",
            "url must not contain credentials",
        ));
    }
    if !parsed.host_str().is_some_and(|host| !host.is_empty()) {
        return Err(AppError::new("INVALID_INPUT", "url missing host"));
    }
    Ok(raw.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_https_urls() {
        for url in [
            "https://example.com/release/123",
            "https://store.example.org/album?id=42&ref=app",
        ] {
            assert_eq!(validate_external_url(url).expect("valid"), url);
        }
    }

    #[test]
    fn rejects_unsafe_schemes() {
        for url in [
            "http://example.com",
            "javascript:alert(1)",
            "file:///etc/passwd",
            "data:text/html,hi",
        ] {
            let err = validate_external_url(url).expect_err("rejected");
            assert_eq!(err.code, "INVALID_INPUT");
        }
    }

    #[test]
    fn rejects_credentials_and_bad_input() {
        for url in [
            "https://user:pass@example.com",
            "https://user@example.com",
            "https://example.com/a b",
            "https://example.com/a\nb",
            "https://example.com/\t",
        ] {
            assert!(validate_external_url(url).is_err());
        }
        let overlong = format!("https://example.com/{}", "a".repeat(MAX_URL_CHARS));
        assert!(validate_external_url(&overlong).is_err());
    }
}
