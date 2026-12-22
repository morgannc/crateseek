use crate::probe_audio;

mod rodio_backend;
#[cfg(test)]
mod tests;
mod types;

pub use types::{
    AudioError, MAX_QUEUE_LEN, PREVIEW_MAX_MS, PlaybackBackend, PlayerState, PlayerTrack,
    TrackInfo, TrackSource,
};

pub struct Player {
    backend: Box<dyn PlaybackBackend>,
    queue: Vec<PlayerTrack>,
    current_index: Option<usize>,
    loaded: bool,
    playing: bool,
    position_ms: u64,
    duration_ms: Option<u64>,
    volume: f32,
    error: Option<String>,
    finished: bool,
}

impl Player {
    pub fn new() -> Self {
        Self::with_backend(Box::new(rodio_backend::RodioBackend::default()))
    }

    pub fn with_backend(mut backend: Box<dyn PlaybackBackend>) -> Self {
        backend.set_volume(1.0);
        Self {
            backend,
            queue: Vec::new(),
            current_index: None,
            loaded: false,
            playing: false,
            position_ms: 0,
            duration_ms: None,
            volume: 1.0,
            error: None,
            finished: false,
        }
    }

    pub fn set_queue(&mut self, mut tracks: Vec<PlayerTrack>) -> Result<(), AudioError> {
        self.error = None;
        tracks.truncate(MAX_QUEUE_LEN);
        self.queue = tracks;
        self.current_index = None;
        self.loaded = false;
        self.playing = false;
        self.position_ms = 0;
        self.duration_ms = None;
        self.finished = false;
        if let Err(err) = self.backend.stop() {
            self.error = Some(err.to_string());
        }
        if self.queue.is_empty() {
            return Ok(());
        }
        self.load_index(0, false)
    }

    pub fn enqueue(&mut self, track: PlayerTrack) -> Result<(), AudioError> {
        if self.queue.len() >= MAX_QUEUE_LEN {
            let err = AudioError::QueueFull;
            self.error = Some(err.to_string());
            return Err(err);
        }
        let was_empty = self.queue.is_empty();
        self.queue.push(track);
        if was_empty {
            self.error = None;
            self.load_index(0, false)
        } else {
            Ok(())
        }
    }

    pub fn play(&mut self) -> Result<(), AudioError> {
        self.error = None;
        if self.queue.is_empty() {
            return Ok(());
        }
        if self.playing {
            return Ok(());
        }
        let index = match self.current_index {
            Some(index) => index,
            None => return self.load_index(0, true),
        };
        if self.loaded && !self.finished {
            self.start_backend()
        } else {
            self.load_index(index, true)
        }
    }

    pub fn pause(&mut self) -> Result<(), AudioError> {
        self.error = None;
        if !self.playing {
            return Ok(());
        }
        match self.backend.pause() {
            Ok(()) => {
                self.playing = false;
                self.sync_position();
                Ok(())
            }
            Err(err) => {
                self.record_error(&err);
                Err(err)
            }
        }
    }

    pub fn resume(&mut self) -> Result<(), AudioError> {
        if self.queue.is_empty() {
            return Ok(());
        }
        if self.playing {
            return Ok(());
        }
        if !self.loaded || self.finished {
            return self.play();
        }
        self.error = None;
        self.start_backend()
    }

    pub fn toggle(&mut self) -> Result<(), AudioError> {
        if self.playing {
            self.pause()
        } else {
            self.resume()
        }
    }

    pub fn stop(&mut self) -> Result<(), AudioError> {
        self.error = None;
        self.playing = false;
        self.loaded = false;
        self.position_ms = 0;
        self.finished = false;
        match self.backend.stop() {
            Ok(()) => Ok(()),
            Err(err) => {
                self.record_error(&err);
                Err(err)
            }
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> Result<(), AudioError> {
        self.error = None;
        if self.queue.is_empty() {
            return Ok(());
        }
        let auto_play = self.playing;
        let current = match self.current_index {
            Some(index) => index,
            None => return self.load_index(0, auto_play),
        };
        let next = current.saturating_add(1);
        if next < self.queue.len() {
            self.load_index(next, auto_play)
        } else {
            self.playing = false;
            self.loaded = false;
            self.position_ms = 0;
            self.finished = true;
            match self.backend.stop() {
                Ok(()) => Ok(()),
                Err(err) => {
                    self.record_error(&err);
                    Err(err)
                }
            }
        }
    }

    pub fn previous(&mut self) -> Result<(), AudioError> {
        self.error = None;
        if self.queue.is_empty() {
            return Ok(());
        }
        let auto_play = self.playing;
        let current = match self.current_index {
            Some(index) => index,
            None => return self.load_index(0, auto_play),
        };
        self.load_index(current.saturating_sub(1), auto_play)
    }

    pub fn seek(&mut self, position_ms: u64) -> Result<(), AudioError> {
        self.error = None;
        let index = match self.current_index {
            Some(index) => index,
            None => return Ok(()),
        };
        let target = self.clamp_position(position_ms);
        if !self.loaded {
            self.load_index(index, false)?;
        }
        match self.backend.seek(target) {
            Ok(()) => {
                self.position_ms = target;
                self.finished = false;
                Ok(())
            }
            Err(err) => {
                self.record_error(&err);
                Err(err)
            }
        }
    }

    pub fn set_volume(&mut self, volume: f32) {
        let clamped = if volume.is_nan() {
            0.0
        } else {
            volume.clamp(0.0, 1.0)
        };
        self.volume = clamped;
        self.backend.set_volume(clamped);
    }

    pub fn is_finished(&self) -> bool {
        self.finished
    }

    pub fn tick(&mut self) {
        self.refresh();
    }

    pub fn state(&mut self) -> PlayerState {
        self.refresh();
        PlayerState {
            queue: self.queue.iter().map(TrackInfo::from).collect(),
            current_index: self.current_index,
            current: self.current_track().map(TrackInfo::from),
            playing: self.playing,
            position_ms: self.position_ms,
            duration_ms: self.current_duration(),
            volume: self.volume,
            error: self.error.clone(),
        }
    }

    fn current_track(&self) -> Option<&PlayerTrack> {
        self.current_index.and_then(|index| self.queue.get(index))
    }

    fn current_duration(&self) -> Option<u64> {
        let track = self.current_track()?;
        self.cap_duration(track.is_preview, self.duration_ms)
    }

    fn current_limit_ms(&self) -> Option<u64> {
        self.current_track()?;
        self.current_duration()
    }

    fn clamp_position(&self, position_ms: u64) -> u64 {
        match self.current_limit_ms() {
            Some(limit) => position_ms.min(limit),
            None => position_ms,
        }
    }

    fn fallback_duration(track: &PlayerTrack) -> Option<u64> {
        if track.is_preview {
            return Some(
                track
                    .duration_ms
                    .map_or(PREVIEW_MAX_MS, |d| d.min(PREVIEW_MAX_MS)),
            );
        }
        if let Some(duration) = track.duration_ms {
            return Some(duration);
        }
        match &track.source {
            TrackSource::Local(path) => probe_audio(path).duration_ms,
            TrackSource::Bytes(_) => None,
        }
    }

    fn cap_duration(&self, is_preview: bool, duration: Option<u64>) -> Option<u64> {
        if is_preview {
            Some(duration.map_or(PREVIEW_MAX_MS, |d| d.min(PREVIEW_MAX_MS)))
        } else {
            duration
        }
    }

    fn load_index(&mut self, index: usize, auto_play: bool) -> Result<(), AudioError> {
        let (is_preview, fallback) = match self.queue.get(index) {
            Some(track) => (track.is_preview, Self::fallback_duration(track)),
            None => return Ok(()),
        };
        self.current_index = Some(index);
        self.loaded = false;
        self.playing = false;
        self.position_ms = 0;
        self.finished = false;
        self.duration_ms = self.cap_duration(is_preview, fallback);
        let max_duration = is_preview.then_some(PREVIEW_MAX_MS);
        let result = {
            let Some(track) = self.queue.get(index) else {
                return Ok(());
            };
            self.backend.load(&track.source, max_duration)
        };
        match result {
            Ok(duration) => {
                self.loaded = true;
                if let Some(duration) = duration {
                    self.duration_ms = self.cap_duration(is_preview, Some(duration));
                }
                if auto_play {
                    self.start_backend()
                } else {
                    Ok(())
                }
            }
            Err(err) => {
                self.record_error(&err);
                Err(err)
            }
        }
    }

    fn start_backend(&mut self) -> Result<(), AudioError> {
        match self.backend.play() {
            Ok(()) => {
                self.playing = true;
                self.finished = false;
                Ok(())
            }
            Err(err) => {
                self.playing = false;
                self.record_error(&err);
                Err(err)
            }
        }
    }

    fn refresh(&mut self) {
        if self.current_index.is_none() || !self.loaded {
            return;
        }
        if self.playing {
            let position = self.backend.position_ms();
            let limit = self.current_limit_ms();
            if self.backend.is_finished() || limit.is_some_and(|max| position >= max) {
                if let Err(err) = self.advance_after_end() {
                    self.record_error(&err);
                }
            } else {
                self.position_ms = self.clamp_position(position);
            }
        } else {
            self.sync_position();
        }
    }

    fn sync_position(&mut self) {
        let position = self.backend.position_ms();
        self.position_ms = self.clamp_position(position);
    }

    fn advance_after_end(&mut self) -> Result<(), AudioError> {
        if let Some(index) = self.current_index {
            let next = index.saturating_add(1);
            if next < self.queue.len() {
                return self.load_index(next, true);
            }
        }
        self.playing = false;
        self.loaded = false;
        self.finished = true;
        self.position_ms = self.current_limit_ms().unwrap_or(self.position_ms);
        self.backend.stop()
    }

    fn record_error(&mut self, err: &AudioError) {
        self.error = Some(err.to_string());
    }
}

impl Default for Player {
    fn default() -> Self {
        Self::new()
    }
}
