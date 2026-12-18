# 0001: Whisper (whisper-rs) for speech-to-text

- Status: accepted
- Date: 2026-12-18

## Context
Must run fully offline, English only, for short commands ("open firefox"). App names vary per machine.

## Decision
Use whisper-rs (whisper.cpp bindings) with an English-only model (`base.en`, upgrade to `small.en` if accuracy needs it), fed only speech segments detected by VAD.

## Alternatives
- **Vosk with a fixed grammar:** lighter and very reliable for exact phrases, but grammar must be rebuilt from installed apps and handles unusual names/phrasing worse.

## Consequences
- ~150 MB+ model on disk, loaded once by the daemon (see 0002).
- Whisper can hallucinate on silence/noise → VAD gating and a minimum speech length are required.
