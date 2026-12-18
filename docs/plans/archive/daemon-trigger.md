Status: done 2026-12-18 (mic recording path through the daemon unverified: no microphone)

# summon daemon + trigger
**Goal:** `summon daemon` keeps the Whisper model loaded; `summon trigger` (bound to a KDE shortcut) makes it record one command and run it.
**ADR:** docs/decisions/0002-daemon-with-trigger.md (new: 0009)

## Decisions
- Socket `$XDG_RUNTIME_DIR/summon.sock`, std `UnixListener`, no new dependency.
- Protocol: the client writes `trigger\n` and exits, with no reply. A failed connect means no daemon. Results reach the user as the daemon's notifications.
- A connection that sends anything else, or nothing within 1 s, is ignored, so the "is one already running?" probe starts no recording.
- One utterance at a time on the main thread (the cpal stream is `!Send`). Triggers that arrived meanwhile are discarded, not replayed.
- Bind: if connecting to the path works, fail "already running"; otherwise remove the stale file and bind. A socket left behind by a killed daemon is cleaned up this way; there is no signal handler.
- The model is loaded once, before binding. Apps and config are re-read on every trigger, so new apps and aliases work without a restart (a changed `model` needs one). The rescan takes ~50 ms (68 apps, debug build), so doing it before the mic opens is acceptable.
- The mic is opened per trigger and dropped after the recording, never held open between triggers (privacy indicator, power, other apps' access to the device).
- A failed utterance is reported and the daemon keeps running. Only startup errors (config, model, socket) exit, with code 1.
- Cue: a "Listening…" notification once the mic is open. It is transient (kept out of the notification history) and expires after 6 s (the VAD cap), so it does not linger next to the result.
- Unit file `packaging/summon.service`, tied to `graphical-session.target`. It restarts only on crashes: exit code 1 means a startup error that a restart would repeat, so it is excluded (`RestartPreventExitStatus=1`).

## Assumptions
- Plasma exports `WAYLAND_DISPLAY` and the D-Bus address to the systemd user manager, so `kstart`, KWin and notifications work from the service. Checked 2026-12-18 with `systemctl --user show-environment`; `kstart` from a service was already verified (architecture.md).
- The binary is installed with `cargo install --path .` (`%h/.cargo/bin/summon`).

## Touches
- `src/ipc.rs` (new), `src/lib.rs`, `src/main.rs`, `packaging/summon.service` (new)
- `docs/setup.md`, `docs/architecture.md`, `docs/roadmap.md`, `CLAUDE.md`, `docs/decisions/0009-daemon-ipc.md` (new)

## Risks
- No microphone: the recording path through the daemon can only be checked up to the "cannot record" error.
- The "Listening…" notification may appear late enough that the first word is missed or the cue is ignored.
- A trigger sent while the daemon is busy, or still loading the model before it binds, is lost: the first case exits 0 with nothing happening, the second reports "not running".
- Two daemons started at the same instant could both remove the stale file and bind, orphaning one. systemd runs a single instance, so this is not handled.
