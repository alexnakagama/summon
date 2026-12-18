# Tasks: whisper-transcribe
Status: not started

- [ ] 0. (user) Install build deps and a model
  - run: `sudo dnf install cmake clang-devel gcc-c++`; put `ggml-base.en.bin` (whisper.cpp model) in `~/.local/share/summon/`
  - done: `cmake --version && clang --version && g++ --version`

- [ ] 1. Add deps and `stt` module: error, trait, WAV reader
  - edit: `Cargo.toml`, `src/stt.rs` (new), `src/lib.rs` | read: `src/config.rs:18-27` (thiserror pattern)
  - contract: `pub const SAMPLE_RATE: u32 = 16_000`; `pub trait Transcriber { fn transcribe(&self, samples: &[f32]) -> Result<String, SttError>; }`; `pub fn read_wav(path: &Path) -> Result<Vec<f32>, SttError>`; `SttError::{Read{path,source}, Format{path,reason}, Model{path,reason}, Transcribe(String)}`
  - edge: non-16 kHz → `Format` saying "record at 16 kHz mono"; stereo is averaged; i16 is scaled to [-1,1]
  - done: `cargo test stt::`

- [ ] 2. Implement `WhisperTranscriber` (after: 0)
  - edit: `src/stt.rs`
  - contract: `WhisperTranscriber::load(model: &Path) -> Result<Self, SttError>` (missing file → `Model` naming the path); `impl Transcriber`: greedy, language "en", no timestamps/progress prints, input padded to ≥1 s, segments joined and trimmed; whisper.cpp logs silenced
  - test: `#[ignore]` test that loads `$SUMMON_TEST_MODEL` and transcribes a 1 s silence buffer without error
  - done: `SUMMON_TEST_MODEL=~/.local/share/summon/ggml-base.en.bin cargo test stt:: -- --ignored`

- [ ] 3. Add model path to config
  - edit: `src/config.rs`, `tests/fixtures/config/model.toml` (new) | read: `src/config.rs:11-16,29-36`
  - contract: `Config.model: Option<PathBuf>`; `pub fn default_model_path() -> Option<PathBuf>` = `$XDG_DATA_HOME` (absolute only) else `~/.local/share`, + `summon/ggml-base.en.bin`
  - done: `cargo test config::`

- [ ] 4. Add `cli::hear`
  - edit: `src/cli.rs` | read: `src/cli.rs:12-31,80-98,161-189` (Outcome, say, fakes)
  - contract: `pub fn hear(samples: &[f32], transcriber: &dyn Transcriber) -> Result<String, Outcome>`: removes `[...]`/`(...)` tags and trims; empty → `Err(UNRECOGNIZED, "Didn't hear anything")`; transcriber error → `Err(FAILED, error text)`
  - tests: `FakeTranscriber` returning fixed `Result`; cases: text, `[BLANK_AUDIO]`, error
  - done: `cargo test cli::`

- [ ] 5. Wire the `Transcribe` subcommand
  - edit: `src/main.rs` | read: `src/main.rs:21-40,52-91`
  - contract: `Transcribe { wav: PathBuf, #[arg(long)] model: Option<PathBuf>, #[arg(long)] dry_run: bool }`; model resolution is flag > config > `default_model_path()`; read the WAV before loading the model; print the transcript to stdout; `--dry-run` → `OK` without acting; otherwise `cli::say(...)` exactly like `Say`
  - done: `cargo run -- transcribe --dry-run <sample.wav>` prints the spoken text

- [ ] 6. Manual accuracy check
  - edit: `.gitignore` (add `/models/samples/`)
  - run: `arecord -f S16_LE -r 16000 -c 1 -d 3 models/samples/<name>.wav` for about 8 commands over your real apps (open/close, multi-word and odd names); `--dry-run` each
  - done: note hits/misses per sample in the ADR (task 7); decide base.en vs small.en

## Fresh session
- [ ] 7. Write `docs/decisions/0007-wav-transcription.md` (model path order, 16 kHz-only WAV, tag stripping, accuracy results) from `git diff` + `PLAN.md`
  - done: records shipped behavior and deviations from `PLAN.md`
- [ ] 8. Update `docs/roadmap.md` (whisper-rs item), `docs/architecture.md:36-38` (`stt` row built), CLAUDE.md status line; add model setup + build deps to docs
  - done: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`
