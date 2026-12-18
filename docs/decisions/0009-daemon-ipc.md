# ADR 0009: Daemon and trigger over a Unix socket

Status: Accepted
Date: 2026-12-18

## Context
ADR 0002 chose a daemon that keeps the model loaded, started by a KDE shortcut. This records how
the trigger reaches it and how it behaves.

## Decisions
- The socket is `$XDG_RUNTIME_DIR/summon.sock`, using std `UnixListener`: no new dependency.
- `summon trigger` writes `trigger\n` and exits, with no reply. Results reach the user as the
  daemon's notifications. A missing or refused socket means "not running or still starting".
- Anything else, or nothing within 1 s, is ignored, so the "already running?" probe records nothing.
- On bind, a successful connect means another daemon is running. A refused connect means the file
  is stale and it is removed. Any other connect error fails without removing anything. There is no
  signal handler.
- One utterance at a time on the main thread (the cpal stream is `!Send`). Triggers that arrive
  meanwhile are discarded, not replayed.
- The model is loaded once, before binding. Apps and config are re-read on every trigger (about
  50 ms for 68 apps in a debug build); changing `model` needs a restart.
- The mic is opened per trigger and dropped after recording, never held open in between.
- A failed utterance or config reload is reported and the daemon stays up.
- The cue is a transient "Listening…" notification with a 6 s timeout (the VAD cap), shown once
  the mic is open. It bypasses `Notifier`, whose messages are meant to stay.
- `packaging/summon.service` is tied to `graphical-session.target` and restarts on failure, except
  exit code 1, which a startup error would only repeat.
- A socket error after startup (accept or discard) exits with code 6, so systemd does restart.

## Not tested
- No microphone was available: through the daemon, only the "cannot record" path was reachable.
  Whether the cue appears early enough is unknown.
- The unit was checked with `systemd-analyze --user verify`; running it as a service and the KDE
  shortcut are unverified.

## Consequences
- A trigger sent while the daemon is busy is silently dropped; one sent while the model is still
  loading fails as "not running".
- Two daemons started at the same instant could both bind, orphaning one. systemd runs only one.
