use crate::cache::CacheKind;
use crate::error::MetadataError;
use crate::http::HttpClient;
use crate::model::{CoverRef, Release, TrackCandidate, TrackQuery};
use crate::provider::{MetadataProvider, ProviderCapabilities};
use crate::providers::{
    ARTIST_RELEASES_LIMIT, MAX_LIMIT, encode_component, endpoint, non_empty,
    normalize_provider_date, normalized_search_query, track_search_term,
};
use async_trait::async_trait;
use serde::Deserialize;
use std::sync::Arc;

pub const DEFAULT_BASE_URL: &str = "https://musicbrainz.org";

pub struct MusicBrainzProvider {
    http: Arc<HttpClient>,
    base_url: String,
}

impl MusicBrainzProvider {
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

    async fn browse_releases(&self, param: &str, id: &str) -> Result<Vec<Release>, MetadataError> {
        let id = id.trim();
        if id.is_empty() {
            return Ok(Vec::new());
        }
        let limit = ARTIST_RELEASES_LIMIT.to_string();
        let url = self.url(
            "/ws/2/release",
            &[
                (param, id),
                ("inc", "artist-credits+labels"),
                ("fmt", "json"),
                ("limit", &limit),
            ],
        );
        let response: ReleaseSearchResponse = self
            .http
            .get_json(self.id(), &url, CacheKind::Metadata)
            .await?;
        Ok(response
            .releases
            .into_iter()
            .filter_map(release_from_mb)
            .take(ARTIST_RELEASES_LIMIT)
            .collect())
    }

    async fn fetch_releases(
        &self,
        query: &str,
        limit: usize,
        kind: CacheKind,
    ) -> Result<Vec<Release>, MetadataError> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let capped = limit.clamp(1, MAX_LIMIT);
        let limit_string = capped.to_string();
        let url = self.url(
            "/ws/2/release",
            &[("query", query), ("fmt", "json"), ("limit", &limit_string)],
        );
        let response: ReleaseSearchResponse = self.http.get_json(self.id(), &url, kind).await?;
        Ok(response
            .releases
            .into_iter()
            .filter_map(release_from_mb)
            .take(capped)
            .collect())
    }
}

#[derive(Debug, Deserialize)]
struct RecordingSearchResponse {
    #[serde(default)]
    recordings: Vec<MbRecording>,
}

#[derive(Debug, Deserialize)]
struct MbRecording {
    id: Option<String>,
    title: Option<String>,
    length: Option<u64>,
    isrcs: Option<Vec<String>>,
    #[serde(rename = "artist-credit", default)]
    artist_credit: Vec<MbArtistCredit>,
    #[serde(default)]
    releases: Vec<MbReleaseRef>,
}

#[derive(Debug, Deserialize)]
struct MbArtistCredit {
    name: Option<String>,
    joinphrase: Option<String>,
    artist: Option<MbArtist>,
}

#[derive(Debug, Deserialize)]
struct MbArtist {
    name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct MbReleaseRef {
    title: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RecordingGenres {
    #[serde(default)]
    genres: Vec<MbGenre>,
}

#[derive(Debug, Deserialize)]
struct MbGenre {
    name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ReleaseSearchResponse {
    #[serde(default)]
    releases: Vec<MbRelease>,
}

#[derive(Debug, Deserialize)]
struct MbRelease {
    id: Option<String>,
    title: Option<String>,
    date: Option<String>,
    #[serde(rename = "artist-credit", default)]
    artist_credit: Vec<MbArtistCredit>,
    #[serde(rename = "label-info", default)]
    label_info: Vec<MbLabelInfo>,
}

#[derive(Debug, Deserialize)]
struct MbLabelInfo {
    label: Option<MbLabel>,
}

#[derive(Debug, Deserialize)]
struct MbLabel {
    name: Option<String>,
}

fn format_artist_credit(credits: &[MbArtistCredit]) -> String {
    let mut out = String::new();
    for (index, credit) in credits.iter().enumerate() {
        let name = credit.name.as_deref().or_else(|| {
            credit
                .artist
                .as_ref()
                .and_then(|artist| artist.name.as_deref())
        });
        if let Some(name) = name {
            out.push_str(name.trim());
        }
        if let Some(joinphrase) = credit.joinphrase.as_deref() {
            if !joinphrase.is_empty() {
                out.push_str(joinphrase);
            }
        } else if index + 1 < credits.len() {
            out.push_str(" & ");
        }
    }
    out.trim().to_string()
}

fn escape_lucene(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if ch == '\\' || ch == '"' {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

fn label_from_info(infos: Vec<MbLabelInfo>) -> Option<String> {
    let mut labels = Vec::new();
    for info in infos {
        if let Some(name) = info.label.and_then(|label| non_empty(label.name))
            && !labels.contains(&name)
        {
            labels.push(name);
        }
    }
    if labels.is_empty() {
        None
    } else {
        Some(labels.join(", "))
    }
}

fn candidate_from_recording(recording: MbRecording) -> Option<TrackCandidate> {
    let id = non_empty(recording.id)?;
    let title = non_empty(recording.title)?;
    let artist = format_artist_credit(&recording.artist_credit);
    let album = recording
        .releases
        .into_iter()
        .find_map(|release| non_empty(release.title));
    let isrc = recording
        .isrcs
        .and_then(|isrcs| isrcs.into_iter().find_map(|isrc| non_empty(Some(isrc))));
    Some(TrackCandidate {
        provider: "musicbrainz".to_string(),
        track_id: id.clone(),
        title,
        artist,
        album,
        duration_secs: recording.length.map(|millis| (millis / 1000) as u32),
        isrc,
        preview_url: None,
        store_url: Some(format!("https://musicbrainz.org/recording/{id}")),
    })
}

fn release_from_mb(release: MbRelease) -> Option<Release> {
    let id = non_empty(release.id)?;
    let title = non_empty(release.title)?;
    let artist = format_artist_credit(&release.artist_credit);
    let artist = if artist.is_empty() {
        "Unknown".to_string()
    } else {
        artist
    };
    let label = label_from_info(release.label_info);
    let release_date = release.date.and_then(|date| normalize_provider_date(&date));
    let search_query = normalized_search_query(&artist, &title);
    Some(Release {
        id: id.clone(),
        title,
        artist,
        label,
        release_date,
        genre: None,
        source: "musicbrainz".to_string(),
        cover: Some(CoverRef {
            provider: "coverart".to_string(),
            release_id: id.clone(),
        }),
        store_url: Some(format!("https://musicbrainz.org/release/{id}")),
        preview_url: None,
        search_query,
    })
}

#[async_trait]
impl MetadataProvider for MusicBrainzProvider {
    fn id(&self) -> &'static str {
        "musicbrainz"
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            search_track: true,
            cover: false,
            preview_url: false,
            genres: true,
            new_releases: true,
            artist_releases: true,
            artist_releases_by_id: true,
            label_releases: true,
            bpm: false,
        }
    }

    async fn search_track(&self, query: &TrackQuery) -> Result<Vec<TrackCandidate>, MetadataError> {
        let term = track_search_term(query);
        if term.is_empty() {
            return Ok(Vec::new());
        }
        let url = self.url(
            "/ws/2/recording",
            &[("query", &term), ("fmt", "json"), ("limit", "10")],
        );
        let response: RecordingSearchResponse = self
            .http
            .get_json(self.id(), &url, CacheKind::Metadata)
            .await?;
        Ok(response
            .recordings
            .into_iter()
            .filter_map(candidate_from_recording)
            .collect())
    }

    async fn genres(&self, query: &TrackQuery) -> Result<Vec<String>, MetadataError> {
        let term = track_search_term(query);
        if term.is_empty() {
            return Ok(Vec::new());
        }
        let search_url = self.url(
            "/ws/2/recording",
            &[("query", &term), ("fmt", "json"), ("limit", "1")],
        );
        let search: RecordingSearchResponse = self
            .http
            .get_json(self.id(), &search_url, CacheKind::Metadata)
            .await?;
        let Some(recording_id) = search
            .recordings
            .into_iter()
            .find_map(|recording| non_empty(recording.id))
        else {
            return Ok(Vec::new());
        };
        let path = format!("/ws/2/recording/{}", encode_component(&recording_id));
        let url = self.url(&path, &[("inc", "genres"), ("fmt", "json")]);
        let detail: RecordingGenres = self
            .http
            .get_json(self.id(), &url, CacheKind::Metadata)
            .await?;
        let mut names = Vec::new();
        for genre in detail.genres {
            if let Some(name) = non_empty(genre.name)
                && !names.contains(&name)
            {
                names.push(name);
            }
        }
        Ok(names)
    }

    async fn new_releases(&self, limit: usize) -> Result<Vec<Release>, MetadataError> {
        self.fetch_releases("date:[now-30days TO now]", limit, CacheKind::News)
            .await
    }

    async fn artist_releases(&self, artist: &str) -> Result<Vec<Release>, MetadataError> {
        let artist = artist.trim();
        if artist.is_empty() {
            return Ok(Vec::new());
        }
        let query = format!("artist:\"{}\"", escape_lucene(artist));
        self.fetch_releases(&query, ARTIST_RELEASES_LIMIT, CacheKind::Metadata)
            .await
    }

    async fn artist_releases_by_id(&self, artist_id: &str) -> Result<Vec<Release>, MetadataError> {
        self.browse_releases("artist", artist_id).await
    }

    async fn label_releases(&self, label_id: &str) -> Result<Vec<Release>, MetadataError> {
        self.browse_releases("label", label_id).await
    }
}
