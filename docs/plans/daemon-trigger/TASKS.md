# Tasks: daemon + trigger
Status: not started

- [ ] 1. Socket IPC module
  - edit: `src/ipc.rs` (new), `src/lib.rs` | read: `src/stt.rs:16-28` (thiserror style)
  - contract: `pub fn socket_path() -> Option<PathBuf>` (`$XDG_RUNTIME_DIR/summon.sock`; None if unset or relative)
  - contract: `pub fn bind(path: &Path) -> Result<UnixListener, IpcError>`; `IpcError::{AlreadyRunning, NotRunning, Io}`
  - contract: `pub fn send_trigger(path: &Path) -> Result<(), IpcError>` (missing or refused → `NotRunning`, message says the daemon is not running or still starting, and names `systemctl --user start summon`)
  - contract: `pub fn wait_for_trigger(listener: &UnixListener) -> io::Result<()>` (skips invalid or silent clients, 1 s read timeout)
  - contract: `pub fn discard_pending(listener: &UnixListener) -> io::Result<()>` (nonblocking accept until WouldBlock, then blocking again)
  - done: `cargo test ipc::` (temp-dir sockets: round trip; stale file replaced; second bind → AlreadyRunning and no trigger; junk ignored; pending discarded; send without daemon → NotRunning)

- [ ] 2. Extract the listen pipeline
  - edit: `src/main.rs` | read: `src/main.rs:79-182`
  - contract: `fn listen_once(transcriber: &dyn Transcriber, apps: &[AppEntry], config: &Config, dry_run: bool, save: Option<&Path>, cue: impl FnOnce()) -> anyhow::Result<Option<cli::Outcome>>`; `None` after a dry run; `cue` runs once the mic is open
  - contract: `Listen` behaviour unchanged (cue = `eprintln!("Listening…")`); the mic is opened inside `listen_once` and dropped before transcribing
  - done: `cargo clippy --all-targets -- -D warnings`; `cargo run -- listen --dry-run` behaves as before (with no input source here: `cannot record: …`, exit 1)

- [ ] 3. `daemon` and `trigger` subcommands (after: 1, 2)
  - edit: `src/main.rs` | read: `src/main.rs:25-100`
  - contract: `Command::Daemon { #[arg(long)] model: Option<PathBuf> }`, `Command::Trigger`; neither needs the app scan at the top of `run`
  - contract: daemon: load config → load model → `ipc::bind` → loop { wait → rescan apps, reload config → `listen_once` (cue: stderr + a transient notification with a 6 s timeout, built with notify-rust in `main.rs`, not through `Notifier`) → `report` outcome or error → `discard_pending` }
  - contract: a config that fails to reload inside the loop is reported and the trigger skipped; the daemon stays up
  - contract: trigger: `ipc::send_trigger`; errors go through `main`'s `report` (exit 1)
  - done: `cargo build`, then with `target/debug/summon` (not `cargo run`, so two processes don't contend for the build): `trigger` with no daemon exits 1; start `daemon` in the background (model is at `~/.local/share/summon/ggml-base.en.bin`); a second `daemon` exits 1 "already running" and the first does not start recording; `trigger` exits 0 and the daemon reports the recording error and stays up; a second `trigger` works too. Stop only the daemon you started, by pid; then `trigger` exits 1 and a new `daemon` replaces the stale socket

- [ ] 4. systemd unit and setup docs (after: 3)
  - edit: `packaging/summon.service` (new), `docs/setup.md`
  - contract: `ExecStart=%h/.cargo/bin/summon daemon`, `Restart=on-failure`, `RestartPreventExitStatus=1`, `PartOf=`/`After=`/`WantedBy=graphical-session.target`
  - contract: setup.md: `cargo install --path .`, copy unit to `~/.config/systemd/user/` (create the directory), `systemctl --user daemon-reload`, `systemctl --user enable --now summon`, KDE custom shortcut Meta+Space → `~/.cargo/bin/summon trigger` (System Settings → Keyboard → Shortcuts → Add New → Command), logs via `journalctl --user -u summon`, restart after changing `model` or reinstalling
  - done: `systemd-analyze --user verify packaging/summon.service` (a missing installed binary is the only acceptable complaint)

## Fresh session
- [ ] 5. Docs: `docs/architecture.md` (ipc module, status), `docs/roadmap.md` (tick model-once, daemon/trigger, unit, cue), `CLAUDE.md` status line
  - done: `grep -n "daemon" docs/architecture.md docs/roadmap.md CLAUDE.md`
- [ ] 6. Write `docs/decisions/0009-daemon-ipc.md` from `git diff` + `PLAN.md`
  - done: records shipped behavior and deviations from `PLAN.md`
- [ ] 7. Full Verify: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`
- [ ] 8. Archive the plan: move `PLAN.md` to `docs/plans/archive/daemon-trigger.md` with a `Status: done <date>` line (note the unverified mic path), delete `TASKS.md` and the `daemon-trigger/` folder
