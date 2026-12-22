use crate::dto::QualityScoreDto;
use crateseek_core::{SearchDelta, SearchFilters, SearchResultItem, SearchTab};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct SearchFiltersDto {
    pub text: String,
    pub excluded_words: Vec<String>,
    pub format: Option<String>,
    pub min_bitrate: Option<u32>,
    #[ts(type = "number | null")]
    pub min_size: Option<u64>,
    #[ts(type = "number | null")]
    pub max_size: Option<u64>,
    pub free_slot_only: bool,
    pub min_score: Option<u8>,
}

impl From<SearchFiltersDto> for SearchFilters {
    fn from(value: SearchFiltersDto) -> Self {
        Self {
            text: value.text,
            excluded_words: value.excluded_words,
            format: value.format,
            min_bitrate: value.min_bitrate,
            min_size: value.min_size,
            max_size: value.max_size,
            free_slot_only: value.free_slot_only,
            min_score: value.min_score,
        }
    }
}

impl From<SearchFilters> for SearchFiltersDto {
    fn from(value: SearchFilters) -> Self {
        Self {
            text: value.text,
            excluded_words: value.excluded_words,
            format: value.format,
            min_bitrate: value.min_bitrate,
            min_size: value.min_size,
            max_size: value.max_size,
            free_slot_only: value.free_slot_only,
            min_score: value.min_score,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct SearchResultDto {
    pub username: String,
    pub path: String,
    #[ts(type = "number")]
    pub size: u64,
    pub format: Option<String>,
    pub bitrate: Option<u32>,
    pub duration: Option<u32>,
    pub free_slot: bool,
    pub upload_speed: u32,
    pub queue_length: u32,
    pub score: QualityScoreDto,
}

impl From<SearchResultItem> for SearchResultDto {
    fn from(value: SearchResultItem) -> Self {
        let score: QualityScoreDto = value.quality_score().into();
        Self {
            username: value.username,
            path: value.path,
            size: value.size,
            format: value.format,
            bitrate: value.bitrate,
            duration: value.duration,
            free_slot: value.free_slot,
            upload_speed: value.upload_speed,
            queue_length: value.queue_length,
            score,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct SearchTabDto {
    #[ts(type = "number")]
    pub id: i64,
    pub filters: SearchFiltersDto,
    pub query: String,
    pub token: Option<u32>,
    pub results: Vec<SearchResultDto>,
    pub result_count: u32,
    pub stopped: bool,
    pub truncated: bool,
    #[ts(type = "number")]
    pub created_at: i64,
}

impl From<SearchTab> for SearchTabDto {
    fn from(value: SearchTab) -> Self {
        Self {
            id: value.id,
            filters: value.filters.into(),
            query: value.query,
            token: value.token,
            results: value.results.into_iter().map(Into::into).collect(),
            result_count: value.result_count,
            stopped: value.stopped,
            truncated: value.truncated,
            created_at: value.created_at,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct SearchDeltaDto {
    #[ts(type = "number")]
    pub search_id: i64,
    pub added: Vec<SearchResultDto>,
    pub result_count: u32,
    pub truncated: bool,
}

impl From<SearchDelta> for SearchDeltaDto {
    fn from(value: SearchDelta) -> Self {
        Self {
            search_id: value.search_id,
            added: value.added.into_iter().map(Into::into).collect(),
            result_count: value.result_count,
            truncated: value.truncated,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn result_item() -> SearchResultItem {
        SearchResultItem {
            username: "alice".into(),
            path: "Music/track.flac".into(),
            size: 40_000_000,
            format: Some("flac".into()),
            bitrate: Some(1_000),
            duration: Some(300),
            free_slot: true,
            upload_speed: 500_000,
            queue_length: 1,
        }
    }

    #[test]
    fn filters_roundtrip_min_score() {
        let dto = SearchFiltersDto {
            text: "track".into(),
            excluded_words: vec!["live".into()],
            format: Some("flac".into()),
            min_bitrate: Some(320),
            min_size: Some(1_000),
            max_size: Some(50_000_000),
            free_slot_only: true,
            min_score: Some(60),
        };
        let core: SearchFilters = dto.clone().into();
        assert_eq!(core.min_score, Some(60));
        let back: SearchFiltersDto = core.into();
        assert_eq!(back.min_score, Some(60));
        assert!(back.free_slot_only);
        assert_eq!(back.min_size, Some(1_000));
    }

    #[test]
    fn result_converts_availability_and_score() {
        let dto: SearchResultDto = result_item().into();
        assert_eq!(dto.upload_speed, 500_000);
        assert_eq!(dto.queue_length, 1);
        assert_eq!(dto.score.total, 94);
        assert_eq!(dto.score.availability, 29);
        assert_eq!(dto.score.max_format_bitrate, 50);
        assert_eq!(dto.score.max_consistency, 15);
        assert_eq!(dto.score.max_availability, 35);
        assert_eq!(dto.score.free_slot, 15);
        assert_eq!(dto.score.upload_speed, 5);
        assert!(dto.score.warning.is_none());
    }

    #[test]
    fn delta_converts_added_results_with_score() {
        let delta = SearchDelta {
            search_id: 7,
            added: vec![result_item()],
            result_count: 1,
            truncated: false,
        };
        let dto: SearchDeltaDto = delta.into();
        assert_eq!(dto.search_id, 7);
        assert_eq!(dto.added.len(), 1);
        assert_eq!(dto.added[0].queue_length, 1);
        assert_eq!(dto.added[0].score.total, 94);
    }
}
