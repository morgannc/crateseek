use super::{MAX_URL_CHARS, MetadataService, validate_identifier};
use crate::cache::CacheKind;
use crate::error::MetadataError;

const MAX_PREVIEW_BYTES: usize = 2 * 1024 * 1024;

impl MetadataService {
    pub async fn release_preview_url(
        &self,
        provider: &str,
        release_id: &str,
    ) -> Result<Option<String>, MetadataError> {
        validate_identifier(provider, "provider")?;
        validate_identifier(release_id, "release id")?;
        let provider_impl = self
            .providers
            .iter()
            .find(|candidate| candidate.id() == provider)
            .filter(|candidate| candidate.capabilities().preview_url)
            .ok_or_else(|| {
                MetadataError::InvalidInput(format!("preview provider not available: {provider}"))
            })?;
        let Some(url) = provider_impl.release_preview_url(release_id).await? else {
            return Ok(None);
        };
        Ok(Some(validate_preview_url(provider, &url)?))
    }

    pub async fn fetch_release_preview(
        &self,
        provider: &str,
        release_id: &str,
    ) -> Result<Vec<u8>, MetadataError> {
        let url = self
            .release_preview_url(provider, release_id)
            .await?
            .ok_or_else(|| MetadataError::InvalidInput("preview not found".to_string()))?;
        self.fetch_preview(provider, &url).await
    }

    pub async fn fetch_preview(&self, provider: &str, url: &str) -> Result<Vec<u8>, MetadataError> {
        validate_identifier(provider, "provider")?;
        if !self
            .providers
            .iter()
            .any(|p| p.id() == provider && p.capabilities().preview_url)
        {
            return Err(MetadataError::InvalidInput(format!(
                "preview provider not available: {provider}"
            )));
        }
        let url = validate_preview_url(provider, url)?;
        let bytes = self
            .cover_http
            .get_bytes(provider, &url, CacheKind::Metadata)
            .await?;
        if bytes.is_empty() || bytes.len() > MAX_PREVIEW_BYTES {
            return Err(MetadataError::InvalidInput("invalid preview size".into()));
        }
        Ok(bytes)
    }
}

fn validate_preview_url(provider: &str, raw: &str) -> Result<String, MetadataError> {
    let trimmed = raw.trim();
    let invalid = || MetadataError::InvalidInput("invalid preview url".to_string());
    if trimmed.is_empty()
        || trimmed.chars().count() > MAX_URL_CHARS
        || trimmed.chars().any(char::is_control)
    {
        return Err(invalid());
    }
    let parsed = reqwest::Url::parse(trimmed).map_err(|_| invalid())?;
    let creds = !parsed.username().is_empty() || parsed.password().is_some();
    if parsed.scheme() != "https" || creds {
        return Err(invalid());
    }
    let host = parsed
        .host_str()
        .map(str::to_ascii_lowercase)
        .filter(|host| !host.is_empty())
        .ok_or_else(invalid)?;
    let allowed = match provider {
        "deezer" => host == "dzcdn.net" || host.ends_with(".dzcdn.net"),
        "itunes" => host == "audio-ssl.itunes.apple.com" || host.ends_with(".mzstatic.com"),
        _ => false,
    };
    if !allowed {
        return Err(invalid());
    }
    Ok(trimmed.to_string())
}
