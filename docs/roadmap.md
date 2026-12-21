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
- [x] Pass app names and aliases to whisper as its initial prompt (ADR 0011)
- [x] Load the model once in the daemon
- [x] `summon eval <dir>`: score labelled recordings without acting (ADR 0012)
- [ ] Measure accuracy with a real voice; choose `base.en` or `small.en` (ADR 0007)
- [x] Command parser on transcripts (`summon say "<text>"`)
- [x] `summon daemon` + `summon trigger` over Unix socket
- [x] systemd user unit; docs for binding the KDE custom shortcut
- [x] Audible/visual "listening" cue (notification)

## Later (maybe)
- [x] Confirmation for ambiguous closes (and opens): clickable choices (ADR 0010)
- [x] Switch to a running app: `summon focus <app>` / "switch to firefox" (ADR 0013)
- [x] Window control: minimize, maximize, full screen, restore (ADR 0014)
- [x] Act on the focused window: "close this", "maximize this" (ADR 0015)
- [x] Window placement: left or right half, or another desktop: "move this to the left" (ADR 0016)
- [x] Command chaining: "close spotify and switch to kate" (ADR 0017)
- [x] Media and volume: "pause", "next song", "volume up", "mute" (ADR 0018)
- [x] CI and RPM releases on GitHub Actions (ADR 0019)
- [x] Toggle trigger: press again to stop recording (ADR 0020)
