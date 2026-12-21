# summon

Offline voice launcher for KDE Plasma (Wayland) on Fedora: say "open firefox", "switch to firefox",
"maximize firefox", "move firefox to the left",
"close firefox" or "close this" and it happens. English only. Nothing leaves the machine.

## Stack
- Rust (edition 2024), single binary `summon`
- Speech: whisper-rs (local model) + VAD; audio via cpal
- Apps: freedesktop `.desktop` files, fuzzy-matched with nucleo
- Opening: `kstart --application <id>` (ADR 0004)
- Switching: KWin script activates the app's topmost window (ADR 0013)
- Window control: KWin script minimizes, maximizes, fullscreens or restores (ADR 0014)
- Window placement: KWin script tiles to a half of the screen or moves to a desktop (ADR 0016)
- Media: MPRIS over D-Bus (zbus); volume: `wpctl` (ADR 0018)
- "This window": KWin script captures the focused window when listening starts (ADR 0015)
- Closing: KWin script over D-Bus (zbus); fallback SIGTERM to `app-<id>@*` systemd units
- Feedback: notify-rust desktop notifications
- Releases: GitHub Actions builds an RPM on a `v*` tag (ADR 0019)

Status: text CLI, speech-to-text, mic capture and the daemon + trigger are built; not yet tried with a real microphone. See [docs/roadmap.md](docs/roadmap.md) for what is built vs planned.

## Commands
- Build: `cargo build`
- Run: `cargo run -- <args>`
- Test: `cargo test`
- Lint: `cargo clippy --all-targets -- -D warnings`
- Format: `cargo fmt` (runs automatically after edits via hook)
- **Verify (before saying "done")**: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`

## Hard rules
- Fully offline: no network calls, no telemetry, no cloud APIs.
- Never commit model files (`models/*.bin`).
- Closing must be graceful first (KWin close = user clicking X); only SIGTERM as fallback, never SIGKILL.
- Ambiguous or low-confidence close matches must not act silently.
- Only pass `kstart` ids from summon's own `.desktop` index, always with a timeout (it hangs on unknown ids).
- Keep KWin/D-Bus, audio and process spawning behind traits so core logic is unit-testable.

## Workflow
- Plan before large changes; check [docs/roadmap.md](docs/roadmap.md) and [docs/decisions/](docs/decisions/).
- Write/update tests with the change; run Verify before declaring done.
- Keep diffs small and focused.
- Don't commit unless asked.
- Record non-obvious design choices as a new ADR in `docs/decisions/`.

## Docs
- [docs/setup.md](docs/setup.md): build dependencies and speech model
- [docs/architecture.md](docs/architecture.md): components and data flow
- [docs/conventions.md](docs/conventions.md): code style, errors, testing
- [docs/roadmap.md](docs/roadmap.md): milestones
- [docs/decisions/](docs/decisions/): ADRs
