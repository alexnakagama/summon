Status: done 2026-12-20

# Media and volume control
**Goal:** Voice commands "pause", "play", "next song", "previous", "pause spotify", "volume up/down",
"mute", "unmute", also inside chains ("pause music and open kate").   **ADR:** new 0018 (last task)

## Decisions
- MPRIS over D-Bus for media (zbus 6, blocking `zbus::block_on`, one session connection per call with
  a method timeout, as in `src/closer/units.rs:90-99`). No new dependency.
- `wpctl` for volume (PipeWire, default on Fedora): `set-volume -l 1.0 @DEFAULT_AUDIO_SINK@ 5%+|5%-`,
  `set-mute @DEFAULT_AUDIO_SINK@ 1|0`. Step 5%, capped at 100%. Run with a timeout.
- Parser: new `Verb::Media(MediaAction)` and `Verb::Volume(VolumeAction)`, and a new
  `Object::Default` = "nothing named: the chosen player / the default output".
- Player choice with no app named: a Playing player first, else Paused, else Stopped. Ties: bus-name
  order. "pause" with no app pauses *every* Playing player.
- With an app named ("pause spotify"), a player matches if its `DesktopEntry` equals the app id or the
  id's last dot segment (case-insensitive), or its `Identity` equals the app name.
- "stop" stays a close verb; only "stop" + a media word ("stop the music", "stop playing") is Pause.
  Bare "stop" stays unrecognized.
- Volume takes no object; "volume up firefox" is not a command (`None`).
- No typed subcommands (`summon media ...`): `summon say "pause"` covers testing; KDE has media keys.
- No absolute volume ("set volume to 40"): later.
- `KstartLauncher::run` becomes a shared `launcher::run_with_timeout`, reused by the volume adapter.

## Assumptions
- ⚠ "Most recently paused" (user's pick) isn't exposed by MPRIS; "Paused before Stopped" approximates it.
  Revisit (e.g. remember the last player in the daemon) if it picks the wrong one in practice.
- ⚠ Flatpak Spotify (`com.spotify.Client`) publishes `DesktopEntry=spotify`; matched via `Identity`.
- Firefox's bus name is `org.mpris.MediaPlayer2.firefox.instance_<pid>`; listing by prefix handles it.
- Whisper transcribes "pause", "volume", "mute" well without adding them to the prompt (`src/prompt.rs`
  unchanged).

## Touches
- `src/media.rs` (new), `src/volume.rs` (new), `src/lib.rs`, `src/launcher.rs`, `src/command.rs`,
  `src/cli.rs`, `src/eval.rs`, `src/main.rs`, `docs/` (ADR, roadmap, architecture, CLAUDE.md)

## Risks
- New chain starters ("play", "next", "mute", "volume", ...) split app names that start with them after
  "and" ("open kate and volume control"); aliases fix that, as in ADR 0017.
- "open spotify and play it": the player may not be on the bus yet; it fails as "Spotify has no media player".
  No waiting for players in this feature.
