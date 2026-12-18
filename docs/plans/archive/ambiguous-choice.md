Status: done 2026-12-18

# Clickable choices for ambiguous matches
**Goal:** when a spoken name is ambiguous, show a notification with one button per candidate (max 3); clicking one runs the open or close. No click means nothing happens.
**ADR:** builds on docs/decisions/0005-when-to-act.md (new: 0010)

## Decisions
- New `Chooser` trait in `src/chooser.rs`, passed to `cli::say`, so the core stays testable with a fake.
- Only `say`, and so `transcribe`, `listen` and the daemon, asks. Typed `open`/`close` keep exiting 4 at once, so scripts never block.
- `say` matches once: `open`/`close` split into resolve + `open_app`/`close_app`, and the chosen app goes straight to the second half.
- A click counts as the confirmation for a close. KWin-first and the SIGTERM rules are unchanged.
- No click, dismissal, timeout or notification error all return `None`, which gives today's `AMBIGUOUS` outcome and message.
- Timeout: the notification expires after 10 s. A 12 s backstop in summon then closes it over D-Bus, because notify-rust waits forever if the server never signals a close.
- The wait runs on its own thread and reports through `mpsc`, since `wait_for_response` consumes the handle and blocks. A click after the backstop is ignored.
- Buttons show the app name, or `name (id)` when two candidates share a name. Action keys are candidate indexes, never ids.
- No new dependency: notify-rust 4.19 and zbus 6 cover it.

## Assumptions
- ⚠ The daemon is busy while a choice is open, so triggers pressed in those ≤12 s are dropped (ADR 0009 behavior).
- The notification server supports `actions` (checked 2026-12-18 with `GetCapabilities` on this machine).

## Touches
- `src/chooser.rs` (new), `src/lib.rs`, `src/cli.rs`, `src/main.rs` (modify)
- `docs/decisions/0010-ambiguous-choice.md` (new), `docs/architecture.md`, `docs/roadmap.md` (modify)

## Risks
- Unverified: whether Plasma sends `NotificationClosed` when a notification with buttons expires into the history. The backstop covers it; task 4 checks it.
- Unverified: whether Plasma shows three long labels legibly; task 4 checks it.
