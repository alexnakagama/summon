# Tasks: window control
Status: not started

- [ ] 1. Add the window arranger
  - edit: `src/arranger.rs` (new), `src/lib.rs` | read: `src/focuser.rs:1-59`, `src/closer/kwin.rs:32-50`
  - contract: `enum WindowAction { Minimize, Maximize, Fullscreen, Restore }` (`Debug, Clone, Copy, PartialEq, Eq`)
  - contract: `enum Arranged { Done, NotRunning, Unsupported }` (`Debug, Clone, Copy, PartialEq, Eq`)
  - contract: `trait WindowArranger { fn arrange(&self, id: &str, action: WindowAction) -> Result<Arranged, CloseError>; }`, `struct KwinArranger`
  - contract: script reports 1 done, 0 no window, -1 unsupported; minimize is done if any window was minimized
  - tests: script text per action, escaped id, no `closeWindow`; `#[ignore]` `manual_arrange_kcalc`
  - done: `cargo test arranger::`
- [ ] 2. Parse the new verbs and run them from `say`
  - edit: `src/command.rs`, `src/cli.rs`, `src/main.rs` | read: `src/command.rs:1-72`, `src/cli.rs:91-162`, `src/cli.rs:312-333`, `src/cli.rs:379-470`, `src/main.rs:329-340`
  - contract: `Verb::Arrange(WindowAction)`; minimize/minimise/hide, maximize/maximise, fullscreen/"full screen", restore/unmaximize
  - contract: "full" is a verb only before "screen"; "full-screen" already collapses to "fullscreen"
  - contract: `say(.., focuser: &dyn WindowFocuser, arranger: &dyn WindowArranger, chooser: &dyn Chooser)`
  - contract: `fn arrange_app(app: &AppEntry, action: WindowAction, arranger: &dyn WindowArranger) -> Outcome`; NotRunning, Unsupported and errors → `FAILED`
  - tests: every spoken form; picked app is arranged; stopped app launches/closes nothing; unsupported; broken arranger
  - done: `cargo test --lib`
- [ ] 3. Add the typed subcommands (after: 2)
  - edit: `src/cli.rs`, `src/main.rs` | read: `src/cli.rs:91-101`, `src/main.rs:33-48`, `src/main.rs:140-149`
  - contract: `pub fn arrange(query, apps, aliases, action: WindowAction, arranger: &dyn WindowArranger) -> Outcome`, like `focus`
  - contract: `Minimize`, `Maximize`, `Fullscreen`, `Restore`, each with required `app: Vec<String>`
  - done: `cargo test cli:: && cargo run -- fullscreen --help`

--- session cut: code -> live KWin ---

- [ ] 4. Check on real windows (asks the user first: it moves windows on their desktop)
  - edit: `src/arranger.rs` (only if a check fails)
  - check: each action with one and two windows, restore from each state, a non-maximizable window, an app not running
  - check: `summon focus` still restores a minimized window
  - done: `cargo test manual_arrange_kcalc -- --ignored`, then results noted for the ADR

## Fresh session
- [ ] 5. Update docs and write `docs/decisions/0014-window-control.md` from `git diff` + `PLAN.md`
  - edit: `docs/architecture.md` (lines 12-16, 26-33, 50-53), `docs/setup.md`, `docs/roadmap.md`, `CLAUDE.md`
  - done: ADR records shipped behavior, the task 4 results and deviations; Verify from `CLAUDE.md` passes
