use super::{analyze_samples, camelot_notation, normalize_musical_key};
use crate::analysis::{analyze_file, analyze_file_cancellable};
use std::f64::consts::TAU;
use std::io::Write;
use std::path::Path;
use std::sync::atomic::AtomicBool;

fn click_track(bpm: f64, sample_rate: u32, seconds: f64) -> Vec<f32> {
    let len = (sample_rate as f64 * seconds) as usize;
    let mut samples = vec![0.0f32; len];
    let period = 60.0 / bpm;
    let burst_len = (sample_rate as f64 * 0.004) as usize;
    let mut time = 0.0f64;
    while time < seconds {
        let start = (time * sample_rate as f64) as usize;
        for i in 0..burst_len {
            let Some(sample) = samples.get_mut(start + i) else {
                break;
            };
            let t = i as f64 / sample_rate as f64;
            let envelope = 1.0 - i as f64 / burst_len as f64;
            *sample += (TAU * 1000.0 * t).sin() as f32 * envelope as f32 * 0.8;
        }
        time += period;
    }
    samples
}

fn noise_signal(sample_rate: u32, seconds: f64, seed: u32) -> Vec<f32> {
    let len = (sample_rate as f64 * seconds) as usize;
    let mut state = seed.max(1);
    let mut samples = Vec::with_capacity(len);
    for _ in 0..len {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        let value = (state as f32 / u32::MAX as f32) * 2.0 - 1.0;
        samples.push(value * 0.3);
    }
    samples
}

fn midi_to_freq(midi: i32) -> f64 {
    440.0 * 2.0f64.powf((midi as f64 - 69.0) / 12.0)
}

fn add_tone(
    samples: &mut [f32],
    start: usize,
    end: usize,
    freq: f64,
    sample_rate: u32,
    amplitude: f32,
) {
    let len = end
        .saturating_sub(start)
        .min(samples.len().saturating_sub(start));
    if len == 0 {
        return;
    }
    let fade = (sample_rate as usize / 100).max(1).min(len / 2).max(1);
    for i in 0..len {
        let envelope = if i < fade {
            i as f32 / fade as f32
        } else if len - i < fade {
            (len - i) as f32 / fade as f32
        } else {
            1.0
        };
        let t = i as f64 / sample_rate as f64;
        samples[start + i] += (TAU * freq * t).sin() as f32 * amplitude * envelope;
    }
}

fn progression_signal(tonic_pc: usize, major: bool, sample_rate: u32) -> Vec<f32> {
    let len = (sample_rate as f64 * 4.0) as usize;
    let mut samples = vec![0.0f32; len];
    let root = 60 + tonic_pc as i32;
    let degrees: &[(i32, bool)] = if major {
        &[(0, true), (5, true), (7, true), (0, true)]
    } else {
        &[(0, false), (5, false), (7, false), (0, false)]
    };
    let chord_len = len / degrees.len();
    for (index, &(offset, chord_major)) in degrees.iter().enumerate() {
        let intervals: [i32; 3] = if chord_major { [0, 4, 7] } else { [0, 3, 7] };
        let start = index * chord_len;
        let end = (start + chord_len).min(len);
        for interval in intervals {
            let freq = midi_to_freq(root + offset + interval);
            add_tone(&mut samples, start, end, freq, sample_rate, 0.22);
        }
    }
    samples
}

#[test]
fn key_notation_covers_all_24_keys() {
    let majors = [
        ("C", "8B"),
        ("Db", "3B"),
        ("D", "10B"),
        ("Eb", "5B"),
        ("E", "12B"),
        ("F", "7B"),
        ("F#", "2B"),
        ("G", "9B"),
        ("Ab", "4B"),
        ("A", "11B"),
        ("Bb", "6B"),
        ("B", "1B"),
    ];
    for (name, camelot) in majors {
        let musical = format!("{name} major");
        assert_eq!(
            normalize_musical_key(&musical).as_deref(),
            Some(musical.as_str())
        );
        assert_eq!(camelot_notation(&musical).as_deref(), Some(camelot));
        assert_eq!(
            normalize_musical_key(camelot).as_deref(),
            Some(musical.as_str())
        );
    }
    let minors = [
        ("C", "5A"),
        ("C#", "12A"),
        ("D", "7A"),
        ("Eb", "2A"),
        ("E", "9A"),
        ("F", "4A"),
        ("F#", "11A"),
        ("G", "6A"),
        ("G#", "1A"),
        ("A", "8A"),
        ("Bb", "3A"),
        ("B", "10A"),
    ];
    for (name, camelot) in minors {
        let musical = format!("{name} minor");
        assert_eq!(
            normalize_musical_key(&musical).as_deref(),
            Some(musical.as_str())
        );
        assert_eq!(camelot_notation(&musical).as_deref(), Some(camelot));
        assert_eq!(
            normalize_musical_key(camelot).as_deref(),
            Some(musical.as_str())
        );
    }
}

#[test]
fn key_notation_handles_aliases_and_enharmonics() {
    assert_eq!(normalize_musical_key("Am").as_deref(), Some("A minor"));
    assert_eq!(normalize_musical_key("F#m").as_deref(), Some("F# minor"));
    assert_eq!(normalize_musical_key("Bbm").as_deref(), Some("Bb minor"));
    assert_eq!(normalize_musical_key("C").as_deref(), Some("C major"));
    assert_eq!(normalize_musical_key("c major").as_deref(), Some("C major"));
    assert_eq!(
        normalize_musical_key("C# major").as_deref(),
        Some("Db major")
    );
    assert_eq!(
        normalize_musical_key("Ab minor").as_deref(),
        Some("G# minor")
    );
    assert_eq!(normalize_musical_key("F♯m").as_deref(), Some("F# minor"));
    assert_eq!(
        normalize_musical_key("D♭ major").as_deref(),
        Some("Db major")
    );
    assert_eq!(normalize_musical_key("8B").as_deref(), Some("C major"));
    assert_eq!(normalize_musical_key("8a").as_deref(), Some("A minor"));
    assert_eq!(camelot_notation("8a").as_deref(), Some("8A"));
    assert_eq!(camelot_notation("C# major").as_deref(), Some("3B"));
    assert_eq!(camelot_notation("G#m").as_deref(), Some("1A"));
    assert_eq!(normalize_musical_key("8C"), None);
    assert_eq!(normalize_musical_key("13A"), None);
    assert_eq!(normalize_musical_key("H major"), None);
    assert_eq!(normalize_musical_key("Cmaj7"), None);
    assert_eq!(camelot_notation("not a key"), None);
}

#[test]
fn bpm_detects_click_tracks_within_one_bpm() {
    for bpm in [70.0, 90.0, 100.0, 120.0, 140.0, 160.0, 180.0] {
        let samples = click_track(bpm, 22050, 8.0);
        let analysis = analyze_samples(&samples, 22050);
        let detected = analysis.bpm.expect("detected bpm");
        assert!(
            (detected - bpm).abs() <= 1.0,
            "expected {bpm}, got {detected}"
        );
        assert!(analysis.bpm_confidence > 0.25);
        assert!(analysis.bpm_confidence <= 1.0);
    }
}

#[test]
fn bpm_distinguishes_70_140_and_180() {
    for bpm in [70.0, 140.0, 180.0] {
        let analysis = analyze_samples(&click_track(bpm, 22050, 8.0), 22050);
        let detected = analysis.bpm.expect("detected bpm");
        assert!((detected - bpm).abs() <= 1.0);
    }
}

#[test]
fn key_detects_generated_major_and_minor_progressions() {
    let cases = [
        ("C major", 0, true, "8B"),
        ("G major", 7, true, "9B"),
        ("F# major", 6, true, "2B"),
        ("Db major", 1, true, "3B"),
        ("A minor", 9, false, "8A"),
        ("E minor", 4, false, "9A"),
        ("F# minor", 6, false, "11A"),
        ("Eb minor", 3, false, "2A"),
    ];
    for (musical, tonic_pc, major, camelot) in cases {
        let samples = progression_signal(tonic_pc, major, 22050);
        let analysis = analyze_samples(&samples, 22050);
        let key = analysis.key.expect("detected key");
        assert_eq!(key.musical, musical);
        assert_eq!(key.camelot, camelot);
        assert!(analysis.key_confidence > 0.25);
        assert!(analysis.key_confidence <= 1.0);
    }
}

#[test]
fn silence_returns_no_analysis_and_zero_confidence() {
    let samples = vec![0.0f32; 22050 * 4];
    let analysis = analyze_samples(&samples, 22050);
    assert_eq!(analysis.bpm, None);
    assert_eq!(analysis.key, None);
    assert_eq!(analysis.bpm_confidence, 0.0);
    assert_eq!(analysis.key_confidence, 0.0);
}

#[test]
fn noise_has_none_or_low_confidence() {
    let samples = noise_signal(22050, 4.0, 0x1234_5678);
    let analysis = analyze_samples(&samples, 22050);
    assert!(analysis.bpm_confidence <= 0.25);
    assert!(analysis.bpm.is_none() || analysis.bpm_confidence <= 0.25);
    assert!(analysis.key_confidence <= 0.25);
    assert!(analysis.key.is_none() || analysis.key_confidence <= 0.25);
}

fn write_pcm_wav(path: &Path, samples: &[f32], sample_rate: u32) {
    let data_len = (samples.len() * 2) as u32;
    let mut file = std::fs::File::create(path).expect("create wav");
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
    for &sample in samples {
        let scaled = (sample.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
        file.write_all(&scaled.to_le_bytes()).expect("sample");
    }
}

#[test]
fn analyze_file_decodes_wav_click_track() {
    let dir = std::env::temp_dir().join(format!(
        "crateseek-audio-analysis-test-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("dir");
    let path = dir.join("clicks.wav");
    let samples = click_track(140.0, 22050, 6.0);
    write_pcm_wav(&path, &samples, 22050);
    let analysis = analyze_file(&path).expect("analyze file");
    let bpm = analysis.bpm.expect("detected bpm");
    assert!((bpm - 140.0).abs() <= 1.0, "got {bpm}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn analyze_file_errors_on_unreadable_or_unsupported_input() {
    assert!(analyze_file(Path::new("/nonexistent/file.mp3")).is_err());
    let dir = std::env::temp_dir().join(format!(
        "crateseek-audio-analysis-bad-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("dir");
    let path = dir.join("garbage.mp3");
    std::fs::write(&path, b"not audio data").expect("write");
    assert!(analyze_file(&path).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn analyze_file_cancellable_returns_none_when_canceled() {
    let dir = std::env::temp_dir().join(format!(
        "crateseek-audio-analysis-cancel-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("dir");
    let path = dir.join("small.wav");
    write_pcm_wav(&path, &[0.0f32; 800], 8000);
    let canceled = AtomicBool::new(true);
    let result = analyze_file_cancellable(&path, &canceled).expect("canceled result");
    assert!(result.is_none());
    let active = AtomicBool::new(false);
    let analysis = analyze_file_cancellable(&path, &active)
        .expect("active result")
        .expect("analysis present");
    assert_eq!(analysis.bpm, None);
    let _ = std::fs::remove_dir_all(&dir);
}
