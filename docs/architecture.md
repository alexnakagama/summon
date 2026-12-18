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
| `launcher` | Launch detached (new session, no inherited stdio); strip `%u %F …` field codes from `Exec` |
| `closer`   | Load a KWin script via D-Bus that closes windows whose `desktopFileName` matches; SIGTERM fallback |
| `audio`    | Capture mic via cpal at 16 kHz mono |
| `vad`      | Detect speech start/end; stop recording after trailing silence; cap max length |
| `stt`      | whisper-rs, English model (`base.en`/`small.en`), loaded once |
| `ipc`      | Daemon ↔ `trigger` over a Unix socket |
| `config`   | `~/.config/summon/config.toml`: aliases, model path, hotkey-independent settings |
| `notify`   | Desktop notifications for result / errors |

## Key flows
- **Open:** transcript → `Open("fire fox")` → matcher → `firefox.desktop` → launcher.
- **Close:** transcript → `Close("firefox")` → matcher → desktop id `firefox` → KWin closes windows with
  `desktopFileName == "firefox"`; if none found / KWin fails → SIGTERM matching process.

TODO(verify): exact KWin D-Bus interface/method names for loading and running scripts on the installed Plasma version.
