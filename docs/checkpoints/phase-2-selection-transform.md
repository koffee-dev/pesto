# Phase 2: Move & transform and Selection

`pesto-phase-2-selection-transform.apk` (arm64). Phase 3.2 plus the two tools Fresco puts right
under the brushes.

## Move & transform

Pick **Move and transform** in the tool column: a blue box appears around what's on the active layer.

- **Drag inside** the box to move it.
- **Drag a corner** to scale (keeps proportions); **drag an edge** to stretch one way.
- **Drag outside** the box to rotate; it clicks onto 0°, 45°, 90°… when you get close.
- The bar at the bottom has **Flip horizontal**, **Flip vertical**, **Reset**, **Cancel** and **Done**.
- Choosing another tool or another layer also applies it. **Undo** takes the whole transform back.
- The layer's mask moves with it. On a **vector layer** the strokes themselves are transformed and
  redrawn sharp (no blur from scaling), and they stay editable.
- Groups and empty layers can't be transformed yet (you'll get a short message).

## Selection

Pick **Selection tools** in the tool column. The options strip lets you choose **Lasso**,
**Rectangle**, **Ellipse** or **Polygon**, and whether a new shape makes a **new selection**, **adds**
or **subtracts**.

- **Polygon:** tap each corner; tap the first corner (the big dot) to close it.
- **Touch Shortcut:** hold it to add, drag to its outer ring to subtract.
- Tap the canvas with nothing drawn to deselect.
- While something is selected, **painting and erasing only land inside it** (on masks too), and an
  action bar appears at the bottom: **Deselect**, **Invert**, **Clear**, **Fill** (current colour),
  **Copy to new layer**, **Cut to new layer**, **Mask** (hides everything outside the selection).
- Every selection change is undoable.

## Please check

| Check | OK / Notes |
|---|---|
| Transform: move, corner scale, edge stretch, rotate (snaps near 0/45/90°) all follow the pen smoothly | |
| Transform a big layer (full-canvas painting): is the live drag still smooth? | |
| Flip H/V, Reset, Cancel, Done; Undo after Done restores it | |
| Transform a vector layer, scale it up: still sharp, vector eraser still removes whole strokes | |
| Lasso / Rectangle / Ellipse / Polygon selections; marching ants follow the shape | |
| Touch Shortcut hold = add, outer ring = subtract | |
| Painting with a selection stays inside it, with soft edges (no jaggies) | |
| Clear, Fill, Copy, Cut, Mask, Invert, Deselect from the bar; Undo each | |
| Pixel drawing feel unchanged when nothing is selected | |

## Known gaps (next)

- No Magic wand or Paint selection yet, and no Feather.
- **Transform** of just the selected area (selection bar) is not there yet: the transform tool moves
  the whole layer.
- No distort/warp; groups and multiple layers can't be transformed together yet.
