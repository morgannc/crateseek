const MIN_BPM: f64 = 70.0;
const MAX_BPM: f64 = 180.0;
const MIN_CONFIDENCE: f32 = 0.25;
const ENVELOPE_HOP_SECONDS: f64 = 0.005;
const ENVELOPE_WINDOW_SECONDS: f64 = 0.020;
const DOUBLE_TEMPO_RATIO: f32 = 0.5;

pub(crate) fn analyze_bpm(samples: &[f32], sample_rate: u32) -> (Option<f64>, f32) {
    let (onset, hop_seconds) = onset_envelope(samples, sample_rate);
    if onset.len() < 16 || hop_seconds <= 0.0 {
        return (None, 0.0);
    }
    let lag_max = (60.0 / (MIN_BPM * hop_seconds)).ceil() as usize + 2;
    let max_lag = lag_max.min(onset.len() - 1);
    if max_lag < 3 {
        return (None, 0.0);
    }
    let autocorr = autocorrelation(&onset, max_lag);
    let at_lag = |bpm: f64| -> f32 {
        let lag = 60.0 / (bpm * hop_seconds);
        if lag <= 0.0 || lag >= (autocorr.len() - 1) as f64 {
            return 0.0;
        }
        let low = lag.floor() as usize;
        let frac = (lag - low as f64) as f32;
        let a = autocorr[low];
        let b = autocorr.get(low + 1).copied().unwrap_or(a);
        a + (b - a) * frac
    };
    let mut best_bpm = MIN_BPM;
    let mut best_score = -1.0f32;
    let steps = ((MAX_BPM - MIN_BPM) / 0.05).round() as usize;
    for step in 0..=steps {
        let bpm = MIN_BPM + step as f64 * 0.05;
        let score = at_lag(bpm);
        if score > best_score {
            best_score = score;
            best_bpm = bpm;
        }
    }
    let mut bpm = best_bpm;
    let mut score = best_score;
    let doubled = bpm * 2.0;
    if doubled <= MAX_BPM {
        let faster_score = at_lag(doubled);
        if faster_score > 0.0 && faster_score >= score * DOUBLE_TEMPO_RATIO {
            bpm = doubled;
            score = faster_score;
        }
    }
    let confidence = score.clamp(0.0, 1.0);
    if confidence < MIN_CONFIDENCE {
        (None, confidence)
    } else {
        (Some(bpm), confidence)
    }
}

fn onset_envelope(samples: &[f32], sample_rate: u32) -> (Vec<f32>, f64) {
    if samples.is_empty() || sample_rate == 0 {
        return (Vec::new(), 0.0);
    }
    let hop = ((sample_rate as f64 * ENVELOPE_HOP_SECONDS).round() as usize).max(1);
    let window = ((sample_rate as f64 * ENVELOPE_WINDOW_SECONDS).round() as usize).max(hop);
    let frames = if samples.len() < window {
        1
    } else {
        (samples.len() - window) / hop + 1
    };
    let mut rms = Vec::with_capacity(frames);
    for frame in 0..frames {
        let start = frame.saturating_mul(hop);
        let end = start.saturating_add(window).min(samples.len());
        if start >= end {
            rms.push(0.0);
            continue;
        }
        let sum = samples[start..end]
            .iter()
            .map(|&s| if s.is_finite() { s * s } else { 0.0 })
            .sum::<f32>();
        rms.push((sum / (end - start) as f32).sqrt());
    }
    let peak = rms.iter().copied().fold(0.0f32, f32::max);
    if peak < 1e-5 {
        return (Vec::new(), hop as f64 / sample_rate as f64);
    }
    let mut onset = Vec::with_capacity(frames);
    let mut previous = 0.0f32;
    for value in rms {
        let normalized = value / peak;
        onset.push((normalized - previous).max(0.0));
        previous = normalized;
    }
    (onset, hop as f64 / sample_rate as f64)
}

fn autocorrelation(onset: &[f32], max_lag: usize) -> Vec<f32> {
    let len = onset.len();
    let mut result = vec![0.0f32; max_lag + 1];
    for (lag, slot) in result.iter_mut().enumerate() {
        if lag >= len {
            break;
        }
        let mut dot = 0.0f32;
        let mut left = 0.0f32;
        let mut right = 0.0f32;
        for i in 0..(len - lag) {
            let a = onset[i];
            let b = onset[i + lag];
            dot += a * b;
            left += a * a;
            right += b * b;
        }
        let denom = (left * right).sqrt();
        if denom > 1e-12 {
            *slot = (dot / denom).clamp(0.0, 1.0);
        }
    }
    result
}
