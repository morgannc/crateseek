use crate::cache::CacheKind;
use crate::error::MetadataError;
use crate::http::HttpClient;
use crate::model::{CoverArt, CoverRef, Release, TrackCandidate, TrackQuery};
use crate::provider::{MetadataProvider, ProviderCapabilities};
use crate::providers::{
    ARTIST_RELEASES_LIMIT, endpoint, non_empty, normalize_provider_date, normalized_search_query,
    track_search_term,
};
use async_trait::async_trait;
use serde::Deserialize;
use std::sync::Arc;

pub const DEFAULT_BASE_URL: &str = "https://itunes.apple.com";

pub struct ItunesProvider {
    http: Arc<HttpClient>,
    base_url: String,
}

impl ItunesProvider {
    pub const DEFAULT_BASE_URL: &str = DEFAULT_BASE_URL;

    pub fn new(http: Arc<HttpClient>) -> Self {
        Self::with_base_url(http, DEFAULT_BASE_URL)
    }

    pub fn with_base_url(http: Arc<HttpClient>, base_url: impl Into<String>) -> Self {
        Self {
            http,
            base_url: base_url.into().trim_end_matches('/').to_string(),
        }
    }

    fn url(&self, path: &str, params: &[(&str, &str)]) -> String {
        endpoint(&self.base_url, path, params)
    }
}

#[derive(Debug, Deserialize)]
struct ItunesResponse {
    #[serde(default)]
    results: Vec<ItunesItem>,
}

#[derive(Debug, Deserialize)]
struct ItunesItem {
    #[serde(rename = "trackId")]
    track_id: Option<u64>,
    #[serde(rename = "trackName")]
    track_name: Option<String>,
    #[serde(rename = "artistName")]
    artist_name: Option<String>,
    #[serde(rename = "collectionId")]
    collection_id: Option<u64>,
    #[serde(rename = "collectionName")]
    collection_name: Option<String>,
    #[serde(rename = "trackTimeMillis")]
    track_time_millis: Option<u64>,
    #[serde(rename = "previewUrl")]
    preview_url: Option<String>,
    #[serde(rename = "trackViewUrl")]
    track_view_url: Option<String>,
    #[serde(rename = "collectionViewUrl")]
    collection_view_url: Option<String>,
    #[serde(rename = "artworkUrl100")]
    artwork_url_100: Option<String>,
    #[serde(rename = "releaseDate")]
    release_date: Option<String>,
    #[serde(rename = "primaryGenreName")]
    primary_genre_name: Option<String>,
}

fn upgrade_artwork(url: &str) -> String {
    url.replace("100x100bb", "600x600bb")
        .replace("100x100", "600x600")
}

fn release_from_album_item(item: ItunesItem) -> Option<Release> {
    let collection_id = item.collection_id?;
    let title = non_empty(item.collection_name)?;
    let artist = non_empty(item.artist_name).unwrap_or_else(|| "Unknown".to_string());
    let id_string = collection_id.to_string();
    let search_query = normalized_search_query(&artist, &title);
    Some(Release {
        id: id_string.clone(),
        title,
        artist,
        label: None,
        release_date: item
            .release_date
            .and_then(|date| normalize_provider_date(&date)),
        genre: non_empty(item.primary_genre_name),
        source: "itunes".to_string(),
        cover: Some(CoverRef {
            provider: "itunes".to_string(),
            release_id: id_string,
        }),
        store_url: non_empty(item.collection_view_url),
        preview_url: None,
        search_query,
    })
}

fn candidate_from_item(item: ItunesItem) -> Option<TrackCandidate> {
    let track_id = item.track_id?;
    let title = non_empty(item.track_name)?;
    let artist = non_empty(item.artist_name).unwrap_or_default();
    Some(TrackCandidate {
        provider: "itunes".to_string(),
        track_id: track_id.to_string(),
        title,
        artist,
        album: non_empty(item.collection_name),
        duration_secs: item.track_time_millis.map(|millis| (millis / 1000) as u32),
        isrc: None,
        preview_url: non_empty(item.preview_url),
        store_url: non_empty(item.track_view_url),
    })
}

#[async_trait]
impl MetadataProvider for ItunesProvider {
    fn id(&self) -> &'static str {
        "itunes"
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            search_track: true,
            cover: true,
            preview_url: true,
            genres: true,
            new_releases: false,
            artist_releases: true,
            artist_releases_by_id: true,
            label_releases: false,
            bpm: false,
        }
    }

    async fn search_track(&self, query: &TrackQuery) -> Result<Vec<TrackCandidate>, MetadataError> {
        let term = track_search_term(query);
        if term.is_empty() {
            return Ok(Vec::new());
        }
        let url = self.url(
            "/search",
            &[("term", &term), ("entity", "song"), ("limit", "10")],
        );
        let response: ItunesResponse = self
            .http
            .get_json(self.id(), &url, CacheKind::Metadata)
            .await?;
        Ok(response
            .results
            .into_iter()
            .filter_map(candidate_from_item)
            .collect())
    }

    async fn cover(&self, release_id: &str) -> Result<Option<CoverArt>, MetadataError> {
        let url = self.url("/lookup", &[("id", release_id)]);
        let response: ItunesResponse = self
            .http
            .get_json(self.id(), &url, CacheKind::Metadata)
            .await?;
        let Some(item) = response.results.into_iter().next() else {
            return Ok(None);
        };
        let Some(artwork) = non_empty(item.artwork_url_100) else {
            return Ok(None);
        };
        Ok(Some(CoverArt {
            url: upgrade_artwork(&artwork),
            width: None,
            height: None,
        }))
    }

    async fn preview_url(&self, track_id: &str) -> Result<Option<String>, MetadataError> {
        let url = self.url("/lookup", &[("id", track_id)]);
        let response: ItunesResponse = self
            .http
            .get_json(self.id(), &url, CacheKind::Metadata)
            .await?;
        let Some(item) = response.results.into_iter().next() else {
            return Ok(None);
        };
        Ok(non_empty(item.preview_url))
    }

    async fn release_preview_url(&self, release_id: &str) -> Result<Option<String>, MetadataError> {
        let url = self.url(
            "/lookup",
            &[("id", release_id), ("entity", "song"), ("limit", "1")],
        );
        let response: ItunesResponse = self
            .http
            .get_json(self.id(), &url, CacheKind::Metadata)
            .await?;
        Ok(response
            .results
            .into_iter()
            .find_map(|item| non_empty(item.preview_url)))
    }

    async fn genres(&self, query: &TrackQuery) -> Result<Vec<String>, MetadataError> {
        let term = track_search_term(query);
        if term.is_empty() {
            return Ok(Vec::new());
        }
        let url = self.url(
            "/search",
            &[("term", &term), ("entity", "song"), ("limit", "1")],
        );
        let response: ItunesResponse = self
            .http
            .get_json(self.id(), &url, CacheKind::Metadata)
            .await?;
        let genre = response
            .results
            .into_iter()
            .find_map(|item| non_empty(item.primary_genre_name));
        Ok(genre.into_iter().collect())
    }

    async fn artist_releases_by_id(&self, artist_id: &str) -> Result<Vec<Release>, MetadataError> {
        let artist_id = artist_id.trim();
        if artist_id.is_empty() {
            return Ok(Vec::new());
        }
        let url = self.url("/lookup", &[("id", artist_id), ("entity", "album")]);
        let response: ItunesResponse = self
            .http
            .get_json(self.id(), &url, CacheKind::Metadata)
            .await?;
        Ok(response
            .results
            .into_iter()
            .filter_map(release_from_album_item)
            .take(ARTIST_RELEASES_LIMIT)
            .collect())
    }

    async fn artist_releases(&self, artist: &str) -> Result<Vec<Release>, MetadataError> {
        let artist = artist.trim();
        if artist.is_empty() {
            return Ok(Vec::new());
        }
        let limit = ARTIST_RELEASES_LIMIT.to_string();
        let url = self.url(
            "/search",
            &[("term", artist), ("entity", "album"), ("limit", &limit)],
        );
        let response: ItunesResponse = self
            .http
            .get_json(self.id(), &url, CacheKind::Metadata)
            .await?;
        Ok(response
            .results
            .into_iter()
            .filter_map(release_from_album_item)
            .take(ARTIST_RELEASES_LIMIT)
            .collect())
    }
}
