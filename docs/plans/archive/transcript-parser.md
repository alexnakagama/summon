Status: done 2026-12-18

# Transcript command parser + `summon say`
**Goal:** turn raw Whisper-style text ("Uh, could you open Firefox, please?") into open/close of one app, testable without a microphone.   **ADR:** builds on `docs/decisions/0005-when-to-act.md`

## Decisions
- New pure module `src/command.rs`, no new dependencies — token normalization, not regex
- Normalize: lowercase, strip punctuation, drop filler/politeness words (uh, um, please, could, can, you, would, hey, summon, the, app) — Whisper output is chatty
- First verb word wins: open/launch/start/run → `Open`; close/quit/exit/kill/stop → `Close`
- "kill" goes through the graceful close path (KWin first, SIGTERM fallback, never SIGKILL) — hard rule in `CLAUDE.md`
- App = the words after the verb, joined with spaces; fuzzy matching stays in `matcher::best`, which already absorbs "fire fox"
- No verb or empty app → `None`; `cli::say` reports `Didn't catch a command in "<text>"`, exit code `UNRECOGNIZED = 5`, does nothing
- `cli::say` delegates to `cli::open`/`cli::close`, so ADR 0005 thresholds apply unchanged

## Assumptions
- ⚠ One command per utterance: app text is cut at "and", so "open firefox and close spotify" runs only the first command
- ⚠ No wake word: the KDE shortcut (ADR 0002) already marks intent
- Filler and verb lists are constants in `command.rs`, tuned by use like the matcher constants

## Touches
- `src/command.rs` (new), `src/lib.rs`, `src/cli.rs`, `src/main.rs` (modify)
- `docs/roadmap.md`, `docs/architecture.md` (modify), `docs/decisions/0006-transcript-commands.md` (new)

## Risks
- Whisper may produce phrasings not covered (e.g. "fire up", "bring up"); extend lists from real transcripts
- Cutting at "and" breaks app names containing "and" (rare; an alias covers it)
