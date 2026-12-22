use rustfft::FftPlanner;
use rustfft::num_complex::Complex;
use std::f64::consts::TAU;

const FFT_SIZE: usize = 8192;
const MIN_KEY_RATE: u32 = 8000;
const MIN_KEY_SAMPLES: usize = 1024;
const MIN_FREQ: f64 = 100.0;
const MAX_FREQ: f64 = 2000.0;
const MIN_CONFIDENCE: f32 = 0.25;
const MIN_CONCENTRATION: f64 = 0.12;

const MAJOR_PROFILE: [f64; 12] = [
    6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88,
];
const MINOR_PROFILE: [f64; 12] = [
    6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17,
];

pub(crate) fn analyze_key(samples: &[f32], sample_rate: u32) -> (Option<(usize, bool)>, f32) {
    if sample_rate < MIN_KEY_RATE || samples.len() < MIN_KEY_SAMPLES {
        return (None, 0.0);
    }
    let chroma = chroma_vector(samples, sample_rate);
    let total: f64 = chroma.iter().sum();
    if total <= 1e-9 {
        return (None, 0.0);
    }
    let max_bin = chroma.iter().copied().fold(0.0f64, f64::max);
    let concentration = max_bin / total;
    let mut best_score = f64::NEG_INFINITY;
    let mut second_score = f64::NEG_INFINITY;
    let mut best_pc = 0usize;
    let mut best_major = true;
    for pc in 0..12 {
        for major in [true, false] {
            let profile = if major {
                &MAJOR_PROFILE
            } else {
                &MINOR_PROFILE
            };
            let score = rotated_correlation(&chroma, profile, pc);
            if score > best_score {
                second_score = best_score;
                best_score = score;
                best_pc = pc;
                best_major = major;
            } else if score > second_score {
                second_score = score;
            }
        }
    }
    let margin = (best_score - second_score).max(0.0);
    let raw = (best_score.max(0.0) * 0.55 + margin * 1.2).clamp(0.0, 1.0);
    let tonal = ((concentration - 0.09) / 0.18).clamp(0.0, 1.0);
    let confidence = (raw * (0.25 + 0.75 * tonal)).clamp(0.0, 1.0) as f32;
    if confidence < MIN_CONFIDENCE || concentration < MIN_CONCENTRATION {
        (None, confidence)
    } else {
        (Some((best_pc, best_major)), confidence)
    }
}

fn chroma_vector(samples: &[f32], sample_rate: u32) -> [f64; 12] {
    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(FFT_SIZE);
    let window: Vec<f32> = (0..FFT_SIZE)
        .map(|i| {
            let phase = TAU as f32 * i as f32 / (FFT_SIZE - 1) as f32;
            0.5 - 0.5 * phase.cos()
        })
        .collect();
    let mut buffer = vec![Complex::new(0.0f32, 0.0f32); FFT_SIZE];
    let mut chroma = [0.0f64; 12];
    let hop = FFT_SIZE / 2;
    let bin_hz = sample_rate as f64 / FFT_SIZE as f64;
    let min_bin = ((MIN_FREQ / bin_hz).ceil() as usize).max(1);
    let max_bin = ((MAX_FREQ / bin_hz).floor() as usize).min(FFT_SIZE / 2);
    let mut start = 0usize;
    while start < samples.len() {
        let mut energy = 0.0f32;
        for i in 0..FFT_SIZE {
            let sample = samples.get(start + i).copied().unwrap_or(0.0);
            let sample = if sample.is_finite() { sample } else { 0.0 };
            energy += sample * sample;
            buffer[i] = Complex::new(sample * window[i], 0.0);
        }
        if energy > 1e-9 {
            fft.process(&mut buffer);
            for (bin, value) in buffer.iter().enumerate().take(max_bin + 1).skip(min_bin) {
                let freq = bin as f64 * bin_hz;
                let magnitude = value.norm() as f64;
                if magnitude <= 0.0 {
                    continue;
                }
                let midi = 69.0 + 12.0 * (freq / 440.0).log2();
                let pc = midi.round().rem_euclid(12.0) as usize;
                chroma[pc.min(11)] += magnitude;
            }
        }
        if start + FFT_SIZE >= samples.len() {
            break;
        }
        start += hop;
    }
    chroma
}

fn rotated_correlation(chroma: &[f64; 12], profile: &[f64; 12], tonic: usize) -> f64 {
    let mut rotated = [0.0f64; 12];
    for i in 0..12 {
        rotated[i] = profile[(i + 12 - tonic % 12) % 12];
    }
    pearson(chroma, &rotated)
}

fn pearson(a: &[f64; 12], b: &[f64; 12]) -> f64 {
    let mean_a = a.iter().sum::<f64>() / 12.0;
    let mean_b = b.iter().sum::<f64>() / 12.0;
    let mut numerator = 0.0f64;
    let mut denom_a = 0.0f64;
    let mut denom_b = 0.0f64;
    for i in 0..12 {
        let x = a[i] - mean_a;
        let y = b[i] - mean_b;
        numerator += x * y;
        denom_a += x * x;
        denom_b += y * y;
    }
    let denom = (denom_a * denom_b).sqrt();
    if denom <= 1e-12 {
        0.0
    } else {
        (numerator / denom).clamp(-1.0, 1.0)
    }
}
