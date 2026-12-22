use crate::cache::{CacheKind, DiskCache};
use crate::error::MetadataError;
use crate::genres::{Genre, map_genre, map_genres};
use crate::http::{DEFAULT_TIMEOUT, HttpClient, MAX_RESPONSE_BYTES};
use crate::matching::{match_track, normalize_artist, normalize_title, parse_filename};
use crate::model::{GenreInfo, MatchResult, Release, TrackQuery};
use crate::provider::{MetadataProvider, ProviderCapabilities};
use crate::providers::{
    CoverArtProvider, DeezerProvider, FeedsProvider, ItunesProvider, MusicBrainzProvider,
    normalized_search_query,
};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::Duration;

mod cooldown;
mod preview;
use cooldown::ProviderCooldown;

const MAX_NEWS: usize = 100;
const MAX_ID_CHARS: usize = 512;
const MAX_URL_CHARS: usize = 2048;

pub struct MetadataConfig {
    pub cache_dir: PathBuf,
    pub feed_urls: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverImage {
    pub mime: String,
    pub bytes: Vec<u8>,
}

pub struct MetadataService {
    providers: Vec<Arc<dyn MetadataProvider>>,
    cover_http: Arc<HttpClient>,
    feed_urls: Arc<RwLock<Vec<String>>>,
    cooldown: ProviderCooldown,
}

fn http_client(cache: &DiskCache, interval_secs: u64) -> Result<HttpClient, MetadataError> {
    HttpClient::with_options(
        cache.clone(),
        DEFAULT_TIMEOUT,
        Duration::from_secs(interval_secs),
    )
}

impl MetadataService {
    pub fn new(config: MetadataConfig) -> Result<Self, MetadataError> {
        let cache = DiskCache::new(config.cache_dir);
        let deezer = Arc::new(http_client(&cache, 1)?);
        let itunes = Arc::new(http_client(&cache, 3)?);
        let musicbrainz = Arc::new(http_client(&cache, 1)?);
        let coverart = Arc::new(http_client(&cache, 1)?);
        let feeds = Arc::new(http_client(&cache, 1)?);
        let cover_http = Arc::new(http_client(&cache, 1)?);
        let feed_urls = Arc::new(RwLock::new(config.feed_urls));
        let providers: Vec<Arc<dyn MetadataProvider>> = vec![
            Arc::new(DeezerProvider::new(deezer)),
            Arc::new(ItunesProvider::new(itunes)),
            Arc::new(MusicBrainzProvider::new(musicbrainz)),
            Arc::new(CoverArtProvider::new(coverart)),
            Arc::new(FeedsProvider::with_shared_urls(
                feeds,
                Arc::clone(&feed_urls),
            )),
        ];
        Ok(Self {
            providers,
            cover_http,
            feed_urls,
            cooldown: ProviderCooldown::new(Self::PROVIDER_COOLDOWN),
        })
    }

    pub const PROVIDER_COOLDOWN: Duration = Duration::from_secs(60);
    pub const PROVIDER_COOLDOWN_CAP: Duration = Duration::from_secs(15 * 60);

    pub fn with_provider_cooldown(mut self, cooldown: Duration) -> Self {
        self.cooldown = ProviderCooldown::new(cooldown);
        self
    }

    pub fn with_providers(
        providers: Vec<Arc<dyn MetadataProvider>>,
        cover_http: Arc<HttpClient>,
    ) -> Self {
        Self::with_providers_and_feed_urls(providers, cover_http, Arc::new(RwLock::new(Vec::new())))
    }

    pub fn with_providers_and_feed_urls(
        providers: Vec<Arc<dyn MetadataProvider>>,
        cover_http: Arc<HttpClient>,
        feed_urls: Arc<RwLock<Vec<String>>>,
    ) -> Self {
        Self {
            providers,
            cover_http,
            feed_urls,
            cooldown: ProviderCooldown::new(Self::PROVIDER_COOLDOWN),
        }
    }

    pub fn set_feed_urls(&self, feed_urls: Vec<String>) {
        let mut guard = match self.feed_urls.write() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        *guard = feed_urls;
    }

    pub fn taxonomy(&self) -> Vec<GenreInfo> {
        Genre::taxonomy()
    }

    pub async fn news(&self) -> Vec<Release> {
        let mut combined: Vec<Release> = Vec::new();
        for provider in &self.providers {
            if !provider.capabilities().new_releases {
                continue;
            }
            if self.cooldown.skip(provider.id()) {
                continue;
            }
            match provider.new_releases(MAX_NEWS).await {
                Ok(releases) => {
                    self.cooldown.success(provider.id());
                    combined.extend(releases);
                }
                Err(error) => self.cooldown.failure(provider.id(), &error),
            }
        }
        let mut seen: HashSet<(String, String)> = HashSet::new();
        let mut out: Vec<Release> = Vec::new();
        for mut release in combined {
            let artist = release.artist.trim();
            let title = release.title.trim();
            if artist.is_empty() || title.is_empty() {
                continue;
            }
            let key = (normalize_artist(artist), normalize_title(title));
            if !seen.insert(key) {
                continue;
            }
            release.genre = release
                .genre
                .as_deref()
                .map(map_genre)
                .filter(|genre| *genre != Genre::Unknown)
                .map(|genre| genre.id().to_string());
            if release.search_query.trim().is_empty() {
                release.search_query = normalized_search_query(artist, title);
            }
            out.push(release);
        }
        out.sort_by(|a, b| b.release_date.cmp(&a.release_date));
        out.truncate(MAX_NEWS);
        out
    }

    pub async fn resolve_genre(&self, query: &TrackQuery) -> String {
        for provider in &self.providers {
            if !provider.capabilities().genres {
                continue;
            }
            if self.cooldown.skip(provider.id()) {
                continue;
            }
            match provider.genres(query).await {
                Ok(raw) => {
                    self.cooldown.success(provider.id());
                    if !raw.is_empty() {
                        let genre = map_genres(&raw);
                        if genre != Genre::Unknown {
                            return genre.id().to_string();
                        }
                    }
                }
                Err(error) => self.cooldown.failure(provider.id(), &error),
            }
        }
        Genre::Unknown.id().to_string()
    }

    pub async fn resolve_genre_for_filename(&self, filename: &str) -> String {
        let parsed = parse_filename(filename);
        if parsed.title.trim().is_empty() {
            return Genre::Unknown.id().to_string();
        }
        let query = TrackQuery {
            artist: parsed.artist,
            title: parsed.title,
            album: None,
            duration_secs: None,
            isrc: None,
        };
        self.resolve_genre(&query).await
    }

    pub async fn match_track(&self, query: &TrackQuery) -> Option<MatchResult> {
        let mut candidates = Vec::new();
        for provider in &self.providers {
            if !provider.capabilities().search_track {
                continue;
            }
            if self.cooldown.skip(provider.id()) {
                continue;
            }
            match provider.search_track(query).await {
                Ok(found) => {
                    self.cooldown.success(provider.id());
                    candidates.extend(found);
                }
                Err(error) => self.cooldown.failure(provider.id(), &error),
            }
        }
        match_track(query, &candidates)
    }

    pub fn supports_follow(&self, kind: &str, provider: &str) -> bool {
        let kind = kind.trim();
        let provider = provider.trim();
        self.providers.iter().any(|candidate| {
            candidate.id() == provider && follow_supported(&candidate.capabilities(), kind)
        })
    }

    pub fn follow_providers(&self) -> Vec<(String, bool, bool)> {
        self.providers
            .iter()
            .map(|provider| {
                let caps = provider.capabilities();
                (
                    provider.id().to_string(),
                    caps.artist_releases_by_id,
                    caps.label_releases,
                )
            })
            .filter(|(_, artist, label)| *artist || *label)
            .collect()
    }

    pub async fn releases_for_follow(
        &self,
        kind: &str,
        provider: &str,
        id: &str,
    ) -> Result<Vec<Release>, MetadataError> {
        let kind = kind.trim();
        let provider = provider.trim();
        validate_identifier(provider, "provider")?;
        validate_identifier(id, "follow id")?;
        if !matches!(kind, "artist" | "label") {
            return Err(MetadataError::InvalidInput(format!(
                "invalid follow kind: {kind}"
            )));
        }
        let provider_impl = self
            .providers
            .iter()
            .find(|candidate| candidate.id() == provider)
            .ok_or_else(|| {
                MetadataError::InvalidInput(format!("follow provider not available: {provider}"))
            })?;
        if !follow_supported(&provider_impl.capabilities(), kind) {
            return Err(MetadataError::InvalidInput(format!(
                "follow kind not supported: {kind} by {provider}"
            )));
        }
        if self.cooldown.skip(provider_impl.id()) {
            return Err(self.cooldown.unavailable(provider_impl.id()));
        }
        let result = match kind {
            "artist" => provider_impl.artist_releases_by_id(id).await,
            _ => provider_impl.label_releases(id).await,
        };
        self.cooldown.record(provider_impl.id(), &result);
        result
    }

    pub async fn provider_bpm(
        &self,
        provider: &str,
        track_id: &str,
    ) -> Result<Option<f64>, MetadataError> {
        let provider = provider.trim();
        validate_identifier(provider, "provider")?;
        validate_identifier(track_id, "track id")?;
        let provider_impl = self
            .providers
            .iter()
            .find(|candidate| candidate.id() == provider && candidate.capabilities().bpm)
            .ok_or_else(|| {
                MetadataError::InvalidInput(format!("bpm provider not available: {provider}"))
            })?;
        if self.cooldown.skip(provider_impl.id()) {
            return Err(self.cooldown.unavailable(provider_impl.id()));
        }
        let result = provider_impl.track_bpm(track_id).await;
        self.cooldown.record(provider_impl.id(), &result);
        result
    }

    pub async fn fetch_cover_image(
        &self,
        provider: &str,
        release_id: &str,
    ) -> Result<CoverImage, MetadataError> {
        validate_identifier(provider, "provider")?;
        validate_identifier(release_id, "release id")?;
        let provider_impl = self
            .providers
            .iter()
            .find(|candidate| candidate.id() == provider)
            .filter(|candidate| candidate.capabilities().cover)
            .ok_or_else(|| {
                MetadataError::InvalidInput(format!("cover provider not available: {provider}"))
            })?;
        let cover = provider_impl
            .cover(release_id)
            .await?
            .ok_or_else(|| MetadataError::InvalidInput("cover not found".to_string()))?;
        let url = validate_cover_url(&cover.url)?;
        let bytes = self
            .cover_http
            .get_bytes(provider, &url, CacheKind::Cover)
            .await?;
        let mime = detect_image_mime(&bytes)?;
        Ok(CoverImage {
            mime: mime.to_string(),
            bytes,
        })
    }
}

fn follow_supported(capabilities: &ProviderCapabilities, kind: &str) -> bool {
    match kind {
        "artist" => capabilities.artist_releases_by_id,
        "label" => capabilities.label_releases,
        _ => false,
    }
}

fn validate_identifier(value: &str, field: &str) -> Result<(), MetadataError> {
    if value.is_empty()
        || value.trim().is_empty()
        || value.chars().count() > MAX_ID_CHARS
        || value.chars().any(char::is_control)
    {
        return Err(MetadataError::InvalidInput(format!("invalid {field}")));
    }
    Ok(())
}

fn validate_cover_url(raw: &str) -> Result<String, MetadataError> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.chars().count() > MAX_URL_CHARS
        || trimmed.chars().any(char::is_control)
    {
        return Err(MetadataError::InvalidInput("invalid cover url".to_string()));
    }
    if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") {
        return Err(MetadataError::InvalidInput(
            "cover url must use http or https".to_string(),
        ));
    }
    let parsed = reqwest::Url::parse(trimmed)
        .map_err(|_| MetadataError::InvalidInput("invalid cover url".to_string()))?;
    if !parsed.host_str().is_some_and(|host| !host.is_empty()) {
        return Err(MetadataError::InvalidInput(
            "cover url missing host".to_string(),
        ));
    }
    Ok(trimmed.to_string())
}

fn detect_image_mime(bytes: &[u8]) -> Result<&'static str, MetadataError> {
    if bytes.is_empty() || bytes.len() > MAX_RESPONSE_BYTES {
        return Err(MetadataError::InvalidInput(
            "invalid cover image size".to_string(),
        ));
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Ok("image/jpeg");
    }
    if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Ok("image/png");
    }
    if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Ok("image/webp");
    }
    Err(MetadataError::InvalidInput(
        "unsupported cover image format".to_string(),
    ))
}
