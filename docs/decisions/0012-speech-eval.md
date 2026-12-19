# ADR 0012: Scoring speech accuracy with `summon eval`

Status: Accepted
Date: 2026-12-18

## Context
Accuracy with a real voice is unmeasured (ADR 0007), and the app-name prompt was only tried on
synthetic speech (ADR 0011). Comparing models or prompts needs a repeatable score.

## Decisions
- `summon eval <dir>` reads WAV files labelled in `<dir>/expected.toml`, a flat `"file.wav" =
  "open firefox"` table. An empty label means nothing should happen. Unlabelled WAVs are ignored.
- The score is the resolved action (verb and desktop id), not the text: "Open fire fox." is `ok` if it
  would open Firefox.
- Verdicts: `ok`, `WRONG` (would act on the wrong thing), `asks` (ambiguous) and `missed` (no command
  or no match). Only `WRONG` is harmful, so it is counted on its own.
- `src/eval.rs` calls `command::parse` and `matcher::best` directly and takes no launcher, closer or
  chooser, so it cannot act.
- A label that does not resolve to one app, an unreadable WAV or an empty table fails before the model
  loads. A transcription failure aborts the run; hearing nothing scores as an empty transcript.
- Only transcription is timed. Results go to stdout with no notification. Exit 0 if every file is
  `ok`, otherwise 1.
- To compare, run twice with `--model`, or with and without `--no-prompt`.

## Deviation from the plan
An ambiguous name scores `asks` even when the verb is wrong, because nothing acts without a pick.

## Limits
- Labels resolve against the installed apps, so scores are not comparable across machines.
- VAD is not judged: saved recordings are already trimmed.
- A silent recording goes straight to whisper, while `listen` can stop before transcribing when the VAD
  heard no speech. `eval` may therefore report a false `asks` or `WRONG` that `listen` would not.
- Time the models with `--release`; debug timings mislead.
