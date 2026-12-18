# ADR 0008: Microphone capture and endpointing

Status: Accepted
Date: 2026-12-18

## Context
`summon listen` records one spoken command and runs it like `transcribe` does. It is a step towards
the daemon (ADR 0002) and the way to measure accuracy (ADR 0007).

## Decisions
- Endpointing is energy (RMS) based, in pure Rust (`vad::Endpointer`): no native dependency, and
  testable with synthetic frames. webrtc-vad or Silero could replace it behind the same API.
- The threshold is `max(floor, noise × factor)`, with the noise measured over the first 300 ms.
- Defaults are in `VadConfig::default()`, with no config keys: 30 ms frames, speech starts after 3
  loud frames and ends after 800 ms of silence, 6 s cap, 4 s wait for speech, floor 0.01, factor 3,
  300 ms of pre-roll so the first phoneme is not clipped.
- While calibrating, only audio above `floor × factor` (0.03) counts as loud, so room noise above
  the floor is still measured. If speech starts then, the threshold stays at the floor, because
  the measurement says nothing about the room.
- A source that ends early counts as silence if speech was seen, otherwise as no speech. A source
  that sends nothing for 2 s is an error.
- `AudioSource` yields 16 kHz mono `f32`. The cpal implementation takes `f32` or `i16` from the
  default input device (no `--device`), averages the channels and resamples linearly, with no
  anti-alias filter.
- The model is loaded before the mic opens, so nobody talks during the load.
- `--save` writes the recording before transcribing it, so a failure still leaves the sample.
- No speech exits with code 5, like an empty transcript.

## Not tested with a real microphone
None was available. The endpointer, recording loop and conversions have unit tests on synthetic
audio. On hardware, only the failure with no input source was seen: `cannot record: The requested
audio device is not available`, exit code 1. Capture from a device, the threshold values and the
end-of-speech behaviour are all **unverified**, and the thresholds are guesses.

To check, confirm `wpctl status` lists a source, then say "open firefox" after "Listening…":

```sh
cargo run -- listen --dry-run --save /tmp/summon-listen.wav && aplay /tmp/summon-listen.wav
```

## Consequences
With a fan or music in the background, silence may never be detected, so recording runs to the 6 s
cap. Speech during the first 300 ms in a noisy room can do the same, since the threshold is then
only the floor.
