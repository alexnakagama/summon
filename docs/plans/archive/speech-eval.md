Status: done 2026-12-18
# `summon eval <dir>`: score speech accuracy on your own recordings
**Goal:** run labelled WAV files through hear → parse → match without acting, and report hits, misses and time per file, so `base.en` vs `small.en` and the app-name prompt can be judged on a real voice.
**ADR:** builds on 0005 (when to act), 0007 (accuracy unmeasured), 0011 (prompt); new: 0012

## Decisions
- Labels live in `<dir>/expected.toml`, a flat table of `"file.wav" = "open firefox"` — `toml` is already a dependency. An empty string means "nothing should happen" (silence, noise).
- Score the resolved action (verb + desktop id), not the transcript text — "Open fire fox." is a hit if it opens Firefox.
- Four results: `ok`, `WRONG` (would act on the wrong thing), `asks` (ambiguous), `missed` (no command or no match). `WRONG` is counted separately because it is the only harmful one.
- New module `src/eval.rs` calls `command::parse` and `matcher::best` directly; it takes no launcher, closer or chooser, so it cannot act.
- A label that doesn't resolve to one app is an error before the model loads, not a miss.
- Results go to stdout with no desktop notification. Exit 0 if every file is `ok`, otherwise 1.
- Compare models by running twice with `--model`; `--no-prompt` passes an empty prompt.

## Assumptions
- ⚠ Labels resolve against the apps installed on this machine, so scores aren't comparable across machines.
- WAVs in the folder without a label are ignored.
- Recordings go in `models/samples/` (already gitignored), made with `summon listen --dry-run --save`.
- Out of scope: VAD thresholds in config. Saved recordings are already trimmed, so `eval` can't judge them.

## Touches
- `src/eval.rs` (new), `src/lib.rs`, `src/main.rs` (modify)
- `docs/setup.md`, `docs/architecture.md`, `docs/roadmap.md`, `docs/decisions/0012-speech-eval.md` (new)

## Risks
- Mic capture has never run on real hardware (ADR 0008). If `listen --save` is broken, there is nothing to score.
- Timings from a debug build may mislead; compare models with `cargo run --release`.
