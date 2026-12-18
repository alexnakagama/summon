# ADR 0010: Clickable choices for ambiguous matches

Status: Accepted
Date: 2026-12-18

## Context
ADR 0005 does nothing when a name is ambiguous. By voice, that means saying it all again, so
summon now asks which app was meant.

## Decisions
- A notification shows one button per candidate (the matcher's three at most). Clicking one runs
  the open or close. No click, dismissal, expiry or a notification error does nothing and reports
  the same "unclear" result and exit code 4 as before.
- Only `say`, and so `transcribe`, `listen` and the daemon, asks. Typed `open`/`close` still exit 4
  at once, so scripts never block.
- `say` matches once and passes the picked app straight to the open or close step.
- The click is the confirmation for a close. KWin-first and the SIGTERM rules (ADR 0005) are
  unchanged.
- The core asks through the `Chooser` trait (`src/chooser.rs`), so tests use a fake.
- Buttons show the app name, or `name (id)` when two candidates share a name. Action keys are
  candidate indexes, never ids.
- The notification expires after 10 s. After 12 s summon closes it itself over D-Bus, because
  notify-rust waits forever if the server never signals a close. A later click is ignored.
- The wait runs on its own thread, since `wait_for_response` blocks. No new dependency.

## Checked on Plasma
- Clicking a button opens or closes that app only; dismissal, expiry and three labels work.
- With no click, `summon say` exited after 12.27 s: the 12 s backstop ended the wait, not the
  10 s expiry. So the backstop is needed here, and both constants stay.

## Consequences
- The daemon is busy while a choice is open, so triggers in those 12 s or less are dropped
  (ADR 0009).
- The notification server must support `actions`.
