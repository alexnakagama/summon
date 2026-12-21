Status: done 2026-12-21

# Toggle trigger: press to start, press again to stop
**Goal:** While the daemon is recording, a second `summon trigger` ends the recording at once and the
command runs on what was captured. VAD silence and the max-length cap still end it on their own.
**ADR:** amends `docs/decisions/0002-daemon-with-trigger.md` (press-once); new ADR 0020.

## Decisions
- A stop press means "stop and run", not "cancel". The user asked for "press again to stop".
- `audio::record` checks a stop callback after each chunk (`READ_TIMEOUT` already bounds each read),
  so no extra thread and no `Arc<AtomicBool>`. The daemon's callback polls the socket without blocking.
- On a stop, reuse the existing "stream ended first" path in `record`: speech heard → `End::Silence`,
  else `End::NoSpeech` → "Didn't hear anything". There's no new `End` variant, and `cli::utterance` stays as it is.
- `record` keeps its signature and delegates to a new `record_until`, so `eval` and the existing tests stay unchanged.
- `summon listen` (one-shot CLI) never stops early: it passes a callback that always returns false.
- Presses while transcribing or acting are still dropped (`discard_pending`, unchanged).
- Rejected: a watcher thread blocking on `accept`. It can't be woken cleanly when the VAD ends first.

## Assumptions
- ⚠ The VAD cap stays at 6 s (`vad.rs:34`). Manual stop doesn't lengthen recordings. Raising the cap is a separate change.
- ⚠ A junk client that connects and sends nothing can delay the stop check by up to 1 s
  (`is_trigger` read timeout). Audio stays in the mpsc channel, so nothing is lost.
- The accepted stream is blocking even when the listener is non-blocking (Linux `accept4` doesn't inherit it).
- The cue text becomes "Listening… press again to stop" in the daemon only.

## Touches
- `src/audio.rs` (modify), `src/ipc.rs` (modify), `src/main.rs` (modify)
- `docs/decisions/0020-toggle-trigger.md` (new), `docs/architecture.md`, `docs/setup.md`, `docs/roadmap.md`

## Risks
- `poll_trigger` leaves the listener non-blocking if it returns early on error. Always restore it, as `discard_pending` does.
- A press that lands just as the VAD ends is discarded, not treated as a new start. That's acceptable and matches today.
