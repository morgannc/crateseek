use crateseek_core::{
    QUALITY_AVAILABILITY_WEIGHT, QUALITY_CONSISTENCY_WEIGHT, QUALITY_FORMAT_WEIGHT, QualityScore,
    TrackAnalysis,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct QualityScoreDto {
    pub total: u8,
    pub format_bitrate: u8,
    pub consistency: u8,
    pub availability: u8,
    pub max_format_bitrate: u8,
    pub max_consistency: u8,
    pub max_availability: u8,
    pub free_slot: u8,
    pub queue: u8,
    pub upload_speed: u8,
    pub inconsistent: bool,
    pub warning: Option<String>,
}

impl From<QualityScore> for QualityScoreDto {
    fn from(value: QualityScore) -> Self {
        Self {
            total: value.total,
            format_bitrate: value.format_bitrate,
            consistency: value.consistency,
            availability: value.availability,
            max_format_bitrate: QUALITY_FORMAT_WEIGHT,
            max_consistency: QUALITY_CONSISTENCY_WEIGHT,
            max_availability: QUALITY_AVAILABILITY_WEIGHT,
            free_slot: value.free_slot,
            queue: value.queue,
            upload_speed: value.upload_speed,
            inconsistent: value.inconsistent,
            warning: value.warning,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct TrackAnalysisDto {
    pub file_hash: String,
    pub bpm: Option<f64>,
    pub bpm_source: Option<String>,
    pub bpm_confidence: Option<f64>,
    pub key_name: Option<String>,
    pub key_camelot: Option<String>,
    pub key_source: Option<String>,
    pub key_confidence: Option<f64>,
    #[ts(type = "number")]
    pub updated_at: i64,
}

impl From<TrackAnalysis> for TrackAnalysisDto {
    fn from(value: TrackAnalysis) -> Self {
        Self {
            file_hash: value.file_hash,
            bpm: value.bpm,
            bpm_source: value.bpm_source,
            bpm_confidence: value.bpm_confidence,
            key_name: value.key_name,
            key_camelot: value.key_camelot,
            key_source: value.key_source,
            key_confidence: value.key_confidence,
            updated_at: value.updated_at,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct SharedTrackAnalysisDto {
    pub path: String,
    pub analysis: Option<TrackAnalysisDto>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export, export_to = "../../ui/src/lib/bindings/")]
pub struct AnalysisStatusDto {
    pub pending: u32,
    pub canceled: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crateseek_core::{QualitySignals, compute_quality_score};

    #[test]
    fn quality_score_converts_fields() {
        let score = compute_quality_score(&QualitySignals {
            path: "/music/track.flac",
            format: Some("flac"),
            bitrate: Some(1_000),
            size: 40_000_000,
            duration: Some(300),
            free_slot: true,
            queue_length: 1,
            upload_speed: 500_000,
        });
        let dto: QualityScoreDto = score.into();
        assert_eq!(dto.total, 94);
        assert_eq!(dto.format_bitrate, 50);
        assert_eq!(dto.consistency, 15);
        assert_eq!(dto.availability, 29);
        assert_eq!(dto.max_format_bitrate, 50);
        assert_eq!(dto.max_consistency, 15);
        assert_eq!(dto.max_availability, 35);
        assert_eq!(dto.free_slot, 15);
        assert_eq!(dto.queue, 9);
        assert_eq!(dto.upload_speed, 5);
        assert!(!dto.inconsistent);
        assert_eq!(dto.warning, None);
    }

    #[test]
    fn track_analysis_converts_all_fields() {
        let dto: TrackAnalysisDto = TrackAnalysis {
            file_hash: "abc".into(),
            bpm: Some(128.0),
            bpm_source: Some("analysis".into()),
            bpm_confidence: Some(0.8),
            key_name: Some("A minor".into()),
            key_camelot: Some("8A".into()),
            key_source: Some("tag".into()),
            key_confidence: Some(1.0),
            updated_at: 1_700_000_000,
        }
        .into();
        assert_eq!(dto.file_hash, "abc");
        assert_eq!(dto.bpm, Some(128.0));
        assert_eq!(dto.bpm_source.as_deref(), Some("analysis"));
        assert_eq!(dto.key_camelot.as_deref(), Some("8A"));
        assert_eq!(dto.updated_at, 1_700_000_000);
        let shared = SharedTrackAnalysisDto {
            path: "Music/track.flac".into(),
            analysis: Some(dto.clone()),
        };
        assert_eq!(shared.path, "Music/track.flac");
        assert_eq!(shared.analysis, Some(dto));
        let empty = SharedTrackAnalysisDto {
            path: "Music/other.flac".into(),
            analysis: None,
        };
        assert!(empty.analysis.is_none());
        let status = AnalysisStatusDto {
            pending: 3,
            canceled: false,
        };
        assert_eq!(status.pending, 3);
    }
}
