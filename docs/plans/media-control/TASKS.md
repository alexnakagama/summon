# Tasks: media and volume control
Status: not started

- [ ] 1. Add media types, the `MediaPlayer` trait and pure player choice
  - edit: `src/media.rs` (new), `src/lib.rs` | read: `src/closer/mod.rs:9-38`, `src/focuser.rs:1-40`
  - contract: `enum MediaAction { Play, Pause, Next, Previous }`; `enum Status { Playing, Paused, Stopped }`;
    `struct Player { bus_name, identity: String, desktop_entry: Option<String>, status: Status }`;
    `trait MediaPlayer { fn players(&self) -> Result<Vec<Player>, MediaError>; fn send(&self, bus_name: &str, action: MediaAction) -> Result<(), MediaError>; }`;
    `pub fn pick<'a>(players: &'a [Player], app: Option<&AppEntry>, action: MediaAction) -> Vec<&'a Player>`.
    No app: Playing > Paused > Stopped, one player; `Pause` returns all Playing. App: match rule in PLAN.md.
    `MediaError` (thiserror) has `Bus(#[from] zbus::Error)`, `Property`.
  - done: `cargo test --lib media::tests`

- [ ] 2. Implement `MprisPlayer` over zbus
  - edit: `src/media.rs` | read: `src/closer/units.rs:85-99`, `src/closer/kwin.rs:112-150`
  - contract: `players` lists `org.freedesktop.DBus.ListNames` with prefix `org.mpris.MediaPlayer2.`,
    reads `Identity`, `DesktopEntry` (missing = `None`) on `org.mpris.MediaPlayer2` and `PlaybackStatus` on
    `org.mpris.MediaPlayer2.Player` at `/org/mpris/MediaPlayer2`; `send` calls `Play|Pause|Next|Previous`.
    A player that fails its property read is skipped, not fatal.
  - done: `cargo test --lib media::tests` (+ `#[ignore] manual_list_players`, run by hand on KDE)

- [ ] 3. Add the `Volume` trait and `WpctlVolume`; share the timeout runner
  - edit: `src/volume.rs` (new), `src/launcher.rs`, `src/lib.rs` | read: `src/launcher.rs:9-92`, `src/launcher.rs:93-130`
  - contract: `pub fn run_with_timeout(command: Command, limit: Duration) -> Result<(), LaunchError>` extracted
    from `KstartLauncher::run` (:55); `enum VolumeAction { Up, Down, Mute, Unmute }`;
    `trait Volume { fn change(&self, action: VolumeAction) -> Result<(), LaunchError>; }`;
    `WpctlVolume { program: String }` (default `"wpctl"`), args per PLAN.md. Tests use fake programs as
    `launcher.rs` tests do.
  - done: `cargo test --lib volume::tests && cargo test --lib launcher::tests`

--- session cut: adapters -> core ---

- [ ] 4. Add `media`/`volume` to `Tools` and the outcome helpers
  - edit: `src/cli.rs`, `src/main.rs` | read: `src/cli.rs:128-140`, `src/cli.rs:210-219`, `src/cli.rs:533-575`, `src/cli.rs:629-652`, `src/main.rs:393-414`
  - contract: `Tools` gains `media: &'a dyn MediaPlayer, volume: &'a dyn Volume`;
    `fn control_media(app: Option<&AppEntry>, action: MediaAction, media: &dyn MediaPlayer) -> Outcome`
    ("Paused Spotify", "Next track on Spotify"; no player → `FAILED` "Nothing is playing" /
    "{name} has no media player"); `fn change_volume(action, &dyn Volume) -> Outcome` ("Volume up", "Muted").
    `FakeMedia`, `FakeVolume` in tests; `say_with` and `main.rs` `say` pass them / `MprisPlayer`, `WpctlVolume`.
  - done: `cargo test --lib cli::tests`

- [ ] 5. Parse media and volume commands and dispatch them (after: 4)
  - edit: `src/command.rs`, `src/cli.rs`, `src/eval.rs` | read: `src/command.rs:1-80`, `src/command.rs:130-234`, `src/cli.rs:227-380`, `src/eval.rs:12-20`, `src/eval.rs:140-152`
  - contract: `Verb::Media(MediaAction)`, `Verb::Volume(VolumeAction)`, `Object::Default`.
    Words: play/resume/unpause → Play; pause, "stop" + media word → Pause; next/skip → Next; previous → Previous;
    media words (music, song, track, video, playing, playback) dropped; "on"/"in" before an app dropped;
    nothing left → `Default`, else `App(name)`. "volume up|down", "turn (the volume|it) up|down", louder,
    quieter, softer, mute, unmute → `Volume` with `Default`; leftover words → `None`.
    `starts_command` recognizes the new starters (so chains split before them); "it" after a media verb resolves as today.
    cli: `say` gets an `Object::Default` arm; `run_on_app`, `question_verb` ("Pause", "Play", ...) and
    `act_on_this` cover the new verbs. eval `target`: `Object::Default` → `Match::Confident` of a new
    `DEFAULT_TARGET` constant, like `THIS_WINDOW`.
  - done: `cargo test --lib command::tests && cargo test --lib cli::tests && cargo test --lib eval::tests`

- [ ] 6. Run Verify and try it on the desktop
  - done: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`, then
    `cargo run -- say "pause"` / `"next song"` / `"volume up"` / `"pause music and open kate"` with a player running

## Fresh session
- [ ] 7. Write `docs/decisions/0018-media-control.md` from `git diff` + `PLAN.md`; update `docs/roadmap.md`
  (Later list), `docs/architecture.md` and the CLAUDE.md stack list
  - done: records shipped behavior and deviations from `PLAN.md`
