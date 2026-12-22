use crate::cache::CacheKind;
use crate::error::MetadataError;
use crate::http::HttpClient;
use crate::model::{CoverArt, CoverRef, Release, TrackCandidate, TrackQuery};
use crate::provider::{MetadataProvider, ProviderCapabilities};
use crate::providers::{
    ARTIST_RELEASES_LIMIT, MAX_LIMIT, encode_component, endpoint, non_empty,
    normalize_provider_date, normalized_search_query, track_search_term,
};
use async_trait::async_trait;
use serde::Deserialize;
use std::sync::Arc;

pub const DEFAULT_BASE_URL: &str = "https://api.deezer.com";

pub struct DeezerProvider {
    http: Arc<HttpClient>,
    base_url: String,
}

impl DeezerProvider {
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
struct SearchTrackResponse {
    #[serde(default)]
    data: Vec<DeezerTrack>,
}

#[derive(Debug, Deserialize)]
struct SearchAlbumResponse {
    #[serde(default)]
    data: Vec<DeezerReleaseAlbum>,
}

#[derive(Debug, Deserialize)]
struct DeezerTrack {
    id: Option<u64>,
    title: Option<String>,
    duration: Option<u32>,
    isrc: Option<String>,
    preview: Option<String>,
    link: Option<String>,
    artist: Option<DeezerArtist>,
    album: Option<DeezerAlbum>,
}

#[derive(Debug, Deserialize)]
struct DeezerArtist {
    name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct DeezerAlbum {
    id: Option<u64>,
    title: Option<String>,
}

#[derive(Debug, Deserialize)]
struct DeezerTrackDetail {
    preview: Option<String>,
    bpm: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct DeezerAlbumDetail {
    cover_xl: Option<String>,
    cover_big: Option<String>,
    cover: Option<String>,
    preview: Option<String>,
    genres: Option<DeezerGenres>,
    tracks: Option<DeezerAlbumTracks>,
}

#[derive(Debug, Deserialize)]
struct DeezerAlbumTracks {
    #[serde(default)]
    data: Vec<DeezerAlbumTrack>,
}

#[derive(Debug, Deserialize)]
struct DeezerAlbumTrack {
    preview: Option<String>,
}

#[derive(Debug, Deserialize)]
struct DeezerGenres {
    #[serde(default)]
    data: Vec<DeezerGenre>,
}

#[derive(Debug, Deserialize)]
struct DeezerGenre {
    name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ChartsResponse {
    albums: Option<ChartsAlbums>,
}

#[derive(Debug, Deserialize)]
struct ChartsAlbums {
    #[serde(default)]
    data: Vec<DeezerReleaseAlbum>,
}

#[derive(Debug, Deserialize)]
struct DeezerReleaseAlbum {
    id: Option<u64>,
    title: Option<String>,
    release_date: Option<String>,
    artist: Option<DeezerArtist>,
    genres: Option<DeezerGenres>,
}

fn candidate_from_track(track: DeezerTrack) -> Option<TrackCandidate> {
    let id = track.id?;
    let title = non_empty(track.title)?;
    let artist = track
        .artist
        .and_then(|artist| non_empty(artist.name))
        .unwrap_or_default();
    let album = track.album.and_then(|album| non_empty(album.title));
    Some(TrackCandidate {
        provider: "deezer".to_string(),
        track_id: id.to_string(),
        title,
        artist,
        album,
        duration_secs: track.duration.filter(|duration| *duration > 0),
        isrc: non_empty(track.isrc),
        preview_url: non_empty(track.preview),
        store_url: non_empty(track.link),
    })
}

fn release_from_album(album: DeezerReleaseAlbum) -> Option<Release> {
    let id = album.id?;
    let title = non_empty(album.title)?;
    let artist = album
        .artist
        .and_then(|artist| non_empty(artist.name))
        .unwrap_or_else(|| "Unknown".to_string());
    let genre = album.genres.and_then(|genres| {
        genres
            .data
            .into_iter()
            .filter_map(|genre| non_empty(genre.name))
            .next()
    });
    let release_date = album
        .release_date
        .and_then(|date| normalize_provider_date(&date));
    let id_string = id.to_string();
    let search_query = normalized_search_query(&artist, &title);
    Some(Release {
        id: id_string.clone(),
        title,
        artist,
        label: None,
        release_date,
        genre,
        source: "deezer".to_string(),
        cover: Some(CoverRef {
            provider: "deezer".to_string(),
            release_id: id_string,
        }),
        store_url: Some(format!("https://www.deezer.com/album/{id}")),
        preview_url: None,
        search_query,
    })
}

#[async_trait]
impl MetadataProvider for DeezerProvider {
    fn id(&self) -> &'static str {
        "deezer"
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            search_track: true,
            cover: true,
            preview_url: true,
            genres: true,
            new_releases: true,
            artist_releases: true,
            artist_releases_by_id: true,
            label_releases: false,
            bpm: true,
        }
    }

    async fn search_track(&self, query: &TrackQuery) -> Result<Vec<TrackCandidate>, MetadataError> {
        let term = track_search_term(query);
        if term.is_empty() {
            return Ok(Vec::new());
        }
        let url = self.url("/search/track", &[("q", &term), ("limit", "10")]);
        let response: SearchTrackResponse = self
            .http
            .get_json(self.id(), &url, CacheKind::Metadata)
            .await?;
        Ok(response
            .data
            .into_iter()
            .filter_map(candidate_from_track)
            .collect())
    }

    async fn cover(&self, release_id: &str) -> Result<Option<CoverArt>, MetadataError> {
        let path = format!("/album/{}", encode_component(release_id));
        let url = self.url(&path, &[]);
        let album: DeezerAlbumDetail = self
            .http
            .get_json(self.id(), &url, CacheKind::Metadata)
            .await?;
        let url = non_empty(album.cover_xl)
            .or_else(|| non_empty(album.cover_big))
            .or_else(|| non_empty(album.cover));
        Ok(url.map(|url| CoverArt {
            url,
            width: None,
            height: None,
        }))
    }

    async fn preview_url(&self, track_id: &str) -> Result<Option<String>, MetadataError> {
        let path = format!("/track/{}", encode_component(track_id));
        let url = self.url(&path, &[]);
        let track: DeezerTrackDetail = self
            .http
            .get_json(self.id(), &url, CacheKind::Metadata)
            .await?;
        Ok(non_empty(track.preview))
    }

    async fn track_bpm(&self, track_id: &str) -> Result<Option<f64>, MetadataError> {
        let path = format!("/track/{}", encode_component(track_id));
        let url = self.url(&path, &[]);
        let track: DeezerTrackDetail = self
            .http
            .get_json(self.id(), &url, CacheKind::Metadata)
            .await?;
        Ok(track.bpm.filter(|bpm| bpm.is_finite() && *bpm > 0.0))
    }

    async fn release_preview_url(&self, release_id: &str) -> Result<Option<String>, MetadataError> {
        let path = format!("/album/{}", encode_component(release_id));
        let url = self.url(&path, &[]);
        let album: DeezerAlbumDetail = self
            .http
            .get_json(self.id(), &url, CacheKind::Metadata)
            .await?;
        let track_preview = album.tracks.and_then(|tracks| {
            tracks
                .data
                .into_iter()
                .find_map(|track| non_empty(track.preview))
        });
        Ok(track_preview.or_else(|| non_empty(album.preview)))
    }

    async fn genres(&self, query: &TrackQuery) -> Result<Vec<String>, MetadataError> {
        let term = track_search_term(query);
        if term.is_empty() {
            return Ok(Vec::new());
        }
        let search_url = self.url("/search/track", &[("q", &term), ("limit", "1")]);
        let search: SearchTrackResponse = self
            .http
            .get_json(self.id(), &search_url, CacheKind::Metadata)
            .await?;
        let Some(album_id) = search
            .data
            .into_iter()
            .find_map(|track| track.album.and_then(|album| album.id))
        else {
            return Ok(Vec::new());
        };
        let path = format!("/album/{}", encode_component(&album_id.to_string()));
        let album_url = self.url(&path, &[]);
        let album: DeezerAlbumDetail = self
            .http
            .get_json(self.id(), &album_url, CacheKind::Metadata)
            .await?;
        let genres = album.genres.map(|genres| genres.data).unwrap_or_default();
        let mut names = Vec::new();
        for genre in genres {
            if let Some(name) = non_empty(genre.name)
                && !names.contains(&name)
            {
                names.push(name);
            }
        }
        Ok(names)
    }

    async fn new_releases(&self, limit: usize) -> Result<Vec<Release>, MetadataError> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let url = self.url("/editorial/0/charts", &[]);
        let response: ChartsResponse = self.http.get_json(self.id(), &url, CacheKind::News).await?;
        let albums = response
            .albums
            .map(|albums| albums.data)
            .unwrap_or_default();
        Ok(albums
            .into_iter()
            .filter_map(release_from_album)
            .take(limit.min(MAX_LIMIT))
            .collect())
    }

    async fn artist_releases_by_id(&self, artist_id: &str) -> Result<Vec<Release>, MetadataError> {
        let artist_id = artist_id.trim();
        if artist_id.is_empty() {
            return Ok(Vec::new());
        }
        let path = format!("/artist/{}/albums", encode_component(artist_id));
        let limit = ARTIST_RELEASES_LIMIT.to_string();
        let url = self.url(&path, &[("limit", &limit)]);
        let response: SearchAlbumResponse = self
            .http
            .get_json(self.id(), &url, CacheKind::Metadata)
            .await?;
        Ok(response
            .data
            .into_iter()
            .filter_map(release_from_album)
            .take(ARTIST_RELEASES_LIMIT)
            .collect())
    }

    async fn artist_releases(&self, artist: &str) -> Result<Vec<Release>, MetadataError> {
        let artist = artist.trim();
        if artist.is_empty() {
            return Ok(Vec::new());
        }
        let query = format!("artist:\"{}\"", artist.replace('"', " "));
        let limit = ARTIST_RELEASES_LIMIT.to_string();
        let url = self.url("/search/album", &[("q", &query), ("limit", &limit)]);
        let response: SearchAlbumResponse = self
            .http
            .get_json(self.id(), &url, CacheKind::Metadata)
            .await?;
        Ok(response
            .data
            .into_iter()
            .filter_map(release_from_album)
            .take(ARTIST_RELEASES_LIMIT)
            .collect())
    }
}
