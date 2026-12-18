# ADR 0004: Launch apps through KDE's launcher (`kstart --application`)

Status: Accepted (2026-12-18, after spike)
Date: 2026-12-18

## Context
`summon open <app>` must start the matched `.desktop` entry. Milestone 1 needs this first, and Milestone 2
runs it from a long-lived daemon. Constraints:

- **Target:** KDE Plasma 6.8.4 on Wayland (Fedora). Checked on this machine.
- **Fully offline, local only** (CLAUDE.md).
- **Apps must outlive summon.** The daemon is a systemd user service (0002). Children left in its cgroup
  are killed when the service stops or restarts.
- **Close must find what open started** (0003): the SIGTERM fallback needs a reliable way to locate an
  app's processes.
- **Entries vary:** `Exec` field codes (`%u %F …`); `DBusActivatable=true` apps (6 here, e.g. Spectacle,
  Elisa); Flatpak exports (`flatpak run …`).
- **Wayland focus:** a window opened by a background process may not get focus without an XDG
  activation token.

Observed on this machine: Plasma starts apps as transient systemd units named
`app-<desktop-id>@<uuid>.service` (e.g. `app-foot@d506….service`). Available tools: `kstart`,
`kioclient`, `gtk-launch`, `gio`, `systemd-run`, `busctl`.

## Options considered

### A. Parse `Exec` ourselves and spawn detached (`setsid`)
Strip field codes, split the command line, then spawn with no inherited stdio.
- Pros: no external tool; full control; easy to test.
- Cons: we must reimplement the spec's quoting and field-code rules. D-Bus activation is not
  handled. The app stays in summon's cgroup, so stopping the daemon kills it. No systemd unit, so close
  falls back to guessing processes by name. No activation token.

### B. `gtk-launch <id>` / `gio launch <file>`
GLib's launcher handles field codes and DBusActivatable.
- Pros: correct parsing; installed here.
- Cons: not KDE-native. Not verified whether it creates a separate systemd unit here, so the cgroup
  problem from A may remain. GTK/GLib dependency on a Qt desktop.

### C. `kstart --application <id>` (KDE's own launch path)
Uses KIO's ApplicationLauncherJob, the same path Plasma's menu and KRunner use.
- Pros: behaves like a launch from the Plasma menu. It handles field codes, DBusActivatable and Flatpak.
  It puts each app in its own `app-<id>@….service`, so the app outlives the daemon. It also gives a stable
  handle for closing: `systemctl --user stop 'app-<id>@*'` sends a graceful SIGTERM to the whole
  cgroup, including apps started from the Plasma menu.
- Cons: depends on an external binary (`kstart`, from kde-cli-tools) and adds one process spawn per
  launch (~tens of ms). Whether the new window gets focus when started from a background daemon is
  **unverified**. Whether `kstart` returns before or after the app exits is **unverified**.

### D. Native: own `Exec` parsing + systemd `StartTransientUnit` over D-Bus (zbus)
Recreate C ourselves: create an `app-<id>@<uuid>` unit through systemd's D-Bus API, and call
`org.freedesktop.Application.Activate` for DBusActivatable apps.
- Pros: no external binary; same cgroup benefits as C; full control.
- Cons: the most code: parsing from A plus systemd and D-Bus wiring, and we'd still have to solve
  activation tokens ourselves. Too much for Milestone 1.

## Comparison
The most important criteria are surviving a daemon restart, having a handle for closing, and correctness
across entry types. Effort comes next.

| Criterion                         | A: own spawn | B: gtk-launch | C: kstart   | D: native systemd |
|-----------------------------------|--------------|---------------|-------------|-------------------|
| Survives daemon restart           | ✗            | ? (unverified) | ✓          | ✓                 |
| Handle for close fallback (0003)  | weak (by name)| ?            | ✓ unit name | ✓ unit name       |
| Field codes / DBus / Flatpak      | partial      | ✓             | ✓           | partial, our code |
| Matches Plasma's own behaviour    | ✗            | ✗             | ✓           | mostly            |
| Wayland focus                     | ✗            | ?             | ? (spike)   | ✗ unless built    |
| External dependency               | none         | GTK tool      | kde-cli-tools | none            |
| Effort                            | medium       | low           | low         | high              |

## Decision
**C: `kstart --application <desktop-id>`**, behind a `Launcher` trait (docs/conventions.md).

It is the least code. It starts apps exactly the way Plasma does, which solves the two hard problems
for free: apps survive the daemon, and each app gets a unit that the close fallback can target.

Close fallback detail: send SIGTERM to the units with `KillUnit(name, "all", 15)` on systemd's D-Bus
API (same as `systemctl --user kill --signal=SIGTERM 'app-<id>@*'`), **not** `stop`. `stop` escalates to
SIGKILL after the stop timeout, which would break the "never SIGKILL" rule. A and B
leave the cgroup problem open. D gives the same result as C, with much more code.

## Consequences
- Gains: correct handling of every entry type; consistent with how Plasma tracks apps; a simpler,
  more reliable close fallback (stop the systemd unit instead of searching processes by name).
- Costs / risks accepted: runtime dependency on `kstart` (summon is KDE-only anyway; give a clear error
  if it's missing). One extra process per launch.
- **Spike before implementing** (~15 min, manual): from a terminal and from a
  `systemd-run --user` context, run `kstart --application org.kde.kcalc` and check:
  1. the window opens focused;
  2. `kstart` returns right away and its exit code reports a bad id;
  3. the app runs in its own `app-org.kde.kcalc@….service`.
  Done: see the results below.
- **Spike results (2026-12-18, Plasma/KWin 6.8.4, kde-cli-tools 6.8.4):**
  | Check | From terminal | From `systemd-run --user` service |
  |---|---|---|
  | Window opens focused | ✓ | ✓ (took focus from Firefox) |
  | `kstart` returns promptly, rc=0 | ✓ 120 ms | ✓ 156 ms |
  | Own `app-org.kde.kcalc@<uuid>.service` unit | ✓ | ✓ (not in the caller's cgroup) |
  | `systemctl --user stop 'app-org.kde.kcalc@*'` closes it cleanly | ✓ | ✓ |
  | Unknown id (`org.example.doesnotexist`) | ✗ **hangs forever**: no output, no dialog, never exits | — |

  Consequence: only pass ids that come from summon's own `.desktop` index, and always run `kstart`
  with a timeout (~5 s). If the timeout fires, kill it and report an error.
- Revisit if: the spike shows unfocused windows or a blocking/unreliable `kstart`. The next choice
  would be D. Also revisit if summon ever targets a non-KDE desktop.

## Follow-ups
- ~~Update 0003's SIGTERM fallback to target `app-<id>@*.service` units.~~ Done 2026-12-18.
- Then use plan-feature for Milestone 1 (index → matcher → `open` → `close`).
