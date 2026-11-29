# Pesto — Project 3: every remaining Fresco tool, layer management, basic Motion — Roadmap design

Date: 2026-11-29
Status: draft, awaiting approval

## 1. Intent

The owner wants nothing in Pesto to say "arrives in a later Pesto update": every Fresco tool working,
layer management that behaves like Fresco's, and basic Motion — still a 1:1 Fresco for Windows,
used daily on the Wacom MovinkPad 11. Biggest impact first; polish later. Brush feel stays the top
priority: no phase may regress drawing latency or stroke quality.

## 2. Goals, non-goals, anti-goals

### Goals (in delivery order — the owner moved vector work up to third)
1. **Layers like Fresco** — blend modes (Fresco's full list), layer masks (create empty / from
   contents, paint on mask, disable, delete, apply), clipping masks, layer groups (create, collapse,
   move in/out, group opacity/blend/visibility), select multiple layers (move, group, merge, delete,
   hide), copy / cut / paste layer and paste from clipboard, lock, convert to pixel layer, background
   (paper) colour, expanded Layers panel (the docked list Fresco shows from the Layers button).
   Alongside: **`.abr` Photoshop brush import** on the existing Add brushes button (owner request).
2. **Selection and Move & transform** — Lasso, Magic wand (tolerance, sample all layers), Paint
   selection, Rectangle, Ellipse, Polygon (sides stepper); add/subtract via Touch Shortcut; selection
   action bar (invert, deselect, feather, clear, fill, mask, copy, cut, duplicate, transform);
   marching ants. Move & transform: free transform (move, scale uniform/non-uniform, rotate, flip),
   distort (corner pins), warp later; nudge; snapping of rotation; transform of layer, selection or
   multiple layers. Painting is clipped to an active selection.
3. **Vector brushes and vector layers** — vector layer type; strokes stored as centre-line curves with
   per-point pressure/width and brush style (Fresco's vector brushes: basic round, taper, etc.),
   rendered resolution-independently; vector eraser (erase whole stroke / partial), Trim strokes
   (Touch Shortcut secondary), smoothing; select/transform strokes; convert to pixel layer; vector
   brush settings panel.
4. **Fill, Shapes, drawing aids, Precision** — Fill (flood fill with Margin and gap closing, sample
   current/all layers, fill selection, fill vector shapes); Shapes panel (library stamps, recent,
   place / resize / fill / erase / mask / select via the shape action bar); drawing aids from the ruler
   sub-menu: Ruler, Circle, Square, Polygon stencils the brush snaps to; Precision panel: Snapping,
   Grids (square, isometric), perspective grid (1/2-point), Symmetry (reflective ×7 presets,
   rotational ×6, move guides, reset).
5. **Smudge, Place image, Type, Adjustments, Liquify** — Smudge tool (pixel smudge brushes,
   strength); Place image (file → transformable layer); Type (text layers: font from bundled OFL
   fonts, size, colour, alignment, tracking; edit later; rasterize); Adjustments (Hue/Saturation,
   Brightness/Contrast, Color balance, Levels, Gaussian blur — applied to layer or selection with live
   preview); Liquify (push, twirl, pinch, bloat, reconstruct).
6. **Motion (basic)** — frame-by-frame animation: frames strip (add, duplicate, delete, reorder),
   per-frame layers, onion skin (frames before/after, opacity), playback with frames per second and
   Loop / Once / Bounce, document timeline toggle, Motion settings popover as captured, export GIF
   and MP4. Motion paths are a follow-up.
7. **Live brushes** — watercolour and oil simulation on Live layers (wet pigment diffusion, drying,
   Live brush settings: water flow, pigment flow, dry / wet), convert to pixel layer.

### Non-goals
- Cloud features (unchanged from earlier projects), PSD export beyond what a later share task adds,
  Motion paths in this project, 3D, AI features.

### Anti-goals
- A tool button that opens something that does nothing.
- Any feature that adds latency to plain pixel drawing or makes the stroke path slower on the
  Mali-G57 (measured with the existing replay + frame-stats tooling).
- Data loss: every new document feature saves, reopens and survives the crash journal; every edit is
  undoable.

## 3. Constraints

- Stack stays: Rust/wgpu engine, Compose Multiplatform UI, JNI bridge; Android-first (Vulkan, GL
  fallback), Windows desktop for testing.
- Document format `.pesto` stays backward compatible: the layer kinds `Vector`, `Live`, `Group`,
  `Adjustment`, `Text` already exist in the format; new data is added as new optional entries.
- UI follows the Fresco UI design (`2026-11-29-pesto-fresco-ui-design.md`): custom kit, Windows 5.7
  layout, panels built from documented structure where no Windows capture exists.
- Undo: every action is one undo step (grouped records), with the existing spill-to-disk budget.
- Each phase ends with all suites green and a tablet APK published as a GitHub pre-release.
- Memory on the dev machine is tight (16 GB RAM, small page file): builds use limited parallelism.

## 4. Approaches considered

| Approach | Trade-off | Verdict |
|---|---|---|
| **Phase by phase, each with a short design + its own plan, published APK after each** | Owner gets usable features every phase; designs stay small and correct; more overhead per phase | **Chosen** |
| One big plan for all seven phases | Less overhead, but a plan this size would be wrong by phase 3 and nothing ships for weeks | Rejected |
| Build every tool's UI first, engines after | Looks complete fast but breaks the anti-goal of buttons that do nothing | Rejected |

Engine-architecture calls inside the chosen approach *(Claude's calls, correctable)*:
- **Blend modes and masks** move compositing from fixed-function "over" blending to a shader that
  reads the accumulated result (ping-pong between two canvas-size textures per group level), so all
  Fresco blend modes, masks, clipping and groups share one compositor path.
- **Selections** are an 8-bit coverage mask (sparse tiles like layers) owned by the document; tools
  produce masks, painting and adjustments read them.
- **Vector layers** store strokes as data (points with pressure, brush id, colour, width); the engine
  tessellates each stroke into a triangle mesh rendered by its own pipeline at view resolution, with
  tile-cached rasters for composition.
- **Live brushes** run a small fluid/pigment simulation on a Live layer's own textures with compute
  passes (wgpu compute on Vulkan; GL fallback gets a reduced CPU path or is marked unsupported if the
  device lacks compute).
- **Motion** frames are layer sets in the same document; the compositor renders one frame plus onion
  skins; export encodes on a worker (GIF in Rust, MP4 via Android MediaCodec / desktop encoder).
- `runtime/core.rs` (~1060 lines) is split into feature modules (layers, selection, vector, motion,
  export) as each phase touches it.

## 5. Decided by the owner
- Scope: all remaining tools, Fresco-like layer management, basic Motion; biggest impact first.
- Order as above, with vector brushes and layers moved up to phase 3.
- `.abr` brush import wanted.

## 6. Claude's calls (correctable)
- Motion "basic" = frame-by-frame with onion skin, playback and GIF/MP4 export; motion paths later.
- Phase order within the owner's ordering; `.abr` import ships with phase 1.
- Per-phase short designs and plans; APK + GitHub pre-release after every phase.
- Engine architecture choices in section 4.
- Adjustment set: Hue/Saturation, Brightness/Contrast, Color balance, Levels, Gaussian blur (Fresco's
  core set); more later if wanted.
- Fonts for Type: bundled OFL families (Source Sans 3, Source Serif 4, Source Code Pro, plus a few
  display fonts), no system font access in the first version.

## 7. Left to the builder (per-phase designs)
Exact UI layout of panels without a Windows capture (follow the documented Fresco structure),
tolerances and default values, shader details, file-format field names, test cases.
