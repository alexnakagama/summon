# Architecture

> Status: the text CLI, command parser, speech-to-text, microphone capture and the daemon with its trigger are built. Nothing has been tried with a real microphone yet.

## Runtime shape

```
KDE custom shortcut (Meta+Space) ──runs──▶ summon trigger
                                              │ Unix socket ($XDG_RUNTIME_DIR/summon.sock)
                                              ▼
summon daemon (systemd --user service, model kept loaded)
  audio  ─▶ vad ─▶ stt ─▶ command ─▶ matcher ─▶ launcher | closer | focuser | arranger | media | volume ─▶ notify
```

Milestone 1 skips the voice front-end: `summon open <app>` / `summon close <app>` /
`summon focus <app>` call `cli → matcher → launcher|closer|focuser` directly, as `summon minimize|maximize|fullscreen|restore <app>`
and `summon move <app> --to <place>` do with `arranger`; `summon say <text>` runs `command` first, standing in for
speech (a chain runs in order, all or nothing before acting, ADR 0017), and `summon transcribe <file.wav>` runs `stt` before that. `summon listen` records with `audio` and `vad`
instead of reading a file. When a command says "this" ("close this"), it acts on the window `active`
captured, at the start of recording for `listen` and the daemon (ADR 0015). `summon daemon` runs the same pipeline once per `summon trigger`, with the
model loaded once (ADR 0009); a second trigger while recording ends it at once (ADR 0020). `summon eval <dir>` runs `stt → command → matcher` on labelled recordings
and only scores the result (ADR 0012). `src/main.rs` only parses arguments and wires the modules up.

## Modules

| Module     | Responsibility |
|------------|----------------|
| `cli`      | What `open`, `close`, `focus`, `minimize`, `maximize`, `fullscreen`, `restore`, `move`, `say`, `transcribe`, `listen` and `list` do, with exit codes: 0 ok, 1 failed, 3 no match, 4 unclear, 5 no command heard, 6 daemon lost its socket |
| `command`  | Parse a transcript into a list of commands, each a verb (`Open`/`Close`/`Focus`/`Arrange`/`Media`/`Volume`) and an app name, "this" or the default player/output, with the place for a move; split at "and"/"then", resolve "it", drop filler words (ADR 0006, ADR 0015, ADR 0016, ADR 0017) |
| `index`    | Scan `applications/` under `$XDG_DATA_HOME` and `$XDG_DATA_DIRS`; first id wins; skip `NoDisplay`/`Hidden`/non-applications; keep id, name, generic name, keywords, path |
| `chooser`  | `Chooser` trait: on an ambiguous match, a notification with one button per candidate (ADR 0010) |
| `matcher`  | Exact alias, then exact name, then nucleo fuzzy match; acts only if the best is near-perfect and well ahead of the runner-up |
| `launcher` | `Launcher` trait: `kstart --application <desktop-id>` with a 5 s timeout; ids only from `index` (ADR 0004) |
| `active`   | Captures the focused normal window with a one-shot KWin script (ADR 0015) |
| `closer`   | `WindowCloser` (one-shot KWin script on a `Target`, an app or one window; reports over D-Bus) and `UnitKiller` (SIGTERM to `app-<id>@*.service`) (ADR 0003) |
| `focuser`  | `WindowFocuser` trait: activates the app's topmost window with the same KWin script runner (ADR 0013) |
| `arranger` | `WindowArranger` trait: minimizes all the targeted windows, or maximizes, fullscreens, restores, tiles or moves to a desktop the topmost, with the same runner (ADR 0014, ADR 0016) |
| `watcher`  | `WindowWatcher` trait: lists an app's normal windows and waits for a new one, so a chain can act on a window it just opened (ADR 0017) |
| `media`    | `MediaPlayer` trait: MPRIS players over D-Bus; picks the player (playing first) and sends play, pause, next, previous (ADR 0018) |
| `volume`   | `Volume` trait: `wpctl` raises, lowers, mutes or unmutes the default output by 5% steps (ADR 0018) |
| `config`   | `~/.config/summon/config.toml`: `model`, `[aliases]` |
| `stt`      | `Transcriber` trait: whisper-rs with a local English model; reads 16 kHz WAV files (ADR 0007), writes them for `listen --save` |
| `prompt`   | App names and alias keys as whisper's initial prompt (ADR 0011) |
| `audio`    | `AudioSource` trait: default mic via cpal, downmixed and resampled to 16 kHz mono; `record` reads one utterance (ADR 0008) |
| `vad`      | Energy-based endpointing: detect speech start, stop after trailing silence, cap the length (ADR 0008) |
| `notify`   | `Notifier` trait: desktop notifications for results and errors |
| `eval`     | Labels in `expected.toml`, verdict per transcript and the report; cannot act (ADR 0012) |
| `ipc`      | The daemon's trigger socket: bind, send, wait for and discard triggers (ADR 0009) |

## Key flows
- **Open:** transcript → `Open("fire fox")` → matcher → `org.mozilla.firefox` → `kstart --application
  org.mozilla.firefox` → Plasma/KIO runs it as `app-org.mozilla.firefox@<uuid>.service` (outlives summon).
- **Close:** transcript → `Close("firefox")` → matcher → desktop id `firefox` → KWin closes windows with
  `desktopFileName == "firefox"`; if none found or KWin is unavailable → SIGTERM to `app-firefox@*.service` units. No SIGTERM
  when KWin was reached but did not reply, so a "save changes?" prompt is never discarded.

- **Focus:** transcript → `Focus("firefox")` → matcher → desktop id → KWin activates the topmost window
  with that `desktopFileName`; if there is none, "not running" and nothing is launched.
- **Window control:** transcript → `Arrange(Maximize)` + `"firefox"` → matcher → desktop id → KWin changes
  the app's window(s); "not running" or "can't be maximized" otherwise, and nothing is launched.
- **Placement:** transcript → `Arrange(TileLeft)` + `"firefox"` → same path as window control → KWin sets the
  topmost window to the left half of its screen, or changes its desktop ("there is no desktop 9" if missing).
- **This window:** `active` captures the focused window → transcript → `Close`/`Arrange` + `This` → KWin
  acts on that window only, by its `internalId`. No matcher, chooser or SIGTERM.
- **Media:** transcript → `Media(Pause)` + optional app → MPRIS players on the session bus → the playing one (or the named app's) gets the call; no player → "Nothing is playing".
- **Volume:** transcript → `Volume(Up)` → `wpctl` on `@DEFAULT_AUDIO_SINK@`, 5% steps, max 100%.
- **Ambiguous (`say` only):** matcher returns candidates → `chooser` asks → the clicked app goes to the
  flow above for its verb; no click does nothing. Typed commands just exit 4.

## Verified platform facts (KDE Plasma/KWin 6.8.4)
- `kstart --application <id>`: returns in ~150 ms, window gets focus even from a systemd service, app
  runs in its own unit. **Hangs forever on an unknown id**, so always use a timeout.
- KWin scripting D-Bus API and logging quirks: see ADR 0003.
