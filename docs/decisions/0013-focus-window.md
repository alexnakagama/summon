# ADR 0013: Switching to a running app with `summon focus`

Status: Accepted
Date: 2026-12-18

## Context
Saying "open firefox" starts an app, but there was no way to bring a running one to the front. It
must work by voice (`say`, `listen`, daemon) and typed, and never launch or close anything.

## Decisions
- `summon focus <app>`, or "switch [to]", "focus [on]", "show [me]" and "go to". "go" alone is not a
  verb, so "go open firefox" still opens. "to", "on" and "me" are dropped only after a focus verb.
- An app that is not running is reported as "{name} is not running" (exit 1). Nothing is launched, so
  a misheard name starts nothing.
- A one-shot KWin script (ADR 0003) sets `workspace.activeWindow`, as KWin's bundled `minimizeall`
  script does. With several windows it takes the last match in `workspace.stackingOrder`, which runs
  bottom to top; `windowList()` has no useful order.
- The script runner moved out of `KwinCloser` into `run_script`, shared by closing and focusing.
- `src/focuser.rs` has its own `WindowFocuser` trait and reuses `CloseError`, whose messages are
  already generic.
- Matcher thresholds and the chooser are the same as for open and close (ADR 0005, ADR 0010). Typed
  `focus` exits 4 on an ambiguous name.

## Checked on KWin 6.8.4
- Activating a window also restores it if minimized and switches to its virtual desktop, so the
  script does neither itself.
- With two windows, the last used one wins. With none, "is not running", exit 1.
- Closing KCalc still works after the runner was extracted.
- One miss, not reproduced: the first switch to a window behind Firefox reported "Switching to KCalc"
  but Firefox stayed active. 7 later runs passed, 4 of them on a fresh KCalc.

## Limits
- Stacking order only approximates "most recently used"; "keep above" windows can skew it.
- Success means the script found a window and asked KWin to activate it, not that it was activated.
- An app already in front stays there; there is no cycling between its windows.
