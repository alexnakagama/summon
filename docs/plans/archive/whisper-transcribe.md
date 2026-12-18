Status: done 2026-12-18 (real-voice accuracy check postponed; see ADR 0007 and the roadmap)

# Whisper transcription from WAV (`summon transcribe`)
**Goal:** `summon transcribe <file.wav>` turns a 16 kHz WAV into text with a local whisper model, then runs it through the existing `say` path. Proves STT before the mic, VAD and daemon exist.   **ADR:** docs/decisions/0001-whisper-for-stt.md, 0006-transcript-commands.md

## Decisions
- New `src/stt.rs`: `Transcriber` trait + `WhisperTranscriber` + `read_wav`. The daemon will reuse the same trait for mic audio later.
- Transcriber takes `&[f32]` 16 kHz mono samples, not a path, so mic capture fits later without changes.
- WAV via `hound`: accepts 16 kHz only; stereo is downmixed; i16/f32 are normalized. No resampling (record at 16 kHz).
- Model path: `--model` flag > `model` in config.toml > `$XDG_DATA_HOME/summon/ggml-base.en.bin` (or `~/.local/share/...`). summon never downloads the model (offline rule).
- `cli::hear` maps transcriber errors to `FAILED` and empty or tag-only text (`[BLANK_AUDIO]`, `(music)`) to `UNRECOGNIZED`, then main prints the transcript to stdout and calls `cli::say`.
- `--dry-run` prints the transcript without acting, for accuracy checks that don't launch apps.

## Assumptions
- ⚠ Model default location is the XDG data dir, not repo `models/` (that's only for dev; pass `--model models/...`).
- Transcript goes to stdout, outcome to stderr + notification (same as `say`).
- WAV tests build their WAVs at runtime with `hound::WavWriter` in `env::temp_dir()`; no binary fixtures committed.

## Touches
- `Cargo.toml` (whisper-rs, hound), `src/stt.rs` (new), `src/lib.rs`, `src/config.rs`, `tests/fixtures/config/model.toml` (new), `src/cli.rs`, `src/main.rs`, `.gitignore`

## Risks
- ⚠ Build toolchain missing: `cmake`, `clang`/libclang (bindgen) and `g++` are not installed; whisper-rs-sys won't build without them.
- whisper-rs API differs across versions (context/state/params names). Code against the docs.rs page for the version Cargo resolves.
- whisper.cpp rejects input < 1 s and logs heavily to stderr: pad short input with silence, silence the logs.
- Compiling whisper.cpp makes clean builds and `cargo test` noticeably slower.
- `base.en` may mishear unusual app names; ADR 0001 allows `small.en`. Task 6 measures this.
