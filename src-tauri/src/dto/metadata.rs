use crateseek_metadata::{CoverImage, CoverRef, GenreInfo, Release};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct GenreDto {
    pub id: String,
    pub label: String,
}

impl From<GenreInfo> for GenreDto {
    fn from(genre: GenreInfo) -> Self {
        Self {
            id: genre.id,
            label: genre.label,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct CoverRefDto {
    pub provider: String,
    pub release_id: String,
}

impl From<CoverRef> for CoverRefDto {
    fn from(cover: CoverRef) -> Self {
        Self {
            provider: cover.provider,
            release_id: cover.release_id,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct ReleaseDto {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub label: Option<String>,
    pub release_date: Option<String>,
    pub genre: Option<String>,
    pub source: String,
    pub cover: Option<CoverRefDto>,
    pub store_url: Option<String>,
    pub preview_url: Option<String>,
    pub search_query: String,
}

impl From<Release> for ReleaseDto {
    fn from(release: Release) -> Self {
        Self {
            id: release.id,
            title: release.title,
            artist: release.artist,
            label: release.label,
            release_date: release.release_date,
            genre: release.genre,
            source: release.source,
            cover: release.cover.map(Into::into),
            store_url: release.store_url,
            preview_url: release.preview_url,
            search_query: release.search_query,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct CoverImageDto {
    pub mime: String,
    pub data_url: String,
}

impl CoverImageDto {
    pub fn from_image(image: CoverImage, encoded: String) -> Self {
        Self {
            data_url: format!("data:{};base64,{encoded}", image.mime),
            mime: image.mime,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_converts_cover() {
        let release = Release {
            id: "r1".into(),
            title: "Title".into(),
            artist: "Artist".into(),
            label: Some("Label".into()),
            release_date: Some("2026-01-01".into()),
            genre: Some("electronic".into()),
            source: "deezer".into(),
            cover: Some(CoverRef {
                provider: "coverart".into(),
                release_id: "r1".into(),
            }),
            store_url: Some("https://example.com/release".into()),
            preview_url: None,
            search_query: "artist title".into(),
        };
        let dto: ReleaseDto = release.into();
        assert_eq!(dto.id, "r1");
        let cover = dto.cover.expect("cover");
        assert_eq!(cover.provider, "coverart");
        assert_eq!(cover.release_id, "r1");
    }

    #[test]
    fn cover_image_builds_data_url() {
        let dto = CoverImageDto::from_image(
            CoverImage {
                mime: "image/png".into(),
                bytes: vec![1, 2, 3],
            },
            "AQID".into(),
        );
        assert_eq!(dto.mime, "image/png");
        assert_eq!(dto.data_url, "data:image/png;base64,AQID");
    }

    #[test]
    fn genre_converts() {
        let dto: GenreDto = GenreInfo {
            id: "rock".into(),
            label: "Rock".into(),
        }
        .into();
        assert_eq!(dto.id, "rock");
        assert_eq!(dto.label, "Rock");
    }
}
