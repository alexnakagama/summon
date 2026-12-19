# Tasks: Window placement
Status: not started

- [ ] 1. Add the placement actions, their KWin scripts and messages
  - edit: `src/arranger.rs`, `src/cli.rs` | read: `src/arranger.rs:1-176`, `src/cli.rs:127-160`, `src/cli.rs:233-242`, `src/cli.rs:430-458`
  - contract: `WindowAction::{TileLeft, TileRight, MoveToDesktop(u8)}` — 1-based, enum stays `Copy`
  - contract: `Arranged::NoSuchDesktop` — script reports -2; -1 stays `Unsupported`
  - contract: tile needs `top.moveable && top.resizeable`; clears `fullScreen`, maximize and `minimized`, sets `frameGeometry`, activates
  - contract: desktop sets `top.desktops = [workspace.desktops[n - 1]]`; never sets `workspace.activeWindow`
  - contract: messages "Moving {name} to the left", "Moving {name} to desktop 2", "{name} can't be moved", "There is no desktop 9", "Cannot move {name}: {error}"; chooser label "Move"
  - done: `cargo test arranger::tests && cargo test cli::tests`
- [ ] 2. Check tiling on real KWin, starting from normal, maximized and full screen
  - edit: `src/arranger.rs` | read: `src/arranger.rs:163-176`
  - contract: ignored test `manual_place_kcalc`; moves a real window, so ask the user to open KCalc and watch
  - done: `cargo test manual_place_kcalc -- --ignored`, and the user confirms the halves are right

--- session cut: arranger -> grammar ---

- [ ] 3. Parse the spoken forms
  - edit: `src/command.rs` | read: `src/command.rs:1-108`, `src/command.rs:110-135`
  - contract: verbs `move`, `put`, `send`, `snap`; `Verb` and `Object` gain no variants
  - contract: cut at "and", then strip a trailing `[to|on|onto] (left|right) [side|half]` or `[to|on|onto] (desktop|workspace) N`; the rest is the name or "this"
  - contract: `pub fn destination(text: &str) -> Option<WindowAction>` — "left", "right", "2", "two"; 0 is `None`
  - contract: no place or no name gives `None`; "maximize firefox to the left" parses as it does today
  - done: `cargo test command::tests`
- [ ] 4. Cover "this", app names and eval labels end to end (after: 1, 3)
  - edit: `src/cli.rs`, `src/eval.rs` | read: `src/cli.rs:631-660`, `src/eval.rs:204-304`
  - contract: "move this to the right" reaches `Target::Window`; left and right score as different actions
  - done: `cargo test cli::tests && cargo test eval::tests`
- [ ] 5. Add `summon move` (after: 3)
  - edit: `src/main.rs` | read: `src/main.rs:54-73`, `src/main.rs:175-178`, `src/main.rs:364-376`
  - contract: `Move { app: Vec<String>, #[arg(long)] to: WindowAction }`, parsed with `command::destination`; a bad place is a usage error
  - done: `cargo run -- move --help` and `cargo run -- move kcalc --to up` fails with a usage error

## Fresh session
- [ ] 6. Write `docs/decisions/0016-window-placement.md` from `git diff` + `PLAN.md`
  - done: records shipped behaviour, the task 2 result and deviations from `PLAN.md`
- [ ] 7. Update the docs that list commands
  - edit: `docs/architecture.md`, `docs/setup.md`, `docs/roadmap.md`, `CLAUDE.md` | read: `docs/architecture.md:16-58`, `docs/setup.md:30-78`, `docs/roadmap.md:22-28`, `CLAUDE.md:3-14`
  - done: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`
