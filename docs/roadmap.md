# Roadmap

## Milestone 1: text CLI (no voice)
- [x] `.desktop` index (system, user, Flatpak)
- [x] Fuzzy matcher + aliases from config
- [x] `summon open <app>`: `kstart --application` with timeout (ADR 0004)
- [x] `summon close <app>`: KWin script via D-Bus; fallback SIGTERM to `app-<id>@*` units
- [x] `summon list`: show indexed apps (debugging)
- [x] Notifications

## Milestone 2: voice daemon
- [x] cpal capture + VAD endpointing: `summon listen` (ADR 0008)
- [ ] Check `summon listen` with a real microphone and tune the VAD thresholds (ADR 0008)
- [x] whisper-rs with English model: `summon transcribe <file.wav>` (ADR 0007)
- [ ] Load the model once in the daemon
- [ ] Measure accuracy with a real voice; choose `base.en` or `small.en` (ADR 0007)
- [x] Command parser on transcripts (`summon say "<text>"`)
- [ ] `summon daemon` + `summon trigger` over Unix socket
- [ ] systemd user unit; docs for binding the KDE custom shortcut
- [ ] Audible/visual "listening" cue

## Later (maybe)
- Confirmation for ambiguous closes
- Re-index on `.desktop` changes
