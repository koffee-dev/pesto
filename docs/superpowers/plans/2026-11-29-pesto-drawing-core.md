# Pesto Drawing Core Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Compose Multiplatform app (Android + Windows desktop) backed by a Rust/wgpu engine where you paint with pressure/tilt-sensitive Photoshop-model pixel brushes on tiled pixel layers, navigate the canvas, undo, and save with crash-safe journaling.

**Architecture:** A pure-Rust `pesto-engine` crate (input → stroke builder → dab generator → GPU dab renderer → tiled layers → compositor) runs on its own render thread and is driven through a thin JNI layer (`pesto-ffi`) shared by Android and the desktop JVM. Kotlin hosts the canvas surface (Android `SurfaceView`; desktop offscreen frame shown as a Compose image), captures pen input, and draws the UI.

**Tech Stack:** Rust (stable), wgpu, glam, bytemuck, serde/serde_json, zip, png, rand_pcg, crossbeam-channel, jni, ndk; Kotlin + Compose Multiplatform, androidx.input motionprediction, JNA (desktop); Gradle with cargo-ndk.

**Spec:** `docs/superpowers/specs/2026-11-29-pesto-drawing-core-design.md` (read it first; feature reference: `docs/research/fresco-feature-inventory.md`).

## Global Constraints

- Android first; target device Wacom MovinkPad 11 (Android 14, Helio G99 / Mali-G57 MC2, 8 GB). Android ABIs: `arm64-v8a`, `x86_64` (emulator). Desktop: `x86_64-pc-windows-msvc`.
- `minSdk 30` (needed for `requestUnbufferedDispatch`), `targetSdk 34`. *(builder's call)*
- No Adobe asset (brush `.abr`, tip/grain images, icons, fonts, video) is copied into the repo. All tips, grains and brushes are authored for Pesto.
- Pixel tiles: 256×256 RGBA8, premultiplied, sRGB-encoded, blended in gamma space. Empty tiles are not stored.
- Stroke buffer: RGBA16F on touched tiles only; merged into the layer once at pen-up.
- Max canvas side 8192 px. Zoom range 1%–6400%.
- Dab spacing = `spacing% × current diameter`, minimum 0.5 px, leftover distance carried across segments.
- Pressure curve: monotone cubic spline baked to a 1024-entry LUT; presets Light, Medium (default, linear), Firm.
- Undo: memory budget 512 MB, spill to disk, at least the last 100 actions kept.
- Crash safety: per-action journal appended and fsynced after every undoable action; a crash loses at most the in-progress stroke.
- File format `.pesto` = zip of `document.json`, `layers/<id>/<tx>_<ty>.png`, `thumbnail.png`; versioned.
- The engine never touches Kotlin objects; Kotlin never touches GPU objects. Hot-path input crosses JNI as packed primitive arrays, one call per batch, no per-sample allocation.
- Brush RNG is seeded per stroke so replaying a recording is deterministic.
- Device testing is done by the owner at checkpoints; every task must be verifiable on desktop, in unit/golden tests, or in the emulator. Device-dependent assumptions go into `docs/device-checks.md`.

## Review Focus

1. **A single tap (pen down + up, no movement)** must leave exactly one dab (a dot), not nothing. → test in Task 3.
2. **Painting on a hidden or locked layer** must change nothing and the engine must emit a `StrokeRejected{reason}` event so the UI can tell the user. → test in Task 9.
3. **Strokes running off the canvas edge** (huge brush at the border, or a stroke that leaves the canvas) must clip at the canvas bounds and never allocate tiles outside it. → test in Task 6.
4. **Inputs with no pressure** (mouse, finger, or a pen reporting 0 on the first sample) must still paint at a sensible pressure (mouse/finger: configured fixed pressure, default 1.0; pen: first-sample fix). → tests in Tasks 2 and 3.
5. **The app backgrounded or the surface destroyed mid-stroke** must commit the stroke drawn so far (as Fresco does), journal it, and never leave a half-merged stroke buffer. → test in Task 10.

---

## File structure

```
engine/                         Cargo workspace
  Cargo.toml
  pesto-engine/src/
    lib.rs                      module wiring, Engine re-export
    geom.rs                     Vec2 helpers, ViewTransform (pan/zoom/rotate/flip)
    input.rs                    InputSample, ToolKind, StrokePhase
    pressure.rs                 PressureCurve (monotone cubic → LUT)
    stroke/smoothing.rs         Smoother (time-based EMA + tail catch-up)
    stroke/spline.rs            centripetal Catmull-Rom
    stroke/dabber.rs            arc-length dab placement with carry
    stroke/mod.rs               StrokeBuilder (ties the three together)
    brush/model.rs              BrushPreset (serde), Control, Dynamics structs
    brush/dynamics.rs           DabParams evaluation (controls, jitter, scatter, color)
    brush/library.rs            built-in brush loading (.pbrush zips)
    gpu/context.rs              GpuContext (device/queue, headless + surface)
    gpu/tiles.rs                TileGrid (sparse 256² textures), readback
    gpu/dab_pipeline.rs         instanced dab shader into stroke buffer
    gpu/merge_pipeline.rs       stroke buffer → layer merge (normal/erase/multiply)
    gpu/composite.rs            below/above caches, frame composite
    gpu/view.rs                 composite → surface with ViewTransform, checkerboard
    gpu/shaders/*.wgsl
    doc/document.rs             Document, Layer, LayerKind, LayerProps, layer ops, limits
    doc/undo.rs                 UndoStack, UndoRecord, spill
    doc/file.rs                 .pesto read/write, PNG export/import
    doc/journal.rs              Journal append/fsync/replay
    runtime/engine.rs           Engine: render thread, command/event queues
    runtime/commands.rs         Command / Event enums (serde for JSON path)
    record.rs                   input recording format (.pinput)
  pesto-engine/tests/           golden + integration tests; tests/golden/*.png
  pesto-ffi/src/lib.rs          JNI exports; android.rs, desktop.rs surface/pen glue
  pesto-replay/src/main.rs      CLI: replay .pinput → PNG
  assets/brushes/*.pbrush       authored starter brushes (built by tools/)
  tools/make-brushes/           Rust bin generating tips/grains/presets procedurally

app/                            Gradle KMP project
  settings.gradle.kts, build.gradle.kts, gradle/libs.versions.toml
  composeApp/src/
    commonMain/kotlin/pesto/
      engine/EngineApi.kt       interface the UI talks to (no JNI types)
      engine/EngineEvents.kt    parsed events → state
      input/GestureClassifier.kt pure-Kotlin touch/pen routing + tap/pinch logic
      state/EditorState.kt      tool, brush, size/flow/smoothing, color, layers
      ui/EditorScreen.kt        layout (left toolbar, top bar, right taskbar, canvas)
      ui/DocumentListScreen.kt
      ui/debug/BrushLab.kt, PressureCurveEditor.kt, LatencyOverlay.kt
    jvmShared/kotlin/pesto/engine/PestoNative.kt   `external` JNI decls + EngineApi impl
    androidMain/kotlin/pesto/
      MainActivity.kt
      canvas/AndroidCanvasView.kt  SurfaceView + Choreographer + MotionEvent capture
    desktopMain/kotlin/pesto/
      Main.kt
      canvas/DesktopCanvas.kt      offscreen frame → ImageBitmap, pointer routing
      canvas/PenTap.kt             reads pen ring buffer filled by Rust WM_POINTER hook
  composeApp/src/*Test/            unit tests
scripts/
  make-checkpoint.ps1            builds APK + checklist for owner checkpoints
docs/device-checks.md            assumptions awaiting owner verification
docs/checkpoints/                per-checkpoint checklists
```

---

### Task 1: Toolchain and two-language skeleton

**Files:**
- Create: `engine/Cargo.toml`, `engine/pesto-engine/{Cargo.toml,src/lib.rs}`, `engine/pesto-ffi/{Cargo.toml,src/lib.rs}`, `engine/pesto-replay/{Cargo.toml,src/main.rs}`
- Create: `app/settings.gradle.kts`, `app/build.gradle.kts`, `app/gradle/libs.versions.toml`, `app/composeApp/build.gradle.kts`, `app/composeApp/src/jvmShared/kotlin/pesto/engine/PestoNative.kt`, `app/composeApp/src/androidMain/kotlin/pesto/MainActivity.kt`, `app/composeApp/src/desktopMain/kotlin/pesto/Main.kt`
- Create: `docs/device-checks.md`, `README.md` (build instructions)
- Test: `app/composeApp/src/desktopTest/kotlin/pesto/NativeLoadTest.kt`

**Interfaces:**
- Produces: `PestoNative.version(): String` (JNI → `pesto_engine::VERSION`); Gradle tasks `:composeApp:cargoBuildDesktop`, `:composeApp:cargoBuildAndroid` wired before `run` / `assembleDebug`; `jvmShared` source set depended on by `androidMain` and `desktopMain`.

- [ ] **Step 1: Install toolchain** — JDK 17 (Temurin, `winget install EclipseAdoptium.Temurin.17.JDK`), Android NDK (latest LTS via `sdkmanager "ndk;<ver>"` from `%LOCALAPPDATA%\Android\Sdk\cmdline-tools`), `cargo install cargo-ndk`, `rustup target add aarch64-linux-android x86_64-linux-android`. Record exact versions in `README.md`.
- [ ] **Step 2: Write the failing test**

```kotlin
class NativeLoadTest {
    @Test fun nativeLibraryLoadsAndReportsVersion() {
        assertTrue(PestoNative.version().startsWith("0."))
    }
}
```

- [ ] **Step 3: Run** `cd app; ./gradlew :composeApp:desktopTest` — Expected: FAIL (no native library / class).
- [ ] **Step 4: Implement** the Cargo workspace (`pesto-engine` exposes `pub const VERSION: &str = env!("CARGO_PKG_VERSION")` at `0.1.0`; `pesto-ffi` is `crate-type = ["cdylib"]` exporting `Java_pesto_engine_PestoNative_version`), the KMP project with targets `androidTarget()` and `jvm("desktop")`, the `jvmShared` intermediate source set, Gradle Exec tasks that run `cargo build -p pesto-ffi` (desktop, copies `pesto_ffi.dll` onto the desktop runtime library path) and `cargo ndk -t arm64-v8a -t x86_64 -o composeApp/src/androidMain/jniLibs build -p pesto-ffi --release` (Android). `MainActivity` / desktop `Main` show a Compose screen with the version text.
- [ ] **Step 5: Run** `./gradlew :composeApp:desktopTest` → PASS; `./gradlew :composeApp:assembleDebug` → APK built containing `lib/arm64-v8a/libpesto_ffi.so`; `cd engine; cargo test` → PASS.
- [ ] **Step 6: Commit** `feat: Rust + Compose Multiplatform skeleton with JNI round-trip`.

---

### Task 2: Geometry, input samples, pressure curve

**Files:**
- Create: `engine/pesto-engine/src/{geom.rs,input.rs,pressure.rs}`
- Test: unit tests in each file (`#[cfg(test)]`)

**Interfaces:**
- Produces:
  - `struct InputSample { pos: glam::Vec2 /*canvas px*/, pressure: f32 /*0..1*/, tilt: f32 /*rad from vertical, 0..π/2*/, orientation: f32 /*rad*/, time_ns: i64 }`
  - `enum ToolKind { Stylus, StylusEraser, Finger, Mouse }`, `enum StrokePhase { Down, Move, Up, Cancel }`
  - `struct ViewTransform { pan: Vec2, zoom: f32, rotation: f32, flip_x: bool }` with `fn screen_to_canvas(&self, p: Vec2, viewport: Vec2) -> Vec2`, `fn canvas_to_screen(..) -> Vec2`, `fn matrix(&self, viewport: Vec2) -> glam::Mat3`, `fn zoom_about(&mut self, screen_pt: Vec2, factor: f32, viewport: Vec2)` clamping zoom to `[0.01, 64.0]`, `fn rotate_about(&mut self, screen_pt, delta_rad, viewport)`, `fn fit(canvas: Vec2, viewport: Vec2) -> Self`.
  - `struct PressureCurve { points: Vec<Vec2> }`, `fn preset(PressurePreset) -> Self` (`Light`, `Medium`, `Firm`), `fn bake(&self) -> PressureLut`, `struct PressureLut([f32; 1024])` with `fn map(&self, p: f32) -> f32` (linear interpolation between entries, input clamped to 0..1).

- [ ] **Step 1: Write failing tests** — `view_roundtrip_is_identity` (for zoom 0.3/2/17, rotation 0.7, flip on/off: `canvas_to_screen(screen_to_canvas(p)) ≈ p` within 1e-3); `zoom_about_keeps_anchor_fixed`; `zoom_clamps_to_1_and_6400_percent`; `medium_curve_is_identity` (`map(x) ≈ x` for x in 0..=1 step 0.05, tol 1e-3); `curve_is_monotone_for_all_presets` (each LUT non-decreasing); `light_curve_is_above_identity_at_midpoint` (`map(0.5) > 0.5`), `firm_curve_below_identity_at_midpoint`; `map_clamps_out_of_range_input` (`map(-1)=map(0)`, `map(2)=map(1)`).
- [ ] **Step 2: Run** `cargo test -p pesto-engine` → FAIL (missing items).
- [ ] **Step 3: Implement.** Pressure spline uses Fritsch–Carlson monotone cubic interpolation over user points sorted by x, with endpoints forced to (0,y0) and (1,y1). Preset points: Light `[(0,0),(0.35,0.55),(1,1)]`, Medium `[(0,0),(1,1)]`, Firm `[(0,0),(0.6,0.4),(1,1)]`.
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `feat(engine): view transform, input samples, pressure curve`.

---

### Task 3: Stroke builder (smoothing, spline, dab placement)

**Files:**
- Create: `engine/pesto-engine/src/stroke/{mod.rs,smoothing.rs,spline.rs,dabber.rs}`
- Test: unit tests in each file; `engine/pesto-engine/tests/stroke_builder.rs`

**Interfaces:**
- Consumes: `InputSample`, `PressureLut` (Task 2).
- Produces:
  - `struct StrokeSettings { smoothing: f32 /*0..100*/, spacing_frac: f32 /*0.01..10*/, base_diameter: f32 /*px*/, fixed_pressure: Option<f32> /*mouse/finger*/ }`
  - `struct DabPoint { pos: Vec2, pressure: f32, tilt: f32, orientation: f32, velocity: f32 /*px/s*/, direction: f32 /*rad*/, distance: f32 /*arc length so far*/, index: u32 }`
  - `struct StrokeBuilder` with `fn new(settings, lut: &PressureLut) -> Self`, `fn push(&mut self, s: InputSample) -> Vec<DabPoint>` (committed dabs), `fn predict(&self, predicted: &[InputSample]) -> Vec<DabPoint>` (does not mutate state), `fn finish(&mut self) -> Vec<DabPoint>` (tail catch-up), and a `diameter_fn: Box<dyn Fn(&DabPoint)->f32>` setter so spacing follows the dynamic size from Task 4.

- [ ] **Step 1: Write failing tests**

```rust
#[test] fn single_tap_produces_exactly_one_dab()          // Review Focus 1: down+up same point → finish() total 1 dab at that point
#[test] fn straight_line_spacing_is_exact()              // 100px line, diameter 10, spacing 0.25 → dabs every 2.5px ±0.01, across many push() calls with uneven sample gaps
#[test] fn spacing_never_below_half_pixel()              // diameter 0.5, spacing 0.01 → consecutive distance ≥ 0.5
#[test] fn smoothing_tail_reaches_last_sample()          // smoothing 100: last dab after finish() within 0.5px of final raw sample
#[test] fn smoothing_tail_does_not_jump()                // max gap between consecutive dabs after finish() ≤ spacing+0.01
#[test] fn zero_smoothing_follows_input_exactly()        // every dab lies on the raw polyline within 0.05px
#[test] fn fast_circle_stays_round()                     // 12 samples around r=200 circle: all dabs within 2% of radius (centripetal CR)
#[test] fn first_sample_low_pressure_is_lifted()         // Review Focus 4: samples p=[0.0, 0.02, 0.4, 0.42] → first dab pressure ≥ 0.38
#[test] fn mouse_uses_fixed_pressure()                   // fixed_pressure Some(1.0), samples p=0 → dab pressure 1.0
#[test] fn predict_does_not_change_committed_output()    // same samples with/without predict() calls → identical push/finish output
#[test] fn deterministic()                               // same input twice → bit-identical dabs
```

- [ ] **Step 2: Run** `cargo test -p pesto-engine stroke` → FAIL.
- [ ] **Step 3: Implement.**
  - Smoother: per sample, `alpha = 1 - exp(-dt / tau)`, `tau = (smoothing/100)^2 * 0.12 s` (tunable constant `MAX_TAU = 0.12`); filtered position `f += alpha*(raw - f)`; pressure uses its own fixed `tau = 0.008 s`. `finish()` appends catch-up points along the straight segment from current filtered point to the last raw sample, spaced so `push`-style spline/dab placement continues seamlessly.
  - First-sample fix: hold back the first 2 samples; once a 3rd arrives (or on finish), set their pressure to `max(p, 0.9 * p_third)`.
  - Spline: centripetal Catmull–Rom (α = 0.5) over filtered points, with the first/last segment using a mirrored phantom point; subdivide each segment into straight pieces of ≤ 1 px for arc-length walking.
  - Dabber: walk pieces, carrying `remaining = spacing_frac * diameter_fn(current)` across calls; recompute the step after each dab from the new dab's diameter; clamp step ≥ 0.5.
  - Velocity = distance / time between filtered points (px/s), smoothed with EMA tau 0.03 s.
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `feat(engine): stroke builder with smoothing tail catch-up and exact spacing`.

---

### Task 4: Brush model and dynamics

**Files:**
- Create: `engine/pesto-engine/src/brush/{model.rs,dynamics.rs,mod.rs}`
- Test: unit tests in `dynamics.rs`; `engine/pesto-engine/tests/brush_json.rs`

**Interfaces:**
- Consumes: `DabPoint` (Task 3).
- Produces:
  - `enum Control { Off, Fade { steps: u32 }, PenPressure, PenTilt, PenRotation, Velocity, InitialDirection, Direction }`
  - `struct Jitter { amount: f32 /*0..1*/, control: Control, minimum: f32 /*0..1*/ }`
  - `enum TipShape { Round { hardness: f32 }, Bitmap { image: String /*path inside .pbrush*/ } }`
  - `struct BrushPreset { id, name, category, tip: TipShape, roundness: f32, angle_deg: f32, flip_x: bool, flip_y: bool, spacing: f32, size_jitter: Jitter, angle_jitter: Jitter, roundness_jitter: Jitter, scatter: Option<Scatter>, texture: Option<Texture>, transfer: Transfer, color_dynamics: Option<ColorDynamics>, dab_blend: DabBlend /*Normal|Multiply|Erase*/, defaults: StrokeDefaults { size_px, flow, opacity, smoothing }, size_pressure_range: Option<(f32,f32)>, flow_pressure_range: Option<(f32,f32)> }` — all serde, `#[serde(default)]` so files can omit fields. `Scatter { amount, both_axes, count, count_jitter: Jitter }`, `Texture { grain: String, scale, brightness, contrast, depth, depth_jitter: Jitter, mode: TextureMode /*Multiply|Subtract|Height*/, each_tip: bool }`, `Transfer { opacity_jitter: Jitter, flow_jitter: Jitter }`, `ColorDynamics { hue, saturation, brightness, purity, per_tip: bool }`.
  - `struct DabParams { pos: Vec2, diameter: f32, angle: f32, roundness: f32, flow: f32, opacity_scale: f32, color: [f32;4] /*linear-free sRGB, straight alpha*/, texture_depth: f32 }`
  - `struct DynamicsEval` with `fn new(preset: &BrushPreset, stroke: &StrokeParams { size_px, flow, opacity, color: [f32;4] }, seed: u64) -> Self` and `fn eval(&mut self, d: &DabPoint) -> smallvec::SmallVec<[DabParams; 4]>` (scatter count may yield several), plus `fn diameter_at(&self, d: &DabPoint) -> f32` used by the dabber.

- [ ] **Step 1: Write failing tests** — `pressure_control_scales_size_to_minimum` (size jitter control PenPressure, minimum 0.2: p=0 → 0.2×size, p=1 → size); `size_pressure_range_maps_linearly` (range (0.1,1.0): p=0.5 → 0.55×size); `fade_reaches_minimum_after_steps` (Fade{steps:10}, minimum 0: dab 10 → diameter 0); `tilt_control_drives_angle` ; `direction_control_rotates_with_stroke`; `jitter_is_deterministic_for_seed`; `scatter_count_yields_n_dabs`; `zero_jitter_produces_no_variation`; `brush_json_roundtrip` (serialize→deserialize equality) and `minimal_json_uses_defaults` (`{"id":"x","name":"x"}` parses).
- [ ] **Step 2: Run** → FAIL.
- [ ] **Step 3: Implement.** Photoshop semantics: a control yields a factor `c ∈ [0,1]`; value = `base × lerp(minimum, 1, c)`, then jitter multiplies by `1 - amount × r` with `r` uniform in [0,1) from `rand_pcg::Pcg32` seeded per stroke. PenTilt factor = `1 - tilt/(π/2)`. Velocity factor = `clamp(velocity / 3000 px/s, 0, 1)`. Angle controls add the control angle to `angle_deg`. Purity: `-100..100` adjusts saturation before jitter.
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `feat(engine): Photoshop-model brush presets and dynamics`.

---

### Task 5: GPU context and sparse tile grid

**Files:**
- Create: `engine/pesto-engine/src/gpu/{mod.rs,context.rs,tiles.rs}`
- Test: `engine/pesto-engine/tests/tiles.rs`

**Interfaces:**
- Produces:
  - `struct GpuContext { device, queue, adapter_info }`, `async fn GpuContext::headless() -> Result<Self>` (falls back to software/WARP adapter when no GPU), `fn GpuContext::for_surface(instance, surface) -> Result<Self>`; test helper `pesto_engine::test_support::gpu()` (blocking via `pollster`).
  - `const TILE: u32 = 256;` `struct TileKey { x: i32, y: i32 }`
  - `struct TileGrid { format: wgpu::TextureFormat, canvas: UVec2, tiles: HashMap<TileKey, Tile> }` with `fn new(format, canvas_size)`, `fn tiles_for_rect(&self, r: Rect) -> impl Iterator<TileKey>` (clipped to canvas), `fn get_or_alloc(&mut self, gpu, key) -> &Tile` (cleared to transparent; panics in debug if key outside canvas), `fn get(&self, key) -> Option<&Tile>`, `fn remove_empty(&mut self, gpu)`, `fn read_rgba8(&self, gpu, rect) -> Vec<u8>` (whole-rect readback, missing tiles = transparent), `fn write_rgba8(&mut self, gpu, rect, data)`.

- [ ] **Step 1: Write failing tests** — `write_then_read_roundtrip` (write 300×300 gradient at (100,100) spanning 4 tiles → read equals input); `tiles_for_rect_clips_to_canvas` (Review Focus 3: canvas 1000×1000, rect (-500,-500,3000,3000) → exactly ceil(1000/256)²=16 keys, none negative or ≥4); `untouched_area_reads_transparent`; `no_tiles_allocated_until_written`.
- [ ] **Step 2: Run** `cargo test -p pesto-engine --test tiles` → FAIL.
- [ ] **Step 3: Implement.** Tiles are individual `Rgba8UnormSrgb`-free textures: store as `Rgba8Unorm` and treat values as sRGB-encoded (gamma-space math, per Global Constraints); usages `TEXTURE_BINDING | RENDER_ATTACHMENT | COPY_SRC | COPY_DST`. Readback pads rows to 256-byte alignment.
- [ ] **Step 4: Run** → PASS (also on a machine without a GPU via the fallback adapter).
- [ ] **Step 5: Commit** `feat(engine): wgpu context and sparse tile grid`.

---

### Task 6: Dab rendering into the stroke buffer, and merge

**Files:**
- Create: `engine/pesto-engine/src/gpu/{dab_pipeline.rs,merge_pipeline.rs}`, `gpu/shaders/{dab.wgsl,merge.wgsl}`, `engine/pesto-engine/src/stroke_render.rs`
- Test: `engine/pesto-engine/tests/dab_render.rs`, golden images in `engine/pesto-engine/tests/golden/`

**Interfaces:**
- Consumes: `TileGrid`, `GpuContext` (Task 5); `DabParams` (Task 4).
- Produces:
  - `struct TipAtlas` with `fn load(gpu, images: &[(String, image_gray8)])`, `fn index(&self, name) -> u32`.
  - `struct StrokeRenderer` with `fn begin(&mut self, gpu, canvas: UVec2, mode: DabBlend, opacity: f32, alpha_lock: bool)`, `fn add_dabs(&mut self, gpu, dabs: &[DabParams], tip: TipRef, texture: Option<TextureRef>)` (batched instanced draw into RGBA16F stroke tiles, allocating only touched tiles inside the canvas), `fn touched_tiles(&self) -> &HashSet<TileKey>`, `fn merge_into(&mut self, gpu, layer: &mut TileGrid)` (single pass per touched tile), `fn cancel(&mut self)`; `fn stroke_tiles(&self) -> &TileGrid` (for live compositing in Task 7).
  - Test helper `fn render_dabs_to_png(dabs, preset, canvas) -> Vec<u8>` and `fn assert_golden(name, rgba, tolerance)` that writes `*.actual.png` on mismatch.

- [ ] **Step 1: Write failing tests**

```rust
#[test] fn hard_round_dab_covers_disc()               // hardness 1, diam 64: pixels with centre dist ≤ 31 alpha ≥ 250, dist ≥ 33 alpha == 0
#[test] fn soft_dab_falls_off_smoothly()               // hardness 0: alpha strictly decreasing along a radius
#[test] fn flow_builds_up_but_never_exceeds_opacity()   // opacity 0.5, flow 0.1, 200 overlapping dabs → merged alpha == 128 ±1
#[test] fn low_flow_soft_brush_reaches_opacity()        // opacity 1.0, flow 0.02, hardness 0, 2000 dabs at same spot → centre alpha ≥ 254 (no 8-bit ceiling)
#[test] fn erase_removes_alpha()
#[test] fn alpha_lock_preserves_transparent_pixels()
#[test] fn tiny_dabs_do_not_vanish()                    // diam 0.6 line of dabs → total alpha sum > 0 and continuous
#[test] fn huge_dab_at_edge_clips_to_canvas()           // Review Focus 3: diam 4000 centred at (0,0) on 1000² canvas → no tile key outside canvas, no panic
#[test] fn golden_textured_pencil_stroke()              // compare to tests/golden/textured_pencil.png, tol 2/255
```

- [ ] **Step 2: Run** → FAIL.
- [ ] **Step 3: Implement.** Stroke-buffer accumulation (premultiplied, per dab, in shader blend state):

```
a_d   = tip_coverage × flow × texture_factor          // per pixel
S_rgb = c_rgb × a_d + S_rgb × (1 − a_d)               // blend: src=ONE(premult) dst=ONE_MINUS_SRC_ALPHA
S_a   = a_d + S_a × (1 − a_d)
merge (Normal):  L = S × opacity + L × (1 − S_a × opacity)
merge (Erase):   L = L × (1 − S_a × opacity)
merge (Multiply):L_rgb = L_rgb × lerp(1, S_rgb/S_a, S_a × opacity) ; L_a unchanged-over as Normal
alpha_lock:      result alpha = L_a (rgb rescaled to stay premultiplied)
```

Round tip coverage: `smoothstep` on normalised radius with the hard core radius `= hardness`, plus 1-px analytic AA for diameters < 4 px (coverage = disc area ∩ pixel approximation). Bitmap tips sample a mipmapped atlas with `textureSampleLevel` at `log2(atlas_px/diameter)`. Grain is sampled in canvas space: `uv = canvas_px / (grain_px × scale)`; modes: Multiply `a_d × g`, Subtract `max(a_d − (1−g)×depth, 0)`, Height `a_d × smoothstep(g − depth, g, a_d)`.
- [ ] **Step 4: Run** → PASS; generate goldens once with `PESTO_UPDATE_GOLDEN=1 cargo test` and eyeball them.
- [ ] **Step 5: Commit** `feat(engine): GPU dab renderer with Photoshop-style stroke buffer`.

---

### Task 7: Compositor and view renderer

**Files:**
- Create: `engine/pesto-engine/src/gpu/{composite.rs,view.rs}`, `gpu/shaders/{composite.wgsl,view.wgsl}`
- Test: `engine/pesto-engine/tests/composite.rs`

**Interfaces:**
- Consumes: `TileGrid`, `StrokeRenderer::stroke_tiles` (Task 6), `ViewTransform` (Task 2), `Document` types are not needed yet: takes `&[LayerView { tiles: &TileGrid, visible, opacity }]` plus `active: usize`.
- Produces: `struct Compositor` with `fn invalidate(&mut self, tiles: impl IntoIterator<TileKey>)`, `fn invalidate_all(&mut self)`, `fn set_active(&mut self, idx)`, `fn render_tiles(&mut self, gpu, layers, live_stroke: Option<(&TileGrid, f32 /*opacity*/, DabBlend)>) -> &TileGrid` (final composite, only dirty tiles recomputed, using cached below/above grids); `struct ViewRenderer` with `fn draw(&mut self, gpu, target: &wgpu::TextureView, viewport: UVec2, composite: &TileGrid, view: &ViewTransform, background: Background /*Color|Checker*/)` (mip-mapped tile sampling when zoomed out, bilinear when zoomed in).

- [ ] **Step 1: Write failing tests** — `three_layers_composite_normal_over` (known colors/opacities → expected pixel ±1); `hidden_layer_ignored`; `live_stroke_matches_merged_result` (composite with live stroke == composite after `merge_into`, ±1 — guarantees no visual jump on pen-up); `only_dirty_tiles_recomputed` (counter of tile renders after one-tile invalidate == 1); `view_draw_rotated_matches_golden` (rotation 30°, zoom 0.5, checker bg).
- [ ] **Step 2: Run** → FAIL.
- [ ] **Step 3: Implement** below/above caches per spec §7: composite = below ⊕ (active ⊕ live) ⊕ above; changing active layer invalidates all.
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `feat(engine): cached compositor and view renderer`.

---

### Task 8: Document model and layer operations

**Files:**
- Create: `engine/pesto-engine/src/doc/{mod.rs,document.rs}`
- Test: unit tests in `document.rs`

**Interfaces:**
- Consumes: `TileGrid` (Task 5).
- Produces: `struct LayerId(u64)`; `enum LayerKind { Pixel, Vector, Live, Group, Adjustment, Text }` (only `Pixel` constructible in this project); `struct LayerProps { name, visible, locked, alpha_lock, opacity, blend: BlendMode /*Normal only*/ }`; `struct Layer { id, kind, props, pixels: Option<TileGrid> }`; `struct Document { size: UVec2, dpi: f32, background: [f32;4], layers: Vec<Layer> /*bottom→top*/, active: LayerId }` with `fn new(size, dpi)`, `fn add_layer(&mut self, above: LayerId) -> Result<LayerId, DocError::LayerLimit>`, `fn delete_layer`, `fn move_layer(id, to_index)`, `fn set_props(id, LayerProps)`, `fn can_paint(&self, id) -> Result<(), PaintBlock /*Hidden|Locked|NotPixel*/>`, `fn max_layers(size: UVec2) -> u32`.

- [ ] **Step 1: Write failing tests** — add/delete/move ordering; `cannot_delete_last_layer`; `can_paint_rejects_hidden_and_locked` (Review Focus 2, document side); `max_layers_scales_with_size` (`max_layers(2200×1440) ≥ 50`, `max_layers(8192×8192) ≥ 8`, monotone non-increasing in area); `add_layer_respects_limit`.
- [ ] **Step 2: Run** → FAIL.
- [ ] **Step 3: Implement.** `max_layers = clamp(floor(2.0 GiB / (w × h × 4 × 1.25)), 8, 200)`; the budget constant `LAYER_BUDGET_BYTES = 2 GiB` is noted in `docs/device-checks.md` for tuning on the 8 GB device.
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `feat(engine): document and layer model`.

---

### Task 9: Undo/redo

**Files:**
- Create: `engine/pesto-engine/src/doc/undo.rs`
- Test: unit + `engine/pesto-engine/tests/undo.rs`

**Interfaces:**
- Consumes: `Document`, `TileGrid` (Tasks 5, 8).
- Produces: `enum UndoRecord { Stroke { layer: LayerId, before: Vec<(TileKey, Option<TileBytes>)> }, AddLayer{..}, DeleteLayer{ layer: Layer snapshot, index }, MoveLayer{..}, Props{ id, before: LayerProps }, Import{..} }`; `struct UndoStack` with `fn push(&mut self, rec)`, `fn undo(&mut self, doc, gpu) -> Option<Changed>`, `fn redo(..)`, `fn can_undo/can_redo`, `fn memory_bytes()`; spill to `cache_dir/undo/<n>.bin` when over 512 MB; never drops below 100 records unless a single record exceeds the budget. `struct Changed { layers: Vec<LayerId>, tiles: Vec<(LayerId, TileKey)>, structure: bool }`.

- [ ] **Step 1: Write failing tests** — `stroke_undo_restores_exact_pixels` (draw → undo → readback equals before; redo → equals after); `undo_restores_previously_empty_tiles_as_empty`; `layer_ops_undo_redo`; `redo_cleared_by_new_action`; `spills_to_disk_over_budget_and_still_undoes` (budget lowered to 1 MB in test); `keeps_at_least_100_records`; `painting_hidden_or_locked_layer_is_rejected` (Review Focus 2: engine-level `begin_stroke` on hidden/locked → `Err(PaintBlock)`, no undo record, pixels unchanged).
- [ ] **Step 2: Run** → FAIL.
- [ ] **Step 3: Implement**; `before` tiles captured from the layer just before `merge_into` (copy-on-write of touched tiles only).
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `feat(engine): tile-snapshot undo with disk spill`.

---

### Task 10: Files, journal, recovery, PNG import/export

**Files:**
- Create: `engine/pesto-engine/src/doc/{file.rs,journal.rs}`
- Test: `engine/pesto-engine/tests/{file_roundtrip.rs,journal_recovery.rs}`

**Interfaces:**
- Consumes: `Document`, `UndoRecord` (Tasks 8, 9).
- Produces: `fn save(doc, gpu, path) -> Result<()>` (writes `path.tmp`, fsync, rename; only dirty tiles re-encoded when an existing file is updated); `fn load(gpu, path) -> Result<Document>`; `struct Journal` with `fn open(path) -> Result<Self>`, `fn append(&mut self, entry: &JournalEntry) -> Result<()>` (length-prefixed + CRC32, fsync), `fn replay(path, doc, gpu) -> Result<usize /*entries applied*/>` (stops cleanly at the first truncated/corrupt entry), `fn truncate()`; `JournalEntry { action: ActionKind, tiles_after: Vec<(LayerId, TileKey, Option<Vec<u8> /*png*/>)>, structure: Option<DocStructure> }`; `fn export_png(doc, gpu, path)`; `fn import_image(doc, gpu, bytes) -> Result<LayerId>` (PNG/JPG, new pixel layer, centred, scaled down to fit if larger than canvas). `document.json` carries `"format": "pesto", "version": 1`.

- [ ] **Step 1: Write failing tests** — `save_load_roundtrip_pixels_and_props`; `save_is_atomic` (simulate failure after tmp write → original file intact); `journal_replay_restores_unsaved_strokes`; `journal_truncated_mid_entry_recovers_prior_entries`; `crc_mismatch_stops_replay`; `export_png_matches_composite`; `import_png_and_jpg_creates_fitted_layer`; `unknown_newer_version_is_rejected_with_error`; `background_mid_stroke_commits_partial_stroke` (Review Focus 5: engine receives `SurfaceLost`/`Background` while a stroke is down → stroke is finished as if pen-up, merged, undoable and journaled; no stroke buffer left).
- [ ] **Step 2: Run** → FAIL.
- [ ] **Step 3: Implement** (the last test lives here but exercises `Engine` from Task 11 — write it now marked `#[ignore]`, un-ignore in Task 11 Step 4).
- [ ] **Step 4: Run** → PASS (except the ignored one).
- [ ] **Step 5: Commit** `feat(engine): .pesto files, crash journal, PNG import/export`.

---

### Task 11: Engine runtime, input recording and replay CLI

**Files:**
- Create: `engine/pesto-engine/src/runtime/{mod.rs,engine.rs,commands.rs}`, `engine/pesto-engine/src/record.rs`, `engine/pesto-replay/src/main.rs`
- Test: `engine/pesto-engine/tests/{engine_runtime.rs,replay_golden.rs}`, recordings in `engine/pesto-engine/tests/recordings/*.pinput`

**Interfaces:**
- Consumes: everything above.
- Produces:
  - `enum Command { Stroke { phase: StrokePhase, tool: ToolKind, samples: Vec<InputSample>, predicted: Vec<InputSample> }, SetBrush { preset_id, size_px, flow, opacity, smoothing }, SetColor([f32;4]), SetEraser(bool), SetPressureCurve(Vec<[f32;2]>), SetFixedPressure(f32), View(ViewTransform), Layer(LayerCommand), Undo, Redo, NewDocument{size,dpi}, Open(PathBuf), Save, ExportPng(PathBuf), ImportImage(Vec<u8>), Background, Foreground, SurfaceLost, StartRecording, StopRecording(PathBuf), RequestFrame { vsync_ns: i64 } }` (serde, `LayerCommand` mirrors Task 8 ops)
  - `enum Event { LayersChanged(Vec<LayerInfo>), Thumbnail { layer, png: Vec<u8> }, UndoState { can_undo, can_redo }, StrokeRejected { reason: PaintBlock }, Saved, Error(String), FrameStats { input_to_present_ms: f32, frame_ms: f32 }, Recovered { entries } }`
  - `struct Engine` with `fn start(config: EngineConfig { data_dir, cache_dir }) -> Self` (spawns render thread), `fn send(&self, Command)`, `fn poll_events(&self) -> Vec<Event>`, `fn attach_surface(&self, target: SurfaceTarget /*RawWindow{..}|Offscreen{size}*/)`, `fn read_offscreen(&self, dst: &mut [u32]) -> bool` (latest frame as ARGB, for desktop).
  - `.pinput` format: header `{version, canvas, brush, color, view}` JSON line + one JSON line per `Command::Stroke`/brush/color command, with original timestamps.
  - CLI: `pesto-replay <in.pinput> <out.png> [--brushes dir]`.

- [ ] **Step 1: Write failing tests** — `engine_draws_stroke_offscreen` (start → new doc 512² → stroke → RequestFrame → read_offscreen has painted pixels); `hidden_layer_stroke_emits_rejected` (Review Focus 2, event side); `undo_event_state`; `recording_replay_is_bit_identical` (record a scripted session, replay twice via `pesto-replay`, PNGs identical); `replay_golden_sketch` against `tests/golden/sketch.png`.
- [ ] **Step 2: Run** → FAIL.
- [ ] **Step 3: Implement.** Render thread loop: block on `crossbeam_channel::Receiver<Command>`; drain all pending commands; on `RequestFrame` render (live predicted dabs into a scratch stroke overlay that is cleared each frame) and present. Input is processed immediately when it arrives, not deferred to the frame, so the next frame always has the newest dabs. `FrameStats.input_to_present_ms` = present time − newest sample `time_ns`. Every undoable action is appended to the `Journal` before the next command is processed (I/O on a separate writer thread, ordered). Save/compaction (`save` + `Journal::truncate`) runs on `Background`, on leaving the editor (`Save`), and when the journal exceeds 64 MB; on `Open`, a non-empty journal is replayed and `Event::Recovered` emitted. Add test `journal_compacts_over_threshold` (threshold lowered in test).
- [ ] **Step 4: Run** → PASS; un-ignore and pass `background_mid_stroke_commits_partial_stroke` from Task 10.
- [ ] **Step 5: Commit** `feat(engine): render-thread runtime, input recording, replay CLI`.

---

### Task 12: JNI bridge and Kotlin engine API

**Files:**
- Modify: `engine/pesto-ffi/src/lib.rs`; Create: `engine/pesto-ffi/src/{android.rs,desktop.rs}`
- Modify: `app/composeApp/src/jvmShared/kotlin/pesto/engine/PestoNative.kt`; Create: `app/composeApp/src/commonMain/kotlin/pesto/engine/{EngineApi.kt,EngineEvents.kt}`
- Test: `app/composeApp/src/desktopTest/kotlin/pesto/EngineBridgeTest.kt`

**Interfaces:**
- Consumes: `Engine`, `Command`, `Event` (Task 11).
- Produces (Kotlin, commonMain):

```kotlin
interface EngineApi {
    fun stroke(phase: Int, tool: Int, samples: FloatArray, times: LongArray, count: Int,
               predicted: FloatArray, predictedTimes: LongArray, predictedCount: Int) // stride 5: x,y,pressure,tilt,orientation (canvas px)
    fun command(json: String)              // low-frequency Command as JSON
    fun requestFrame(vsyncNanos: Long)
    fun pollEvents(): List<EngineEvent>
    fun close()
}
```

  `PestoNative` (jvmShared) holds `external` functions `create(configJson): Long`, `destroy(h)`, `stroke(h, ...)`, `command(h, json)`, `requestFrame(h, ns)`, `pollEvents(h): String`, `attachAndroidSurface(h, surface: Any)`, `detachSurface(h)`, `attachOffscreen(h, w, hgt)`, `readOffscreen(h, dst: IntArray): Boolean`, `installPenHook(h, hwnd: Long)`, `readPenSamples(h, dst: FloatArray, times: LongArray): Int`; `class NativeEngine(configJson) : EngineApi`. JNI uses `GetPrimitiveArrayCritical` for sample arrays (no copies).
- [ ] **Step 1: Write failing test** — `EngineBridgeTest.strokeThroughJniPaintsPixels` (create, attachOffscreen 256×256, NewDocument 256², stroke across, requestFrame, readOffscreen → some pixel alpha > 0), `eventsParse` (LayersChanged parsed into `EngineEvent.LayersChanged`).
- [ ] **Step 2: Run** `./gradlew :composeApp:desktopTest` → FAIL.
- [ ] **Step 3: Implement.** `android.rs`: `ANativeWindow_fromSurface` → `raw-window-handle` → wgpu surface (Vulkan, GLES fallback). `desktop.rs`: offscreen texture + double-buffered readback; `installPenHook` subclasses the HWND with `SetWindowSubclass` and pushes `WM_POINTERUPDATE/DOWN/UP` pen frames (`GetPointerPenInfoHistory`: position in screen px, pressure/1024, tiltX/tiltY → tilt+orientation, rotation, eraser flag, timestamps) into a lock-free ring buffer read by `readPenSamples`.
- [ ] **Step 4: Run** → PASS; `./gradlew :composeApp:assembleDebug` still builds.
- [ ] **Step 5: Commit** `feat: JNI bridge and Kotlin EngineApi`.

---

### Task 13: Input routing and gesture classifier (shared Kotlin)

**Files:**
- Create: `app/composeApp/src/commonMain/kotlin/pesto/input/GestureClassifier.kt`
- Test: `app/composeApp/src/commonTest/kotlin/pesto/input/GestureClassifierTest.kt`

**Interfaces:**
- Produces: platform-neutral `data class Pointer(id: Long, kind: PointerKind /*Stylus,Eraser,Finger,Mouse*/, x: Float, y: Float, pressure: Float, tilt: Float, orientation: Float, timeNs: Long)`; `class GestureClassifier(config: GestureConfig { fingerDrawing=false, tapUndo=true, tapMaxMs=250, tapSlopPx=20, palmCancelMs=100, fixedPressure=1f })` with `fun onEvent(e: PointerEvent /*Down,Move,Up,Cancel,HoverEnter,HoverExit*/): List<Action>`, where `sealed interface Action { StrokeBegin; StrokeMove; StrokeEnd; StrokeCancel; Navigate(panDx, panDy, scale, rotation, pivotX, pivotY); Undo; Redo; FitCanvas }`.

- [ ] **Step 1: Write failing tests** — `stylusDrawsWhileFingersIgnored` (pen down + finger down → only stroke actions); `fingerDoesNotDrawByDefault`; `fingerDrawsWhenEnabled`; `twoFingerTapUndo`, `threeFingerTapRedo` (within 250 ms, < 20 px movement); `twoFingerDragNavigates`; `pinchProducesScaleAboutCentroid`; `secondFingerWithin100msCancelsPalmStroke` (finger drawing on: one finger begins stroke, second within 100 ms → StrokeCancel then Navigate); `penHoverBlocksTouchStrokes`; `quickPinchInFitsCanvas` (scale < 0.6 within 300 ms → FitCanvas); `rotationSnapsToZeroWithinThreshold` (accumulated rotation within ±`snapAngleDeg` (default 5°, from document settings) of 0 → emitted rotation lands exactly on 0); `mousePressureIsFixed` (Review Focus 4).
- [ ] **Step 2: Run** `./gradlew :composeApp:desktopTest --tests '*GestureClassifierTest*'` → FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `feat: shared pen/touch gesture classifier`.

---

### Task 14: Platform canvas hosts

**Files:**
- Create: `app/composeApp/src/androidMain/kotlin/pesto/canvas/AndroidCanvasView.kt`, `app/composeApp/src/desktopMain/kotlin/pesto/canvas/{DesktopCanvas.kt,PenTap.kt}`, `app/composeApp/src/commonMain/kotlin/pesto/canvas/CanvasHost.kt` (`expect fun CanvasHost(engine: EngineApi, state: EditorState, modifier: Modifier)`)
- Test: `app/composeApp/src/androidUnitTest/kotlin/pesto/canvas/MotionEventPackingTest.kt` (Robolectric), `app/composeApp/src/desktopTest/kotlin/pesto/canvas/ShortcutMapTest.kt`

**Interfaces:**
- Consumes: `EngineApi` (Task 12), `GestureClassifier` (Task 13), `ViewTransform` semantics via `Command::View`.
- Produces: `CanvasHost` composable on both platforms; `fun packMotionEvent(ev: MotionEvent, view: ViewMatrix, out: SampleBuffer): Int` (all historical samples, axes PRESSURE/TILT/ORIENTATION, eraser tool type); desktop `ShortcutMap` (Space+drag pan, Ctrl+wheel zoom, R+drag rotate, Ctrl+0 fit, Ctrl+Z / Ctrl+Shift+Z, Shift+H flip).

- [ ] **Step 1: Write failing tests** — `packsAllHistoricalSamples` (MotionEvent with 5 historical + current → 6 samples in order, timestamps ascending); `eraserToolTypeMapsToEraser`; `screenToCanvasApplied`; `shortcutMapCoversFrescoKeys`.
- [ ] **Step 2: Run** → FAIL.
- [ ] **Step 3: Implement.**
  - Android: `SurfaceView` inside `AndroidView`; `surfaceCreated/Changed/Destroyed` → `attachAndroidSurface` / `Command::SurfaceLost`; `Choreographer.postFrameCallback` → `requestFrame`; on stylus `ACTION_DOWN` call `requestUnbufferedDispatch(ev)`; `MotionEventPredictor.newInstance(view)` → `record(ev)` and `predict()` per event; hover events update a brush-outline cursor (drawn in Compose over the SurfaceView). `onPause` → `Command::Background`.
  - Desktop: `attachOffscreen` at canvas-host size; each frame `readOffscreen` into an `IntArray` backing a reused `ImageBitmap` drawn with `Canvas`; pointer events from Compose decide routing; when the pointer is a pen, samples come from `PenTap.read()` (Rust ring buffer), converted from screen px to host px.
- [ ] **Step 4: Run** tests → PASS. Manual desktop check: `./gradlew :composeApp:run`, draw with the mouse, pan/zoom/rotate with shortcuts; screenshot saved to `docs/checkpoints/desktop-canvas.png`. Emulator check: install the APK on an `x86_64` API 34 emulator, draw with the mouse (acts as finger → enable finger drawing in debug menu), confirm no crash on rotate/background/foreground.
- [ ] **Step 5: Commit** `feat: Android SurfaceView and desktop offscreen canvas hosts`.

---

### Task 15: Starter brushes, editor shell, document list

**Files:**
- Create: `engine/tools/make-brushes/src/main.rs`, `engine/assets/brushes/*.pbrush` (generated), `engine/pesto-engine/src/brush/library.rs`
- Create: `app/composeApp/src/commonMain/kotlin/pesto/state/EditorState.kt`, `ui/{EditorScreen.kt,DocumentListScreen.kt}`
- Test: `engine/pesto-engine/tests/brush_library.rs`, `app/composeApp/src/commonTest/kotlin/pesto/state/EditorStateTest.kt`

**Interfaces:**
- Consumes: `BrushPreset` (Task 4), `EngineApi` (Task 12), `CanvasHost` (Task 14).
- Produces: built-in brush ids `pesto.basic.hard_round`, `pesto.basic.soft_round`, `pesto.basic.hard_round_size_flow`, `pesto.basic.airbrush`, `pesto.sketch.pencil`, `pesto.sketch.tilt_pencil`, `pesto.ink.pen`, `pesto.ink.brush_pen`, `pesto.marker.flat`, `pesto.dry.charcoal`, `pesto.dry.chalk`, `pesto.eraser.hard`, `pesto.eraser.soft`; `BrushLibrary::builtin() -> Vec<BrushPreset>`; `EditorState` (current tool Brush/Eraser, brush id, size/flow/smoothing per brush, colour HSB+opacity, layer list from events, undo state).

- [ ] **Step 1: Write failing tests** — `all_builtin_brushes_parse_and_render` (each brush renders a test stroke with nonzero alpha and no NaN); `tips_and_grains_are_generated_not_copied` (every image in `assets/brushes` is listed in `make-brushes` output manifest); `EditorStateTest.sizePerBrushIsRemembered`, `switchingEraserKeepsBrushSettings`.
- [ ] **Step 2: Run** → FAIL.
- [ ] **Step 3: Implement.** `make-brushes` generates tips (noise-eroded discs for pencil/charcoal, ellipses for markers, bristle clusters) and grains (tileable value/Worley noise, paper fibre) deterministically from seeds. Editor shell, positioned like Fresco so project 2 restyles rather than rearranges: left toolbar (brush list popup, eraser, colour chip with HSB square + hue + opacity, then vertical size / flow / smoothing controls), top bar (home, undo, redo, document settings: rotation-snap angle, flip, fit), right taskbar (layer thumbnails, add, delete, hide, lock, alpha lock, opacity, drag reorder). `DocumentListScreen`: grid of `.pesto` files with thumbnails, new document with presets (Screen size, Letter 8.5×11 in @300, A4 210×297 mm @300, Comic Book 6.625×10.125 in @600 capped to 8192, Square 2048², Custom), open, delete (confirm dialog), import image as new document.
- [ ] **Step 4: Run** tests → PASS; `./gradlew :composeApp:run` manual pass: create doc, paint with each brush, layers, undo/redo, save, reopen; screenshot `docs/checkpoints/editor-shell.png`.
- [ ] **Step 5: Commit** `feat: starter brushes, editor shell, document list`.

---

### Task 16: Debug tools: brush lab, pressure curve editor, latency overlay, report export

**Files:**
- Create: `app/composeApp/src/commonMain/kotlin/pesto/ui/debug/{BrushLab.kt,PressureCurveEditor.kt,LatencyOverlay.kt,DebugMenu.kt}`, `app/composeApp/src/commonMain/kotlin/pesto/debug/ReportExporter.kt`
- Test: `app/composeApp/src/commonTest/kotlin/pesto/debug/ReportExporterTest.kt`

**Interfaces:**
- Consumes: `EngineApi`, `Event::FrameStats`, `Command::{SetPressureCurve, StartRecording, StopRecording}`.
- Produces: debug menu (long-press the document title in the top bar) with Brush lab (all `BrushPreset` fields as sliders/dropdowns with a live test pad and "save as user brush"), Pressure curve editor (presets + draggable nodes + test pad; persisted in app settings and sent to the engine), Latency overlay (p50/p95 of input-to-present and frame time over the last 2 s), Record input toggle, Export report → one zip `pesto-report-<timestamp>.zip` with `device.json` (model, Android version, refresh rate, GPU adapter info), `stats.json` (frame/latency histograms), and any `.pinput` recordings, shared through the Android share sheet / saved next to the documents on desktop.

- [ ] **Step 1: Write failing test** — `ReportExporterTest.zipContainsDeviceStatsAndRecordings`.
- [ ] **Step 2: Run** → FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** → PASS; manual desktop check of each debug screen.
- [ ] **Step 5: Commit** `feat: brush lab, pressure curve editor, latency overlay, report export`.

---

### Task 17: Owner checkpoint 1

**Files:**
- Create: `scripts/make-checkpoint.ps1`, `docs/checkpoints/checkpoint-1.md`
- Modify: `docs/device-checks.md`

**Interfaces:**
- Consumes: the whole app.

- [ ] **Step 1:** `make-checkpoint.ps1 -Name checkpoint-1` builds a release-optimised, debug-signed `arm64-v8a` APK (`pesto-checkpoint-1.apk`) into `dist/` and prints its SHA-256.
- [ ] **Step 2:** Write `checkpoint-1.md`: how to sideload; then a checklist — draw fast circles/scribbles with Hard Round and Pencil (yes/no: ink keeps up? curves round? stroke ends clean?), light-pressure start test, tilt pencil shading, read p50/p95 latency and frame time from the overlay while drawing with a 500 px soft brush on an A4@300 document and while panning a 20-layer document, try each pressure preset, record two typical sketching sessions, export the report and drop it in `docs/device-reports/`.
- [ ] **Step 3:** Update `docs/device-checks.md` with every assumption made so far (smoothing constants, first-sample fix threshold, layer budget, swapchain/present mode chosen, whether wet-ink fallback is expected to be needed).
- [ ] **Step 4:** Run the full test suite: `cd engine; cargo test --workspace` and `cd app; ./gradlew check assembleDebug` → all PASS.
- [ ] **Step 5: Commit** `chore: checkpoint 1 build script and checklist`.

When the owner's report arrives: turn recordings into replay golden tests, tune constants, and decide the wet-ink front-buffer fallback per spec §5.4 (a follow-up task added then, only if p95 input-to-present exceeds 35 ms after tuning).
