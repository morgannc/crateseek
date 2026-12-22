use crate::error::MetadataError;
use crate::model::{CoverArt, Release, TrackCandidate, TrackQuery};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderCapabilities {
    pub search_track: bool,
    pub cover: bool,
    pub preview_url: bool,
    pub genres: bool,
    pub new_releases: bool,
    pub artist_releases: bool,
    pub artist_releases_by_id: bool,
    pub label_releases: bool,
    pub bpm: bool,
}

#[async_trait]
pub trait MetadataProvider: Send + Sync {
    fn id(&self) -> &'static str;

    fn capabilities(&self) -> ProviderCapabilities;

    async fn search_track(
        &self,
        _query: &TrackQuery,
    ) -> Result<Vec<TrackCandidate>, MetadataError> {
        Err(MetadataError::Unsupported {
            provider: self.id(),
            capability: "search_track",
        })
    }

    async fn cover(&self, _release_id: &str) -> Result<Option<CoverArt>, MetadataError> {
        Err(MetadataError::Unsupported {
            provider: self.id(),
            capability: "cover",
        })
    }

    async fn preview_url(&self, _track_id: &str) -> Result<Option<String>, MetadataError> {
        Err(MetadataError::Unsupported {
            provider: self.id(),
            capability: "preview_url",
        })
    }

    async fn release_preview_url(
        &self,
        _release_id: &str,
    ) -> Result<Option<String>, MetadataError> {
        Err(MetadataError::Unsupported {
            provider: self.id(),
            capability: "release_preview_url",
        })
    }

    async fn genres(&self, _query: &TrackQuery) -> Result<Vec<String>, MetadataError> {
        Err(MetadataError::Unsupported {
            provider: self.id(),
            capability: "genres",
        })
    }

    async fn new_releases(&self, _limit: usize) -> Result<Vec<Release>, MetadataError> {
        Err(MetadataError::Unsupported {
            provider: self.id(),
            capability: "new_releases",
        })
    }

    async fn artist_releases(&self, _artist: &str) -> Result<Vec<Release>, MetadataError> {
        Err(MetadataError::Unsupported {
            provider: self.id(),
            capability: "artist_releases",
        })
    }

    async fn artist_releases_by_id(&self, _artist_id: &str) -> Result<Vec<Release>, MetadataError> {
        Err(MetadataError::Unsupported {
            provider: self.id(),
            capability: "artist_releases_by_id",
        })
    }

    async fn label_releases(&self, _label_id: &str) -> Result<Vec<Release>, MetadataError> {
        Err(MetadataError::Unsupported {
            provider: self.id(),
            capability: "label_releases",
        })
    }

    async fn track_bpm(&self, _track_id: &str) -> Result<Option<f64>, MetadataError> {
        Err(MetadataError::Unsupported {
            provider: self.id(),
            capability: "track_bpm",
        })
    }
}
