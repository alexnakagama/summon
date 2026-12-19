Status: done 2026-12-18
# `summon focus <app>` / "switch to firefox"
**Goal:** bring the most recently used window of a running app to the front, by voice (`say`, `listen`, daemon) or typed. It never launches or closes anything.
**ADR:** builds on 0003 (KWin script), 0005 (when to act), 0006 (transcripts), 0010 (choices); new: 0013

## Decisions
- App not running → notify "{name} is not running", exit 1. No launch, so a misheard name starts nothing.
- Several windows → the topmost in `workspace.stackingOrder` (ordered bottom to top, so the last match). `windowList()` has no useful order.
- Activate with `workspace.activeWindow = window`, as KWin's bundled `minimizeall` script does.
- Extract the script runner from `KwinCloser` and share it, rather than copying the D-Bus setup and unload logic.
- New `src/focuser.rs` with its own trait, reusing `CloseError`: its messages are already generic, and renaming it would touch every closer file for no behaviour change.
- Spoken forms: "switch [to]", "focus [on]", "show [me]", "go to". "go" alone is not a verb, so "go open firefox" still opens.
- Same matcher thresholds and chooser as open/close; typed `focus` exits 4 on ambiguity, like typed `open`/`close`.

## Assumptions
- ⚠ Activating a window also restores it if minimized and switches virtual desktop (KWin 6.8.4 here). Task 5 checks this; if not, set `window.minimized = false` / `workspace.currentDesktop` in the script.
- ⚠ Stacking order is close enough to "most recently used"; "keep above" windows can skew it.
- If the app is already in front, focusing it again is a harmless success; no cycling between its windows.
- `eval` needs no code change: labels such as "switch to firefox" go through `command::parse`.

## Touches
- `src/focuser.rs` (new); `src/closer/kwin.rs`, `src/command.rs`, `src/cli.rs`, `src/main.rs`, `src/lib.rs` (modify)
- `docs/architecture.md`, `docs/setup.md`, `docs/roadmap.md`, `CLAUDE.md` (modify); `docs/decisions/0013-focus-window.md` (new)

## Risks
- The refactor touches the working close path, and unit tests don't reach KWin. Task 5 re-runs the real close test.
