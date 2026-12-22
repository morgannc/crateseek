//! Audio decoding, playback, tags, BPM and key analysis.

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::fs::File;
use std::path::Path;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::{MetadataOptions, StandardTagKey};
use symphonia::core::probe::Hint;

mod analysis;
mod player;
pub use analysis::{
    AudioAnalysis, DetectedKey, analyze_file, analyze_file_cancellable, analyze_samples,
    camelot_notation, normalize_musical_key,
};
pub use player::{
    AudioError, MAX_QUEUE_LEN, PREVIEW_MAX_MS, PlaybackBackend, Player, PlayerState, PlayerTrack,
    TrackInfo, TrackSource,
};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AudioMetadata {
    pub duration_ms: Option<u64>,
    pub bitrate_kbps: Option<u32>,
    pub format: Option<String>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub bpm: Option<f64>,
    pub key: Option<String>,
}

fn parse_bpm_tag(value: &str) -> Option<f64> {
    let parsed = value.trim().parse::<f64>().ok()?;
    if parsed.is_finite() && (20.0..=400.0).contains(&parsed) {
        Some(parsed)
    } else {
        None
    }
}

fn parse_key_tag(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

pub fn is_audio_extension(extension: &str) -> bool {
    matches!(
        extension.to_ascii_lowercase().as_str(),
        "mp3" | "flac" | "wav" | "ogg" | "oga" | "m4a" | "aac" | "mp4" | "alac" | "mka" | "mkv"
    )
}

pub fn is_audio_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(is_audio_extension)
}

pub fn probe_audio(path: &Path) -> AudioMetadata {
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase());
    let mut metadata = AudioMetadata {
        format: extension.clone(),
        ..AudioMetadata::default()
    };
    let Ok(file) = File::open(path) else {
        return metadata;
    };
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = extension.as_deref() {
        hint.with_extension(ext);
    }
    let probed = match symphonia::default::get_probe().format(
        &hint,
        mss,
        &FormatOptions::default(),
        &MetadataOptions::default(),
    ) {
        Ok(probed) => probed,
        Err(_) => return metadata,
    };
    let mut format = probed.format;
    if let Some(track) = format.default_track() {
        let params = &track.codec_params;
        if let (Some(frames), Some(sample_rate)) = (params.n_frames, params.sample_rate)
            && sample_rate > 0
        {
            metadata.duration_ms = Some(frames.saturating_mul(1000) / u64::from(sample_rate));
        }
        if metadata.format.is_none() {
            metadata.format = Some(format!("{:?}", params.codec).to_ascii_lowercase());
        }
    }
    if metadata.bitrate_kbps.is_none()
        && let Some(duration_ms) = metadata.duration_ms
        && duration_ms > 0
        && let Ok(file_meta) = std::fs::metadata(path)
    {
        let kbps = file_meta
            .len()
            .saturating_mul(8)
            .saturating_div(duration_ms.max(1));
        metadata.bitrate_kbps = u32::try_from(kbps).ok();
    }
    if let Some(meta) = format.metadata().current() {
        for tag in meta.tags() {
            let std_key = tag.std_key;
            let name = tag.key.to_ascii_lowercase();
            let value = tag.value.to_string();
            if value.is_empty() {
                continue;
            }
            let is_title = std_key == Some(StandardTagKey::TrackTitle)
                || (std_key.is_none() && name == "title");
            let is_artist =
                std_key == Some(StandardTagKey::Artist) || (std_key.is_none() && name == "artist");
            let is_album =
                std_key == Some(StandardTagKey::Album) || (std_key.is_none() && name == "album");
            let is_bpm = std_key == Some(StandardTagKey::Bpm) || name == "tbpm" || name == "bpm";
            let is_key = matches!(name.as_str(), "tkey" | "initialkey" | "key");
            if is_title && metadata.title.is_none() {
                metadata.title = Some(value);
            } else if is_artist && metadata.artist.is_none() {
                metadata.artist = Some(value);
            } else if is_album && metadata.album.is_none() {
                metadata.album = Some(value);
            } else if is_bpm && metadata.bpm.is_none() {
                metadata.bpm = parse_bpm_tag(&value);
            } else if is_key && metadata.key.is_none() {
                metadata.key = parse_key_tag(&value);
            }
        }
    }
    metadata
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn write_wav(path: &Path, samples: u32, sample_rate: u32) {
        let data_len = samples * 2;
        let mut file = File::create(path).expect("create wav");
        file.write_all(b"RIFF").expect("riff");
        file.write_all(&(36 + data_len).to_le_bytes())
            .expect("size");
        file.write_all(b"WAVEfmt ").expect("wave");
        file.write_all(&16u32.to_le_bytes()).expect("fmt size");
        file.write_all(&1u16.to_le_bytes()).expect("pcm");
        file.write_all(&1u16.to_le_bytes()).expect("mono");
        file.write_all(&sample_rate.to_le_bytes()).expect("rate");
        file.write_all(&(sample_rate * 2).to_le_bytes())
            .expect("byte rate");
        file.write_all(&2u16.to_le_bytes()).expect("align");
        file.write_all(&16u16.to_le_bytes()).expect("bits");
        file.write_all(b"data").expect("data");
        file.write_all(&data_len.to_le_bytes()).expect("data len");
        file.write_all(&vec![0u8; data_len as usize])
            .expect("samples");
    }

    #[test]
    fn probes_wav_duration_and_format() {
        let dir = std::env::temp_dir().join(format!("crateseek-audio-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let path = dir.join("tone.wav");
        write_wav(&path, 8000, 8000);
        let metadata = probe_audio(&path);
        assert_eq!(metadata.duration_ms, Some(1000));
        assert_eq!(metadata.format.as_deref(), Some("wav"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unreadable_file_returns_fallback() {
        let metadata = probe_audio(Path::new("/nonexistent/file.mp3"));
        assert_eq!(metadata.duration_ms, None);
        assert_eq!(metadata.format.as_deref(), Some("mp3"));
    }

    #[test]
    fn parses_bpm_tag_values_in_valid_range() {
        assert_eq!(parse_bpm_tag(" 128 "), Some(128.0));
        assert_eq!(parse_bpm_tag("20"), Some(20.0));
        assert_eq!(parse_bpm_tag("400.0"), Some(400.0));
        assert_eq!(parse_bpm_tag("19.99"), None);
        assert_eq!(parse_bpm_tag("400.01"), None);
        assert_eq!(parse_bpm_tag("NaN"), None);
        assert_eq!(parse_bpm_tag("fast"), None);
    }

    #[test]
    fn parses_key_tag_values() {
        assert_eq!(parse_key_tag(" Am ").as_deref(), Some("Am"));
        assert_eq!(parse_key_tag("8B").as_deref(), Some("8B"));
        assert_eq!(parse_key_tag("   "), None);
    }
}
