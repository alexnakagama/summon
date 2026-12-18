# ADR 0005: When summon acts on a name or falls back to SIGTERM

Status: Accepted
Date: 2026-12-18

## Matching
An exact alias, then an exact app name, wins. Otherwise the best fuzzy match is used only if it
scores at least 70% of a perfect match **and** at least 1.5× the runner-up. Anything else prints up
to three candidates and does nothing. The 70% floor stops a lone, weak match from being acted on.
Both numbers are constants in `src/matcher.rs`, to be tuned by use.

## Close fallback
SIGTERM runs only when KWin closed no window or KWin is unavailable (`loadScript` fails). If KWin
loaded the script but running it or its reply fails, summon reports the error and stops: windows may
already be showing a "save changes?" prompt, which SIGTERM would discard.

## D-Bus
zbus 6 has no blocking module. The traits are synchronous and drive async calls with
`zbus::block_on`; there is no tokio.
