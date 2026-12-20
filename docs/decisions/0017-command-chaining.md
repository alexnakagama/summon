# ADR 0017: Command chaining

Status: Accepted
Date: 2026-12-20

## Context
One utterance ran one command (ADR 0006). "close spotify and switch to kate" ran only the first part.
Replaces "One command per utterance" in ADR 0006; extends ADR 0012 and ADR 0015.

## Decisions
- A transcript splits at "and", "then" or "and then" only when a command verb follows, so app names
  with "and" work without an alias. "go" and "full" start a command only as "go to" / "full screen".
  A trailing "and"/"then" is dropped.
- All or nothing before acting: one unparsable part or unmatched name means nothing runs. Ambiguous
  names are asked about up front, once per distinct name; a declined pick runs nothing.
- "it" is replaced by the previous command's object inside the parser (no new `Object` variant). A
  leading "it" stays an app name; "it" after "this" means "this"; "it" with open/focus is not a command.
- Steps run in order and stop at the first one that isn't `OK`. The message joins the steps run with
  "; " and the code is the last step's. So "close spotify and open kate" stops if Spotify isn't running.
- After an open, a later step on the same app waits for a window that wasn't there before
  (`src/watcher.rs`, `WindowWatcher` trait, `KwinWatcher`, polling every 250 ms). If the app already had
  windows and none appears in 3 s, its topmost is used; if it had none, it gives up after 10 s
  (`FAILED`, "{name} didn't open a window"). Windows are listed before the open only if a later step
  uses the app; a failed listing is `FAILED` and opens nothing. Single commands never call the watcher.
- `say` takes a `Tools` struct (launcher, windows, units, focuser, arranger, chooser, watcher) instead
  of one parameter per trait. `act_on_this` borrows `this`, as several steps may use it.
- Eval: `expected.toml` labels may be chains ("open firefox and move it to the left"). `judge` takes a
  list of actions: any no-match means nothing runs, else any ambiguous means `Asks`, else compare in order.
- Typed subcommands (`summon open ...`) stay single-command.

## Checked on KWin 6.8.4
`summon say` with real windows, all exit 0:
- "open kcalc and move it to the left/right", KCalc closed and already open: the new window moved. With
  KCalc already open, "open" starts a second instance.
- Firefox already open: the new window moved. The Firefox-closed case was not run, to keep the user's session.
- "open kcalc then maximize it and close it": all three ran, one window closed.
- "open kcalc and close nonsenseapp": `No app matches "nonsenseapp"`, exit 3, nothing opened.

## Limits
- A pause over 800 ms (`hangover_ms`) ends the recording, so only the first command runs. VAD is
  untouched until tested with a real microphone.
- "open firefox and switch to kate": Firefox's window may appear later and take focus. Not handled.
- Some apps show a short-lived normal window first or set `desktopFileName` late; the wait may pick
  the wrong window or time out.
- A misheard chain does more than a misheard command; the all-or-nothing check is the only guard.
- Close after open on the same app closes all its windows, like any named close.
- "move kate and put it left" is not a command (the first move has no place).
