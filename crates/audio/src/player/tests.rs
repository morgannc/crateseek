use super::*;
use std::sync::{Arc, Mutex};

mod extra;

#[derive(Default)]
struct FakeState {
    loads: usize,
    plays: usize,
    pauses: usize,
    stops: usize,
    seeks: Vec<u64>,
    volume: f32,
    duration: Option<u64>,
    position: u64,
    finished: bool,
    playing: bool,
    fail_load: Option<AudioError>,
    fail_play: Option<AudioError>,
    fail_seek: Option<AudioError>,
    fail_stop: Option<AudioError>,
    last_max_duration: Option<Option<u64>>,
}

struct FakeBackend {
    state: Arc<Mutex<FakeState>>,
}

impl FakeBackend {
    fn new() -> (Box<Self>, Arc<Mutex<FakeState>>) {
        let state = Arc::new(Mutex::new(FakeState::default()));
        (
            Box::new(Self {
                state: Arc::clone(&state),
            }),
            state,
        )
    }
}

impl PlaybackBackend for FakeBackend {
    fn load(
        &mut self,
        _source: &TrackSource,
        max_duration_ms: Option<u64>,
    ) -> Result<Option<u64>, AudioError> {
        let mut state = self.state.lock().expect("fake lock");
        state.loads += 1;
        state.last_max_duration = Some(max_duration_ms);
        if let Some(err) = state.fail_load.clone() {
            return Err(err);
        }
        state.position = 0;
        state.finished = false;
        state.playing = false;
        Ok(state.duration)
    }

    fn play(&mut self) -> Result<(), AudioError> {
        let mut state = self.state.lock().expect("fake lock");
        if let Some(err) = state.fail_play.clone() {
            return Err(err);
        }
        state.plays += 1;
        state.playing = true;
        Ok(())
    }

    fn pause(&mut self) -> Result<(), AudioError> {
        let mut state = self.state.lock().expect("fake lock");
        state.pauses += 1;
        state.playing = false;
        Ok(())
    }

    fn stop(&mut self) -> Result<(), AudioError> {
        let mut state = self.state.lock().expect("fake lock");
        state.stops += 1;
        if let Some(err) = state.fail_stop.clone() {
            return Err(err);
        }
        state.playing = false;
        state.finished = false;
        state.position = 0;
        Ok(())
    }

    fn seek(&mut self, position_ms: u64) -> Result<(), AudioError> {
        let mut state = self.state.lock().expect("fake lock");
        if let Some(err) = state.fail_seek.clone() {
            return Err(err);
        }
        state.seeks.push(position_ms);
        state.position = position_ms;
        Ok(())
    }

    fn set_volume(&mut self, volume: f32) {
        self.state.lock().expect("fake lock").volume = volume;
    }

    fn position_ms(&self) -> u64 {
        self.state.lock().expect("fake lock").position
    }

    fn is_finished(&self) -> bool {
        self.state.lock().expect("fake lock").finished
    }
}

fn track(id: &str, duration_ms: Option<u64>, is_preview: bool) -> PlayerTrack {
    PlayerTrack {
        id: id.to_string(),
        title: format!("Title {id}"),
        artist: "Artist".to_string(),
        source: TrackSource::Bytes(vec![1, 2, 3]),
        duration_ms,
        is_preview,
    }
}

fn with_fake() -> (Player, Arc<Mutex<FakeState>>) {
    let (backend, state) = FakeBackend::new();
    (Player::with_backend(backend), state)
}

#[test]
fn queue_set_enqueue_next_previous_stop() {
    let (mut player, fake) = with_fake();
    player
        .set_queue(vec![
            track("a", Some(1000), false),
            track("b", Some(2000), false),
            track("c", Some(3000), false),
        ])
        .expect("set queue");
    let state = player.state();
    assert_eq!(state.queue.len(), 3);
    assert_eq!(state.current_index, Some(0));
    assert_eq!(state.current.as_ref().map(|t| t.id.as_str()), Some("a"));
    assert_eq!(state.duration_ms, Some(1000));
    assert!(!state.playing);
    assert_eq!(fake.lock().expect("fake").loads, 1);
    assert_eq!(fake.lock().expect("fake").plays, 0);

    player.play().expect("play");
    assert!(player.state().playing);
    assert_eq!(fake.lock().expect("fake").plays, 1);

    player.next().expect("next");
    let state = player.state();
    assert_eq!(state.current_index, Some(1));
    assert_eq!(state.current.as_ref().map(|t| t.id.as_str()), Some("b"));
    assert!(state.playing);

    player.next().expect("next");
    assert_eq!(player.state().current_index, Some(2));

    player.previous().expect("previous");
    assert_eq!(player.state().current_index, Some(1));

    player.pause().expect("pause");
    assert!(!player.state().playing);
    player.resume().expect("resume");
    assert!(player.state().playing);

    player.stop().expect("stop");
    let state = player.state();
    assert!(!state.playing);
    assert_eq!(state.position_ms, 0);
    assert_eq!(state.current_index, Some(1));
    assert!(fake.lock().expect("fake").stops >= 1);

    player.next().expect("next");
    player.next().expect("next at end");
    assert!(player.is_finished());
    assert!(!player.state().playing);
}

#[test]
fn enqueue_appends_and_selects_first_when_empty() {
    let (mut player, fake) = with_fake();
    player
        .enqueue(track("a", Some(1000), false))
        .expect("enqueue");
    assert_eq!(player.state().current_index, Some(0));
    assert_eq!(fake.lock().expect("fake").loads, 1);
    player
        .enqueue(track("b", Some(1000), false))
        .expect("enqueue");
    let state = player.state();
    assert_eq!(state.queue.len(), 2);
    assert_eq!(state.current_index, Some(0));
    assert_eq!(fake.lock().expect("fake").loads, 1);
}

#[test]
fn set_queue_truncates_at_limit() {
    let (mut player, _) = with_fake();
    let tracks = (0..MAX_QUEUE_LEN + 5)
        .map(|id| track(&id.to_string(), Some(1000), false))
        .collect();
    player.set_queue(tracks).expect("set queue");
    assert_eq!(player.state().queue.len(), MAX_QUEUE_LEN);
}

#[test]
fn seek_clamps_and_preview_is_capped_at_30s() {
    let (mut player, fake) = with_fake();
    fake.lock().expect("fake").duration = Some(60_000);
    player
        .set_queue(vec![track("preview", Some(60_000), true)])
        .expect("set queue");
    let state = player.state();
    assert_eq!(state.duration_ms, Some(PREVIEW_MAX_MS));
    assert_eq!(
        fake.lock().expect("fake").last_max_duration,
        Some(Some(PREVIEW_MAX_MS))
    );
    player.play().expect("play");
    player.seek(45_000).expect("seek past cap");
    let state = player.state();
    assert_eq!(state.position_ms, PREVIEW_MAX_MS);
    assert_eq!(fake.lock().expect("fake").seeks.last(), Some(&30_000));

    player.seek(12_345).expect("seek");
    assert_eq!(player.state().position_ms, 12_345);
}

#[test]
fn preview_without_duration_caps_at_30s_and_short_preview_keeps_duration() {
    let (mut player, _) = with_fake();
    player
        .set_queue(vec![track("unknown", None, true)])
        .expect("set queue");
    assert_eq!(player.state().duration_ms, Some(PREVIEW_MAX_MS));

    player
        .set_queue(vec![track("short", Some(12_000), true)])
        .expect("set queue");
    assert_eq!(player.state().duration_ms, Some(12_000));
}

#[test]
fn seek_clamps_to_local_duration() {
    let (mut player, fake) = with_fake();
    fake.lock().expect("fake").duration = Some(5_000);
    player
        .set_queue(vec![track("local", Some(5_000), false)])
        .expect("set queue");
    player.seek(99_999).expect("seek");
    assert_eq!(player.state().position_ms, 5_000);
    assert_eq!(fake.lock().expect("fake").seeks.last(), Some(&5_000));
}

#[test]
fn volume_is_clamped() {
    let (mut player, fake) = with_fake();
    player.set_volume(-1.0);
    assert_eq!(player.state().volume, 0.0);
    assert_eq!(fake.lock().expect("fake").volume, 0.0);
    player.set_volume(2.5);
    assert_eq!(player.state().volume, 1.0);
    assert_eq!(fake.lock().expect("fake").volume, 1.0);
    player.set_volume(0.35);
    assert_eq!(player.state().volume, 0.35);
    player.set_volume(f32::NAN);
    assert_eq!(player.state().volume, 0.0);
    player.set_volume(f32::INFINITY);
    assert_eq!(player.state().volume, 1.0);
    player.set_volume(f32::NEG_INFINITY);
    assert_eq!(player.state().volume, 0.0);
}

#[test]
fn auto_advances_at_track_end_and_on_backend_finish() {
    let (mut player, fake) = with_fake();
    player
        .set_queue(vec![
            track("a", Some(1000), false),
            track("b", Some(2000), false),
            track("c", Some(3000), false),
        ])
        .expect("set queue");
    player.play().expect("play");

    fake.lock().expect("fake").position = 1000;
    let state = player.state();
    assert_eq!(state.current_index, Some(1));
    assert_eq!(state.current.as_ref().map(|t| t.id.as_str()), Some("b"));
    assert!(state.playing);
    assert_eq!(state.position_ms, 0);

    fake.lock().expect("fake").finished = true;
    let state = player.state();
    assert_eq!(state.current_index, Some(2));
    assert!(state.playing);

    fake.lock().expect("fake").position = 3000;
    let state = player.state();
    assert_eq!(state.current_index, Some(2));
    assert!(!state.playing);
    assert_eq!(state.position_ms, 3000);
    assert!(player.is_finished());
    assert!(player.state().error.is_none());
}

#[test]
fn load_error_is_reported_and_play_retries() {
    let (mut player, fake) = with_fake();
    fake.lock().expect("fake").fail_load = Some(AudioError::OutputUnavailable("no device".into()));
    let err = player
        .set_queue(vec![track("a", Some(3000), false)])
        .expect_err("load should fail");
    assert!(matches!(err, AudioError::OutputUnavailable(_)));
    let state = player.state();
    assert_eq!(state.current_index, Some(0));
    assert_eq!(state.duration_ms, Some(3000));
    assert!(!state.playing);
    assert!(
        state
            .error
            .as_deref()
            .is_some_and(|e| e.contains("no device"))
    );

    assert!(player.play().is_err());
    assert!(!player.state().playing);
    fake.lock().expect("fake").fail_load = None;
    player.play().expect("play retry");
    let state = player.state();
    assert!(state.playing);
    assert!(state.error.is_none());
}

#[test]
fn playback_and_seek_errors_are_reported() {
    let (mut player, fake) = with_fake();
    player
        .set_queue(vec![track("a", Some(1000), false)])
        .expect("set queue");
    fake.lock().expect("fake").fail_play = Some(AudioError::Playback("device lost".into()));
    let err = player.play().expect_err("play should fail");
    assert!(matches!(err, AudioError::Playback(_)));
    let state = player.state();
    assert!(!state.playing);
    assert!(
        state
            .error
            .as_deref()
            .is_some_and(|e| e.contains("device lost"))
    );
    fake.lock().expect("fake").fail_play = None;
    player.play().expect("play");

    fake.lock().expect("fake").fail_seek = Some(AudioError::Seek("unsupported".into()));
    let err = player.seek(500).expect_err("seek should fail");
    assert!(matches!(err, AudioError::Seek(_)));
    assert!(player.state().error.is_some());
}
