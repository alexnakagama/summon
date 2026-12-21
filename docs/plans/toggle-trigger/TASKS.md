# Tasks: toggle trigger
Status: not started

- [ ] 1. Add a stop callback to the capture loop
  - edit: `src/audio.rs` | read: `src/audio.rs:133-148`, `src/audio.rs:150-200` (tests, `FakeSource` at :156)
  - contract: `pub fn record_until(src: &mut dyn AudioSource, cfg: VadConfig, stop: &mut dyn FnMut() -> bool) -> Result<(Vec<f32>, End), AudioError>`.
    Call `stop()` after each chunk the endpointer didn't end on; when it returns true, break into the
    existing "stream ended first" tail. `record(src, cfg)` becomes `record_until(src, cfg, &mut || false)`.
  - tests: `a_stop_mid_speech_counts_as_silence` and `a_stop_before_speech_is_no_speech`. Also check that
    a stop that never fires leaves silence endpointing as it was.
  - done: `cargo test audio::`

- [ ] 2. Poll the socket for a trigger without blocking
  - edit: `src/ipc.rs` | read: `src/ipc.rs:60-96`, tests from `src/ipc.rs:98`
  - contract: `pub fn poll_trigger(listener: &UnixListener) -> io::Result<bool>`. Set the listener to
    non-blocking, accept every queued connection, and return true if any `is_trigger`. `WouldBlock` →
    false. Always restore blocking, even on error.
  - tests: `a_queued_trigger_is_polled`, `polling_with_nothing_queued_is_false`, `junk_clients_do_not_stop`.
    After each, check that the listener blocks again (e.g. `wait_for_trigger` still works).
  - done: `cargo test ipc::`

- [ ] 3. Wire the stop into the daemon (after: 1, 2)
  - edit: `src/main.rs` | read: `src/main.rs:221-230`, `src/main.rs:300-372`
  - contract: `listen_once(..., cue: impl FnOnce(), stop: &mut dyn FnMut() -> bool)` calls
    `audio::record_until(&mut mic, VadConfig::default(), stop)`. `serve` passes a closure over
    `ipc::poll_trigger(listener)` that logs an error with `eprintln!` and treats it as false. `summon listen`
    (:227) passes `&mut || false`. `listening_cue` body: "Listening… press again to stop".
  - done: `cargo clippy --all-targets -- -D warnings`

- [ ] 4. Manual check with the real daemon
  - run `summon daemon`. Then `summon trigger` twice in a row while you speak: the command runs right away.
    Then once and stay quiet: it ends on silence or "Didn't hear anything", as before.
  - done: both behaviours are seen. Note the result in the ADR.

## Fresh session
- [ ] 5. Write `docs/decisions/0020-toggle-trigger.md` from `git diff` + `PLAN.md` (supersedes the
  press-once part of 0002). Update `docs/architecture.md:20`, `docs/setup.md:50-51` and add a checked
  item to `docs/roadmap.md` under "Later".
  - done: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`
