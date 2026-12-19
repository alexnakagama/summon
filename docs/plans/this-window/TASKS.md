# Tasks: "this window" commands
Status: not started

- [ ] 1. Carry KWin replies as strings
  - edit: `src/closer/kwin.rs`, `src/closer/mod.rs`, tests in `src/arranger.rs`, `src/focuser.rs` | read: `src/closer/kwin.rs:18-50,96-143`, `src/arranger.rs:121`, `src/focuser.rs:50`
  - contract: `Callback(Sender<String>)`; `report(value)` sends `String({value})`; `run_script_text(action, source) -> Result<String, CloseError>`; `run_script` keeps its signature and parses it; new `CloseError::BadReply(String)`
  - done: `cargo test --lib script`
- [ ] 2. Let the closer target an app or one window
  - edit: `src/closer/mod.rs`, `src/closer/kwin.rs`, `src/cli.rs` | read: `src/closer/mod.rs:20-23`, `src/closer/kwin.rs:52-67`, `src/cli.rs:72-92,330-340,495-503`
  - contract: `enum Target<'a> { App(&'a str), Window(&'a str) }` (Copy, Debug, Eq); `close_windows(&self, target: Target) -> Result<u32, CloseError>`; script keeps `const target = ...` and compares `window.desktopFileName` or `String(window.internalId)`
  - done: `cargo test --lib close`
- [ ] 3. Let the arranger target an app or one window (after: 2)
  - edit: `src/arranger.rs`, `src/cli.rs` | read: `src/arranger.rs:27-103`, `src/cli.rs:126-144,388-403`
  - contract: `arrange(&self, target: Target, action: WindowAction) -> Result<Arranged, CloseError>`; same comparison helper as task 2
  - done: `cargo test --lib arrang`
- [ ] 4. Capture the active window (after: 1, 2)
  - edit: `src/active.rs` (new), `src/lib.rs` | read: `src/focuser.rs:1-59`
  - contract: `struct ActiveWindow { pub window: String, pub app_id: String }`; `capture() -> Result<Option<ActiveWindow>, CloseError>`; reply is `id<TAB>desktopFileName`, empty (`None`) unless `workspace.activeWindow` is a `normalWindow`; parsing is a separate tested fn
  - contract: `#[ignore]` test captures, then minimizes and restores that window by id
  - done: `cargo test --lib active && cargo test --lib active -- --ignored` (run from a terminal window; it blinks)

--- session cut: KWin layer -> commands ---

- [ ] 5. Parse "this"
  - edit: `src/command.rs`, `src/eval.rs`, `src/cli.rs` | read: `src/command.rs:20-67`, `src/eval.rs:11-16,77-85,98-127`, `src/cli.rs:163-201`
  - contract: `Command { verb, object: Object }`; `enum Object { App(String), This }`; `This` only with `Close` and `Arrange`
  - contract: `eval` scores `This` as id `"this window"`; `say` answers `FAILED`, "No window to act on", until task 6
  - done: `cargo test --lib command && cargo test --lib eval`
- [ ] 6. Act on the captured window (after: 3, 4, 5)
  - edit: `src/cli.rs`, `src/main.rs` | read: `src/cli.rs:146-208,449-547`, `src/main.rs:175-197,320-380`
  - contract: `say(..., this: Result<Option<ActiveWindow>, CloseError>)`; used only for `Object::This`, so a failed capture never breaks named commands
  - contract: messages use the app name found by `app_id`, else "this window"; `close_windows` of 0 is `FAILED`, with no `terminate_units` call
  - contract: `listen_once` spawns `active::capture` before `MicSource::open_default` and joins before `say`; `Say` and `Transcribe` capture just before `say`
  - done: `cargo test --lib say`
- [ ] 7. Check on real KWin with KCalc, two windows open
  - contract: each action by `sleep 3; summon say "... this"` with KCalc focused; only that window changes; "close this" on the desktop is refused; named `close`, `maximize` and `focus` still work
  - contract: daemon via the KDE shortcut: the captured window is the one in use, not the notification
  - done: Verify command from `CLAUDE.md` passes, and results are noted here

## Fresh session
- [ ] 8. Write `docs/decisions/0015-this-window.md` from `git diff` + `PLAN.md`; update `docs/architecture.md`, `docs/setup.md`, `docs/roadmap.md`, `CLAUDE.md`
  - done: records shipped behavior and deviations from `PLAN.md`
