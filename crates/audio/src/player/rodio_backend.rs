use super::{AudioError, PlaybackBackend, TrackSource};
use rodio::mixer::Mixer;
use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player, Source};
use std::fs::File;
use std::io::{BufReader, Cursor};
use std::time::Duration;

#[derive(Default)]
pub(super) struct RodioBackend {
    output: Option<MixerDeviceSink>,
    player: Option<Player>,
    volume: f32,
    duration_ms: Option<u64>,
}

impl PlaybackBackend for RodioBackend {
    fn load(
        &mut self,
        source: &TrackSource,
        max_duration_ms: Option<u64>,
    ) -> Result<Option<u64>, AudioError> {
        if let Some(player) = self.player.take() {
            player.stop();
        }
        self.duration_ms = None;
        let decoded = decode_track(source)?;
        let duration = cap_duration(
            decoded.total_duration().map(duration_to_ms),
            max_duration_ms,
        );
        let source: Box<dyn Source + Send> = match max_duration_ms {
            Some(max) => Box::new(decoded.take_duration(Duration::from_millis(max))),
            None => decoded,
        };
        let mixer = self.mixer()?;
        let (player, queue) = Player::new();
        player.set_volume(self.volume);
        player.append(source);
        player.pause();
        mixer.add(queue);
        self.player = Some(player);
        self.duration_ms = duration;
        Ok(duration)
    }

    fn play(&mut self) -> Result<(), AudioError> {
        if let Some(player) = &self.player {
            player.play();
        }
        Ok(())
    }

    fn pause(&mut self) -> Result<(), AudioError> {
        if let Some(player) = &self.player {
            player.pause();
        }
        Ok(())
    }

    fn stop(&mut self) -> Result<(), AudioError> {
        if let Some(player) = self.player.take() {
            player.stop();
        }
        self.duration_ms = None;
        Ok(())
    }

    fn seek(&mut self, position_ms: u64) -> Result<(), AudioError> {
        let Some(player) = &self.player else {
            return Ok(());
        };
        player
            .try_seek(Duration::from_millis(position_ms))
            .map_err(|err| AudioError::Seek(err.to_string()))
    }

    fn set_volume(&mut self, volume: f32) {
        self.volume = volume;
        if let Some(player) = &self.player {
            player.set_volume(volume);
        }
    }

    fn position_ms(&self) -> u64 {
        self.player
            .as_ref()
            .map_or(0, |player| duration_to_ms(player.get_pos()))
    }

    fn is_finished(&self) -> bool {
        self.player.as_ref().is_some_and(rodio::Player::empty)
    }
}

impl RodioBackend {
    fn mixer(&mut self) -> Result<Mixer, AudioError> {
        if self.output.is_none() {
            let output = DeviceSinkBuilder::open_default_sink()
                .map_err(|err| AudioError::OutputUnavailable(err.to_string()))?;
            self.output = Some(output);
        }
        self.output
            .as_ref()
            .map(|output| output.mixer().clone())
            .ok_or_else(|| AudioError::OutputUnavailable("audio output unavailable".into()))
    }
}

fn decode_track(source: &TrackSource) -> Result<Box<dyn Source + Send>, AudioError> {
    match source {
        TrackSource::Local(path) => {
            let file = File::open(path)
                .map_err(|err| AudioError::Decode(format!("{}: {err}", path.display())))?;
            let len = file
                .metadata()
                .map_err(|err| AudioError::Decode(format!("{}: {err}", path.display())))?
                .len();
            let mut builder = Decoder::builder()
                .with_data(BufReader::new(file))
                .with_byte_len(len)
                .with_seekable(true);
            if let Some(ext) = path.extension().and_then(|ext| ext.to_str()) {
                builder = builder.with_hint(&ext.to_ascii_lowercase());
            }
            let decoder = builder
                .build()
                .map_err(|err| AudioError::Decode(err.to_string()))?;
            Ok(Box::new(decoder))
        }
        TrackSource::Bytes(bytes) => {
            if bytes.is_empty() {
                return Err(AudioError::Decode("empty audio data".into()));
            }
            let len = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
            let decoder = Decoder::builder()
                .with_data(Cursor::new(bytes.clone()))
                .with_byte_len(len)
                .with_seekable(true)
                .build()
                .map_err(|err| AudioError::Decode(err.to_string()))?;
            Ok(Box::new(decoder))
        }
    }
}

fn cap_duration(duration: Option<u64>, max_duration_ms: Option<u64>) -> Option<u64> {
    match max_duration_ms {
        Some(max) => Some(duration.map_or(max, |duration| duration.min(max))),
        None => duration,
    }
}

fn duration_to_ms(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}
