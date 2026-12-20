# ADR 0018: Media and volume control

Status: Accepted
Date: 2026-12-20

## Context
Summon could open, focus, close and arrange apps, but not pause the music or change the volume.
Extends ADR 0006 (parser) and ADR 0017 (chains).

## Decisions
- Media goes over MPRIS on the D-Bus session bus (zbus, no new dependency): `MediaPlayer` trait,
  `MprisPlayer` adapter in `src/media.rs`. One connection per call, 2 s method timeout. A player that
  fails a property read is skipped.
- Volume uses `wpctl` (PipeWire) behind a `Volume` trait (`src/volume.rs`): `set-volume -l 1.0
  @DEFAULT_AUDIO_SINK@ 5%+|5%-` and `set-mute ... 1|0`, 2 s timeout. `KstartLauncher::run` became the
  shared `launcher::run_with_timeout`.
- Commands: `Verb::Media(Play|Pause|Next|Previous)`, `Verb::Volume(Up|Down|Mute|Unmute)` and
  `Object::Default` ("the chosen player / the default output"). `Tools` gained `media` and `volume`.
- Words: play/resume/unpause, pause, next/skip, previous; volume up/down, turn (the volume|it) up/down,
  louder, quieter, softer, mute, unmute. Media words (music, song, track, video, playing, playback)
  are dropped; "on"/"in" before an app is dropped. "stop" stays a close verb, but "stop" + a media
  word is Pause; bare "stop" is not recognized.
- Player choice with no app named: Playing, else Paused, else Stopped; ties by bus name. "pause" with
  no app pauses every Playing player. With an app, a player matches by `DesktopEntry` (the id or its
  last dot segment) or by `Identity`.
- Volume takes no object ("volume up firefox" is not a command). Step 5%, capped at 100%.
- The new verbs start a command in a chain ("pause music and open kate"). The eval uses a
  `DEFAULT_TARGET` constant for `Object::Default`.
- No typed subcommands (`summon say "pause"` covers it) and no absolute volume ("set volume to 40").

## Checked on KDE Plasma
`summon say "pause"` and "volume up"/"volume down" worked with a real player. "pause music and open
kate" was not tried live.

## Limits
- "Most recently paused" is not exposed by MPRIS; "Paused before Stopped" only approximates it.
- "next song" failed with Firefox: it exposes no Next for the current page (player side).
- New chain starters (play, next, mute, volume, ...) split app names that start with them after "and"
  ("open kate and volume control"); add an alias.
- "open spotify and play it" fails ("Spotify has no media player") if the player isn't on the bus yet.
  Nothing waits for players.
- Flatpak Spotify matches through `Identity`, not `DesktopEntry`.
