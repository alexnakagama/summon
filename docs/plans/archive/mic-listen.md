Status: done 2026-12-18 (mic check deferred: never run with a real microphone, see ADR 0008)

# summon listen: mic capture + VAD endpointing
**Goal:** `summon listen [--dry-run] [--save out.wav] [--model PATH]` records from the default mic until trailing silence, transcribes, and runs the transcript like `transcribe` does. Stepping stone to the daemon (ADR 0002), and the tool for ADR 0007's accuracy check.
**ADR:** docs/decisions/0002-daemon-with-trigger.md, docs/decisions/0007-wav-transcription.md (new: 0008)

## Decisions
- Energy (RMS) VAD, pure Rust, in its own module: no native dependency, unit-testable with synthetic frames. webrtc-vad/Silero can replace it later behind the same `Endpointer` API.
- Threshold = max(absolute floor, noise floor × factor). The noise floor is measured over the first ~300 ms, so a quiet room and a noisy one both work without config.
- Defaults: 30 ms frames, speech starts after 3 loud frames, ends after 800 ms of silence, 6 s max, 4 s timeout if no speech arrives. Constants in `VadConfig::default()`, no config keys yet.
- Keep 300 ms of pre-roll before speech onset so the first phoneme isn't clipped.
- `AudioSource` trait yields 16 kHz mono f32 chunks. The cpal impl downmixes and linearly resamples from the device rate. Pure `downmix`/`resample` functions are tested; cpal itself is not.
- Load the model **before** opening the mic, then print "Listening…" to stderr. Otherwise the user talks during the 0.5–1 s model load.
- The cpal stream is `!Send`: keep it on the main thread and drain the callback through `std::sync::mpsc` with `recv_timeout`.
- Default input device only (no `--device`).
- `--save` writes the 16 kHz mono recording with hound (already a dependency), before transcription, so a failed transcription still leaves the sample.
- No speech heard → exit 5 (`cli::UNRECOGNIZED`), the same as an empty transcript.

## Assumptions
- ⚠ cpal's ALSA backend reaches PipeWire through the pipewire-alsa plugin on Fedora (default). Needs `alsa-lib-devel` to build.
- ⚠ The device offers f32 or i16 input. Other formats → `AudioError::Format`.
- Linear resampling is good enough for Whisper at 48k→16k (speech band only; no anti-alias filter).

## Touches
- `Cargo.toml` (add cpal), `src/lib.rs`, `src/vad.rs` (new), `src/audio.rs` (new), `src/stt.rs` (write_wav), `src/cli.rs`, `src/main.rs`
- `docs/setup.md`, `docs/architecture.md`, `docs/roadmap.md`, `docs/decisions/0008-mic-capture-vad.md` (new)

## Risks
- Energy VAD with fans or music in the background: may never end, so it falls back to the 6 s cap. Acceptable for now; tune or swap after real use.
- cpal can't be tested without hardware. Verify by hand with `summon listen --dry-run --save`.
- Default factor/floor values are guesses until checked with a real voice.
