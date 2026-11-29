# Phase 3 vector + basic Motion — review build

`dist/pesto-phase-3-vector-motion.apk` (arm64, release build signed with the debug key).
This is a build of the review branch **`agent/layers-vector-motion`**, not merged yet. It adds the
layer-strip fixes, vector layers/brushes and basic Motion described in
`docs/superpowers/plans/2026-11-29-pesto-vector-motion.md`.

Sideload the same way as earlier builds (`adb install -r`, or copy to the tablet and open it in
Files). The SHA-256 is printed by the build and pinned on the release.

## New in this build

- **Layers UI is Fresco's floating strip only.** The custom expanded panel is gone. The Layers
  taskbar button shows/hides the strip and is highlighted while it is shown. **Select multiple**
  now works in the strip (checkmarks + Group / Merge / Hide / Delete / Done). Tapping a mask badge
  switches between painting pixels and the mask. Deleting a group works whenever a layer remains.
- **Vector layers and brushes.** Vector brushes in the left column (Round, Taper, G-Pen, Flat,
  Chisel) draw vector strokes on vector layers; drawing with one on a pixel layer creates a vector
  layer automatically (and the reverse for pixel brushes). Strokes preview live, the eraser removes
  whole strokes, Layer actions > Convert to pixel layer bakes them, and undo/save/reopen keep the
  editable curves.
- **Motion.** The Motion taskbar button opens the frame strip: thumbnails, `n/total`, `+`, Play all
  and Settings. Add a blank frame or long-press a frame to duplicate/delete it. Draw different
  frames, turn on onion skin (frame count and opacity), play with Loop / Once / Bounce and set
  frames per second. Frames and settings are saved with the document.

## Please check

### Layers
| Check | OK / Notes |
|---|---|
| The Layers button in the right taskbar shows the strip and lights up while it is shown; pressing it again hides the strip | |
| No other layers panel appears anywhere | |
| Select multiple: checking thumbnails, then Group / Merge / Hide / Delete / Done | |
| Deleting a group from `...` (Layer actions) removes the group and its contents; undo brings it back | |
| Tapping the mask badge on a layer thumbnail paints on the mask; tapping again goes back to pixels | |

### Vector
| Check | OK / Notes |
|---|---|
| Vector brushes: draw a line, a fast curve, light and heavy pressure — does it look like Fresco's vector brushes? | |
| A vector layer is created automatically; the thumbnail shows the vector badge | |
| Eraser on a vector layer removes whole strokes (not pixels) | |
| Layer actions > Convert to pixel layer; undo returns the vector stroke | |
| Vector brush sizes/brushes feel right (Round, Taper, G-Pen, Flat, Chisel) | |
| Save, reopen: vector strokes are still editable (eraser still removes them) | |
| Drawing a pixel brush on a vector layer creates a pixel layer above it | |

### Motion
| Check | OK / Notes |
|---|---|
| Motion button opens the bar at the bottom; pressed state matches | |
| `+` adds a blank frame; long-press a frame for Duplicate frame / Delete frame | |
| Drawing on one frame does not change the others; switching frames shows the right drawing | |
| Onion skin: previous/next frames show faintly; Frames and Opacity settings change it | |
| Play all: Loop / Once / Bounce and Frames/second behave; drawing stops playback | |
| Save, reopen: frames, current frame and motion settings survive | |

### Drawing feel (still the priority)
| Check | OK / Notes |
|---|---|
| Pixel drawing feels the same as phase 1.1 (no new lag, stroke ends clean) | |
| With Motion open and several frames, drawing on the current frame still keeps up | |
| Latency overlay p50/p95 with a vector layer + a few frames (Settings > Experimental > Latency overlay) | |

## Known gaps (next increments, not bugs to chase)

- No GIF/MP4 export yet, no expanded document-timeline view, and onion skins are plain opacity
  (not Fresco's red/green tint).
- Vector brush settings (Roundness, Angle, Begin/End taper) are preset-defined for now; no partial
  stroke trim and no vector stroke transform.
- Frame thumbnails refresh at most every 750 ms after drawing, to keep the timeline off the pen-up
  path.

Send back the filled tables (or just notes), plus the latency numbers for the last two rows.
