use crate::cache::CacheKind;
use crate::error::MetadataError;
use crate::http::HttpClient;
use crate::model::CoverArt;
use crate::provider::{MetadataProvider, ProviderCapabilities};
use crate::providers::{encode_component, endpoint, non_empty};
use async_trait::async_trait;
use serde::Deserialize;
use std::sync::Arc;

pub const DEFAULT_BASE_URL: &str = "https://coverartarchive.org";

pub struct CoverArtProvider {
    http: Arc<HttpClient>,
    base_url: String,
}

impl CoverArtProvider {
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
}

#[derive(Debug, Deserialize)]
struct ReleaseCoverResponse {
    #[serde(default)]
    images: Vec<CoverImage>,
}

#[derive(Debug, Deserialize)]
struct CoverImage {
    front: Option<bool>,
    image: Option<String>,
    thumbnails: Option<CoverThumbnails>,
    width: Option<u32>,
    height: Option<u32>,
}

#[derive(Debug, Deserialize)]
struct CoverThumbnails {
    #[serde(rename = "500")]
    size_500: Option<String>,
    large: Option<String>,
}

fn image_url(image: &CoverImage) -> Option<String> {
    let thumbnails = image.thumbnails.as_ref();
    let thumb_500 = thumbnails.and_then(|value| non_empty(value.size_500.clone()));
    let large = thumbnails.and_then(|value| non_empty(value.large.clone()));
    thumb_500
        .or(large)
        .or_else(|| non_empty(image.image.clone()))
}

#[async_trait]
impl MetadataProvider for CoverArtProvider {
    fn id(&self) -> &'static str {
        "coverart"
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            search_track: false,
            cover: true,
            preview_url: false,
            genres: false,
            new_releases: false,
            artist_releases: false,
            artist_releases_by_id: false,
            label_releases: false,
            bpm: false,
        }
    }

    async fn cover(&self, release_id: &str) -> Result<Option<CoverArt>, MetadataError> {
        let path = format!("/release/{}", encode_component(release_id));
        let url = endpoint(&self.base_url, &path, &[]);
        let response: ReleaseCoverResponse = self
            .http
            .get_json(self.id(), &url, CacheKind::Metadata)
            .await?;
        if response.images.is_empty() {
            return Ok(None);
        }
        let preferred = response
            .images
            .iter()
            .find(|image| image.front == Some(true));
        let remaining = response
            .images
            .iter()
            .filter(|image| image.front != Some(true));
        let selected = preferred.into_iter().chain(remaining);
        for image in selected {
            if let Some(url) = image_url(image) {
                return Ok(Some(CoverArt {
                    url,
                    width: image.width,
                    height: image.height,
                }));
            }
        }
        Ok(None)
    }
}
