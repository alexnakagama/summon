//! Speech to text with a local whisper model.

use std::path::{Path, PathBuf};

use hound::{SampleFormat, WavReader, WavSpec, WavWriter};
use whisper_rs::{
    FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperError,
};

/// The only sample rate whisper accepts.
pub const SAMPLE_RATE: u32 = 16_000;

/// whisper.cpp rejects anything shorter than a second; the extra covers its rounding.
const MIN_SAMPLES: usize = SAMPLE_RATE as usize * 11 / 10;

#[derive(Debug, thiserror::Error)]
pub enum SttError {
    #[error("cannot read {path}: {source}")]
    Read { path: PathBuf, source: hound::Error },
    #[error("cannot write {path}: {source}")]
    Write { path: PathBuf, source: hound::Error },
    #[error("unsupported audio in {path}: {reason}")]
    Format { path: PathBuf, reason: String },
    #[error("cannot load model {path}: {reason}")]
    Model { path: PathBuf, reason: String },
    #[error("transcription failed: {0}")]
    Transcribe(String),
}

pub trait Transcriber {
    /// `samples` are mono, at [`SAMPLE_RATE`], in [-1, 1]. `prompt` holds words
    /// likely to be spoken, and may be empty.
    fn transcribe(&self, samples: &[f32], prompt: &str) -> Result<String, SttError>;
}

pub struct WhisperTranscriber {
    context: WhisperContext,
}

impl WhisperTranscriber {
    pub fn load(model: &Path) -> Result<Self, SttError> {
        let error = |reason: String| SttError::Model {
            path: model.to_owned(),
            reason,
        };
        if !model.is_file() {
            return Err(error("no such file".into()));
        }
        // Without a logging backend feature this discards whisper.cpp's stderr chatter.
        whisper_rs::install_logging_hooks();
        let context = WhisperContext::new_with_params(model, WhisperContextParameters::default())
            .map_err(|source| error(source.to_string()))?;
        Ok(Self { context })
    }
}

impl Transcriber for WhisperTranscriber {
    fn transcribe(&self, samples: &[f32], prompt: &str) -> Result<String, SttError> {
        let failed = |source: WhisperError| SttError::Transcribe(source.to_string());

        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        params.set_language(Some("en"));
        params.set_no_timestamps(true);
        params.set_print_special(false);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_timestamps(false);
        if !prompt.is_empty() {
            params.set_initial_prompt(prompt);
        }

        let mut audio = samples.to_vec();
        audio.resize(audio.len().max(MIN_SAMPLES), 0.0);

        let mut state = self.context.create_state().map_err(failed)?;
        state.full(params, &audio).map_err(failed)?;
        let mut text = String::new();
        for segment in state.as_iter() {
            text.push_str(&segment.to_str_lossy().map_err(failed)?);
        }
        Ok(text.trim().to_owned())
    }
}

/// Reads a 16 kHz WAV file as mono samples; extra channels are averaged.
pub fn read_wav(path: &Path) -> Result<Vec<f32>, SttError> {
    let read = |source| SttError::Read {
        path: path.to_owned(),
        source,
    };
    let unsupported = |reason: String| SttError::Format {
        path: path.to_owned(),
        reason,
    };

    let mut reader = WavReader::open(path).map_err(read)?;
    let spec = reader.spec();
    if spec.sample_rate != SAMPLE_RATE {
        return Err(unsupported(format!(
            "{} Hz; record at 16 kHz mono",
            spec.sample_rate
        )));
    }
    let samples: Vec<f32> = match (spec.sample_format, spec.bits_per_sample) {
        (SampleFormat::Int, 16) => reader
            .samples::<i16>()
            .map(|sample| sample.map(|value| f32::from(value) / 32_768.0))
            .collect::<Result<_, _>>(),
        (SampleFormat::Float, 32) => reader.samples::<f32>().collect(),
        (format, bits) => {
            return Err(unsupported(format!(
                "{bits}-bit {format:?} samples; use 16-bit integer or 32-bit float"
            )));
        }
    }
    .map_err(read)?;

    let channels = usize::from(spec.channels);
    Ok(samples
        .chunks_exact(channels)
        .map(|frame| frame.iter().sum::<f32>() / f32::from(spec.channels))
        .collect())
}

/// Writes mono samples at [`SAMPLE_RATE`] as a 16-bit WAV; values outside [-1, 1] are clamped.
pub fn write_wav(path: &Path, samples: &[f32]) -> Result<(), SttError> {
    let write = |source| SttError::Write {
        path: path.to_owned(),
        source,
    };
    let spec = WavSpec {
        channels: 1,
        sample_rate: SAMPLE_RATE,
        bits_per_sample: 16,
        sample_format: SampleFormat::Int,
    };

    let mut writer = WavWriter::create(path, spec).map_err(write)?;
    for &sample in samples {
        // The cast saturates, so +1.0 becomes i16::MAX.
        let value = (sample.clamp(-1.0, 1.0) * 32_768.0) as i16;
        writer.write_sample(value).map_err(write)?;
    }
    writer.finalize().map_err(write)
}

#[cfg(test)]
mod tests {
    use std::{env, fs, process};

    use super::*;

    /// Writes a WAV to a temporary file, reads it back and removes it.
    fn round_trip<S: hound::Sample + Copy>(
        name: &str,
        spec: WavSpec,
        samples: &[S],
    ) -> Result<Vec<f32>, SttError> {
        let path = env::temp_dir().join(format!("summon-{}-{name}.wav", process::id()));
        let mut writer = WavWriter::create(&path, spec).unwrap();
        for &sample in samples {
            writer.write_sample(sample).unwrap();
        }
        writer.finalize().unwrap();
        let result = read_wav(&path);
        fs::remove_file(path).unwrap();
        result
    }

    fn spec(channels: u16, sample_rate: u32, sample_format: SampleFormat) -> WavSpec {
        WavSpec {
            channels,
            sample_rate,
            bits_per_sample: match sample_format {
                SampleFormat::Int => 16,
                SampleFormat::Float => 32,
            },
            sample_format,
        }
    }

    #[test]
    fn scales_integers() {
        let spec = spec(1, SAMPLE_RATE, SampleFormat::Int);
        let samples = round_trip("int", spec, &[i16::MIN, 0, 16_384]).unwrap();
        assert_eq!(samples, [-1.0, 0.0, 0.5]);
    }

    #[test]
    fn averages_stereo_floats() {
        let spec = spec(2, SAMPLE_RATE, SampleFormat::Float);
        let samples = round_trip("stereo", spec, &[0.5f32, -0.5, 1.0, 0.5]).unwrap();
        assert_eq!(samples, [0.0, 0.75]);
    }

    #[test]
    fn rejects_other_sample_rates() {
        let spec = spec(1, 44_100, SampleFormat::Int);
        let error = round_trip("rate", spec, &[0i16]).unwrap_err();
        assert!(matches!(error, SttError::Format { .. }));
        assert!(error.to_string().contains("record at 16 kHz mono"));
    }

    #[test]
    fn written_wav_reads_back() {
        let path = env::temp_dir().join(format!("summon-{}-written.wav", process::id()));
        let samples = [-2.0, -1.0, -0.25, 0.0, 0.3, 1.0, 2.0];
        write_wav(&path, &samples).unwrap();
        let read = read_wav(&path).unwrap();
        fs::remove_file(path).unwrap();
        assert_eq!(read.len(), samples.len());
        for (read, written) in read.iter().zip(samples) {
            assert!((read - written.clamp(-1.0, 1.0)).abs() <= 1.0 / 32_768.0);
        }
    }

    #[test]
    fn unwritable_wav_is_a_write_error() {
        let error = write_wav(Path::new("/nonexistent/out.wav"), &[]).unwrap_err();
        assert!(matches!(error, SttError::Write { .. }));
    }

    #[test]
    fn missing_wav_is_a_read_error() {
        let error = read_wav(Path::new("/nonexistent.wav")).unwrap_err();
        assert!(matches!(error, SttError::Read { .. }));
    }

    #[test]
    fn missing_model_is_named() {
        let Err(error) = WhisperTranscriber::load(Path::new("/nonexistent.bin")) else {
            panic!("loaded a missing model");
        };
        assert!(matches!(error, SttError::Model { .. }));
        assert!(error.to_string().contains("/nonexistent.bin"));
    }

    #[test]
    #[ignore = "needs a model in $SUMMON_TEST_MODEL"]
    fn transcribes_silence() {
        let model = env::var_os("SUMMON_TEST_MODEL").expect("SUMMON_TEST_MODEL is set");
        let transcriber = WhisperTranscriber::load(Path::new(&model)).unwrap();
        let silence = vec![0.0; SAMPLE_RATE as usize];
        transcriber.transcribe(&silence, "Firefox").unwrap();
    }
}
