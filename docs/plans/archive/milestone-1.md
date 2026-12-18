Status: done 2026-12-18

# Milestone 1: text CLI
**Goal:** `summon open|close|list <app>` without voice.   **ADR:** docs/decisions/0003, 0004
## Decisions
- Library + binary: logic in `src/lib.rs` modules, `src/main.rs` only sets up clap. No tokio yet; zbus 6 blocking API.
- Side effects behind traits: `Launcher`, `WindowCloser` (KWin), `UnitKiller` (systemd), `Notifier`; tests use fakes.
- App list read from `$XDG_DATA_HOME` + `$XDG_DATA_DIRS`/applications (covers Flatpak here), first id wins, skip NoDisplay/Hidden.
- Matching with nucleo-matcher on name, generic name, keywords and aliases; exact name/alias match always wins.
- Unclear matches don't act: print the top 3 candidates and exit non-zero (open and close).
- KWin script reports how many windows it closed by calling back over D-Bus to a temporary `org.summon.Callback` name summon owns.
- Backup close only when 0 windows were closed: `ListUnitsByPatterns("app-<id>@*")` then `KillUnit(.., "all", 15)`.

## Assumptions to check
- ⚠ Confidence threshold: a fixed score ratio (best ≥ 1.5× the runner-up); will be tuned by hand on your 266 apps.
- ⚠ KWin `callDBus` from a script can reach a name summon owns for a moment. If not, fall back to reading `console.warn` lines from the journal.
- The first `.desktop` id found wins (user overrides system), as the XDG spec says.
- No `--dry-run` flag in Milestone 1; `list` is enough for debugging.

## Risks
- Windows of apps that host several apps (browser PWAs, Electron) may report a `desktopFileName` that isn't the app's id.
- A "save changes?" prompt keeps the window open; that still counts as closed, with no backup kill.
