# Tasks: speech-eval
Status: not started

- [ ] 1. Parse and resolve the labels
  - edit: `src/eval.rs` (new), `src/lib.rs` | read: `src/command.rs:8-40`, `src/matcher.rs:17-34`, `src/config.rs:20-30`
  - contract: `pub struct Action { pub verb: Verb, pub id: String }` (Debug, PartialEq, Eq)
  - contract: `pub struct Case { pub file: String, pub expected: Option<Action> }` — `None` for an empty label
  - contract: `pub fn parse_cases(toml: &str, apps: &[AppEntry], aliases: &BTreeMap<String, String>) -> Result<Vec<Case>, EvalError>` — error names the file and label; an empty table is an error
  - done: `cargo test --lib eval::`
- [ ] 2. Score one transcript
  - edit: `src/eval.rs` | read: `src/cli.rs:92-156`
  - contract: `pub enum Verdict { Ok, Wrong, Asks, Missed }`
  - contract: `pub fn judge(transcript: &str, expected: Option<&Action>, apps: &[AppEntry], aliases: &BTreeMap<String, String>) -> Verdict`
  - contract: expected `None`: no action is `Ok`, a confident one `Wrong`, ambiguous `Asks`; wrong verb is `Wrong`
  - done: `cargo test --lib eval::`
- [ ] 3. Format the report
  - edit: `src/eval.rs` | read: `src/cli.rs:178-185`
  - contract: `pub struct Scored { pub file: String, pub heard: String, pub verdict: Verdict, pub took: Duration }`
  - contract: `pub fn line(scored: &Scored) -> String` — tab-separated verdict, ms, file, quoted transcript
  - contract: `pub fn summary(all: &[Scored]) -> String` — `7/8 ok, 1 wrong, 0 asks, 0 missed, 412 ms average`
  - done: `cargo test --lib eval::`

--- session cut: eval -> main ---

- [ ] 4. Add the `eval` subcommand (after: 3)
  - edit: `src/main.rs` | read: `src/main.rs:46-72`, `src/main.rs:88-165`
  - contract: `Eval { dir: PathBuf, #[arg(long)] model: Option<PathBuf>, #[arg(long)] no_prompt: bool }`
  - contract: read labels and every WAV before `WhisperTranscriber::load`; time only `cli::hear`
  - contract: `hear` error with code `UNRECOGNIZED` scores as an empty transcript; `FAILED` aborts the run
  - contract: print each line as it finishes, then the summary; return the code without calling `report`
  - done: `cargo run -- eval --help` and `cargo clippy --all-targets -- -D warnings`
- [ ] 5. Try it end to end on synthetic speech (after: 4)
  - edit: none (write the WAVs and `expected.toml` to the scratchpad; resample `espeak-ng` output to 16 kHz)
  - contract: one open, one close, one silent file with an empty label; run with and without `--no-prompt`
  - done: `cargo run --release -- eval <dir>` prints 3 lines and a summary, and no app opens or closes

## Fresh session
- [ ] 6. Write `docs/decisions/0012-speech-eval.md` from `git diff` + `PLAN.md`; update `docs/setup.md`, `docs/architecture.md:23-38`, `docs/roadmap.md`
  - contract: `setup.md` shows recording a sample, `expected.toml` and comparing two models; leave the "Measure accuracy" box unchecked
  - done: Verify from `CLAUDE.md` passes; the ADR records deviations from `PLAN.md`
