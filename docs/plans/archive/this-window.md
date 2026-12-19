Status: done 2026-12-19
# "This window" commands
**Goal:** "close this", "minimize this", "maximize this", "full screen this" and "restore this" act on the window that was focused when the user triggered summon, by voice or `summon say`.
**ADR:** builds on 0003 (KWin script), 0005, 0006, 0013, 0014; new: 0015

## Decisions
- The window is captured when listening starts, not after transcription: focus can move in the seconds between.
- Capture runs on a thread and is joined before acting, so a slow KWin never delays the mic.
- "This" is exactly "this", "this window" or "this one" after a close or window-control verb. "close this app" also works, as "app" is filler. Anything longer stays an app name.
- A bare "close" still does nothing.
- "close this" closes only that window, never sends SIGTERM and never asks the chooser.
- Only normal windows are captured, so the desktop, panels and dialogs are refused.
- Reuse `WindowCloser` and `WindowArranger` with a `Target` (app or window) instead of adding traits.
- KWin replies become strings, since a window id is a UUID and `Report` carries only an `i32`.
- "open this" and "switch to this" stay app-name lookups. Typed `summon close this` is unchanged: use `say`.

## Assumptions
- ⚠ `String(window.internalId)` is a stable id that compares equal in a later script. Unverified on KWin 6.8.4; task 4 checks it before anything depends on it.
- ⚠ The KDE shortcut and the "Listening…" notification do not take focus. Task 7 checks.
- From a terminal, `summon say "close this"` targets that terminal.

## Touches
- `src/active.rs` (new); `src/closer/mod.rs`, `src/closer/kwin.rs`, `src/arranger.rs`, `src/focuser.rs`, `src/command.rs`, `src/eval.rs`, `src/cli.rs`, `src/main.rs`, `src/lib.rs` (modify)
- `docs/architecture.md`, `docs/setup.md`, `docs/roadmap.md`, `CLAUDE.md` (modify); `docs/decisions/0015-this-window.md` (new)

## Risks
- A misheard "close this" has no app name to check against. The graceful close still lets apps ask about unsaved work, but a window without such a prompt is gone.
- Tasks 1-3 change the reply and target code that open windows already rely on; task 7 rechecks named commands.
