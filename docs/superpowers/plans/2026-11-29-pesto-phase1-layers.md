# Pesto Phase 1: Layers like Fresco + .abr import — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Fresco's layer management (all blend modes, layer masks, clipping masks, groups, multi-select, copy/cut/paste, paper colour, expanded Layers panel) plus Photoshop `.abr` brush import, shipped as a tablet APK.

**Architecture:** The compositor moves from fixed-function "over" blending to a per-tile shader chain (ping-pong tile textures) that reads the accumulated result, so blend modes, masks, clipping and isolated groups share one path; the below-active cache stays, the above cache is used only while every layer above is a plain Normal, unclipped, unmasked layer outside a group. Document gains `mask`, `parent` and new props, all optional in the file format. Kotlin gets the matching model and Fresco's expanded Layers panel.

**Tech Stack:** Rust/wgpu engine (`pesto-engine`), WGSL; Kotlin Compose Multiplatform UI; existing test harnesses (`cargo test`, `scripts/gw :shared:desktopTest`).

**Spec:** `docs/superpowers/specs/2026-11-29-pesto-fresco-tools-roadmap-design.md` (phase 1). UI rules: `docs/superpowers/specs/2026-11-29-pesto-fresco-ui-design.md`.

## Global Constraints

- Every edit is one undo step; every new document field saves, reopens and survives the crash journal.
- `.pesto` stays backward compatible: new fields use `#[serde(default)]`; old files open unchanged.
- No regression in stroke compositing cost when all layers above the active one are Normal, unclipped, unmasked and ungrouped.
- Blending happens in gamma space on premultiplied sRGB-encoded RGBA8 (as today), matching Photoshop.
- Fresco blend mode list (menu order): Normal, Multiply, Darken, Color burn, Linear burn, Lighten, Screen, Color dodge, Linear dodge (Add), Overlay, Soft light, Hard light, Vivid light, Linear light, Pin light, Hard mix, Difference, Exclusion, Subtract, Divide, Hue, Saturation, Color, Luminosity.
- UI: custom kit only (no Material), Windows 5.7 layout; screenshots for new panels in `docs/checkpoints/ui/`.
- Android cargo builds use `CARGO_BUILD_JOBS=2`; Android and desktop Gradle builds run in separate invocations; engine runtime tests run with `--test-threads=1`.
- Commits end with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

1. **Opening a document saved before this phase** (no masks/groups/new props) works and looks identical. → `old_format_document_opens_unchanged` in Task 1.
2. **Undo/redo of every structural edit** (mask create/apply/delete, group/ungroup, merge many, paste, background) restores pixels and structure exactly in one step. → `structural_edits_undo_in_one_step` in Task 5.
3. **Crash recovery after group/mask edits** replays to the same structure. → `journal_replays_groups_and_masks` in Task 4.
4. **Deleting, moving or merging the layer a clipped layer is clipped to** — the clipped layer clips to whatever is below it now, or draws normally when it is the bottom layer of its group. → `clip_follows_layer_below_after_edits` in Task 3.
5. **Live stroke cost with a non-Normal layer above the active one** — still correct (stroke shows blended) and only touched tiles recomposite. → `live_stroke_under_multiply_layer_blends_and_touches_only_stroke_tiles` in Task 1.

---

## File structure

```
engine/pesto-engine/src/
  doc/document.rs        BlendMode (24 modes), LayerProps {clipped, mask_enabled, collapsed}, Layer {mask, parent}, group invariants
  doc/layers.rs          NEW: structural ops (group, ungroup, merge many, masks, clipboard) on Document, pure + undo records
  doc/undo.rs            UndoRecord::{Mask, Structure, Background} additions
  doc/file.rs            mask tiles + structure in save/load (optional)
  gpu/blend.rs           NEW: BlendPipeline (per-tile blend: dst, src, mask, opacity, mode, clip)
  gpu/shaders/blend.wgsl NEW: W3C/Photoshop blend formulas, premultiplied
  gpu/composite.rs       tree compositing over tiles; cache rules
  runtime/layers.rs      NEW: LayerCommand handling moved out of core.rs
  runtime/commands.rs    new LayerCommand variants, SetBackground, EditTarget
  brush/abr.rs           NEW: .abr v1/v2 and v6–v10 parser → BrushPreset + tip/pattern images
app/shared/src/commonMain/kotlin/pesto/
  engine/EngineEvents.kt, Commands.kt     LayerInfo fields, new commands
  state/EditorState.kt                     selection set, edit target, clipboard flags, paper colour
  ui/panels/LayersPanel.kt                 NEW: expanded Layers panel (docked)
  ui/editor/LayerThumbnails.kt, EditorPopovers.kt, Taskbar.kt, panels/LayerPropertiesPanel.kt  updates
```

---

### Task 1: Blend modes and the shader compositor

**Files:** Create `gpu/blend.rs`, `gpu/shaders/blend.wgsl`; Modify `doc/document.rs` (BlendMode), `gpu/composite.rs`, `runtime/core.rs` (LayerView construction); Test `tests/compositing.rs` (new), `tests/engine_runtime.rs`.

**Interfaces — Produces:**
- `pub enum BlendMode { Normal, Multiply, Darken, ColorBurn, LinearBurn, Lighten, Screen, ColorDodge, LinearDodge, Overlay, SoftLight, HardLight, VividLight, LinearLight, PinLight, HardMix, Difference, Exclusion, Subtract, Divide, Hue, Saturation, Color, Luminosity }` (serde by variant name; `#[default] Normal`; `pub fn shader_id(self) -> u32` = declaration index).
- `pub fn blend_reference(mode: BlendMode, dst: [f32;4], src: [f32;4], opacity: f32) -> [f32;4]` in `gpu/blend.rs` (CPU reference on premultiplied 0..1 values; used by tests and by `pick_color`/`merge_down`).
- `LayerView { tiles, visible, opacity, blend: BlendMode, mask: Option<&TileGrid>, mask_enabled: bool, clipped: bool, parent: Option<LayerId>, id: LayerId, is_group: bool }`.
- `BlendPipeline::encode(&self, gpu, enc, dst: &TextureView, src: &TextureView, mask: Option<&TextureView>, out: &TextureView, mode: BlendMode, opacity: f32, clip_alpha: Option<&TextureView>)`.

- [ ] **Step 1: Write failing tests** in `tests/compositing.rs`: `every_blend_mode_matches_reference` (for each of the 24 modes: bottom layer solid (0.2, 0.5, 0.8, 1.0), top layer solid (0.9, 0.3, 0.1, 0.6) at opacity 0.75; offscreen composite pixel within 2/255 of `blend_reference` over the paper), `old_format_document_opens_unchanged` (load `tests/fixtures/pre-phase1.pesto` — create it in this step by saving a 2-layer doc with the current code before changing the format — and compare flattened pixels to a stored PNG), `live_stroke_under_multiply_layer_blends_and_touches_only_stroke_tiles` (layer above active set to Multiply with red pixels; draw a short stroke in one tile; composite pixel = multiply result; `tiles_rendered_last()` ≤ 2).
- [ ] **Step 2: Run** `cargo test -p pesto-engine --test compositing -- --test-threads=1` → FAIL (unresolved BlendMode variants).
- [ ] **Step 3: Implement.** Blend formulas: separable modes per W3C Compositing & Blending (premultiplied result `(1−Sa)·D + (1−Da)·S + Sa·Da·B(Cs,Cd)`, alpha `Sa + Da − Sa·Da`); Photoshop definitions for Linear burn `Cs+Cd−1`, Linear dodge `min(1,Cs+Cd)`, Vivid light (burn below 0.5, dodge above), Linear light `Cd+2Cs−1`, Pin light, Hard mix (`Vivid ≥ 0.5 ? 1 : 0`), Subtract `max(0,Cd−Cs)`, Divide `Cd/Cs` (Cs=0 → 1); non-separable Hue/Saturation/Color/Luminosity per W3C (SetLum/SetSat/ClipColor). Compositor per dirty tile: start from below-cache (or paper-less transparent), then for the active layer and every layer above, `BlendPipeline` from ping-pong tile A into B; the above cache is built and used only when all above layers are Normal, unclipped, unmasked, parent = None; final tile copied into the canvas texture with the existing replace pipeline.
- [ ] **Step 4: Run** the compositing tests and the full engine suite (`cargo test -p pesto-engine -- --test-threads=1`) → PASS; existing golden tests unchanged.
- [ ] **Step 5: Commit** `feat(engine): all Fresco blend modes via shader compositor`.

### Task 2: Layer masks

**Files:** Modify `doc/document.rs`, `doc/undo.rs`, `doc/file.rs`, `gpu/composite.rs`, `runtime/commands.rs`, `runtime/core.rs` (stroke target), new `doc/layers.rs`, `runtime/layers.rs`; Test `tests/masks.rs`.

**Interfaces — Produces:**
- `Layer.mask: Option<TileGrid>` — alpha channel = **hidden** amount (empty tile = fully visible), so an empty mask is sparse.
- `LayerProps { ..., mask_enabled: bool (default true), clipped: bool (default false), collapsed: bool (default false) }`.
- `LayerCommand::CreateMask { id, from_contents: bool }` (from_contents: hidden = 1 − layer alpha), `DeleteMask { id }`, `ApplyMask { id }` (multiply layer alpha by 1 − hidden, remove mask), `SetEditTarget(EditTarget)` with `pub enum EditTarget { Pixels, Mask }`.
- Painting with `EditTarget::Mask`: brush strokes add hidden coverage (colour ignored, Normal), eraser strokes remove it; strokes on a layer without a mask paint pixels.
- `UndoRecord::Mask { id, mask: Option<TileGrid> }` (swap whole mask) and mask pixel strokes reuse `Pixels` with a `target: EditTarget` field.
- `LayerInfo { id, kind, props, parent: Option<LayerId>, has_mask: bool }`; `Event::LayersChanged` also carries `edit_target: EditTarget`.

- [ ] **Step 1: Write failing tests** `create_empty_mask_changes_nothing_until_painted`, `painting_on_mask_hides_and_erasing_reveals` (pick_color all-layers before/after), `mask_from_contents_then_apply_keeps_pixels`, `disabled_mask_shows_layer_fully`, `delete_mask_restores_view_and_undo_brings_it_back`, `masks_save_and_reopen` (file round trip compares flattened PNG).
- [ ] **Step 2: Run** `cargo test -p pesto-engine --test masks -- --test-threads=1` → FAIL.
- [ ] **Step 3: Implement**; masks saved in `.pesto` as extra tile sets keyed `"<layer>/mask"` in the existing tile list (absent = no mask).
- [ ] **Step 4: Run** → PASS (plus full engine suite).
- [ ] **Step 5: Commit** `feat(engine): layer masks`.

### Task 3: Clipping masks

**Files:** Modify `gpu/composite.rs`, `doc/layers.rs`; Test `tests/compositing.rs`.

**Interfaces — Consumes:** `LayerProps.clipped`. **Produces:** compositor rule — a run of `clipped` layers directly above a non-clipped base (same parent) is composited onto the base in isolation, each clipped layer's alpha multiplied by the base's alpha, then the base group is blended onto the result with the base's blend mode and opacity; a clipped layer with no base below it in its parent draws as unclipped.

- [ ] **Step 1: Write failing tests** `clipped_layer_shows_only_inside_base_alpha`, `clipped_layer_uses_its_own_blend_mode_inside_base`, `clip_follows_layer_below_after_edits` (delete base → clipped layer clips to the next layer below; move clipped layer to bottom → draws normally; merge down of base keeps clip relationship of the merged result).
- [ ] **Step 2: Run** → FAIL. **Step 3: Implement.** **Step 4: Run** → PASS. **Step 5: Commit** `feat(engine): clipping masks`.

### Task 4: Layer groups

**Files:** Modify `doc/document.rs` (invariants), `doc/layers.rs`, `doc/undo.rs`, `doc/file.rs`, `gpu/composite.rs`, `runtime/layers.rs`, `runtime/commands.rs`; Test `tests/groups.rs`.

**Interfaces — Produces:**
- `Layer.parent: Option<LayerId>`; group layers have `kind = LayerKind::Group`, no pixels. Invariant (bottom→top list): a group's descendants form one contiguous run directly **below** the group entry.
- `LayerCommand::Group { ids: Vec<LayerId> }` (new group above the topmost selected, named "Group N"), `Ungroup { id }`, `MoveInto { id, group: Option<LayerId>, index: usize }` (index within the parent's children, bottom→top).
- `Delete { id }` on a group deletes its descendants. `Move` keeps groups contiguous (moves the whole run).
- Compositing: groups are isolated (children composited into a transparent tile, then blended with the group's mode/opacity/mask); a hidden group hides its children.
- `UndoRecord::Structure { before: DocStructure }`-style snapshot of order/parents/props (no pixels) used by group/ungroup/move-into.

- [ ] **Step 1: Write failing tests** `group_and_ungroup_keep_pixels_and_order`, `group_opacity_and_blend_apply_to_children_together` (two overlapping children at 100%; group at 50% → overlap pixel equals single 50% composite of the children, not double-blended), `hidden_group_hides_children`, `delete_group_deletes_children_and_undo_restores`, `move_keeps_group_contiguous`, `groups_save_and_reopen`, `journal_replays_groups_and_masks` (crash without save after group + mask edits → reopened structure equal).
- [ ] **Step 2: Run** `cargo test -p pesto-engine --test groups -- --test-threads=1` → FAIL. **Step 3: Implement.** **Step 4: Run** → PASS. **Step 5: Commit** `feat(engine): layer groups`.

### Task 5: Multi-layer operations, clipboard, paper colour

**Files:** Modify `doc/layers.rs`, `runtime/layers.rs`, `runtime/commands.rs`, `doc/undo.rs`; Test `tests/layer_ops.rs`.

**Interfaces — Produces:**
- `LayerCommand::MergeMany { ids }` (composite in order into the lowest, blend modes honoured, result Normal 100%), `DeleteMany { ids }` (never deletes the last layer: error event), `SetVisibleMany { ids, visible }`.
- `LayerCommand::Copy { id }`, `Cut { id }`, `Paste` (engine-internal layer clipboard incl. mask and props; pasted above the active layer, name "<name> copy"); system-clipboard images use the existing `ImportImageFile`.
- `Command::SetBackground([f32; 4])` with `UndoRecord::Background([f32;4])`; `Event::DocumentInfo { background: [f32;4] }` sent on open and on change.

- [ ] **Step 1: Write failing tests** `merge_many_honours_blend_modes`, `delete_many_keeps_one_layer`, `copy_paste_and_cut_paste`, `paste_with_empty_clipboard_does_nothing`, `background_colour_changes_composite_and_undoes`, `structural_edits_undo_in_one_step` (for each of: CreateMask, ApplyMask, DeleteMask, Group, Ungroup, MergeMany, Paste, SetBackground → snapshot flattened PNG + structure before, do, undo → equal; redo → equal to after).
- [ ] **Step 2: Run** → FAIL. **Step 3: Implement.** **Step 4: Run** → PASS (full engine suite). **Step 5: Commit** `feat(engine): multi-layer ops, layer clipboard, paper colour`.

### Task 6: Fresco layer UI

**Files:** Modify `engine/EngineEvents.kt` (LayerInfo + `parent`, `hasMask`, `clipped`, `maskEnabled`, `collapsed`; `editTarget`; `DocumentInfo`), `engine/Commands.kt`, `state/EditorState.kt`, `ui/editor/LayerThumbnails.kt`, `ui/editor/EditorPopovers.kt`, `ui/editor/Taskbar.kt`, `ui/editor/EditorScreen.kt`, `ui/panels/LayerPropertiesPanel.kt`; Create `ui/panels/LayersPanel.kt`; Test `desktopTest/.../ui/editor/LayersUiTest.kt` (extend), `desktopTest/.../ui/panels/LayersPanelTest.kt`.

**Interfaces — Produces (Kotlin):** `EditorState.selectedLayers: Set<Long>` and `toggleLayerSelection(id)`, `selectMultiple: Boolean`; `EditorState.editTarget: EditTarget` with `setEditTarget()`; `EditorState.paperColor: Hsva` with `setPaperColor()`; commands mirroring Tasks 2–5.

- Layers button behaviour: tap toggles the expanded **Layers panel** (SidePanel.Layers, 255 dp, docked) instead of only hiding thumbnails; thumbnails stay visible when the panel is closed (Fresco Windows).
- Layers panel rows (top layer first, groups indented 16 dp with a collapse chevron): 48 dp thumbnail, mask thumbnail when present (tap = edit mask, blue border on the edit target), name, eye toggle, lock badge, clip arrow badge for clipped layers; long-press-drag reorder (into/out of groups); "Select multiple" mode shows check circles and a bottom bar: Group, Merge, Hide, Delete.
- Layer actions menu (Fresco order): Add layer, Hide layer, Hide all other layers, Delete layer | Paste from clipboard, Select multiple, Duplicate layer, Copy layer, Cut layer | Create empty mask, Mask layer contents (or Delete mask / Apply mask / Disable mask when the layer has one), Clipping mask on/off, Lock layer, Clear layer | Group layers / Ungroup, Convert to pixel layer (disabled until phase 3), Merge down.
- Layer properties: blend mode dropdown with all 24 modes enabled.
- Background thumbnail tap opens the Color panel targeting the paper colour.

- [ ] **Step 1: Write failing tests** — `LayersPanelTest`: `layersButtonOpensExpandedPanel`, `rowsShowTopFirstWithGroupIndentAndCollapse`, `maskThumbnailTapSetsEditTarget`, `selectMultipleGroupsSelection`, `selectMultipleMergeAndDelete`, `dragRowIntoGroupSendsMoveInto`; `LayersUiTest` additions: `layerActionsShowMaskEntriesForMaskState`, `clippingToggleSendsProps`, `copyCutPasteSendCommands`, `blendDropdownAllModesEnabled` (choosing Multiply sends SetProps with `"blend":"Multiply"`), `backgroundTapOpensPaperColor`.
- [ ] **Step 2: Run** `scripts/gw :shared:desktopTest --tests '*Layers*'` → FAIL. **Step 3: Implement.** **Step 4: Run** → PASS; screenshot `layers-panel.png` reviewed against Fresco's documented structure. **Step 5: Commit** `feat(ui): Fresco layers panel, masks, clipping, groups, multi-select`.

### Task 7: Photoshop `.abr` brush import

**Files:** Create `brush/abr.rs`; Modify `brush/library.rs` (`load_abr`), `runtime/core.rs` (`ImportBrushes` accepts `.abr`), Kotlin pickers (accept `.abr`); Test `tests/abr.rs` with fixtures built in the test (synthetic ABR bytes).

**Interfaces — Produces:** `pub fn parse_abr(bytes: &[u8]) -> Result<Vec<AbrBrush>, AbrError>`; `pub struct AbrBrush { name: String, tip: Option<GrayImage>, preset: BrushPreset }`; `Library::load_abr(&mut self, path) -> Result<Vec<String>, String>` (returns added ids `abr.<file-stem>.<n>`, category = file stem); `ImportBrushes` with an `.abr` path copies it into the brushes dir and loads it; the library loads `*.abr` from the dir at start.

- Supported: v1/v2 (sampled + computed tips), v6–v10 (`8BIMsamp` tips with raw or RLE PackBits data, 8- and 16-bit; `8BIMdesc` brush descriptors: `Dmtr` diameter, `Spcn` spacing, `Angl`, `Rndn`, `Hrdn`, `szVr`/`angleDynamics`/`roundnessDynamics` jitter + control, `scatterDynamics`, `Txtr`/`textureDepth`, transfer `opVr`/`flVr`, `flipX`/`flipY`). Unknown keys are skipped; dual brush and colour dynamics beyond hue/sat/bright are ignored (logged once).
- [ ] **Step 1: Write failing tests** `parses_v2_computed_and_sampled_brushes`, `parses_v6_sampled_rle_tip_and_descriptor_values` (spacing 25% → 0.25, angle 30°, roundness 50%, size jitter 40% with pen pressure), `sixteen_bit_tips_downsample_to_8_bit`, `corrupt_file_returns_error_not_panic` (truncate the fixture at every 37th byte), `imported_abr_renders_preview`.
- [ ] **Step 2: Run** `cargo test -p pesto-engine --test abr` → FAIL. **Step 3: Implement.** **Step 4: Run** → PASS. **Step 5: Commit** `feat(engine): Photoshop .abr brush import`.

### Task 8: Phase 1 build and release

- [ ] **Step 1:** `cd engine; cargo test --workspace -- --test-threads=1` and `scripts/gw check` (then `:androidApp:assembleDebug` separately) → PASS.
- [ ] **Step 2:** Write `docs/checkpoints/phase-1.md` (what's new, what to check on the tablet).
- [ ] **Step 3:** `scripts/make-checkpoint.ps1 -Name phase-1 -Publish -NotesFile docs/checkpoints/phase-1.md`; send the APK to the owner.
- [ ] **Step 4: Commit** `chore: phase 1 build (layers like Fresco, .abr import)`.
