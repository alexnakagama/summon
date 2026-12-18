# summon daemon + trigger
**Goal:** `summon daemon` keeps the Whisper model loaded; `summon trigger` (bound to a KDE shortcut) makes it record one command and run it.
**ADR:** docs/decisions/0002-daemon-with-trigger.md (new: 0009)

## Decisions
- Socket `$XDG_RUNTIME_DIR/summon.sock`, std `UnixListener`, no new dependency.
- Protocol: the client writes `trigger\n` and exits, with no reply. A failed connect means no daemon. Results reach the user as the daemon's notifications.
- A connection that sends anything else, or nothing within 1 s, is ignored, so the "is one already running?" probe starts no recording.
- One utterance at a time on the main thread (the cpal stream is `!Send`). Triggers that arrived meanwhile are discarded, not replayed.
- Bind: if connecting to the path works, fail "already running"; otherwise remove the stale file and bind.
- The model is loaded once, before binding. Apps and config are re-read on every trigger, so new apps and aliases work without a restart (a changed `model` needs one).
- A failed utterance is reported and the daemon keeps running.
- Cue: a "Listening…" notification once the mic is open.
- Unit file `packaging/summon.service`, tied to `graphical-session.target`.

## Assumptions
- ⚠ Plasma exports `WAYLAND_DISPLAY` and the D-Bus address to the systemd user manager, so `kstart` and KWin work from the service.
- The binary is installed with `cargo install --path .` (`%h/.cargo/bin/summon`).

## Touches
- `src/ipc.rs` (new), `src/lib.rs`, `src/main.rs`, `packaging/summon.service` (new)
- `docs/setup.md`, `docs/architecture.md`, `docs/roadmap.md`, `CLAUDE.md`, `docs/decisions/0009-daemon-ipc.md` (new)

## Risks
- No microphone: the recording path through the daemon can only be checked up to the "cannot record" error.
- The "Listening…" notification may appear late enough that the first word is missed or the cue is ignored.
