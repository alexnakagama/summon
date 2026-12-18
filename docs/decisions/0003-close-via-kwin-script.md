# 0003: Close apps via KWin scripting over D-Bus

- Status: accepted
- Date: 2026-12-18

## Context
On Wayland, clients cannot close other clients' windows. Killing processes is abrupt (no "save changes?" prompt).

## Decision
Generate a small KWin script that closes windows whose `desktopFileName` matches the target app id,
load and run it through KWin's scripting D-Bus interface (via zbus). Fall back to SIGTERM on the matching
process only if no window was found or KWin is unavailable. Never SIGKILL. Same technique as `kdotool`.

## Consequences
- KDE-specific (acceptable: target is KDE Plasma).
- Matching uses the same desktop ids as the launcher index, so open/close stay consistent.
- TODO(verify): KWin scripting D-Bus method names on the installed Plasma version.
