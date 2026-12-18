//! Finds where an utterance starts and ends, from the energy of each frame.

use std::collections::VecDeque;

use crate::stt::SAMPLE_RATE;

#[derive(Debug, Clone, Copy)]
pub struct VadConfig {
    pub frame_ms: u32,
    /// Consecutive loud frames that start speech.
    pub onset_frames: u32,
    /// Silence that ends speech.
    pub hangover_ms: u32,
    /// Cap on the whole recording, counted from its start.
    pub max_ms: u32,
    /// How long to wait for speech before giving up.
    pub no_speech_ms: u32,
    /// Leading span used to measure the noise floor.
    pub calibrate_ms: u32,
    /// Audio kept from before the onset.
    pub preroll_ms: u32,
    /// Lowest RMS that can count as speech.
    pub floor: f32,
    /// Speech must be this many times louder than the noise.
    pub factor: f32,
}

impl Default for VadConfig {
    fn default() -> Self {
        Self {
            frame_ms: 30,
            onset_frames: 3,
            hangover_ms: 800,
            max_ms: 6000,
            no_speech_ms: 4000,
            calibrate_ms: 300,
            preroll_ms: 300,
            floor: 0.01,
            factor: 3.0,
        }
    }
}

/// Why recording stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Silence,
    MaxLength,
    NoSpeech,
}

pub struct Endpointer {
    cfg: VadConfig,
    /// Samples waiting to fill a frame.
    pending: Vec<f32>,
    /// The latest audio from before speech, onset frames included.
    lead: VecDeque<f32>,
    speech: Vec<f32>,
    frames: u32,
    loud_run: u32,
    quiet_run: u32,
    noise_sum: f32,
    noise_frames: u32,
    started: bool,
    started_in_calibration: bool,
    end: Option<End>,
}

impl Endpointer {
    pub fn new(cfg: VadConfig) -> Self {
        Self {
            cfg,
            pending: Vec::new(),
            lead: VecDeque::new(),
            speech: Vec::new(),
            frames: 0,
            loud_run: 0,
            quiet_run: 0,
            noise_sum: 0.0,
            noise_frames: 0,
            started: false,
            started_in_calibration: false,
            end: None,
        }
    }

    /// Feeds mono audio at [`SAMPLE_RATE`]. Returns `Some` once the recording is over;
    /// audio pushed after that is dropped.
    pub fn push(&mut self, chunk: &[f32]) -> Option<End> {
        if self.end.is_none() {
            self.pending.extend_from_slice(chunk);
            let len = samples_in(self.cfg.frame_ms);
            let pending = std::mem::take(&mut self.pending);
            let mut frames = pending.chunks_exact(len);
            for frame in frames.by_ref() {
                self.end = self.frame(frame);
                if self.end.is_some() {
                    return self.end;
                }
            }
            self.pending = frames.remainder().to_vec();
        }
        self.end
    }

    /// Pre-roll and speech, trailing silence included. Empty if no speech started.
    pub fn into_samples(self) -> Vec<f32> {
        self.speech
    }

    fn frame(&mut self, frame: &[f32]) -> Option<End> {
        let level = rms(frame);
        let calibrating = self.frames * self.cfg.frame_ms < self.cfg.calibrate_ms;
        let loud = level > self.threshold(calibrating);
        self.frames += 1;
        if calibrating && !loud {
            self.noise_sum += level;
            self.noise_frames += 1;
        }

        if self.started {
            self.speech.extend_from_slice(frame);
            self.quiet_run = if loud { 0 } else { self.quiet_run + 1 };
        } else {
            self.lead.extend(frame);
            let keep = samples_in(self.cfg.preroll_ms)
                + self.cfg.onset_frames as usize * samples_in(self.cfg.frame_ms);
            let excess = self.lead.len().saturating_sub(keep);
            self.lead.drain(..excess);

            self.loud_run = if loud { self.loud_run + 1 } else { 0 };
            if self.loud_run >= self.cfg.onset_frames {
                self.started = true;
                self.started_in_calibration = calibrating;
                self.speech = self.lead.drain(..).collect();
            }
        }

        let elapsed = self.frames * self.cfg.frame_ms;
        if self.started && self.quiet_run * self.cfg.frame_ms >= self.cfg.hangover_ms {
            Some(End::Silence)
        } else if !self.started && elapsed >= self.cfg.no_speech_ms {
            Some(End::NoSpeech)
        } else if elapsed >= self.cfg.max_ms {
            Some(End::MaxLength)
        } else {
            None
        }
    }

    /// The RMS a frame must exceed to count as speech.
    fn threshold(&self, calibrating: bool) -> f32 {
        if calibrating {
            // The noise is still unknown: only clearly loud audio is taken as speech.
            self.cfg.floor * self.cfg.factor
        } else if self.started_in_calibration || self.noise_frames == 0 {
            // Speech got into the measurement, so it says nothing about the room.
            self.cfg.floor
        } else {
            let noise = self.noise_sum / self.noise_frames as f32;
            self.cfg.floor.max(noise * self.cfg.factor)
        }
    }
}

fn samples_in(ms: u32) -> usize {
    (SAMPLE_RATE * ms / 1000) as usize
}

fn rms(frame: &[f32]) -> f32 {
    (frame.iter().map(|s| s * s).sum::<f32>() / frame.len() as f32).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A constant level has that RMS, which is all the endpointer looks at.
    fn audio(level: f32, ms: u32) -> Vec<f32> {
        vec![level; samples_in(ms)]
    }

    /// Pushes in chunks that don't line up with frames; returns the end and when it came.
    fn run(endpointer: &mut Endpointer, samples: &[f32]) -> Option<(End, usize)> {
        let mut pushed = 0;
        for chunk in samples.chunks(700) {
            pushed += chunk.len();
            if let Some(end) = endpointer.push(chunk) {
                return Some((end, pushed));
            }
        }
        None
    }

    fn endpointer() -> Endpointer {
        Endpointer::new(VadConfig::default())
    }

    #[test]
    fn silence_is_no_speech_after_four_seconds() {
        let mut vad = endpointer();
        let (end, pushed) = run(&mut vad, &audio(0.0, 8000)).unwrap();
        assert_eq!(end, End::NoSpeech);
        assert!((samples_in(4000)..samples_in(4100)).contains(&pushed));
        assert!(vad.into_samples().is_empty());
    }

    #[test]
    fn tone_then_silence_ends_on_silence() {
        let mut vad = endpointer();
        let samples = [audio(0.0, 600), audio(0.2, 900), audio(0.0, 3000)].concat();
        let (end, pushed) = run(&mut vad, &samples).unwrap();
        assert_eq!(end, End::Silence);
        assert!((samples_in(2300)..samples_in(2400)).contains(&pushed));
    }

    #[test]
    fn long_tone_hits_the_cap() {
        let mut vad = endpointer();
        let samples = [audio(0.0, 600), audio(0.2, 8000)].concat();
        let (end, pushed) = run(&mut vad, &samples).unwrap();
        assert_eq!(end, End::MaxLength);
        assert!((samples_in(6000)..samples_in(6100)).contains(&pushed));
    }

    #[test]
    fn keeps_the_preroll() {
        let mut vad = endpointer();
        let samples = [audio(0.001, 900), audio(0.2, 600), audio(0.0, 2000)].concat();
        run(&mut vad, &samples).unwrap();
        let kept = vad.into_samples();
        let onset = kept.iter().position(|&s| s == 0.2).unwrap();
        assert_eq!(onset, samples_in(300));
        assert_eq!(kept.iter().filter(|&&s| s == 0.2).count(), samples_in(600));
    }

    #[test]
    fn short_click_is_ignored() {
        let mut vad = endpointer();
        let samples = [audio(0.0, 600), audio(0.5, 60), audio(0.0, 5000)].concat();
        assert_eq!(run(&mut vad, &samples).unwrap().0, End::NoSpeech);
    }

    #[test]
    fn speech_from_the_very_start_is_heard() {
        let mut vad = endpointer();
        let samples = [audio(0.2, 900), audio(0.0, 2000)].concat();
        assert_eq!(run(&mut vad, &samples).unwrap().0, End::Silence);
        assert!(vad.into_samples().starts_with(&audio(0.2, 900)));
    }

    #[test]
    fn steady_noise_raises_the_threshold() {
        let mut vad = endpointer();
        assert_eq!(run(&mut vad, &audio(0.02, 8000)).unwrap().0, End::NoSpeech);
    }
}
