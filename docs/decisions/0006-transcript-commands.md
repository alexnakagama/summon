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
Replaced by [ADR 0017](0017-command-chaining.md): a transcript can now hold several commands.
(Originally the app name was cut at "and", so "open firefox and close spotify" ran only the first
command.)

## No wake word
The KDE shortcut (ADR 0002) already marks intent.
