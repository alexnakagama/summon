# Tasks: Command chaining
Status: not started

- [ ] 1. Bundle the side effects of `say`, with no behavior change
  - edit: `src/cli.rs`, `src/main.rs` | read: `src/cli.rs:214-277,525-640,715-735`, `src/main.rs:392-410`
  - contract: `pub struct Tools<'a> { launcher, windows, units, focuser, arranger, chooser }` (each `&'a dyn Trait`); `say(transcript, apps, aliases, tools: &Tools, this) -> Outcome`; drop the `too_many_arguments` expect
  - done: `cargo test --lib cli::`
- [ ] 2. Parse a transcript into a list of commands
  - edit: `src/command.rs` | read: `src/command.rs:49-133,207-210,293-342,385-409`
  - contract: `parse_all(&str) -> Option<Vec<Command>>`, never empty; `None` if any part is incomplete. `Object` and `Command` derive `Clone`. Keep `parse` until task 4
  - cases: "go"/"full" start a command only as "go to"/"full screen"; a trailing "and"/"then" is dropped; "it" after "this" means "this", but is `None` with open/focus; "move kate and put it left" stays `None`
  - done: `cargo test --lib command::`
- [ ] 3. Score chains in eval
  - edit: `src/eval.rs`, `src/main.rs` | read: `src/eval.rs:14-137,177-280`, `src/main.rs:262-285`
  - contract: `Case.expected: Vec<Action>` (empty = nothing should happen); `judge(&str, &[Action], apps, aliases) -> Verdict`; any no-match = nothing runs, else any ambiguous = `Asks`, else compare in order
  - done: `cargo test --lib eval::`
- [ ] 4. Run chains in `say`; remove `parse` (after: 1, 2, 3)
  - edit: `src/cli.rs`, `src/command.rs` | read: `src/cli.rs:177-277,332-371`
  - contract: resolve every object before acting, failing on any no-match before the chooser is asked; ask once per distinct name; a declined pick runs nothing; then run in order, stopping at the first non-`OK`
  - contract: `act_on_this` borrows `this`, as several steps may use it; single-command messages and codes are unchanged
  - done: `cargo test --lib cli:: && cargo test --lib command::`

--- session cut: parsing and execution -> waiting for windows ---

- [ ] 5. Add the window watcher
  - edit: `src/watcher.rs` (new), `src/lib.rs` | read: `src/focuser.rs:1-59`, `src/active.rs:15-47`, `src/closer/kwin.rs:49-63,121-160`
  - contract: `trait WindowWatcher { fn windows(&self, id: &str) -> Result<Vec<String>, CloseError>; fn wait_for_new(&self, id: &str, before: &[String]) -> Result<Option<String>, CloseError>; }`, `KwinWatcher`; ids are `String(window.internalId)` of normal windows
  - contract: the poll loop is a private function taking the lister, interval and limit, so tests use zero durations; 250 ms interval, limit 3 s if `before` has windows, else 10 s
  - done: `cargo test --lib watcher::`
- [ ] 6. Wait for the opened app's window in chains (after: 4, 5)
  - edit: `src/cli.rs`, `src/main.rs` | read: `src/cli.rs:114-176`, `src/arranger.rs:28-34`
  - contract: `Tools` gains `watcher`. List windows before an open only if a later step uses that app; wait once, before the first such step; arrange steps then use `Target::Window(new)`
  - contract: no new window: fall back to `Target::App` if it had windows, else `FAILED` "{name} didn't open a window". A failed listing before the open is `FAILED` and opens nothing. Single commands never call the watcher
  - done: `cargo test --lib cli::`
- [ ] 7. Check on real KWin, with the user's OK as it opens and moves windows
  - run `cargo run -- say "..."`: "open kcalc and move it to the left" with KCalc closed, then already open; the same with Firefox; "open kcalc then maximize it and close it"; "open kcalc and close nonsenseapp" (must open nothing)
  - done: results noted here for the ADR

## Fresh session
- [ ] 8. Write `docs/decisions/0017-command-chaining.md` from `git diff` + `PLAN.md`; mark the replaced section of ADR 0006; update `docs/architecture.md`, `docs/setup.md` (eval labels) and `docs/roadmap.md`
  - done: records shipped behavior, task 7 results and deviations; `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`
