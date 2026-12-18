# Tasks: app-name-prompt
Status: not started

- [ ] 1. Build the prompt text from apps and aliases
  - edit: `src/prompt.rs` (new), `src/lib.rs` | read: `src/index.rs:12-19`, `src/matcher.rs:135-145`
  - contract: `pub fn vocabulary(apps: &[AppEntry], aliases: &BTreeMap<String, String>) -> String`
    - `", "`-joined: multi-word names, single-word names, alias keys; input order within each group
    - case-insensitive dedup keeps the last occurrence; control characters (including NUL) removed, since `set_initial_prompt` panics on NUL; blank names skipped; no apps or aliases gives `""`
  - done: `cargo test prompt::`
- [ ] 2. Pass the prompt through to whisper
  - edit: `src/stt.rs`, `src/cli.rs`, `src/main.rs` | read: `src/stt.rs:30-79`, `src/stt.rs:234-241`, `src/cli.rs:142-153`, `src/cli.rs:482-494`, `src/main.rs:125-145`, `src/main.rs:217-245`
  - contract: `Transcriber::transcribe(&self, samples: &[f32], prompt: &str) -> Result<String, SttError>`
  - contract: `cli::hear(samples: &[f32], transcriber: &dyn Transcriber, prompt: &str) -> Result<String, Outcome>`
    - call `params.set_initial_prompt(prompt)` only when non-empty
    - both `main.rs` callers pass `prompt::vocabulary(apps, &config.aliases)`
    - new `cli` test: `hear` hands the prompt to the transcriber unchanged
  - done: `cargo test cli:: && SUMMON_TEST_MODEL=~/.local/share/summon/ggml-base.en.bin cargo test transcribes_silence -- --ignored`
- [ ] 3. Compare against the baseline in `PLAN.md`
  - edit: none (WAVs go in the scratchpad)
  - per name: `espeak-ng -v en-us -s 150 -w raw.wav "open <name>"`, then `ffmpeg -i raw.wav -ar 16000 -ac 1 -c:a pcm_s16le <n>.wav`, then `cargo run -- transcribe --dry-run <n>.wav`
  - run the 18 baseline names, then 2 s each of silence and quiet white noise (ffmpeg `anullsrc`, `anoisesrc=a=0.01`)
  - always `--dry-run`, so nothing opens or closes
  - done: more than 2 of 18 exact, Firefox and System Settings still right, and silence and noise give no text with a command verb. Otherwise stop and report.

## Fresh session
- [ ] 4. Write `docs/decisions/0011-app-name-prompt.md` from `git diff` + `PLAN.md`; update `docs/architecture.md` (module table, near line 33) and `docs/roadmap.md`
  - done: ADR has the before/after table from task 3 and says it is synthetic speech; then run Verify from `CLAUDE.md`
