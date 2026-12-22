use super::*;
use std::fs::File;
use std::io::Write;
use std::path::Path;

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
fn default_player_is_lazy_without_audio_device() {
    let mut player = Player::new();
    let state = player.state();
    assert!(state.queue.is_empty());
    assert!(state.current.is_none());
    assert!(!state.playing);
    assert_eq!(state.volume, 1.0);
    assert!(player.play().is_ok());
    assert!(player.pause().is_ok());
    assert!(player.stop().is_ok());
}

#[test]
fn default_player_reports_decode_error_without_output() {
    let mut player = Player::new();
    let mut bad = track("bad", None, false);
    bad.source = TrackSource::Bytes(vec![0, 1, 2, 3]);
    let err = player.set_queue(vec![bad]).expect_err("decode should fail");
    assert!(matches!(err, AudioError::Decode(_)));
    let state = player.state();
    assert!(!state.playing);
    assert!(state.error.is_some());
    assert!(player.play().is_err());
}

#[test]
fn local_duration_falls_back_to_probe_audio() {
    let (mut player, fake) = with_fake();
    let dir = std::env::temp_dir().join(format!(
        "crateseek-audio-player-test-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("dir");
    let path = dir.join("tone.wav");
    write_wav(&path, 8000, 8000);
    let mut local = track("local", None, false);
    local.source = TrackSource::Local(path);
    player.set_queue(vec![local]).expect("set queue");
    assert_eq!(player.state().duration_ms, Some(1000));
    assert_eq!(fake.lock().expect("fake").last_max_duration, Some(None));
    let _ = std::fs::remove_dir_all(&dir);
}
