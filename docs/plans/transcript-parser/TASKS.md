# Tasks: transcript command parser + `summon say`
Status: not started

- [ ] 1. Add the transcript parser
  - edit: `src/command.rs` (new), `src/lib.rs` (add `pub mod command;`)
  - contract: `pub enum Verb { Open, Close }`, `pub struct Command { pub verb: Verb, pub app: String }` (derive `Debug, PartialEq, Eq`), `pub fn parse(transcript: &str) -> Option<Command>`
  - tests: case/punctuation, filler dropped, each synonym, "fire fox" kept as "fire fox", cut at "and", no verb → `None`, verb only → `None`, empty/whitespace → `None`
  - done: `cargo test command::`

- [ ] 2. Add `cli::say` and the `UNRECOGNIZED` exit code
  - edit: `src/cli.rs` | read: `src/cli.rs:10-76`, fakes at `src/cli.rs:122-180`
  - contract: `pub const UNRECOGNIZED: u8 = 5;` `pub fn say(transcript: &str, apps: &[AppEntry], aliases: &BTreeMap<String, String>, launcher: &dyn Launcher, windows: &dyn WindowCloser, units: &dyn UnitKiller) -> Outcome` — unparsed text touches no trait
  - tests: open routed to launcher, close routed to `FakeWindows`, garbage → code 5 with nothing launched
  - done: `cargo test cli::tests::say`

- [ ] 3. Wire the `say` subcommand (after: 2)
  - edit: `src/main.rs` | read: `src/main.rs:21-73`
  - contract: `Say { #[arg(required = true)] text: Vec<String> }`, joined with spaces, same wiring as `Open`/`Close`
  - done: `cargo run -- say "Could you open Firefox, please?"` opens Firefox; `cargo run -- say hello` exits 5

## Fresh session
- [ ] 4. Update docs and record the ADR
  - edit: `docs/roadmap.md` (tick "Command parser on transcripts"), `docs/architecture.md:22` (`say`, exit code 5, `command` module row), `docs/decisions/0006-transcript-commands.md` (new: verb/filler rules, "kill" = graceful, cut at "and")
  - done: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`
