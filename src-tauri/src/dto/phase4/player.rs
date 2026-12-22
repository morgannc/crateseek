use crateseek_audio::{PlayerState, TrackInfo};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct TrackInfoDto {
    pub id: String,
    pub title: String,
    pub artist: String,
    #[ts(type = "number | null")]
    pub duration_ms: Option<u64>,
    pub is_preview: bool,
}

impl From<TrackInfo> for TrackInfoDto {
    fn from(value: TrackInfo) -> Self {
        Self {
            id: value.id,
            title: value.title,
            artist: value.artist,
            duration_ms: value.duration_ms,
            is_preview: value.is_preview,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct PlayerStateDto {
    pub queue: Vec<TrackInfoDto>,
    pub current: Option<TrackInfoDto>,
    #[ts(type = "number | null")]
    pub current_index: Option<usize>,
    pub playing: bool,
    #[ts(type = "number")]
    pub position_ms: u64,
    #[ts(type = "number | null")]
    pub duration_ms: Option<u64>,
    pub volume: f32,
    pub error: Option<String>,
}

impl From<PlayerState> for PlayerStateDto {
    fn from(value: PlayerState) -> Self {
        Self {
            queue: value.queue.into_iter().map(Into::into).collect(),
            current: value.current.map(Into::into),
            current_index: value.current_index,
            playing: value.playing,
            position_ms: value.position_ms,
            duration_ms: value.duration_ms,
            volume: value.volume,
            error: value.error,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_state_converts_queue_and_current() {
        let info = TrackInfo {
            id: "t1".into(),
            title: "Title".into(),
            artist: "Artist".into(),
            duration_ms: Some(5000),
            is_preview: true,
        };
        let dto: PlayerStateDto = PlayerState {
            queue: vec![info.clone()],
            current_index: Some(0),
            current: Some(info),
            playing: true,
            position_ms: 100,
            duration_ms: Some(5000),
            volume: 0.5,
            error: None,
        }
        .into();
        assert_eq!(dto.queue.len(), 1);
        assert_eq!(dto.current_index, Some(0));
        assert_eq!(dto.current.expect("current").title, "Title");
        assert!(dto.playing);
        assert_eq!(dto.position_ms, 100);
    }
}
