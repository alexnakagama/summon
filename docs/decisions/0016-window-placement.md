# ADR 0016: Window placement

Status: Accepted
Date: 2026-12-19

## Context
Window control (ADR 0014) could change a window's state but not where it was. Extends ADR 0014 and
ADR 0015.

## Decisions
- "move", "put", "send" and "snap" take an app or "this", then a required place at the end: "left" or
  "right" (optionally with "side" or "half"), or "desktop N" / "workspace N". "to", "on" or "onto" may
  come before it. "move firefox" alone is not a command.
- Desktops count from 1, as digits or as "one" to "ten". After "desktop" or "workspace", "to" and "too"
  mean 2 and "for" means 4, as Whisper likely mishears those numbers this way.
- Typed: `summon move <app>... --to <left|right|N>`. A bad place is a usage error.
- The places are new `WindowAction` variants (`TileLeft`, `TileRight`, `MoveToDesktop(u8)`), not a new
  trait, so app matching, "this", the chooser (button label "Move") and eval work unchanged.
- Only the topmost window moves, as with maximize.
- Tiling leaves full screen, maximized and minimized, sets `frameGeometry` to half of
  `workspace.clientArea(KWin.MaximizeArea, window)`, which respects panels, and activates the window.
  The right half is measured from the right edge, so an odd width leaves no gap there.
  `slotWindowQuickTileLeft` was rejected: it acts on the active window only, and repeating it may move
  the window again.
- Moving to a desktop neither activates the window nor switches desktop.
- A desktop that does not exist is an error ("There is no desktop 9", exit 1); none is created.

## Checked on KWin 6.8.4
`manual_place_kcalc` tiled KCalc to each half from a normal, a maximized and a full screen window, and
the halves were confirmed by eye. The risk that leaving maximized or full screen would finish late and
overwrite the new geometry did not show up.

Moving to a desktop has only unit tests on the script; there is no record of a check on real KWin.

## Deviations from the plan
- The plan's tile check was `moveable && resizeable`. KWin reports a full screen window as not
  `moveable`, so a full screen window also passes.

## Limits
- `summon restore` does not bring back the size from before tiling: KWin does not see this as a quick
  tile.
- An app with a large minimum width will not fit in half a screen, but is still reported as moved.
- No other screens, top, bottom or quarters, "next desktop", or creating desktops.
- The first verb wins, so a transcript with "put" or "send" before another verb and no place at the end
  is no command.
