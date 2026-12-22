use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const MAX_QUEUE_LEN: usize = 10_000;
pub const PREVIEW_MAX_MS: u64 = 30_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrackSource {
    Local(PathBuf),
    Bytes(Vec<u8>),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerTrack {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub source: TrackSource,
    pub duration_ms: Option<u64>,
    pub is_preview: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackInfo {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub duration_ms: Option<u64>,
    pub is_preview: bool,
}

impl From<&PlayerTrack> for TrackInfo {
    fn from(track: &PlayerTrack) -> Self {
        Self {
            id: track.id.clone(),
            title: track.title.clone(),
            artist: track.artist.clone(),
            duration_ms: track.duration_ms,
            is_preview: track.is_preview,
        }
    }
}

impl PlayerTrack {
    pub fn info(&self) -> TrackInfo {
        TrackInfo::from(self)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerState {
    pub queue: Vec<TrackInfo>,
    pub current_index: Option<usize>,
    pub current: Option<TrackInfo>,
    pub playing: bool,
    pub position_ms: u64,
    pub duration_ms: Option<u64>,
    pub volume: f32,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AudioError {
    #[error("audio output unavailable: {0}")]
    OutputUnavailable(String),
    #[error("failed to decode audio: {0}")]
    Decode(String),
    #[error("failed to seek: {0}")]
    Seek(String),
    #[error("audio playback failed: {0}")]
    Playback(String),
    #[error("queue limit reached")]
    QueueFull,
}

pub trait PlaybackBackend: Send {
    fn load(
        &mut self,
        source: &TrackSource,
        max_duration_ms: Option<u64>,
    ) -> Result<Option<u64>, AudioError>;
    fn play(&mut self) -> Result<(), AudioError>;
    fn pause(&mut self) -> Result<(), AudioError>;
    fn stop(&mut self) -> Result<(), AudioError>;
    fn seek(&mut self, position_ms: u64) -> Result<(), AudioError>;
    fn set_volume(&mut self, volume: f32);
    fn position_ms(&self) -> u64;
    fn is_finished(&self) -> bool;
}
