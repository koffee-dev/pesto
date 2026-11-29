# Pesto — Project 1: Drawing Core — Design

Date: 2026-11-29
Status: draft, awaiting approval

## 1. Intent and why

Pesto is a personal, not-for-release Android drawing app that reproduces Adobe Fresco 1:1 in layout,
features and feel, because Fresco has no Android version. The owner draws on a **Wacom MovinkPad 11**
(Android 14, MediaTek Helio G99 / Mali-G57 MC2 GPU, 8 GB RAM, 2200×1440 11.45" etched-glass IPS,
battery-free EMR Wacom Pro Pen 3 with 8192 pressure levels). A Windows desktop build exists for
testing.

The whole app is split into seven projects, built in this order:

1. **Drawing core** (this document)
2. Fresco shell UI 1:1 (toolbar, taskbar, colour panel, brush panel and settings, Touch Shortcut,
   gestures, haptics, app settings, home/gallery)
3. Vector layers and vector brushes (incl. trimmer, vector eraser, auto layer routing)
4. Live brushes (watercolour and oil simulation)
5. Editing tools (selection, transform, fill, smudge, mixer brushes, liquify, masks, adjustment
   layers, full blend modes)
6. Precision (ruler, drawing aids, grids/perspective, symmetry, shapes, text)
7. Motion, timelapse, import/export (PSD, `.abr` import)

The reference for "what Fresco does" is `docs/research/fresco-feature-inventory.md`.

Project 1 exists because **the brush engine has to feel good to draw with**; that's the owner's top
priority and everything else sits on top of it. Project 1 ends with an app on the tablet where you
can paint with pressure-sensitive pixel brushes on layers, navigate the canvas, undo, and save, and
where the drawing feel is already final quality.

## 2. Goals, non-goals, anti-goals

### Goals
- Stylus-to-ink feel on the MovinkPad at least as good as Fresco (the owner's own judgement of
  Fresco is the bar; side-by-side tests use Fresco on Windows): low latency, smooth curves at
  any speed, faithful pressure and tilt response, no lost or jumping stroke ends.
- A Photoshop-model stamp brush engine (the model Fresco's pixel brushes use), so that later
  projects can add mixer, smudge and `.abr` import without redesign.
- Pixel layers with the data model that later layer types (vector, live, group, adjustment, text)
  slot into.
- A canvas that pans, zooms and rotates smoothly with two fingers, at 60 fps or better, at the
  canvas sizes Fresco offers.
- Undo/redo for every action, save/open, PNG export, image import as a layer.
- The same engine and UI code runs on Android and Windows desktop.

### Non-goals (project 1)
- Pixel-perfect Fresco UI chrome. Project 1 has functional controls placed where Fresco places them
  (tools on the left, layers on the right), but the real Fresco look is project 2.
- Vector layers, live brushes, selection, transform, blend modes other than Normal, masks, text,
  motion, PSD. Their places in the data model are reserved.
- Cloud sync of any kind (for all projects).
- Shipping any Adobe asset. Brushes, tips, grain textures and icons are authored for Pesto.

### Anti-goals (would make this a failure even if it "works")
- Perceptible lag between the pen tip and the ink, or ink that visibly "catches up".
- Faceted, polygonal curves on fast strokes, or visible dab stepping.
- Smoothing that swallows the end of a stroke or makes the stroke jump on pen-up.
- Banding or a "can't reach full opacity" ceiling with soft, low-flow brushes.
- Frame drops while panning/zooming large canvases, or while a stroke is in progress.
- Pressure that feels wrong at the light end (too thin or too thick on first contact).
- Losing work: a crash or a backgrounded app must not lose more than the in-progress stroke.

## 3. Approaches considered

| Approach | Trade-off | Verdict |
|---|---|---|
| **Compose Multiplatform UI + Rust/wgpu engine** | One Kotlin UI for Android + desktop; one GPU engine for both; direct access to Android's low-latency input APIs. Cost: two-language build (Gradle + Cargo + JNI). | **Chosen by owner** |
| Flutter UI + Rust engine | Fast UI building, but Flutter's texture compositing adds a frame of latency and makes the Android low-latency path hard to reach. | Rejected: hurts brush feel |
| Android-only Kotlin + OpenGL ES | Simplest, but no desktop build; testing only through the emulator. | Rejected: owner wants a desktop test build |

## 4. Architecture

```
┌─────────────────────── Kotlin (Compose Multiplatform) ───────────────────────┐
│ commonMain: app state, tool state, layer list UI, brush controls, settings   │
│ androidMain: SurfaceView host, MotionEvent capture, predictor, haptics        │
│ desktopMain: AWT Canvas host (HWND), WM_POINTER pen capture                   │
└──────────────── JNI (same C ABI on Android and desktop JVM) ─────────────────┘
┌──────────────────────────── Rust: pesto-engine ──────────────────────────────┐
│ input → stroke builder → dab generator → GPU dab renderer → tiled layers     │
│ document model, compositor, view renderer, undo, file I/O                    │
│ own render thread; wgpu (Vulkan on Android, DX12 on Windows, GLES fallback)  │
└──────────────────────────────────────────────────────────────────────────────┘
```

### 4.1 Repository layout
- `app/` — Gradle Kotlin Multiplatform project (`commonMain`, `androidMain`, `desktopMain`).
- `engine/` — Cargo workspace: `pesto-engine` (pure Rust, no JNI, fully unit-testable),
  `pesto-ffi` (JNI bindings, surface creation per platform), `pesto-replay` (CLI that replays
  recorded input and renders images, for tests and benchmarks).
- Gradle builds the Rust libraries (cargo-ndk for Android `arm64-v8a`, plus `x86_64` for the
  emulator; plain cargo for `x86_64-pc-windows-msvc`) and packages them.
- `docs/` — research, specs, plans.

### 4.2 Threading and the Kotlin↔Rust boundary
- Rust owns a dedicated render thread with the wgpu device. Kotlin never touches GPU objects.
- Kotlin sends commands (input batches, tool changes, layer ops, view transform, undo) into a
  lock-free queue; the render thread drains it each frame. Calls return immediately.
- Rust pushes state changes back (layer list, thumbnails, undo availability, stats) as compact
  events that Kotlin polls each frame and turns into Compose state.
- Input samples cross JNI as packed primitive arrays (one call per MotionEvent batch, no per-sample
  JNI call, no allocations on the hot path).

### 4.3 Surfaces
- **Android:** `SurfaceView` embedded through `AndroidView`; its `ANativeWindow` becomes a wgpu
  surface. Frames are driven by `Choreographer` vsync callbacks forwarded to Rust.
- **Desktop:** the canvas renders offscreen and the frame is copied into a Compose image, so every
  later Fresco overlay (popovers, floating brush controls, Touch Shortcut, brush cursor) draws over
  the canvas exactly as on Android. A heavyweight AWT canvas was rejected because Compose can't draw
  over it. The extra copy costs a little latency, which is acceptable for a test build. The Compose
  window's procedure is subclassed to read `WM_POINTER` pen messages (pressure, tilt, rotation,
  barrel button, eraser end), so a real pen tablet works on desktop. Mouse input uses a configurable
  fixed pressure. *(Claude's call: the desktop build should be able to show the full UI.)*
- **Android:** Compose UI draws over the `SurfaceView` canvas.

## 5. Input pipeline (the core of "feel")

### 5.1 Capture (Android)
- On `ACTION_DOWN` from a stylus, call `requestUnbufferedDispatch` so every pen sample arrives
  immediately instead of once per frame.
- Read all historical samples (`getHistoricalX/Y/Pressure/AxisValue/EventTime`) — never drop them.
- Per sample: x, y (sub-pixel), pressure, tilt (`AXIS_TILT`), orientation (`AXIS_ORIENTATION`),
  timestamp (ns), tool type (stylus / eraser / finger / mouse), button state.
- Predicted samples from `androidx.input.motionprediction.MotionEventPredictor` are sent separately
  and flagged as predicted.
- Hover events (`ACTION_HOVER_*`) drive a brush-outline cursor and tell the palm-rejection logic the
  pen is near.
- Touch handling: while the pen is in hover range or down, finger touches never draw. One finger
  draws only if "draw with finger" is enabled (default off, like Fresco). Two-finger gestures
  navigate. Two-finger tap = undo, three-finger tap = redo (Fresco gestures, needed for testing).
  A gesture that starts as a pan cancels any stroke a palm may have begun within the first ~100 ms.

### 5.2 Pressure
- One global pressure curve (Fresco: App settings → Input → stylus pressure) stored as monotone
  cubic spline control points; baked to a 1024-entry LUT in Rust. Presets: Light, Medium (default,
  linear), Firm, plus custom nodes. Project 1 includes the editor with a test pad, because tuning
  feel needs it.
- Raw pressure first passes a tiny first-sample fix: the first 1–2 samples of a stroke often report
  low pressure on EMR pens; their pressure is clamped up to the pressure of the next samples, so
  strokes don't start with a hairline.

### 5.3 Stroke building
1. **Smoothing** (Fresco's 0–100 Smoothing slider): a time-based exponential filter on position,
   whose time constant grows with the slider. Pressure gets light smoothing independent of the
   slider. On pen-up, the filtered point is brought to the real last sample by appending catch-up
   points along the remaining path — the tail is never lost and never jumps.
2. **Interpolation:** centripetal Catmull-Rom between filtered points (no cusps/overshoot), so fast
   strokes stay round.
3. **Dab placement:** walk the curve by arc length; spacing = `spacing% × current diameter`
   (minimum 0.5 px), with the leftover distance carried across segments so spacing is exact.
   Pressure, tilt, orientation and velocity are interpolated at each dab.
4. **Committed vs predicted:** dabs from real samples are rendered into the stroke buffer. Dabs from
   predicted samples are rendered into a throwaway overlay each frame and discarded when real
   samples arrive.

### 5.4 Latency target and plan
- Target: pen-to-ink latency (excluding the display's own scan-out) ≤ 1 frame + render time, i.e.
  roughly ≤ 25–35 ms on the MovinkPad, with prediction hiding most of the rest.
- Measurement is part of the work: a debug overlay shows input-to-present timing, and a slow-motion
  phone video of the pen tip versus the ink is the ground truth.
- **Decision point:** if the standard swapchain path can't meet the target after tuning (render
  right after input arrives, minimal swapchain length, frame pacing), the fallback is a
  front-buffered "wet ink" overlay for the in-progress stroke using Android's low-latency front
  buffer API, drawing the same dabs. This is only built if measurement says it's needed.

## 6. Brush engine

### 6.1 Brush model
A Pesto brush is a JSON document (`*.pbrush`, a zip holding JSON + tip/grain PNGs) mirroring the
Photoshop brush model, since Fresco's pixel brushes *are* Photoshop brushes and `.abr` import comes
later. Fields:

- **Tip:** computed round tip (diameter, hardness 0–100%, roundness, angle) or sampled bitmap tip
  (grayscale); flip X/Y.
- **Spacing** (1–1000% of diameter).
- **Shape dynamics:** size jitter + control, minimum diameter, angle jitter + control, roundness
  jitter + control, minimum roundness, flip jitter.
- **Scattering:** scatter %, both-axes flag, count, count jitter + control.
- **Texture (grain):** pattern PNG, scale, brightness, contrast, depth, depth jitter + control, mode
  (multiply / subtract / height), "texture each tip". Grain is fixed to canvas space so it stays put
  under overlapping strokes.
- **Transfer:** opacity jitter + control, flow jitter + control.
- **Color dynamics:** hue/saturation/brightness jitter, purity, per-tip or per-stroke.
- **Controls** for every dynamic: Off, Fade (n steps), Pen pressure, Pen tilt, Pen rotation
  (orientation), Velocity, Initial direction, Direction.
- **Stroke-level:** size, flow, opacity, smoothing defaults; build-up; dab blend mode (Normal,
  Multiply, Erase in project 1).
- **Fresco extras:** pressure → size range and pressure → flow range shortcuts (how Fresco's Basic
  "Hard Round / Size+Flow / Variable / Opacity" variants differ).

### 6.1a Fidelity target for the dab math *(Claude's call)*
The goal is 1:1 with Fresco, and Fresco renders `.abr` brushes with Photoshop's math. So the core
formulas follow Photoshop's documented behaviour from project 1: round-tip hardness falloff,
spacing, flow vs opacity build-up, Fade steps, jitter distributions, and the texture modes (multiply,
subtract, height, with depth, brightness and contrast). Calibration is side-by-side renders against
Fresco of the same parameter sets (hardness sweep, spacing sweep, flow build-up, texture modes),
done once these features exist. Brushes Pesto authors itself are then tuned by feel in the brush
lab on top of that math. This avoids rewriting shaders when `.abr` import lands in project 7.

### 6.2 The stroke buffer (avoids banding and the opacity ceiling)
Same model as Photoshop:
- While a stroke is in progress, dabs accumulate **flow** into a per-stroke buffer (RGBA16F on
  touched tiles only). Within one stroke, alpha builds up toward, but never past, the stroke's
  **opacity**.
- The layer is displayed as `layer ⊕ (stroke buffer × opacity)` live, and on pen-up the stroke
  buffer is merged once into the layer's 8-bit tiles. One 8-bit write per stroke avoids the banding
  that per-dab 8-bit blending causes with soft, low-flow brushes.
- Erase strokes use the same buffer as a removal amount.

### 6.3 Dab rendering
- Dabs are GPU-instanced quads (centre, size, angle, roundness, hardness, flow, colour, tip index,
  grain params) batched per frame. Round tips are computed analytically in the shader with
  anti-aliasing for small sizes; bitmap tips sample a mipmapped atlas so tiny dabs don't alias.
- Very small brushes (< 1 px) render with sub-pixel coverage instead of disappearing.

### 6.4 Starter brushes
About 12 brushes authored for Pesto, matching the *roles* of Fresco's defaults without copying
them: Hard Round, Soft Round, Hard Round Size+Flow, Soft Airbrush, Pencil (grainy), Sketch Pencil
(tilt-shaded), Ink Pen, Brush Pen (tapered), Marker (flat, tilt-angled), Charcoal, Chalk, plus a hard
eraser and a soft eraser. Tips and grain textures are generated procedurally or drawn for Pesto.

### 6.5 Brush tuning workflow
A brush lab screen (debug) shows a live test pad, all parameters as sliders, and the pressure
curve. It's needed to get the brushes feeling right on the actual device.

## 7. Document, layers, compositing

- **Document:** canvas width/height (up to 8192 px per side in project 1), DPI, background colour,
  layer tree, view state. The tree already supports groups (reserved, not exposed in project 1).
- **Layer:** id, name, kind (`Pixel` now; `Vector`, `Live`, `Group`, `Adjustment`, `Text` reserved),
  visible, locked, opacity, blend mode (Normal now), alpha lock, pixel data.
- **Pixel data:** sparse 256×256 RGBA8 tiles, premultiplied, sRGB-encoded, blended in gamma space
  (Photoshop/Fresco compatible). Empty tiles aren't stored. Tiles live on the GPU while the
  document is open; CPU copies exist only for undo snapshots and saving.
- **Layer limit:** like Fresco, the maximum layer count scales with canvas size so memory stays
  bounded (exact formula derived from a memory budget on the 8 GB device).
- **Compositor:** keeps cached composites of everything **below** and everything **above** the
  active layer. A frame composites three things: below + (active layer ⊕ stroke buffer) + above.
  Changing the active layer, visibility or opacity rebuilds the caches for dirty tiles only.
- **View renderer:** draws the composite to the screen with the view transform (pan, zoom
  1%–6400%, rotation, horizontal flip), mipmaps for zoomed-out quality, bilinear when zoomed in,
  and a checkerboard or background colour behind transparent areas.

## 8. Canvas navigation
- Two-finger pinch/pan/rotate together, with rotation snapping to 0° (configurable angle, like
  Fresco's document setting).
- Project 1 ships pinch/pan/rotate, a quick pinch-in to fit the canvas, reset rotation, and
  horizontal flip. The exact Fresco gesture set is verified and completed in project 2.
- Desktop: Space+drag pan, Ctrl+wheel zoom, R+drag rotate, Ctrl+0 fit (Fresco shortcuts).

## 9. Undo
- Every action is an undo record. Stroke records store the pre-stroke copies of only the tiles the
  stroke touched (copy-on-write, captured before the merge).
- Layer operations (add, delete, reorder, property change, import) have their own records.
- Memory budget (e.g. 512 MB); oldest records spill to an on-disk cache in app storage, then drop.
  At least the last 100 actions stay available.

## 10. Files
- **Format:** `.pesto` = zip: `document.json` (version, size, layer tree, properties),
  `layers/<id>/<tx>_<ty>.png` per non-empty tile, `thumbnail.png`. Versioned so later projects can
  add vector paths, live-paint state and frames.
- **Crash safety (per-stroke journal):** after every pen-up (and every other undoable action), the
  changed tiles plus the action record are appended to a journal file on a background thread and
  fsynced. On launch, a document with a non-empty journal is recovered by replaying the journal over
  the last saved file. So a crash loses at most the stroke in progress, as the anti-goal requires.
  *(Claude's call.)*
- **Save/compaction:** on backgrounding, on leaving the editor, and when the journal grows past a
  threshold, the journal is folded into the `.pesto` file (only dirty tiles rewritten, temp file +
  atomic rename) and then truncated.
- **Project 1 file UI:** a minimal document list (new with size presets from Fresco's list, open,
  delete). The real Fresco home/gallery is project 2.
- **Export:** flattened PNG. **Import:** PNG/JPG as a new pixel layer (centred, fitted).

## 11. Project 1 UI (functional placeholder)
Placed where Fresco places things, so project 2 restyles rather than rearranges:
- Left toolbar: brush (opens a simple brush list), eraser, colour chip (simple HSB picker +
  opacity), and under it size / flow / smoothing controls.
- Top bar: home, undo, redo, document settings.
- Right taskbar: layer list with thumbnails, add, delete, hide, lock, reorder by drag, opacity.
- Debug menu: brush lab, pressure curve editor, latency overlay, input recorder.

## 12. Testing and verification
- **Engine unit tests** (Rust): smoothing tail behaviour, spacing exactness across segments,
  pressure LUT, dynamics controls, tile bookkeeping, undo round-trips, file round-trips.
- **Input recording + replay:** the app can record raw pen input to a file. `pesto-replay`
  re-renders a recording headlessly to PNG. Recorded strokes from the real tablet become golden-image
  regression tests and benchmarks.
- **Performance checks on the MovinkPad:** frame time while drawing with the largest brush on the
  largest canvas, while panning a many-layer document, and pen-to-ink latency via the overlay and
  slow-motion video.
- **Feel review:** the owner tests on the tablet against Fresco side by side (Fresco on Windows with
  the same pen); brush defaults are tuned in the brush lab.

### 12.1 Who tests what (decided by the owner)
The owner does all on-device testing, when they have time. The builder has no access to the
tablet, so work must keep moving without device feedback:
- The builder verifies everything it can on its own: Rust unit tests, golden-image replay tests,
  the Windows desktop build (mouse input plus synthetic pen input scripts), and the Android emulator
  for build, launch and UI checks.
- Work is ordered so device-dependent decisions don't block progress. While a device check is
  pending, the builder continues on parts that don't depend on its answer, and records assumptions
  in a running `docs/device-checks.md` list.
- Device checks are batched into **owner checkpoints**. Each checkpoint delivers a signed debug APK
  to sideload, plus a short checklist of what to try and what to report (numbers from the latency
  overlay, yes/no feel questions, and optional input recordings shared from the app).
- The app makes reporting cheap: the debug menu can export input recordings and a perf/latency
  report as one file the owner drops into `docs/device-reports/`.

## 13. Decided by the owner
- Stack: Compose Multiplatform UI + Rust/wgpu engine.
- Android first, Windows desktop for testing. Target device: Wacom MovinkPad 11.
- Fresco 1:1 in design, features, hidden features, haptics and QoL; no cloud sync.
- Brush engine feel is the top priority; vector, raster (pixel) and live layers all required.
- Project order as listed in section 1.

## 14. Left to the builder (Claude's calls, correctable)
- Exact smoothing filter constants, prediction horizon, swapchain/present mode tuning.
- Tile size (256 proposed), undo memory budget, autosave interval.
- JNI binding approach (hand-written C ABI over the `jni` crate is the default).
- Exact starter-brush parameter values (tuned in the brush lab).
- Whether the front-buffered wet-ink fallback is needed (decided by measurement).
