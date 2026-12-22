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
}

impl From<SearchResultItem> for SearchResultDto {
    fn from(value: SearchResultItem) -> Self {
        Self {
            username: value.username,
            path: value.path,
            size: value.size,
            format: value.format,
            bitrate: value.bitrate,
            duration: value.duration,
            free_slot: value.free_slot,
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
