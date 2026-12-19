# Tasks: focus-app
Status: not started

- [ ] 1. Extract the shared KWin script runner; closing behaves as before
  - edit: `src/closer/kwin.rs` | read: `src/closer/kwin.rs:1-129`
  - contract: `pub(crate) fn run_script(action: &str, source: &str) -> Result<i32, CloseError>` — plugin `summon-{action}-{pid}`; always unloads and removes the file
  - contract: `pub(crate) fn js_string(text: &str) -> String`; `pub(crate) fn report(value: &str) -> String` returns the `callDBus(...)` line for a JS expression
  - contract: `close_windows` becomes `run_script("close", &script(id))` plus `unsigned_abs()`; existing tests unchanged
  - done: `cargo test closer::kwin`
- [ ] 2. Add the focuser (after: 1)
  - edit: `src/focuser.rs` (new), `src/lib.rs` | read: `src/closer/mod.rs:8-23`, `src/closer/kwin.rs:45-59`
  - contract: `pub trait WindowFocuser { fn focus_window(&self, id: &str) -> Result<bool, CloseError>; }` — `false` when the app has no window
  - contract: `pub struct KwinFocuser;` (Debug, Default); script keeps the last `stackingOrder` window with `desktopFileName === target && normalWindow`, activates it, reports 1 or 0
  - tests: script targets the escaped id, sets `activeWindow`, never contains `closeWindow`; `#[ignore]` `manual_focus_kcalc`
  - done: `cargo test focuser::`

--- session cut: KWin -> commands ---

- [ ] 3. Parse the focus verbs and act on them in `say` (after: 2)
  - edit: `src/command.rs`, `src/cli.rs`, `src/main.rs` | read: `src/command.rs:1-49`, `src/cli.rs:57-132`, `src/cli.rs:328-406`, `src/main.rs:320-330`
  - contract: `Verb::Focus`; "switch", "focus", "show" are verbs, "go" only when "to" follows; then drop one leading "to"/"on"/"me" from the name (focus verbs only)
  - contract: `fn focus_app(app: &AppEntry, focuser: &dyn WindowFocuser) -> Outcome` — `Ok(true)` OK "Switching to {name}"; `Ok(false)` FAILED "{name} is not running"; `Err` FAILED "Cannot switch to {name}: {error}"
  - contract: `say(..., units, focuser: &dyn WindowFocuser, chooser)`; question "Switch to which app for \"{}\"?"; `main.rs` passes `&KwinFocuser`
  - tests: each spoken form; "go open firefox" is Open; "switch to" alone is None; not running launches and closes nothing; an ambiguous name asks, then focuses the pick
  - done: `cargo test command:: && cargo test cli::`
- [ ] 4. Add the typed `summon focus <app>`
  - edit: `src/cli.rs`, `src/main.rs` | read: `src/cli.rs:38-68`, `src/main.rs:31-43`, `src/main.rs:128-140`
  - contract: `pub fn focus(query: &str, apps: &[AppEntry], aliases: &BTreeMap<String, String>, focuser: &dyn WindowFocuser) -> Outcome`; clap `Focus { app: Vec<String> }`, "Switch to an app's window"
  - tests: ambiguous exits 4 without focusing; no match exits 3
  - done: `cargo test cli:: && cargo run -- focus --help`

--- session cut: code -> desktop check and docs ---

- [ ] 5. Check on the real desktop (user present: moves focus and closes KCalc)
  - edit: none, or `src/focuser.rs` if an assumption fails
  - check: with KCalc open, `cargo run -- focus kcalc` when it is behind, minimized, and on another virtual desktop; with two windows, the last used one wins; with none, "is not running", exit 1
  - done: the checks above, then `cargo test manual_close_kcalc -- --ignored` with one KCalc window open

## Fresh session
- [ ] 6. Write ADR 0013 and update the docs
  - edit: `docs/decisions/0013-focus-window.md` (new), `docs/architecture.md`, `docs/setup.md`, `docs/roadmap.md`, `CLAUDE.md` | read: `docs/architecture.md:12-50`, `CLAUDE.md:1-15`
  - contract: ADR from `git diff` + `PLAN.md`, with the task 5 results and any deviations; architecture gets the `focuser` row, verb and flow; roadmap gets a ticked item under "Later"; setup gets a "switch to" label example
  - done: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`
