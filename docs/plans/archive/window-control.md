Status: done 2026-12-18
# Window control: minimize, maximize, fullscreen, restore
**Goal:** "minimize firefox", "maximize firefox", "full screen firefox" and "restore firefox", by voice (`say`, `listen`, daemon) or typed. Never launches or closes anything.
**ADR:** builds on 0003 (KWin script), 0005, 0006, 0010, 0013; new: 0014

## Decisions
- One trait method taking an action, not four traits: the actions differ only in a few script lines.
- `minimize` acts on all the app's normal windows (else the next one is just revealed); the others act on the topmost in `workspace.stackingOrder`, as `focus` does.
- The others also set `workspace.activeWindow`, so the changed window is visible.
- `restore` = leave fullscreen, unmaximize and unminimize. It is the spoken undo for all three.
- Windows that don't allow the action (`minimizable`, `maximizable`, `fullScreenable`) report "can't be ..." rather than a false success.
- Same matcher thresholds and chooser as `focus`; typed commands exit 4 on ambiguity.
- Four flat subcommands (`summon minimize <app>`), matching `open`/`close`/`focus`.

## Assumptions
- ⚠ KWin 6.8.4 scripts can call `window.setMaximize(v, h)` and write `window.fullScreen`. Only `minimized`/`minimizable` are confirmed (bundled `minimizeall` script); the other names only appear in libkwin. Task 4 checks.
- Verb comes first: "make firefox full screen" is out of scope.
- `eval` and `prompt` need no code change: labels go through `command::parse`; the prompt holds app names only.

## Touches
- `src/arranger.rs` (new); `src/command.rs`, `src/cli.rs`, `src/main.rs`, `src/lib.rs` (modify)
- `docs/architecture.md`, `docs/setup.md`, `docs/roadmap.md`, `CLAUDE.md` (modify); `docs/decisions/0014-window-control.md` (new)

## Risks
- KWin may apply fullscreen/maximize asynchronously, so `restore` on a fullscreen and maximized window may need a different order. Unit tests only see the script text; task 4 is the real check.
