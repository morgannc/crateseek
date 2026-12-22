use crate::search::SearchResultItem;
use serde::{Deserialize, Serialize};

pub const QUALITY_DISCLAIMER: &str =
    "Heuristic estimate only; it does not prove a file is genuine lossless.";
pub const QUALITY_MAX_SCORE: u8 = 100;
pub const QUALITY_FORMAT_WEIGHT: u8 = 50;
pub const QUALITY_CONSISTENCY_WEIGHT: u8 = 15;
pub const QUALITY_AVAILABILITY_WEIGHT: u8 = 35;
pub const QUALITY_FREE_SLOT_WEIGHT: u8 = 15;
pub const QUALITY_QUEUE_WEIGHT: u8 = 10;
pub const QUALITY_SPEED_WEIGHT: u8 = 10;
pub const QUALITY_MAX_QUEUE: u32 = 10;
pub const QUALITY_UPLOAD_SPEED_REFERENCE: u32 = 1_000_000;
pub const QUALITY_MISSING_CONSISTENCY: u8 = 7;
const QUALITY_FORMAT_BITRATE_320: u8 = 42;
const QUALITY_FORMAT_BITRATE_256: u8 = 36;
const QUALITY_FORMAT_BITRATE_192: u8 = 24;
const QUALITY_FORMAT_BITRATE_OTHER: u8 = 10;
const QUALITY_FORMAT_BITRATE_UNKNOWN: u8 = 15;
pub const LOSSLESS_MIN_BITRATE_KBPS: u32 = 400;
pub const LOSSLESS_MAX_BITRATE_KBPS: u32 = 25_000;
pub const LOSSLESS_FORMATS: &[&str] = &[
    "flac", "wav", "wave", "aiff", "aif", "aifc", "ape", "alac", "wv", "wavpack", "tta", "tak",
    "dsf", "dff", "shn", "pcm",
];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct QualitySignals<'a> {
    pub path: &'a str,
    pub format: Option<&'a str>,
    pub bitrate: Option<u32>,
    pub size: u64,
    pub duration: Option<u32>,
    pub free_slot: bool,
    pub queue_length: u32,
    pub upload_speed: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QualityScore {
    pub total: u8,
    pub format_bitrate: u8,
    pub consistency: u8,
    pub availability: u8,
    pub free_slot: u8,
    pub queue: u8,
    pub upload_speed: u8,
    pub inconsistent: bool,
    pub warning: Option<String>,
}

impl QualityScore {
    pub fn compute(signals: &QualitySignals<'_>) -> Self {
        compute_quality_score(signals)
    }

    pub fn disclaimer(&self) -> &'static str {
        QUALITY_DISCLAIMER
    }

    pub fn tooltip(&self) -> String {
        let mut text = format!(
            "{QUALITY_DISCLAIMER} Format/bitrate: {}/{}; consistency: {}/{}; \
             availability: {}/{} (free slot {}, queue {}, upload speed {}).",
            self.format_bitrate,
            QUALITY_FORMAT_WEIGHT,
            self.consistency,
            QUALITY_CONSISTENCY_WEIGHT,
            self.availability,
            QUALITY_AVAILABILITY_WEIGHT,
            self.free_slot,
            self.queue,
            self.upload_speed
        );
        if let Some(warning) = &self.warning {
            text.push_str(" Warning: ");
            text.push_str(warning);
        }
        text
    }
}

impl SearchResultItem {
    pub fn quality_signals(&self) -> QualitySignals<'_> {
        QualitySignals {
            path: &self.path,
            format: self.format.as_deref(),
            bitrate: self.bitrate,
            size: self.size,
            duration: self.duration,
            free_slot: self.free_slot,
            queue_length: self.queue_length,
            upload_speed: self.upload_speed,
        }
    }

    pub fn quality_score(&self) -> QualityScore {
        compute_quality_score(&self.quality_signals())
    }
}

fn path_tokens(path: &str) -> impl Iterator<Item = &str> {
    path.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|token| !token.is_empty())
}

fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

fn path_extension(path: &str) -> Option<&str> {
    let name = file_name(path);
    let (_, extension) = name.rsplit_once('.')?;
    if extension.is_empty() {
        None
    } else {
        Some(extension)
    }
}

pub fn has_v0_marker(path: &str) -> bool {
    path_tokens(path).any(|token| token.eq_ignore_ascii_case("v0"))
}

pub fn is_lossless(format: Option<&str>, path: &str) -> bool {
    let format_match = format
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| value.trim_start_matches('.'))
        .is_some_and(|value| {
            LOSSLESS_FORMATS
                .iter()
                .any(|candidate| value.eq_ignore_ascii_case(candidate))
        });
    if format_match {
        return true;
    }
    if let Some(extension) = path_extension(path)
        && LOSSLESS_FORMATS
            .iter()
            .any(|candidate| extension.eq_ignore_ascii_case(candidate))
    {
        return true;
    }
    path_tokens(file_name(path)).any(|token| {
        LOSSLESS_FORMATS
            .iter()
            .any(|candidate| token.eq_ignore_ascii_case(candidate))
    })
}

fn format_bitrate_score(signals: &QualitySignals<'_>, lossless: bool) -> u8 {
    if lossless {
        return QUALITY_FORMAT_WEIGHT;
    }
    match signals.bitrate {
        Some(bitrate) if bitrate >= 320 => QUALITY_FORMAT_BITRATE_320,
        Some(bitrate) if bitrate >= 256 => QUALITY_FORMAT_BITRATE_256,
        Some(bitrate) if bitrate >= 192 => QUALITY_FORMAT_BITRATE_192,
        Some(0) | None => {
            if has_v0_marker(signals.path) {
                QUALITY_FORMAT_BITRATE_256
            } else {
                QUALITY_FORMAT_BITRATE_UNKNOWN
            }
        }
        Some(_) => QUALITY_FORMAT_BITRATE_OTHER,
    }
}

fn consistency_score(signals: &QualitySignals<'_>, lossless: bool) -> (u8, bool, Option<String>) {
    let Some(duration) = signals.duration.filter(|duration| *duration > 0) else {
        return (QUALITY_MISSING_CONSISTENCY, false, None);
    };
    if signals.size == 0 {
        return (QUALITY_MISSING_CONSISTENCY, false, None);
    }
    if lossless {
        let bps = (signals.size as u128 * 8) / duration as u128;
        let min_bps = LOSSLESS_MIN_BITRATE_KBPS as u128 * 1000;
        let max_bps = LOSSLESS_MAX_BITRATE_KBPS as u128 * 1000;
        if (min_bps..=max_bps).contains(&bps) {
            return (QUALITY_CONSISTENCY_WEIGHT, false, None);
        }
        return (
            0,
            true,
            Some("file size is implausible for a lossless duration".to_owned()),
        );
    }
    let Some(bitrate) = signals.bitrate.filter(|bitrate| *bitrate > 0) else {
        return (QUALITY_MISSING_CONSISTENCY, false, None);
    };
    let actual_scaled = signals.size as u128 * 8 * 10;
    let advertised = bitrate as u128 * 1000;
    let lower = advertised * duration as u128 * 9;
    let upper = advertised * duration as u128 * 11;
    if actual_scaled >= lower && actual_scaled <= upper {
        (QUALITY_CONSISTENCY_WEIGHT, false, None)
    } else {
        (
            0,
            true,
            Some("file size does not match advertised bitrate".to_owned()),
        )
    }
}

fn availability_score(signals: &QualitySignals<'_>) -> (u8, u8, u8, u8) {
    let free_slot = if signals.free_slot {
        QUALITY_FREE_SLOT_WEIGHT
    } else {
        0
    };
    let queue = if signals.queue_length >= QUALITY_MAX_QUEUE {
        0
    } else {
        QUALITY_QUEUE_WEIGHT - signals.queue_length as u8
    };
    let reference = u64::from(QUALITY_UPLOAD_SPEED_REFERENCE);
    let speed = (u64::from(signals.upload_speed).min(reference) * u64::from(QUALITY_SPEED_WEIGHT)
        / reference) as u8;
    let total = free_slot + queue + speed;
    (total, free_slot, queue, speed)
}

pub fn compute_quality_score(signals: &QualitySignals<'_>) -> QualityScore {
    let lossless = is_lossless(signals.format, signals.path);
    let format_bitrate = format_bitrate_score(signals, lossless);
    let (consistency, inconsistent, warning) = consistency_score(signals, lossless);
    let (availability, free_slot, queue, upload_speed) = availability_score(signals);
    let total = (format_bitrate + consistency + availability).min(QUALITY_MAX_SCORE);
    QualityScore {
        total,
        format_bitrate,
        consistency,
        availability,
        free_slot,
        queue,
        upload_speed,
        inconsistent,
        warning,
    }
}
