use crate::AudioError;
use crate::analysis::{MAX_ANALYSIS_SECONDS, analyze_samples};
use std::fs::File;
use std::io::ErrorKind;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::DecoderOptions;
use symphonia::core::errors::Error;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

const RESAMPLE_TARGET_RATE: u32 = 22050;
const RESAMPLE_THRESHOLD_RATE: u32 = 44100;

fn is_canceled(cancel: Option<&AtomicBool>) -> bool {
    cancel.is_some_and(|flag| flag.load(Ordering::Relaxed))
}

pub fn analyze_file(path: &Path) -> Result<crate::AudioAnalysis, AudioError> {
    let (samples, rate) = decode_mono(path, None)?
        .ok_or_else(|| AudioError::Decode("no audio samples decoded".into()))?;
    analyze_decoded(samples, rate)
}

pub fn analyze_file_cancellable(
    path: &Path,
    cancel: &AtomicBool,
) -> Result<Option<crate::AudioAnalysis>, AudioError> {
    if is_canceled(Some(cancel)) {
        return Ok(None);
    }
    let Some((samples, rate)) = decode_mono(path, Some(cancel))? else {
        return Ok(None);
    };
    if is_canceled(Some(cancel)) {
        return Ok(None);
    }
    let analysis = analyze_decoded(samples, rate)?;
    if is_canceled(Some(cancel)) {
        return Ok(None);
    }
    Ok(Some(analysis))
}

fn analyze_decoded(samples: Vec<f32>, rate: u32) -> Result<crate::AudioAnalysis, AudioError> {
    if samples.is_empty() || rate == 0 {
        return Err(AudioError::Decode("no audio samples decoded".into()));
    }
    if rate > RESAMPLE_THRESHOLD_RATE {
        let resampled = resample_linear(&samples, rate, RESAMPLE_TARGET_RATE);
        return Ok(analyze_samples(&resampled, RESAMPLE_TARGET_RATE));
    }
    Ok(analyze_samples(&samples, rate))
}

fn decode_mono(
    path: &Path,
    cancel: Option<&AtomicBool>,
) -> Result<Option<(Vec<f32>, u32)>, AudioError> {
    let file = File::open(path).map_err(|_| AudioError::Decode("failed to open audio".into()))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|ext| ext.to_str()) {
        hint.with_extension(&ext.to_ascii_lowercase());
    }
    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|err| AudioError::Decode(format!("unsupported or unreadable audio: {err}")))?;
    let mut format = probed.format;
    let (track_id, codec_params) = {
        let track = format
            .default_track()
            .ok_or_else(|| AudioError::Decode("no audio track".into()))?;
        (track.id, track.codec_params.clone())
    };
    let mut decoder = symphonia::default::get_codecs()
        .make(&codec_params, &DecoderOptions::default())
        .map_err(|err| AudioError::Decode(format!("unsupported audio codec: {err}")))?;
    let mut sample_buf: Option<SampleBuffer<f32>> = None;
    let mut samples: Vec<f32> = Vec::new();
    let mut sample_rate = 0u32;
    let mut max_samples = usize::MAX;
    loop {
        if is_canceled(cancel) {
            return Ok(None);
        }
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(Error::IoError(err)) if err.kind() == ErrorKind::UnexpectedEof => break,
            Err(Error::ResetRequired) => break,
            Err(Error::IoError(_)) => break,
            Err(err) => {
                return Err(AudioError::Decode(format!(
                    "failed to read audio packet: {err}"
                )));
            }
        };
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(decoded) => decoded,
            Err(Error::DecodeError(_)) | Err(Error::IoError(_)) => continue,
            Err(Error::ResetRequired) => break,
            Err(err) => return Err(AudioError::Decode(format!("failed to decode audio: {err}"))),
        };
        let spec = *decoded.spec();
        if spec.rate == 0 {
            continue;
        }
        let channels = spec.channels.count();
        if channels == 0 {
            continue;
        }
        if sample_rate == 0 {
            sample_rate = spec.rate;
            max_samples = (spec.rate as usize).saturating_mul(MAX_ANALYSIS_SECONDS);
        }
        let frames = decoded.frames();
        let needed = frames.saturating_mul(channels);
        if needed == 0 {
            continue;
        }
        if sample_buf
            .as_ref()
            .is_none_or(|buf| buf.capacity() < needed)
        {
            sample_buf = Some(SampleBuffer::<f32>::new(frames as u64, spec));
        }
        let Some(buf) = sample_buf.as_mut() else {
            continue;
        };
        buf.copy_interleaved_ref(decoded);
        if samples.len() >= max_samples {
            break;
        }
        let remaining = max_samples - samples.len();
        for frame in buf.samples().chunks_exact(channels).take(remaining) {
            let sum: f32 = frame
                .iter()
                .map(|&sample| if sample.is_finite() { sample } else { 0.0 })
                .sum();
            samples.push(sum / channels as f32);
        }
    }
    if is_canceled(cancel) {
        return Ok(None);
    }
    if samples.is_empty() || sample_rate == 0 {
        return Err(AudioError::Decode("no audio samples decoded".into()));
    }
    Ok(Some((samples, sample_rate)))
}

fn resample_linear(samples: &[f32], from_rate: u32, to_rate: u32) -> Vec<f32> {
    if samples.is_empty() || from_rate == 0 || to_rate == 0 || from_rate == to_rate {
        return samples.to_vec();
    }
    let ratio = from_rate as f64 / to_rate as f64;
    let output_len = ((samples.len() as f64) / ratio).floor().max(1.0) as usize;
    let mut output = Vec::with_capacity(output_len);
    for i in 0..output_len {
        let position = i as f64 * ratio;
        let index = position.floor() as usize;
        let frac = (position - index as f64) as f32;
        let first = samples.get(index).copied().unwrap_or(0.0);
        let second = samples.get(index + 1).copied().unwrap_or(first);
        output.push(first + (second - first) * frac);
    }
    output
}
