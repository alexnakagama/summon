# Roadmap

## Milestone 1: text CLI (no voice)
- [ ] `.desktop` index (system, user, Flatpak)
- [ ] Fuzzy matcher + aliases from config
- [ ] `summon open <app>`: `kstart --application` with timeout (ADR 0004)
- [ ] `summon close <app>`: KWin script via D-Bus; fallback SIGTERM to `app-<id>@*` units
- [ ] `summon list`: show indexed apps (debugging)
- [ ] Notifications

## Milestone 2: voice daemon
- [ ] cpal capture + VAD endpointing (press once, stops on silence, max length cap)
- [ ] whisper-rs with English model, loaded once in daemon
- [ ] Command parser on transcripts
- [ ] `summon daemon` + `summon trigger` over Unix socket
- [ ] systemd user unit; docs for binding the KDE custom shortcut
- [ ] Audible/visual "listening" cue

## Later (maybe)
- Confirmation for ambiguous closes
- Re-index on `.desktop` changes
