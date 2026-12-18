# Tasks: ambiguous-choice
Status: not started

- [ ] 1. Add the `Chooser` trait and its pure helpers
  - edit: `src/chooser.rs` (new), `src/lib.rs` | read: `src/notify.rs:1-22`, `src/index.rs` (`AppEntry`)
  - contract: `pub trait Chooser { fn choose(&self, question: &str, options: &[&AppEntry]) -> Option<usize>; }` — index into `options`
  - contract: `fn labels(options: &[&AppEntry]) -> Vec<String>` — `name (id)` only for shared names
  - contract: `fn selected(response: &NotificationResponse, count: usize) -> Option<usize>` — `None` for `Default`, `Closed`, junk, out of range
  - done: `cargo test --lib chooser::`
- [ ] 2. Let `say` ask when the match is ambiguous
  - edit: `src/cli.rs`, `src/main.rs` | read: `src/cli.rs:37-102`, `src/cli.rs:153-179`, `src/cli.rs:281-321`, `src/main.rs:246-255`
  - contract: `say(transcript, apps, aliases, launcher, windows, units, chooser: &dyn Chooser) -> Outcome`; `open`/`close` signatures unchanged
  - contract: question is `Open which app for "fire"?` / `Close which app for "fire"?`; `None` → current `AMBIGUOUS` outcome
  - contract: `main.rs` passes a temporary `NoChooser` (always `None`), so this task compiles alone
  - tests: pick opens that id; pick closes that id; `None` launches and closes nothing; confident and no-match never call the chooser
  - done: `cargo test --lib cli::`

--- session cut: core -> desktop ---

- [ ] 3. Implement `NotificationChooser` and use it in `main.rs`
  - edit: `src/chooser.rs`, `src/main.rs` | read: `src/main.rs:198-212`, `src/closer/kwin.rs:55-125`
  - contract: `pub struct NotificationChooser;` implements `Chooser`; replaces and removes `NoChooser`
  - contract: the thread shows the notification, sends its `id()`, then calls `wait_for_response` and sends `selected(..)`
  - contract: after 12 s, call `CloseNotification(id: u32)` on `org.freedesktop.Notifications` (path `/org/freedesktop/Notifications`) and return `None`
  - contract: a show error goes to stderr and returns `None`; no `unwrap`
  - done: `cargo clippy --all-targets -- -D warnings && cargo test --lib`
- [ ] 4. Check on the real desktop, with the user (pick an ambiguous name from `cargo run -- list`)
  - checks with `cargo run -- say "open <name>"`: click a button, dismiss it, let it expire; note which of the 10 s expiry or 12 s backstop ended the wait
  - check with `cargo run -- say "close <name>"`: clicking closes only that app
  - done: results noted here; constants or labels adjusted if needed

## Fresh session
- [ ] 5. Write `docs/decisions/0010-ambiguous-choice.md` from `git diff` + `PLAN.md`; update `docs/architecture.md` (module table, close flow) and `docs/roadmap.md`
  - roadmap: tick "Confirmation for ambiguous closes"; drop "Re-index on `.desktop` changes" (the daemon rescans on every trigger)
  - done: records shipped behavior and deviations; `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`
