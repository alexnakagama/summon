# ADR 0014: Minimize, maximize, full screen and restore

Status: Accepted
Date: 2026-12-18

## Context
A running app's windows could be switched to or closed, but not minimized, maximized or made full
screen. It must work by voice (`say`, `listen`, daemon) and typed, and never launch or close anything.

## Decisions
- `summon minimize|maximize|fullscreen|restore <app>`, flat like `open`, `close` and `focus`.
- Spoken: "minimize"/"minimise"/"hide", "maximize"/"maximise", "fullscreen"/"full screen"/
  "full-screen", "restore"/"unmaximize". "full" is a verb only before "screen". The verb comes first,
  so "make firefox full screen" is not understood.
- `src/arranger.rs` has one `WindowArranger` trait method taking a `WindowAction`, not four traits, as
  the actions differ in a few script lines. It runs a one-shot KWin script through `run_script`
  (ADR 0003, ADR 0013) and reuses `CloseError`.
- `minimize` acts on all the app's normal windows, else minimizing the topmost would reveal the next
  one. The others act on the topmost in `workspace.stackingOrder`, as `focus` does.
- `maximize`, `fullscreen` and `restore` also set `workspace.activeWindow`, so the change is visible.
- `restore` leaves full screen, unmaximizes and unminimizes: one spoken undo for all three.
- A window that does not allow the action (`minimizable`, `maximizable`, `fullScreenable`) is
  reported as "{name} can't be ...", and a stopped app as "{name} is not running" (both exit 1).
- Matcher thresholds and the chooser are the same as for `focus` (ADR 0005, ADR 0010). Typed commands
  exit 4 on an ambiguous name.

## Checked on KWin 6.8.4
Checked on 2026-12-18 with KCalc, with one and two windows.

- `window.setMaximize(vertically, horizontally)` and writing `window.fullScreen` work from a script.
- All four actions, `restore` from each state and from combined states, and an app that is not running
  behaved as above. `focus` still restores a minimized window.
- A full screen window is not maximizable, so "maximize" then says "can't be maximized". This was the
  only check of the unsupported case; no fixed-size window was tried.
- One miss, not reproduced in 3 retries: a window restored from full screen was not left active.

No deviations from the plan; the checks needed no code change.

## Limits
- `restore` does not fully undo `minimize` with several windows: it brings back only the topmost.
- `minimize` succeeds if any window could be minimized.
- Success means the script asked KWin for the change, not that KWin applied it.
