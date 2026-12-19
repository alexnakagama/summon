Status: done 2026-12-18

# Teach whisper the installed app names
**Goal:** pass installed app names and aliases to whisper as its initial prompt, so "open dolphin" is heard as "Dolphin", not "mouth in".
**ADR:** builds on docs/decisions/0007-wav-transcription.md and 0005-when-to-act.md (new: 0011)

## Baseline (espeak-ng en-us, 150 wpm, `base.en`, no prompt)
2 of 18 names exact (Firefox, System Settings). Near misses: Konsole → "console", KCalc → "KCal", Akregator → "Acregator", Filelight → "file light", Krfb → "KRF-B".
Misses: Dolphin, Okular, Gwenview, Kleopatra, Spectacle, KWrite, Elisa, NeoChat, Kamoso, Skanpage, LibreOffice Writer.

## Decisions
- The prompt is names only, each ended by a full stop (changed from comma-separated after task 3: commas glued the verb to the name, "OpenKCal"), with no verbs — noise echoed from the prompt then can't parse as a command (no verb means exit 5).
- Most useful names go last — whisper.cpp keeps only the last 223 prompt tokens and drops the front. Order: multi-word names, single-word names, alias keys.
- No token counting: whisper.cpp already truncates.
- The prompt is an argument to `transcribe`, not transcriber state — the daemon rescans apps and aliases on every trigger.
- Always on, no config key or flag. If task 3 shows no gain, stop and report instead of shipping.

## Assumptions
- ⚠ Synthetic speech predicts the direction of the change, not real-voice accuracy.
- whisper-rs leaks the prompt string on each call (`CString::into_raw`), about 1 KB per trigger: acceptable.

## Touches
- `src/prompt.rs` (new), `src/lib.rs`, `src/stt.rs`, `src/cli.rs`, `src/main.rs` (modify)

## Risks
- The prompt may pull a correct word toward a wrong app name, which matters most for "close". ADR 0005 thresholds still apply, but they can't detect a confident mishearing.
- Silence or noise may come back as a list of app names instead of nothing; task 3 checks this.
- The 68 names here (849 characters) may exceed 223 tokens, so some multi-word names may be dropped.
