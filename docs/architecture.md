# Architecture

> Status: **planned**. Only `src/main.rs` (cargo stub) exists. Update this file as modules land.

## Runtime shape

```
KDE custom shortcut (Meta+Space) ──runs──▶ summon trigger
                                              │ Unix socket ($XDG_RUNTIME_DIR/summon.sock)
                                              ▼
summon daemon (systemd --user service, model kept loaded)
  audio  ─▶ vad ─▶ stt ─▶ command ─▶ matcher ─▶ launcher | closer ─▶ notify
```

Milestone 1 skips the voice front-end: `summon open <app>` / `summon close <app>` call
`command → matcher → launcher|closer` directly.

## Planned modules

| Module     | Responsibility |
|------------|----------------|
| `cli`      | Subcommands: `open`, `close`, `list`, `daemon`, `trigger` |
| `index`    | Scan `.desktop` files (`/usr/share/applications`, `~/.local/share/applications`, `/var/lib/flatpak/exports/share/applications`, `~/.local/share/flatpak/exports/share/applications`); skip `NoDisplay`/`Hidden`; keep id, name, keywords, exec |
| `matcher`  | Fuzzy-match spoken name against names, keywords, and aliases (nucleo); return best + confidence |
| `command`  | Parse transcript into `Open(name)` / `Close(name)`; tolerate filler ("please", "the", "app") |
| `launcher` | Run `kstart --application <desktop-id>` with a ~5 s timeout; ids only from `index` (ADR 0004) |
| `closer`   | Load a KWin script via D-Bus that closes windows whose `desktopFileName` matches; fallback: SIGTERM to `app-<id>@*.service` units (ADR 0003) |
| `audio`    | Capture mic via cpal at 16 kHz mono |
| `vad`      | Detect speech start/end; stop recording after trailing silence; cap max length |
| `stt`      | whisper-rs, English model (`base.en`/`small.en`), loaded once |
| `ipc`      | Daemon ↔ `trigger` over a Unix socket |
| `config`   | `~/.config/summon/config.toml`: aliases, model path, hotkey-independent settings |
| `notify`   | Desktop notifications for result / errors |

## Key flows
- **Open:** transcript → `Open("fire fox")` → matcher → `org.mozilla.firefox` → `kstart --application
  org.mozilla.firefox` → Plasma/KIO runs it as `app-org.mozilla.firefox@<uuid>.service` (outlives summon).
- **Close:** transcript → `Close("firefox")` → matcher → desktop id `firefox` → KWin closes windows with
  `desktopFileName == "firefox"`; if none found / KWin fails → SIGTERM to `app-firefox@*.service` units.

## Verified platform facts (KDE Plasma/KWin 6.8.4)
- `kstart --application <id>`: returns in ~150 ms, window gets focus even from a systemd service, app
  runs in its own unit. **Hangs forever on an unknown id**, so always use a timeout.
- KWin scripting D-Bus API and logging quirks: see ADR 0003.
