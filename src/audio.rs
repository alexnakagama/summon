//! Records one utterance from an audio source.

use std::io::Write;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::stt::SAMPLE_RATE;
use crate::vad::{End, Endpointer, VadConfig};

/// A source silent for this long is taken to be dead.
const READ_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Debug, thiserror::Error)]
pub enum AudioError {
    #[error("no microphone found")]
    NoDevice,
    #[error("unsupported microphone format: {0}")]
    Format(String),
    #[error("cannot record: {0}")]
    Stream(String),
    #[error("no audio from the microphone")]
    Timeout,
}

pub trait AudioSource {
    /// The next chunk of 16 kHz mono audio, or `None` once the stream has ended.
    /// Fails with [`AudioError::Timeout`] if nothing arrives within `timeout`.
    fn read(&mut self, timeout: Duration) -> Result<Option<Vec<f32>>, AudioError>;
}

/// The default input device, recording for as long as this is alive.
pub struct MicSource {
    _stream: cpal::Stream,
    rx: mpsc::Receiver<Vec<f32>>,
    rate: u32,
    channels: u16,
}

impl MicSource {
    pub fn open_default() -> Result<Self, AudioError> {
        let device = cpal::default_host()
            .default_input_device()
            .ok_or(AudioError::NoDevice)?;
        let supported = device.default_input_config().map_err(stream_error)?;
        let config = supported.config();
        let (tx, rx) = mpsc::channel();
        let stream = match supported.sample_format() {
            cpal::SampleFormat::F32 => build_stream(&device, config, tx, |s: f32| s),
            cpal::SampleFormat::I16 => {
                build_stream(&device, config, tx, |s: i16| f32::from(s) / 32768.0)
            }
            other => return Err(AudioError::Format(other.to_string())),
        }?;
        stream.play().map_err(stream_error)?;
        Ok(Self {
            _stream: stream,
            rx,
            rate: config.sample_rate,
            channels: config.channels,
        })
    }
}

impl AudioSource for MicSource {
    fn read(&mut self, timeout: Duration) -> Result<Option<Vec<f32>>, AudioError> {
        match self.rx.recv_timeout(timeout) {
            Ok(chunk) => {
                let mono = downmix(&chunk, self.channels);
                Ok(Some(resample(&mono, self.rate, SAMPLE_RATE)))
            }
            Err(RecvTimeoutError::Timeout) => Err(AudioError::Timeout),
            Err(RecvTimeoutError::Disconnected) => Ok(None),
        }
    }
}

fn build_stream<T: cpal::SizedSample + 'static>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    tx: mpsc::Sender<Vec<f32>>,
    to_f32: fn(T) -> f32,
) -> Result<cpal::Stream, AudioError> {
    device
        .build_input_stream(
            config,
            move |data: &[T], _: &cpal::InputCallbackInfo| {
                // The receiver is gone once recording is over.
                let _ = tx.send(data.iter().map(|&s| to_f32(s)).collect());
            },
            |error| {
                // Not `eprintln!`, which panics if stderr is closed.
                let _ = writeln!(std::io::stderr(), "microphone: {error}");
            },
            None,
        )
        .map_err(stream_error)
}

fn stream_error(error: cpal::Error) -> AudioError {
    AudioError::Stream(error.to_string())
}

/// Averages the channels of each interleaved frame.
pub fn downmix(interleaved: &[f32], channels: u16) -> Vec<f32> {
    let channels = usize::from(channels.max(1));
    interleaved
        .chunks_exact(channels)
        .map(|frame| frame.iter().sum::<f32>() / channels as f32)
        .collect()
}

/// Linear interpolation, with no anti-alias filter: good enough for speech.
pub fn resample(input: &[f32], from_hz: u32, to_hz: u32) -> Vec<f32> {
    if from_hz == to_hz {
        return input.to_vec();
    }
    let len = input.len() as u64 * u64::from(to_hz) / u64::from(from_hz);
    let step = f64::from(from_hz) / f64::from(to_hz);
    (0..len)
        .map(|i| {
            let position = i as f64 * step;
            let index = position as usize;
            let next = input[(index + 1).min(input.len() - 1)];
            let fraction = (position - index as f64) as f32;
            input[index] + (next - input[index]) * fraction
        })
        .collect()
}

/// Reads from `src` until the utterance is over.
pub fn record(src: &mut dyn AudioSource, cfg: VadConfig) -> Result<(Vec<f32>, End), AudioError> {
    record_until(src, cfg, &mut || false)
}

/// Like [`record`], but also ends as soon as `stop` returns true (checked after each chunk).
/// A stop is treated like the stream ending: speech heard counts as silence, else no speech.
pub fn record_until(
    src: &mut dyn AudioSource,
    cfg: VadConfig,
    stop: &mut dyn FnMut() -> bool,
) -> Result<(Vec<f32>, End), AudioError> {
    let mut endpointer = Endpointer::new(cfg);
    while let Some(chunk) = src.read(READ_TIMEOUT)? {
        if let Some(end) = endpointer.push(&chunk) {
            return Ok((endpointer.into_samples(), end));
        }
        if stop() {
            break;
        }
    }
    // The stream ended first, or a stop was requested.
    let samples = endpointer.into_samples();
    let end = if samples.is_empty() {
        End::NoSpeech
    } else {
        End::Silence
    };
    Ok((samples, end))
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use super::*;

    struct FakeSource(VecDeque<Result<Vec<f32>, AudioError>>);

    impl AudioSource for FakeSource {
        fn read(&mut self, _timeout: Duration) -> Result<Option<Vec<f32>>, AudioError> {
            self.0.pop_front().transpose()
        }
    }

    /// Chunks of 100 ms, each at one level.
    fn source(levels: &[(f32, usize)]) -> FakeSource {
        FakeSource(
            levels
                .iter()
                .flat_map(|&(level, chunks)| (0..chunks).map(move |_| Ok(vec![level; 1600])))
                .collect(),
        )
    }

    fn run(mut src: FakeSource) -> Result<(Vec<f32>, End), AudioError> {
        record(&mut src, VadConfig::default())
    }

    #[test]
    fn stops_at_the_silence_after_speech() {
        let mut src = source(&[(0.0, 5), (0.2, 8), (0.0, 30)]);
        let (samples, end) = record(&mut src, VadConfig::default()).unwrap();
        assert_eq!(end, End::Silence);
        assert!(!samples.is_empty());
        assert!(!src.0.is_empty(), "kept reading after the end");
    }

    #[test]
    fn a_stream_ending_mid_speech_counts_as_silence() {
        let (samples, end) = run(source(&[(0.0, 5), (0.2, 5)])).unwrap();
        assert_eq!(end, End::Silence);
        assert!(!samples.is_empty());
    }

    #[test]
    fn a_stream_ending_without_speech_is_no_speech() {
        let (samples, end) = run(source(&[(0.0, 5)])).unwrap();
        assert_eq!(end, End::NoSpeech);
        assert!(samples.is_empty());
    }

    #[test]
    fn a_stop_mid_speech_counts_as_silence() {
        let mut src = source(&[(0.0, 5), (0.2, 10), (0.2, 10)]);
        let mut chunks = 0;
        let (samples, end) = record_until(&mut src, VadConfig::default(), &mut || {
            chunks += 1;
            chunks == 8
        })
        .unwrap();
        assert_eq!(end, End::Silence);
        assert!(!samples.is_empty());
        assert!(!src.0.is_empty(), "kept reading after the stop");
    }

    #[test]
    fn a_stop_before_speech_is_no_speech() {
        let mut src = source(&[(0.0, 10)]);
        let (samples, end) = record_until(&mut src, VadConfig::default(), &mut || true).unwrap();
        assert_eq!(end, End::NoSpeech);
        assert!(samples.is_empty());
    }

    #[test]
    fn a_stop_that_never_fires_keeps_silence_endpointing() {
        let mut src = source(&[(0.0, 5), (0.2, 8), (0.0, 30)]);
        let (_, end) = record_until(&mut src, VadConfig::default(), &mut || false).unwrap();
        assert_eq!(end, End::Silence);
        assert!(!src.0.is_empty());
    }

    #[test]
    fn passes_source_errors_on() {
        let src = FakeSource(VecDeque::from([Err(AudioError::Timeout)]));
        assert!(matches!(run(src), Err(AudioError::Timeout)));
    }

    #[test]
    fn downmix_averages_stereo() {
        assert_eq!(downmix(&[1.0, 0.0, 0.5, -0.5], 2), [0.5, 0.0]);
    }

    #[test]
    fn resample_48k_to_16k_keeps_duration_and_level() {
        let out = resample(&vec![0.25; 4800], 48_000, 16_000);
        assert_eq!(out.len(), 1600);
        assert!(out.iter().all(|&s| s == 0.25));
    }

    #[test]
    fn resample_interpolates() {
        assert_eq!(resample(&[0.0, 1.0], 8_000, 16_000), [0.0, 0.5, 1.0, 1.0]);
        assert_eq!(resample(&[0.1, 0.2], 16_000, 16_000), [0.1, 0.2]);
    }
}
