# Tasks: summon listen
Status: tasks 1-3 done; next is task 4

- [x] 1. Energy-VAD endpointer (pure logic)
  - note: during calibration only levels above floor*factor (0.03) count as loud, so room noise over the floor is still measured
  - edit: `src/vad.rs` (new), `src/lib.rs` | read: `src/stt.rs:11` (SAMPLE_RATE)
  - contract: `pub struct VadConfig { frame_ms, onset_frames, hangover_ms, max_ms, no_speech_ms, calibrate_ms, preroll_ms: u32, floor: f32, factor: f32 }` + `Default` (30, 3, 800, 6000, 4000, 300, 300, 0.01, 3.0)
  - contract: `pub struct Endpointer::new(cfg: VadConfig)`; `fn push(&mut self, chunk: &[f32]) -> Option<End>` (buffers partial frames); `fn into_samples(self) -> Vec<f32>` (pre-roll + speech, trailing silence kept)
  - contract: `pub enum End { Silence, MaxLength, NoSpeech }`. A loud start during calibration still counts as speech (floor wins).
  - done: `cargo test vad::` (tests: silence→NoSpeech at 4 s; tone then silence→Silence; long tone→MaxLength; pre-roll kept; short click under onset_frames ignored)

- [x] 2. Audio source trait, pure conversions, recording loop
  - edit: `src/audio.rs` (new), `src/lib.rs` | read: `src/launcher.rs:23-27` (trait pattern), `src/stt.rs:16-26` (thiserror style)
  - contract: `pub trait AudioSource { fn read(&mut self, timeout: Duration) -> Result<Option<Vec<f32>>, AudioError>; }` 16 kHz mono; `Ok(None)` = stream ended
  - contract: `pub fn downmix(interleaved: &[f32], channels: u16) -> Vec<f32>`; `pub fn resample(input: &[f32], from_hz: u32, to_hz: u32) -> Vec<f32>` (linear; identity when equal)
  - contract: `pub fn record(src: &mut dyn AudioSource, cfg: VadConfig) -> Result<(Vec<f32>, End), AudioError>`. A source ending early counts as `End::Silence` when speech was seen, else `NoSpeech`.
  - contract: `pub enum AudioError { NoDevice, Format(String), Stream(String), Timeout }` (thiserror). `Timeout` if no chunk arrives for 2 s (mic dead).
  - done: `cargo test audio::` (FakeSource of scripted chunks; downmix stereo; resample 48k→16k length and DC value)

- [x] 3. cpal default-mic source (after: 2)
  - edit: `Cargo.toml` (cpal), `src/audio.rs` | read: `src/audio.rs` (task 2)
  - contract: `pub struct MicSource { _stream: cpal::Stream, rx: mpsc::Receiver<Vec<f32>>, rate: u32, channels: u16 }`; `MicSource::open_default() -> Result<Self, AudioError>`. Handle `SampleFormat::F32` and `I16` (i16/32768), else `Format`; `read` does recv_timeout → downmix → resample
  - contract: callback never blocks or panics: `try_send`/`send` and ignore a disconnected receiver
  - done: `cargo clippy --all-targets -- -D warnings` (no hardware test; manual check in task 6)

--- session cut: audio -> cli wiring ---

- [ ] 4. WAV writer for --save
  - edit: `src/stt.rs` | read: `src/stt.rs:16-26`, `src/stt.rs:80-117`
  - contract: `pub fn write_wav(path: &Path, samples: &[f32]) -> Result<(), SttError>`: 16 kHz mono 16-bit, clamped; new variant `SttError::Write { path, source: hound::Error }`
  - done: `cargo test stt::` (round-trip write_wav → read_wav in a temp dir, within 1/32768)

- [ ] 5. Map recording outcome in cli
  - edit: `src/cli.rs` | read: `src/cli.rs:13-32`, `src/cli.rs:102-111`, `src/cli.rs:312-346`
  - contract: `pub fn utterance(samples: Vec<f32>, end: End) -> Result<Vec<f32>, Outcome>`: `NoSpeech` → `UNRECOGNIZED` "Didn't hear anything"; `Silence`/`MaxLength` → Ok
  - done: `cargo test cli::`

- [ ] 6. `summon listen` subcommand (after: 3, 4, 5)
  - edit: `src/main.rs` | read: `src/main.rs:25-53`, `src/main.rs:65-116`
  - contract: `Command::Listen { #[arg(long)] model: Option<PathBuf>, #[arg(long)] dry_run: bool, #[arg(long)] save: Option<PathBuf> }`
  - contract: extract `fn resolve_model(arg: Option<PathBuf>, config: &Config) -> anyhow::Result<PathBuf>` from the Transcribe arm (l.94-98) and use it in both arms
  - flow: load model → `MicSource::open_default` → eprintln "Listening…" → `audio::record` → save if `--save` → `cli::utterance` → `cli::hear` → print transcript → dry-run return / `say`. `AudioError` → anyhow (exit 1 + report)
  - done: `cargo build && cargo run -- listen --dry-run --save /tmp/summon-listen.wav` (say "open firefox": transcript printed, exits after silence; the wav plays back with `aplay`)

## Fresh session
- [ ] 7. Docs: `docs/setup.md` (alsa-lib-devel, `listen` usage), `docs/architecture.md` (audio/vad modules), `docs/roadmap.md` (tick the cpal+VAD box)
  - done: `grep -n "listen" docs/setup.md docs/architecture.md`
- [ ] 8. Write `docs/decisions/0008-mic-capture-vad.md` from `git diff` + `PLAN.md`; record measured VAD behavior and any threshold changes
  - done: records shipped behavior and deviations from `PLAN.md`
- [ ] 9. Full Verify: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`
