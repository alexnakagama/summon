Status: done 2026-12-19

# Window placement
**Goal:** "move this to the left", "put firefox on the right" and "move firefox to desktop two" place the topmost window on a half of its screen or on a numbered virtual desktop.
**ADR:** extends [0014](../../decisions/0014-window-control.md) and [0015](../../decisions/0015-this-window.md); new 0016 at the end

## Decisions
- New `WindowAction` variants, no new trait — app matching, "this", the chooser and eval then work unchanged.
- Tile by setting `frameGeometry` to half of `workspace.clientArea(KWin.MaximizeArea, window)` — it respects panels and repeats safely. Rejected `slotWindowQuickTileLeft`: acts on the active window only, and repeating it may move the window again.
- Act on the topmost window only, like maximize.
- Tiling activates the window; moving to a desktop neither activates it nor switches desktop.
- A place is required: "move firefox" alone is not a command.
- "desktop to/too" means 2 and "desktop for" means 4 — likely Whisper mishearings.
- A desktop that doesn't exist is an error; never create one.
- CLI: `summon move <app>... --to <left|right|N>`.

## Assumptions
- ⚠ Not following the window to its new desktop is the wanted behaviour.
- ⚠ `summon restore` won't bring back the size from before tiling, since KWin doesn't see this as a quick tile.
- Out of scope: other screens, top/bottom/quarters, "next desktop", creating desktops.

## Touches
- `src/arranger.rs`, `src/cli.rs`, `src/command.rs`, `src/main.rs`, `src/eval.rs` (tests only)
- `docs/architecture.md`, `docs/setup.md`, `docs/roadmap.md`, `CLAUDE.md`, `docs/decisions/0016-window-placement.md` (new)

## Risks
- On Wayland, leaving maximized or full screen may finish after `frameGeometry` is set and overwrite it. Task 2 checks this on real KWin (6.8.4 here) before the grammar is built on it.
- Apps with a large minimum width won't fit in half a screen; the script still reports success.
