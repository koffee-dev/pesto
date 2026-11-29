# Pesto phase 3 (vector) + basic Motion — implementation notes

Branch: `agent/layers-vector-motion`. This document is for review: what changed, why, what is
tested, and what is deliberately still missing.

## 1. Layer UI fixes (Fresco 5.7 behaviour)

The custom docked Layers panel is gone. Fresco 5.7's floating layer strip is the only layers UI:

- The **Layers taskbar button** now shows/hides the strip and is highlighted exactly while the
  strip is visible (the captured Windows frames have the button pressed while thumbnails show).
  The strip is visible by default.
- **Multi-select** moved into the strip: while selecting, each thumbnail gets a check circle and a
  small action bar appears beside the strip with **Group / Merge / Hide / Delete / Done**. Nothing
  the old panel did is lost (collapse is not needed: tapping a group opens it in the strip).
- **Mask editing** is still reachable: tapping the mask badge on a thumbnail switches painting
  between pixels and the mask.
- **Deleting a group**: the Layer-actions `Delete layer` entry was disabled for groups by a broken
  condition. It now enables whenever a layer would remain, and the engine's last-layer guard counts
  vector layers too. Deleting a group removes the group and its contents as one undo step.
- `LayerInfo.index` (engine list index) is sent to the UI so drag/drop keeps working when Motion
  filters the visible layer list.

Tests: `LayerStripTest` (14), `LayersUiTest` (15), `EditorChromeTest` (15), plus engine
`groups`/`layer_ops` suites.

## 2. Vector layers and vector brushes

### Data model

- `LayerKind::Vector`. A vector layer keeps `vector: Some(Vec<VectorStroke>)` — the editable data —
  plus a `pixels` tile grid that is only a **raster cache** for the existing compositor.
- `VectorStroke`: id, brush preset id, straight sRGB colour, size, opacity, the smoothed centre-line
  knots (`x, y, pressure`) and a copy of the brush's `VectorStyle`.
- `VectorStyle` (new `BrushPreset.vector`): roundness, nib angle, begin/end taper, pressure range,
  minimum width. Presets carry the style; strokes copy it, so editing a brush only affects later
  strokes (Fresco semantics).
- Built-in vector brushes (`category = "Vector"`, shown only for the Vector brushes tool):
  **Round, Taper, G-Pen, Flat, Chisel**.

### Strokes

- `stroke/vector.rs` builds the centre line like the dab pipeline does (first-sample pressure fix,
  global pressure curve, time-based smoothing) but stops at the knots; pen-up adds a straight
  catch-up to the real last sample.
- Rendering (`doc/vector.rs`) sweeps the nib along a centripetal Catmull-Rom spline through the
  knots, emitting dabs at ~8% of the diameter with a taper envelope at each end, then runs them
  through the existing GPU dab pipeline into the layer's raster cache. The stroke's opacity is
  applied once at merge time, so overlaps never darken. This keeps the pixel pipeline untouched and
  makes the stored strokes re-renderable at another resolution later.
- **Live preview**: while a vector stroke is in progress, only the new tail of the path is fed to an
  incremental live renderer as samples arrive; nothing is rebuilt per frame. The final stroke is
  re-rendered once on lift-off (with its taper), so drawing cost stays flat.
- **Auto layer routing** (Fresco): a vector brush on a pixel layer creates a vector layer above it;
  a pixel brush on a vector layer creates a pixel layer above it.
- **Vector eraser**: with a vector layer active, the Eraser (or Touch-Shortcut erase) removes whole
  strokes whose nib the eraser path touches, then re-renders the layer.
- **Convert to pixel layer** (Layer actions) bakes the raster and drops the curves; undo restores
  the editable strokes and re-renders.
- **Persistence**: `layers/<id>/vector.json` in `.pesto` files; `has_vector` in the layer metadata.
  Journal entries carry append-only stroke deltas (one small blob per new stroke, full replacement
  only for erase/clear/convert/undo), and journal replay re-renders vector rasters. Undo/redo use
  per-stroke add/remove records, not whole-list copies, so memory stays linear in the drawn strokes.
- **Performance**: pen-up rasterises only the new stroke on top of the existing cache (it no longer
  replays the layer's whole stroke history), and undo/journal metadata no longer clone the whole
  layer. `tests/vector.rs` includes an `#[ignore]` benchmark: 60 strokes commit at roughly 0.4 ms
  each in a debug build after the first one (the first pays GPU/layer setup).
- Clear, Duplicate, Delete, masks, blend modes, clipping and groups all work on vector layers
  through the same raster cache.
- The Vector brushes tool is its own selectable tool; its Brushes panel lists only vector presets
  and the type dropdown switches between Pixel and Vector libraries (Fresco separates them).

### Still missing (next vector increments)

- Brush settings UI for roundness/angle/taper (currently the five built-ins' styles).
- Partial geometric erase / trim strokes (Fresco's Touch-Shortcut trimmer) — the eraser removes
  whole strokes.
- Stroke selection, transform, nudge, and true resolution-independent export (the cache rasterises
  at document resolution; the data is ready for a view/export-resolution renderer).
- Copy/cut a vector layer copies its raster, not its curves (paste becomes a pixel layer).

Tests: `tests/vector.rs` (9 engine end-to-end tests: creation, routing, undo/redo, eraser + undo
order, convert + undo, save/reopen, live preview before pen-up, crash-journal recovery; plus an
`#[ignore]` commit-time benchmark) and geometry unit tests in `doc/vector.rs` /
`stroke/vector.rs`.

## 3. Basic Motion

### Model

- `Document.motion: Option<Motion>`: `frames: Vec<LayerId>` (timeline order), `current`, `enabled`,
  `fps`, `playback` (Loop / Once / Bounce), `onion_skin`, `onion_frames` (1–5), `onion_opacity`,
  `timeline`.
- A frame is a **top-level layer group** ("frame group") with its own layers. The group is hidden
  from the layer strip: `LayersChanged` lists only the current frame's layers, with the frame
  parent mapped to `None`. The engine keeps every frame in the normal layer list, so groups,
  masks, blend modes and vector layers work inside frames without a second layer system.
- `Document.layer_views()` now returns the current frame only, which makes export, thumbnails,
  colour picking and the compositor agree automatically. `onion_views()` builds the current frame
  plus neighbours at reduced opacity for the screen only (never exports, never playback).

### Commands and behaviour

- `Command::Motion(MotionCommand)`: Enable/Disable, AddFrame, DuplicateFrame, DeleteFrame,
  SelectFrame, MoveFrame, Play, Pause, SetSettings, RequestState, RequestFrameThumbnail.
- Enabling Motion the first time wraps today's top-level layers into **Frame 1** (undoable: the
  arrangement and the Motion state are one undo step). Add frame creates a blank frame with one
  empty layer; duplicate copies all layers, pixels, masks and vector strokes; delete removes the
  frame and contents. All three are undoable as one step (whole-frame attach/detach, tiles included
  in the journal record), and reordering frames is undoable too.
- Playback advances in the render loop at `fps`, honours Loop / Once / Bounce, stops when a stroke
  starts, and emits Motion + LayersChanged so the strip and layer list follow.
- Onion skin renders `onion_frames` neighbours before/after at `onion_opacity` (forced visible;
  current frame on top).
- Frame thumbnails are composited per frame on request (`RequestFrameThumbnail` → `Thumbnail`).
- Settings/state persist in `document.json` and journal entries; reopening restores frames,
  current frame, fps, playback and onion settings.
- `Event::Motion(MotionInfo)` carries the strip/settings state.

### UI (Motion bar + settings)

- The Motion taskbar button toggles Motion (highlighted while on).
- Bottom-centre **Motion bar**, matching the captures: frame thumbnails (document proportions over a
  checkerboard, blue border on the current frame), `n/total`, `+`, then icon+label **Play all /
  Settings** row. Tap a frame to select it; long-press opens **Duplicate frame / Delete frame**
  (the capture's per-frame actions). Settings opens the captured **Motion settings** popover:
  Frames/second, Playback (Loop/Once/Bounce), Onion skin toggle, Frames, Opacity. `Play all` becomes
  `Pause` while playing.
- Screenshots: `app/shared/build/screenshots/motion-bar.png` and `motion-settings.png` (generated by
  `PanelScreenshots`), next to the captured `docs/research/screens/motion-*.png`.

### Still missing (motion follow-ups)

- GIF / MP4 / PNG-sequence export (roadmap basic-Motion scope; needs an encoder task).
- Document timeline view (the model has `timeline`, but the captured toggle has no expanded timeline
  UI yet; it is deliberately not shown as a dead control).
- Onion-skin colour tinting (Fresco tints before/after frames; Pesto currently uses plain opacity).
- Frame thumbnails refresh after undo/redo of frame content (they refresh after strokes, frame
  changes, add/duplicate/delete).
- Motion paths are a roadmap non-goal for this project; the captured `Path` button is therefore not
  built.

Tests: `tests/motion.rs` (7 engine tests: enable/undo, blank frames + switching, duplicate/delete +
undo with pixels, reorder, playback loop, onion skin on the rendered frame, save/reopen) and
`MotionUiTest` (5 Compose tests: taskbar toggle, add/select frame, play, settings controls,
long-press frame actions).

## 4. Verification on this machine

```
cd engine && CARGO_BUILD_JOBS=2 cargo test --workspace -- --test-threads=1   # all suites green
JAVA_TOOL_OPTIONS=-XX:TieredStopAtLevel=1 CARGO_BUILD_JOBS=2 scripts/gw :shared:desktopTest --no-daemon --max-workers=2
                                                                            # 169 tests green
JAVA_TOOL_OPTIONS=-XX:TieredStopAtLevel=1 CARGO_BUILD_JOBS=2 scripts/gw :shared:testAndroidHostTest --no-daemon
                                                                            # green
JAVA_TOOL_OPTIONS=-XX:TieredStopAtLevel=1 CARGO_BUILD_JOBS=2 scripts/gw :androidApp:assembleDebug --no-daemon
                                                                            # APK built
```

Note: this PC's JDK 21 crashes intermittently in its C2 compiler thread (JVM `EXCEPTION_ACCESS_
VIOLATION` in `jvm.dll`, `hs_err_pid*.log`), which killed the Gradle daemon twice. Running Gradle
with `JAVA_TOOL_OPTIONS=-XX:TieredStopAtLevel=1` avoids it (the Kotlin daemon may still crash once
and Gradle falls back to in-process compilation). This is an environment issue, not a project one;
the engine test binaries themselves run single-threaded to avoid the same flakiness across many
headless GPU contexts.

The Android debug APK builds with the same toolchain (`:androidApp:assembleDebug`, arm64-v8a plus
x86_64 engine), so the shared UI and JNI bridge compile for the tablet as well. Frame thumbnails
refreshing on pen-up are throttled to at most one per 750 ms so the frame strip cannot add latency
to drawing.

## 5. Review checklist

1. Layers taskbar button: strip hidden/shown matches the button's pressed state; no second layers UI
   exists anywhere.
2. Group deletion from Layer actions (`...`) is enabled whenever other content remains and removes
   the group with its contents; undo restores it.
3. Draw with **Vector brushes** (left column) on a new document: a vector layer is created, the
   stroke previews live, thumbnails show a vector badge, the eraser removes whole strokes,
   Convert to pixel layer bakes and undo restores the vectors; save, reopen, still editable.
4. Motion: tap the Motion taskbar button, add/duplicate/delete frames, draw on different frames,
   turn on onion skin, play with Loop/Once/Bounce, change fps, save and reopen.
