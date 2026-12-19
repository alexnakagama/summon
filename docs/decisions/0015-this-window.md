# ADR 0015: "This window" commands

Status: Accepted
Date: 2026-12-19

## Context
Closing and window control needed an app name, so there was no way to act on the window in use, or on
one window of an app with several.

## Decisions
- "close", "minimize", "maximize", "full screen" and "restore" followed by exactly "this",
  "this window" or "this one" act on the focused window. "close this app" also works, as "app" is
  filler. Anything longer ("close this editor") stays an app name, and so does "this" after "open" or
  "switch to". A bare "close" still does nothing.
- It works by voice and with `summon say`. Typed `summon close this` is still an app-name lookup.
- The window is captured when listening starts, not after transcription, as focus can move while the
  user talks. `listen` and the daemon capture on a thread, so a slow KWin never delays the mic, and
  join it before acting. `say` and `transcribe` capture just before acting.
- A failed capture only matters for "this": named commands run as before.
- `src/active.rs` runs a one-shot KWin script (ADR 0003) that reports
  `internalId<TAB>desktopFileName`, or nothing unless `workspace.activeWindow` is a normal window, so
  the desktop, panels and dialogs are refused.
- `WindowCloser` and `WindowArranger` take a `Target` (an app or one window) instead of gaining new
  traits.
- KWin replies are now strings (`Report(s)`), as a window id is a UUID and did not fit the old `i32`.
- "close this" closes only that window. It never sends SIGTERM and never asks the chooser.
- Messages name the app found by the window's `desktopFileName`, else say "this window". Without a
  window: "No window to act on"; if it closed in the meantime: "{name} is no longer open" (both
  exit 1).
- `summon eval` scores "this" as the id `this window`.

## Checked on KWin 6.8.4
Checked on 2026-12-19 with KCalc, with two windows.

- `String(window.internalId)` compares equal in a later script.
- Each action on "this" changed only the focused window, and "close this" on the desktop was refused.
- Through the daemon and the KDE shortcut, the captured window was the one in use: neither the
  shortcut nor the "Listening…" notification took focus.
- Named `close`, `maximize`, `restore`, `minimize` and `focus` still worked.

No deviations from the plan.

## Limits
- "This" is whatever had focus at capture time. In a scripted check, focus moved just before the
  capture and "close this" closed a Firefox window in use.
- From a terminal, `summon say "close this"` targets that terminal.
- A misheard "close this" has no app name to check against. The close is graceful, so apps can ask
  about unsaved work, but a window without such a prompt is gone.
