# ADR 0011: App names as whisper's initial prompt

Status: Accepted
Date: 2026-12-18

## Context
Without help `base.en` rarely spells app names: "Konsole" comes out as "console", "KCalc" as "KCal".

## Decisions
- Every trigger passes the installed app names and alias keys to whisper as its initial prompt.
  `Transcriber::transcribe` takes it as an argument, because the daemon rescans apps each time.
- Format: `" Name. Other Name. alias."`. No verbs, so noise echoed from the prompt is not a command.
- Order: multi-word names, single-word names, alias keys. whisper.cpp keeps only the last 223 prompt
  tokens, so it is left to truncate the front.
- Always on: no config key or flag.

## Prompt format
Ten formats, each on 72 clips (18 apps, 4 `espeak-ng` voices, "open <name>" only):

| Format | Right app | Wrong app | No verb found |
|---|---|---|---|
| No prompt | 21 | 0 | 12 |
| Comma-separated | 27 | 0 | 16 |
| Trailing comma | 26 | 0 | 19 |
| Leading space | 27 | 0 | 16 |
| Trailing period | 33 | 1 | 9 |
| Leading space and period | 33 | 1 | 9 |
| "Apps:" label | 33 | 1 | 9 |
| Full sentence | 32 | 0 | 10 |
| **Full stop after each name** | **37** | **0** | **7** |
| Single-word names only | 39 | 1 | 6 |

Commas often glued the verb to the name ("OpenKCal"), which parses as no command. Single-word names
only resolved two more, but heard "open Firefox" as "Open Firewall".

## Before and after
`en-us`, 150 wpm, `base.en`:

| Said "open …" | No prompt | With prompt |
|---|---|---|
| Firefox | Open Firefox. | Open Firefox. |
| System Settings | Open System Settings. | Open System Settings. |
| Konsole | Open console. | Open console. |
| KCalc | Open KCal. | Open KCalc. |
| Akregator | Open Acregator | Open Acregator. |
| Filelight | Open file light. | Open file light. |
| Krfb | Open KRF-B. | Open KRFB. |
| Dolphin | open mouth in | Open Nalfin. |
| Okular | Oh, no, Keeler. | Open Okeyllar. |
| Gwenview | Open when you | Open when you. |
| Kleopatra | Open clear pot row. | Open Kleopatra. |
| Spectacle | Open stack to cool. | Open-stack-tacle. |
| KWrite | Open K Riot. | Open K Riot. |
| Elisa | Oh, but it is, huh? | KnoPaleesa. |
| NeoChat | Open the old chat. | Open the old chat. |
| Kamoso | Open camo so | Open Kamoso. |
| Skanpage | opens campaign. | Open Skanpage. |
| LibreOffice Writer | Openly, Brofist Rider. | Openly Brofist Rider. |
| (2 s silence) | you | Kirt. |
| (2 s white noise) | nothing | Kirt. |

## Limits
- **Synthetic speech only:** no microphone was available, so real-voice accuracy is unknown.
- The format was chosen on the same clips that scored it, so the figures are optimistic.
- "Close" commands were not measured. The prompt may pull a word toward a wrong app name, and the
  ADR 0005 thresholds cannot detect a confident mishearing.
- Dolphin, Okular and others are still missed.
- whisper-rs leaks the prompt string on each call, about 1 KB per trigger.
