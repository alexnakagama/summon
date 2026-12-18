# ADR 0006: How a transcript becomes a command

Status: Accepted
Date: 2026-12-18

## Parsing
`src/command.rs` splits the transcript into words, lowercases them and strips punctuation, then drops
filler and politeness words ("uh", "please", "could you", "the", "app", ...). The first verb wins:
open/launch/start/run open, close/quit/exit/kill/stop close. The app name is the words after the
verb, and `matcher` resolves it. No verb or no name means nothing happens (exit code 5).

The word lists are constants, to be extended from real transcripts.

## "kill" is graceful
"kill" takes the same path as "close" (KWin first, SIGTERM only as fallback, never SIGKILL), so a
spoken word can't discard unsaved work. ADR 0005 thresholds apply to both verbs.

## One command per utterance
The app name is cut at "and", so "open firefox and close spotify" runs only the first command. An app
with "and" in its name needs an alias without it.

## No wake word
The KDE shortcut (ADR 0002) already marks intent.
