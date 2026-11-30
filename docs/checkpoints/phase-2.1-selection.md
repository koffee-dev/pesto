# Phase 2.1: Magic wand, Feather, Transform selection

`pesto-phase-2.1-selection.apk` (arm64). Phase 2 plus the rest of the selection tools.

## New

- **Magic wand** (Selection tools > the wand icon in the options strip): tap to select the connected
  area of similar colour. **Tolerance** is the well under it (drag it, or tap for a slider); the
  layers icon toggles **Sample all layers** (off = only the active layer). New / Add / Subtract and
  the Touch Shortcut work with it like the other shapes.
- **Feather** (selection bar): softens the selection edge by 1–100 px; tap **Apply**.
- **Transform selection** (selection bar): moves, scales, rotates or flips **only the selected
  pixels**. The rest of the layer stays where it is, and the selection moves with the pixels, so
  you can keep painting inside it. Done / Cancel / Undo as usual. On a vector layer it still
  transforms the whole layer's strokes.

## Please check

| Check | OK / Notes |
|---|---|
| Magic wand on a filled shape: selects just that shape; Tolerance changes how far it spreads | |
| Magic wand with Sample all layers on vs off | |
| Feather 20 px, then Fill or paint: soft edge | |
| Select part of a drawing, Transform selection: only that part moves; the hole it leaves is clean | |
| After Done, the marching ants are around the moved part and painting stays inside it | |
| Undo after a selection transform restores both the pixels and the selection | |

## Known gaps

- Paint selection (brushing a selection) is still to come.
- The magic wand has hard edges (feather it for soft ones).
- Distort/warp, and transforming groups or several layers together, are still to come.
