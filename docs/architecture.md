# Architecture

> Status: Milestone 1 (text CLI) is built. The command parser, speech-to-text and one-shot microphone capture (`summon listen`, not yet tried with a real microphone) are built; the daemon modules below are **planned**.

## Runtime shape

```
KDE custom shortcut (Meta+Space) ──runs──▶ summon trigger
                                              │ Unix socket ($XDG_RUNTIME_DIR/summon.sock)
                                              ▼
summon daemon (systemd --user service, model kept loaded)
  audio  ─▶ vad ─▶ stt ─▶ command ─▶ matcher ─▶ launcher | closer ─▶ notify
```

Milestone 1 skips the voice front-end: `summon open <app>` / `summon close <app>` call
`cli → matcher → launcher|closer` directly; `summon say <text>` runs `command` first, standing in for
speech, and `summon transcribe <file.wav>` runs `stt` before that. `summon listen` records with `audio` and `vad`
instead of reading a file (`src/main.rs` only parses arguments and wires them up).

## Modules

| Module     | Responsibility |
|------------|----------------|
| `cli`      | What `open`, `close`, `say`, `transcribe`, `listen` and `list` do, with exit codes: 0 ok, 1 failed, 3 no match, 4 unclear, 5 no command heard |
| `command`  | Parse a transcript into a verb (`Open`/`Close`) and an app name; drop filler words (ADR 0006) |
| `index`    | Scan `applications/` under `$XDG_DATA_HOME` and `$XDG_DATA_DIRS`; first id wins; skip `NoDisplay`/`Hidden`/non-applications; keep id, name, generic name, keywords, path |
| `matcher`  | Exact alias, then exact name, then nucleo fuzzy match; acts only if the best is near-perfect and well ahead of the runner-up |
| `launcher` | `Launcher` trait: `kstart --application <desktop-id>` with a 5 s timeout; ids only from `index` (ADR 0004) |
| `closer`   | `WindowCloser` (one-shot KWin script, reports over D-Bus) and `UnitKiller` (SIGTERM to `app-<id>@*.service`) (ADR 0003) |
| `config`   | `~/.config/summon/config.toml`: `model`, `[aliases]` |
| `stt`      | `Transcriber` trait: whisper-rs with a local English model; reads 16 kHz WAV files (ADR 0007), writes them for `listen --save` |
| `audio`    | `AudioSource` trait: default mic via cpal, downmixed and resampled to 16 kHz mono; `record` reads one utterance (ADR 0008) |
| `vad`      | Energy-based endpointing: detect speech start, stop after trailing silence, cap the length (ADR 0008) |
| `notify`   | `Notifier` trait: desktop notifications for results and errors |

## Planned modules

| Module    | Responsibility |
|-----------|----------------|
| `ipc`     | `daemon` and `trigger` over a Unix socket |

## Key flows
- **Open:** transcript → `Open("fire fox")` → matcher → `org.mozilla.firefox` → `kstart --application
  org.mozilla.firefox` → Plasma/KIO runs it as `app-org.mozilla.firefox@<uuid>.service` (outlives summon).
- **Close:** transcript → `Close("firefox")` → matcher → desktop id `firefox` → KWin closes windows with
  `desktopFileName == "firefox"`; if none found or KWin is unavailable → SIGTERM to `app-firefox@*.service` units. No SIGTERM
  when KWin was reached but did not reply, so a "save changes?" prompt is never discarded.

## Verified platform facts (KDE Plasma/KWin 6.8.4)
- `kstart --application <id>`: returns in ~150 ms, window gets focus even from a systemd service, app
  runs in its own unit. **Hangs forever on an unknown id**, so always use a timeout.
- KWin scripting D-Bus API and logging quirks: see ADR 0003.
