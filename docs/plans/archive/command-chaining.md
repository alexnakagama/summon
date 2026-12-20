Status: done 2026-12-20

# Command chaining
**Goal:** one utterance runs several commands in order: "close spotify and switch to kate", "open firefox and move it to the left".
**ADR:** new 0017 at the end; replaces "One command per utterance" in [0006](../../decisions/0006-transcript-commands.md), extends [0012](../../decisions/0012-speech-eval.md) and [0015](../../decisions/0015-this-window.md)

## Decisions
- Split at "and", "then" or "and then" only when a command verb follows — names containing "and" then work without an alias.
- All or nothing before acting: one unparsable part or unmatched name means nothing runs. Ambiguous names are asked about up front, once per distinct name.
- "it" is replaced by the previous command's object inside the parser — no new `Object` variant. A leading "it" stays an app name, as today.
- Run in order and stop at the first step that isn't `OK`; the message joins the steps run with "; ", the code is the last step's.
- After an open, a later step on the same app waits for a window that wasn't there before. If the app already had windows and no new one comes in 3 s, use its topmost; if it had none, give up after 10 s.
- `say` takes a `Tools` struct instead of one parameter per trait — it already has 10 parameters and gains another.
- Typed subcommands (`summon open ...`) stay single-command.

## Assumptions
- ⚠ "close spotify and open kate" stops if Spotify isn't running, as that is `FAILED` today.
- ⚠ A pause over 800 ms (`hangover_ms`) ends the recording, so only the first command runs. VAD is left alone until tested with a real mic.
- Close after open on the same app closes all its windows, like any named close.

## Touches
- `src/command.rs`, `src/cli.rs`, `src/eval.rs`, `src/main.rs`, `src/lib.rs` (modify), `src/watcher.rs` (new)
- `docs/architecture.md`, `docs/setup.md`, `docs/roadmap.md`, `docs/decisions/0006-transcript-commands.md` (modify)

## Risks
- Some apps may show a short-lived normal window first, or set `desktopFileName` late; the wait could pick the wrong window or time out. Task 7 checks this.
- "open firefox and switch to kate": Firefox's window may appear later and take focus. Not handled; record as a limit.
- A misheard chain does more than a misheard single command; the all-or-nothing check is the only guard.
