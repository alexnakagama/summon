# 0002: Long-running daemon, triggered by `summon trigger`

- Status: accepted
- Date: 2026-12-18

## Context
Loading the Whisper model takes ~0.5–1 s. On Wayland, apps cannot grab global hotkeys themselves.

## Decision
`summon daemon` runs as a systemd user service and keeps the model loaded. A KDE custom shortcut runs
`summon trigger`, which signals the daemon over a Unix socket in `$XDG_RUNTIME_DIR`. Interaction is
press-once: recording stops when VAD detects trailing silence (with a max duration).

## Alternatives
- One-shot `summon listen` per press: simpler but adds model-load latency every time.
- Hold-to-talk: KDE shortcuts don't expose key release easily.
- Registering shortcuts via KGlobalAccel D-Bus: possible later; custom shortcut is simpler.

## Consequences
- Need IPC, a service unit, and graceful handling when the daemon isn't running (trigger prints a clear error).
