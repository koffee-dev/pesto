# Phase 3.1: vector tool + performance fixes

`dist/pesto-phase-3.1-vector-motion.apk` (arm64, release build signed with the debug key), built from
`agent/layers-vector-motion` after the first tablet test of phase 3. Motion is unchanged in this
build.

## Fixed after testing

- **The Vector brushes tool is now selectable.** `selectTool()` used to reset the selected Fresco
  tool to Pixel brushes, so tapping Vector brushes only changed the underlying brush, not the tool.
  The tool stays selected, the options strip shows its size/smoothing (no pixel-only Flow), and its
  Brushes panel lists vector brushes only.
- **Pixel and vector brush libraries are separated in the panel.** The type dropdown now shows
  `Vector brushes` for the vector tool and switches between the Pixel and Vector libraries, matching
  Fresco's separation (Live is still disabled until that project). Vector brushes are their own
  presets and never appear in the pixel list or eraser list.
- **Drawing with a vector brush off a vector layer creates one.** This auto-routing already existed
  in the engine; it was unreachable because the tool selection above was broken. Now a vector stroke
  on a pixel layer (or any non-vector layer) adds a vector layer above it and draws there.
- **Vector drawing performance.** The old path rebuilt the entire stroke every rendered frame and
  re-rasterised every stroke on the layer on every pen-up (O(n²) over a session), and each stroke's
  undo/journal data cloned the whole layer history. Now:
  - the live preview is appended incrementally as samples arrive (nothing is recomputed per frame);
  - pen-up rasterises only the new stroke on top of the existing cache;
  - undo records are per-stroke add/remove deltas, and journal entries store only the appended
    stroke, so memory and disk stay linear in the number of strokes;
  - the dab generator walks the path once at the real spacing (it used to step in 0.25 px
    increments and do 4x the work).
  A debug benchmark in `tests/vector.rs` (60 strokes, `--ignored --nocapture`) shows later strokes
  committing around 0.4 ms each, flat instead of growing with the session; the first stroke pays
  GPU/layer setup.

## Please check

| Check | OK / Notes |
|---|---|
| Vector brushes tool: tapping it keeps it selected (blue tile) and the next tap opens its brush list | |
| The brush list shows ONLY vector brushes (Round, Taper, G-Pen, Flat, Chisel); the type dropdown says "Vector brushes" | |
| With a pixel layer active, draw with a vector brush: a vector layer appears above it and the stroke goes there | |
| Vector drawing latency: long, fast strokes on a vector layer — does it keep up with the pen now? | |
| A long session on one vector layer (30+ strokes): does the last stroke feel like the first? | |
| Vector eraser removes whole strokes; undo puts them back in order; redo removes them again | |
| Save/reopen and crash recovery: vector strokes are still editable | |
| Pixel drawing is unaffected (same feel as phase 1.1) | |

Read the latency overlay (Settings > Experimental) on a long vector scribble, and again after 30+
strokes on the same layer; send p50/p95 and frame p95 for both if possible.

## Known gaps

- No Vector brush settings panel yet (Roundness, Angle, Begin/End taper are preset-defined).
- The vector eraser re-renders the layer from its strokes on lift-off; with hundreds of strokes an
  erase can still spike (drawing itself is flat now).
- Selection and Fill tools are not in this build; still planned as their own pass.
- Motion unchanged: GIF/MP4 export, document timeline and onion tinting still to come.
