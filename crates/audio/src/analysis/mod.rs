mod bpm;
mod file;
mod key;
mod notation;

#[cfg(test)]
mod tests;

pub use file::{analyze_file, analyze_file_cancellable};
pub use notation::{camelot_notation, normalize_musical_key};
use serde::{Deserialize, Serialize};

pub(crate) const MAX_ANALYSIS_SECONDS: usize = 90;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AudioAnalysis {
    pub bpm: Option<f64>,
    pub bpm_confidence: f32,
    pub key: Option<DetectedKey>,
    pub key_confidence: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetectedKey {
    pub musical: String,
    pub camelot: String,
}

pub fn analyze_samples(samples: &[f32], sample_rate: u32) -> AudioAnalysis {
    if samples.is_empty() || sample_rate == 0 {
        return AudioAnalysis::default();
    }
    let max_samples = (sample_rate as usize)
        .saturating_mul(MAX_ANALYSIS_SECONDS)
        .max(1);
    let samples = &samples[..samples.len().min(max_samples)];
    let mean_square = samples
        .iter()
        .map(|&s| if s.is_finite() { s * s } else { 0.0 })
        .sum::<f32>()
        / samples.len() as f32;
    if mean_square.sqrt() < 1e-4 {
        return AudioAnalysis::default();
    }
    let (bpm, bpm_confidence) = bpm::analyze_bpm(samples, sample_rate);
    let (key_parts, key_confidence) = key::analyze_key(samples, sample_rate);
    let key = key_parts.map(|(pc, major)| notation::detected_key(pc, major));
    AudioAnalysis {
        bpm,
        bpm_confidence,
        key,
        key_confidence,
    }
}
