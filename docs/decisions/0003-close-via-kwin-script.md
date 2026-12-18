# 0003: Close apps via KWin scripting over D-Bus

- Status: accepted
- Date: 2026-12-18

## Context
On Wayland, clients cannot close other clients' windows. Killing processes is abrupt (no "save changes?" prompt).

## Decision
Generate a small KWin script that closes windows whose `desktopFileName` matches the target app id,
load and run it through KWin's scripting D-Bus interface (via zbus). Fall back to SIGTERM only if no window was found or KWin is unavailable. Never SIGKILL. Same technique as `kdotool`.

Amended 2026-12-18 (see 0004): the fallback targets the app's systemd units `app-<id>@*.service`
(which Plasma and `kstart` create per launch) instead of searching processes by name. List them with
`ListUnitsByPatterns`, then `KillUnit(unit, "all", SIGTERM)` over systemd's D-Bus API. Never `StopUnit`,
because it escalates to SIGKILL. Apps not started as such a unit (e.g. from a terminal) only get the KWin path.

## Consequences
- KDE-specific (acceptable: target is KDE Plasma).
- Matching uses the same desktop ids as the launcher index, so open/close stay consistent.
- Verified on KWin 6.8.4 (2026-12-18, during the 0004 spike): `org.kde.KWin /Scripting`
  `org.kde.kwin.Scripting.loadScript(s path, s pluginName) → i id`, then
  `/Scripting/Script<id>` `org.kde.kwin.Script.run()`, then `unloadScript(s pluginName)`.
  `workspace.windowList()`, `workspace.activeWindow` and `window.desktopFileName` work.
  Script `print()` output does not reach the journal; `console.warn()` does. To get results back,
  use `callDBus` or the journal, not `print`.
