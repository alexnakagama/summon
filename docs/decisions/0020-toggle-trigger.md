# 0020: Toggle trigger: press again to stop

- Status: accepted
- Date: 2026-12-21
- Amends: [0002](0002-daemon-with-trigger.md) (the press-once part)

## Context
With press-once, a recording only ended on VAD silence or the 6 s cap. Someone who had finished
speaking, or pressed by mistake, had to wait.

## Decision
While the daemon is recording, a second `summon trigger` ends the recording at once and the command runs
on what was captured. It means "stop and run", not "cancel". VAD silence and the cap still end it on their own.

- `audio::record_until` takes a stop callback and calls it after each chunk (`READ_TIMEOUT` already bounds
  each read). No extra thread. `record` delegates to it with a callback that never fires.
- A stop reuses the "stream ended first" path: speech heard is `End::Silence`, else `End::NoSpeech`
  ("Didn't hear anything"). There is no new `End` variant.
- The daemon's callback is `ipc::poll_trigger`: it accepts every queued connection without blocking and
  returns true if any is a trigger. The listener is always put back to blocking.
- `summon listen` never stops early. The cue reads "Listening… press again to stop" in the daemon only.
- Presses during transcription or acting are still dropped (`discard_pending`).

## Alternatives
- A watcher thread blocking on `accept`: it cannot be woken cleanly when the VAD ends first.
- A press that cancels the command: not what was asked for.

## Consequences
- The cap stays at 6 s, so a manual stop does not allow longer recordings.
- A junk client that connects and sends nothing can delay the stop check by up to 1 s (`is_trigger` read
  timeout). Audio stays queued, so nothing is lost.
- A press that lands just as the VAD ends is discarded, not treated as a new start.
- Checked by hand with the real daemon and mic: two presses run the command at once; one press and
  silence ends as before.
