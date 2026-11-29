# Pesto Fresco UI (Windows layout) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the placeholder editor shell with a 1:1 recreation of Fresco 5.7's Windows interface, delivered in three stages with tablet APKs after stages 1 and 3.

**Architecture:** A custom Compose component kit (`ui/kit`) built on a Fresco theme (`ui/theme`) and icon set (`ui/icons`); screens and panels compose the kit and talk to the engine only through `EditorState` / `EngineApi` commands. A few new engine commands (colour pick, brush previews, layer ops) back the panels. Platform differences sit behind small `expect` hooks.

**Tech Stack:** Kotlin + Compose Multiplatform 1.12 (commonMain UI, desktop + Android), Compose resources (fonts), compose ui-test (desktop), `ImageComposeScene` screenshot tests; Rust engine (`pesto-engine`) for new commands.

**Spec:** `docs/superpowers/specs/2026-11-29-pesto-fresco-ui-design.md`. Visual reference: `docs/research/fresco-ui-reference.md` and `docs/research/screens/` (Windows crops; Adobe help shots in `screens/web/`).

## Global Constraints

- Windows Fresco 5.7 layout; dark theme default; light theme only via Settings > General > Interface > Appearance.
- Colours: chrome `#323232`, options strip `#313131`, workspace `#252525`, panels `#252525`-`#2C2C2C` with 1 px `#3A3A3A` border and 4 px radius, dropdown field `#2F2F2F`, zoom chip `#4A4A4A`, accent `#1473E6`, text `#E6E6E6` / `#9A9A9A`.
- Metrics (1 capture px = 1 dp): top bar 48 dp; tool column 48 dp wide, tools at 48 dp pitch from y 108 (window) / 32 dp below the top bar; options strip 40 dp wide at x 58; right taskbar 46 dp; layer thumbnails 62 dp; side panel 255 dp; menu rows ~40 dp; slider thumb 16 dp.
- Font: Source Sans 3 (OFL) bundled; no Material typography, ripples, sliders, dialogs or switches anywhere in `ui/`.
- Icons: vector `ImageVector`s authored in the repo; Spectrum Workflow (Apache-2.0) shapes allowed; nothing copied from the Fresco install.
- Cloud features are omitted (comments, invite, collaboration, CC libraries, Discover, Learn, Shared with you, Send to Ps/Ai/Pr).
- Tools without engine support stay visible; tapping shows the dark toast "<Tool name> arrives in a later Pesto update" and keeps the current tool.
- Layout anchors to edges (column left, taskbar right, top bar, thumbnails left of the taskbar); works in landscape and portrait; tool column scrolls when short; floating panels clamp to the visible area.
- UI is shared commonMain code; Android/desktop differences only through `expect` hooks (`Haptics`, `PlatformSettingsStore`).
- Every screen/panel gets an `ImageComposeScene` screenshot at 1920x1080 dp-equivalent written to `app/shared/build/screenshots/<name>.png` and copied to `docs/checkpoints/ui/` when reviewed.

## Review Focus

1. **Popovers near an edge or in portrait** must stay fully on screen (shifted/clamped, arrow re-pointed). → `popoverClampsInsideWindow` in Task 2.
2. **Switching tool or brush mid-stroke** must not change the stroke in progress; the change applies to the next stroke. → `toolChangeDuringStrokeAppliesToNextStroke` in Task 4.
3. **Very long document names** ellipsize in the title without pushing any top-bar button off screen. → `longTitleEllipsizesAndKeepsButtons` in Task 4.
4. **Touch Shortcut held while the pen lifts and touches again**: the held state persists across pen strokes; releasing the finger mid-stroke changes only the next stroke. → `heldShortcutPersistsAcrossStrokes` in Task 3.
5. **Drawing while a transient popover is open** (brush panel, colour panel, menus) closes the popover; docked side panels stay open. → `canvasTouchClosesPopoversNotDockedPanels` in Task 4.

---

## File structure

```
app/shared/src/commonMain/kotlin/pesto/ui/
  theme/FrescoTheme.kt        FrescoPalette (Dark, Light), FrescoType, FrescoMetrics, LocalFresco, FrescoTheme {}
  icons/FrescoIcons.kt        object FrescoIcons { val PixelBrush: ImageVector ... }
  kit/                        IconButton, ToolButton (sub-menu triangle), Well, SliderRow, Toggle, Dropdown,
                              Popover, Menu (MenuItem, MenuDivider), Accordion, SegmentedControl, Toast/ToastHost,
                              NumericKeypad, FloatingPanel (+ PanelPositions), SidePanel
  editor/                     EditorScreen, TopBar, ToolColumn, OptionsStrip, Taskbar, LayerThumbnails,
                              TouchShortcut (composable), HoverCursor, Loupe
  panels/                     BrushesPanel, BrushSettingsPanel, ColorPanel, LayerPropertiesPanel, LayerActionsMenu,
                              HelpMenu, TouchShortcutMap, GesturesSheet, KeyboardShortcutsSheet, ShareMenu,
                              DocumentSettingsMenu
  home/                       HomeScreen, FormatPicker
  settings/                   SettingsScreen, GeneralTab, InputTab, AboutTab, ExperimentalTab, PressureCurveEditor
app/shared/src/commonMain/kotlin/pesto/state/
  Tools.kt                    enum class FrescoTool (13 tools, built flag, sub-menu flag, label)
  UiState.kt                  open popover/panel, full screen, toast queue, appearance
  TouchShortcutState.kt       state machine (Idle, Primary, Secondary, Locked) + per-tool action map
  EditorState.kt              (existing) + tool, unsaved flag, colour pick, recent colours, favourites
app/shared/src/commonMain/kotlin/pesto/platform/Haptics.kt          expect object Haptics { fun tick(); fun confirm() }
app/shared/src/commonMain/kotlin/pesto/platform/SettingsStore.kt    expect class PlatformSettingsStore
app/shared/src/commonMain/composeResources/font/SourceSans3-*.ttf
engine/pesto-engine/src/runtime/{commands.rs,core.rs}   new commands (Tasks 5, 7)
scripts/make-checkpoint.ps1, docs/checkpoints/checkpoint-1.md, checkpoint-2.md
```

---

## Stage 1 — kit and editor chrome

### Task 1: Fresco theme, font and icon set

**Files:** Create `ui/theme/FrescoTheme.kt`, `ui/icons/FrescoIcons.kt`, fonts under `composeResources/font/`; Modify `app/shared/build.gradle.kts` (compose resources, `compose.components.resources`, desktop `compose.uiTest`); Test `desktopTest/.../ui/ThemeTest.kt`, `desktopTest/.../ui/IconSheetScreenshot.kt`.

**Interfaces — Produces:** `data class FrescoPalette(chrome, strip, workspace, panel, panelBorder, field, chip, accent, text, textDim, icon, toastBlue, toastDark)`; `FrescoPalette.Dark`, `FrescoPalette.Light`; `object FrescoMetrics { val topBar = 48.dp; val column = 48.dp; val toolPitch = 48.dp; val strip = 40.dp; val taskbar = 46.dp; val thumb = 62.dp; val sidePanel = 255.dp; val menuRow = 40.dp; val radius = 4.dp }`; `@Composable fun FrescoTheme(dark: Boolean = true, content)`; `val LocalFresco`; `object FrescoIcons` with: Back, Undo, Redo, Help, Share, Settings, FullScreen, PixelBrush, LiveBrush, VectorBrush, Eraser, Smudge, MoveTransform, Lasso, Fill, Shapes, Type, Eyedropper, PlaceImage, Layers, LayerProperties, Precision, AddLayer, Eye, EyeOff, Mask, Adjustments, More, Motion, Ruler, PaintInside, BrushSettings, Smoothing, Size, Flow, Lock, Trash, Duplicate, Copy, Cut, Paste, SelectMultiple, HideOthers, ConvertPixel, MergeDown, Star, StarFilled, Recent, Chevron, ChevronDown, Close, Plus, Minus, Reset, Check, TouchShortcut, Gestures, Keyboard, Tutorials.

- [ ] **Step 1: Write failing tests** — `darkPaletteMatchesSampledFresco` (asserts every Global Constraints colour), `metricsMatchCaptures` (asserts the metric values), `iconSheetRendersEveryIcon` (renders all `FrescoIcons` in a grid via `ImageComposeScene`, asserts each cell has non-background pixels, writes `build/screenshots/icon-sheet.png`).
- [ ] **Step 2: Run** `scripts/gw :shared:desktopTest --tests 'pesto.ui.*Theme*' --tests 'pesto.ui.IconSheet*'` → FAIL (unresolved).
- [ ] **Step 3: Implement.** Download Source Sans 3 Regular/Semibold/Bold TTFs from the official adobe-fonts/source-sans GitHub release (verify the release SHA-256 from the GitHub API) into `composeResources/font/`; `FrescoType`: title 16 sp semibold, row 14 sp, label 13 sp, secondary 12 sp, value 12 sp. Icons drawn on a 20-unit grid, 1.5-unit strokes, rounded caps, matching the Windows crops in `docs/research/screens/left-toolbar-and-options.png`, `right-taskbar.png`, `layer-actions-menu.png`.
- [ ] **Step 4: Run** → PASS; review `icon-sheet.png` against the crops side by side and fix any glyph that reads differently.
- [ ] **Step 5: Commit** `feat(ui): Fresco theme, Source Sans 3 and icon set`.

### Task 2: Component kit

**Files:** Create `ui/kit/*.kt`; Test `desktopTest/.../ui/kit/KitTest.kt` (compose ui-test `runComposeUiTest`).

**Interfaces — Produces:** `ToolButton(icon, selected, hasSubmenu, onTap, onLongPress)`; `Well(valueText, icon, value: Float, range, default, onChange, onOpen)`; `SliderRow(label, value, range, step, default, format, onChange)`; `Toggle(checked, onChange)`; `Dropdown(options: List<String>, selected: Int, onSelect)`; `Popover(anchor: Rect, side: PopoverSide, onDismiss, content)`; `Menu(title: String?, content: MenuScope.() -> Unit)` with `item(icon, label, enabled, onClick)` and `divider()`; `Accordion(title, expanded, onToggle, trailing, content)`; `SegmentedControl(items, selected, onSelect)`; `ToastHost(state: ToastState)` with `ToastState.show(text, style = ToastStyle.Dark|Blue)`; `NumericKeypad(initial, range, onDone)`; `FloatingPanel(id, title, defaultOffset, positions: PanelPositions, onClose, content)`; `class PanelPositions { fun get(id): Offset?; fun set(id, Offset) }`; `SidePanel(title, content)`.

- [ ] **Step 1: Write failing tests** — `sliderTapRightOfThumbStepsUp` (value 50, step 1, tap right side → 51), `sliderDoubleTapThumbResets` (→ default), `sliderTapValueOpensKeypad`, `wellVerticalDragChangesValue` (drag up 40 dp at 2 dp/unit → +20), `wellTapOpensPopover`, `toggleFlips`, `dropdownSelects`, `popoverDismissesOnOutsideTap`, `popoverClampsInsideWindow` (Review Focus 1: anchor at x = window width - 10 → popover bounds inside window), `floatingPanelRemembersPosition` (drag handle 100 dp, remove + recreate → same offset), `toastAutoHidesAfter2500ms`, `keypadRejectsOutOfRange`.
- [ ] **Step 2: Run** → FAIL.
- [ ] **Step 3: Implement** with `Modifier.pointerInput` gestures only (no Material components). Popover: 4 dp radius, `#3A3A3A` border, 8 dp shadow, 8 dp arrow; clamping keeps 8 dp from window edges and moves the arrow to keep pointing at the anchor.
- [ ] **Step 4: Run** → PASS. Screenshot `kit-gallery.png` of every component in its states.
- [ ] **Step 5: Commit** `feat(ui): Fresco component kit`.

### Task 3: Touch Shortcut and haptics

**Files:** Create `state/TouchShortcutState.kt`, `editor/TouchShortcut.kt`, `platform/Haptics.kt` (+ android/desktop actuals); Modify `EditorState.kt` (current stroke tool resolution); Test `commonTest/.../state/TouchShortcutStateTest.kt`.

**Interfaces — Produces:** `enum class ShortcutMode { Idle, Primary, Secondary, Locked }`; `class TouchShortcutState(haptics: () -> Unit) { val mode; fun press(); fun dragTo(distanceFromCentreDp: Float); fun release(); fun doubleTap() }`; `fun shortcutAction(tool: FrescoTool, mode: ShortcutMode): ShortcutAction` with `enum class ShortcutAction { None, EraseWithBrush, PaintClearColor, TrimStrokes, Constrain, Nudge10px, AddToSelection, SubtractFromSelection }` per the Touch Shortcut map (Pixel: Erase with brush / None; Live: Paint with clear color / None; Vector: Erase with brush / Trim Strokes); `EditorState.effectiveEraser(): Boolean` = eraser tool OR (brush tool AND action == EraseWithBrush), read at stroke start; `expect object Haptics { fun tick(); fun confirm() }` (Android: `View.performHapticFeedback(CLOCK_TICK / CONFIRM)` via a registered view; desktop: no-op).

- [ ] **Step 1: Write failing tests** — `pressEntersPrimary`, `dragBeyondInnerRadiusEntersSecondary` (inner radius 28 dp), `releaseReturnsToIdle`, `doubleTapLocksAndDoubleTapUnlocks`, `everyModeChangeTicksHaptics`, `heldShortcutPersistsAcrossStrokes` (Review Focus 4: press → begin stroke A erases → end → begin stroke B still erases → release mid-stroke B → B keeps erasing, stroke C paints), `pixelBrushPrimaryErases`, `vectorSecondaryTrims`.
- [ ] **Step 2: Run** `scripts/gw :shared:desktopTest --tests '*TouchShortcut*'` → FAIL.
- [ ] **Step 3: Implement**; composable: 76 dp translucent circle (white 20% fill, 1.5 dp white 70% ring), inner dot turns `#1473E6` when Locked, draggable to reposition (position saved in `PanelPositions`), bottom-left default 40 dp from the canvas edges.
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Commit** `feat(ui): Touch Shortcut state machine and haptics`.

### Task 4: Editor chrome

**Files:** Create `state/Tools.kt`, `state/UiState.kt`, `editor/{EditorScreen,TopBar,ToolColumn,OptionsStrip,Taskbar,LayerThumbnails,HoverCursor}.kt`; Delete old `ui/EditorScreen.kt`, `ui/Controls.kt`, `ui/Icons.kt`, `ui/Theme.kt`, `ui/ColorPicker.kt`; Modify `ui/App.kt`, `state/EditorState.kt` (unsaved flag: true after any UndoState change or stroke, false on Saved/DocumentOpened), `canvas/CanvasController.kt` (hover position callback); Test `desktopTest/.../ui/editor/EditorChromeTest.kt`, `EditorScreenshotTest.kt` (rewrite).

**Interfaces — Produces:** `enum class FrescoTool(label, icon, hasSubmenu, built)`: PixelBrush("Pixel brushes", sub, built), LiveBrush("Live brushes", sub, false), VectorBrush("Vector brushes", sub, false), Eraser(sub, built), Smudge(sub, false), MoveTransform(sub, false), Selection("Selection tools", sub, false), Fill(false), Shapes(sub, false), Type(false), Eyedropper(built), PlaceImage(false), Color (colour chip; built); `class UiState { var popover: Popover?; var sidePanel: SidePanel?; var fullScreen; val toasts: ToastState; val positions: PanelPositions; var dark }` with `enum class Popover { Brushes, BrushSettings, Color, SizeWell, FlowWell, SmoothingWell, LayerActions, AddLayer, Help, Share, DocumentSettings }`, `enum class SidePanel { Layers, LayerProperties, Precision }`; `@Composable fun EditorScreen(state: EditorState, ui: UiState, documentName: String, onHome, onSettings, canvas: @Composable (Modifier) -> Unit)`.

- [ ] **Step 1: Write failing tests** — `toolColumnShowsThirteenToolsInFrescoOrder`, `unbuiltToolShowsToastAndKeepsTool` ("Live brushes arrives in a later Pesto update"), `tappingSelectedBrushToolOpensBrushesPopover`, `undoDisabledWithoutHistory`, `titleShowsAsteriskWhenUnsaved`, `longTitleEllipsizesAndKeepsButtons` (Review Focus 3: 200-char name, all right-side buttons have non-zero visible bounds), `toolChangeDuringStrokeAppliesToNextStroke` (Review Focus 2: engine fake sees SetEraser only after StrokeEnd), `canvasTouchClosesPopoversNotDockedPanels` (Review Focus 5), `fullScreenHidesChromeButKeepsStrip`, `portraitLayoutKeepsAllChromeOnScreen` (1080x1920), `layerThumbnailTapSelectsLayer`, `paintInsideToggleShowsBlueToast` ("Paint inside on" / "Paint inside off"), `strokeOnHiddenLayerShowsToastAndDoesNotPaint`, `strokeOnLockedLayerShowsToast`, `rotationSnapToZeroTicksHaptics`.
- [ ] **Step 2: Run** → FAIL.
- [ ] **Step 3: Implement** to the Global Constraints metrics and the reference (top bar: back x 22, title centred with chevron and zoom chip "NN%" from `view.zoom`, right group Undo 1611/Redo/Help/Share/Settings/FullScreen 1897 with 47 dp pitch; taskbar groups: top [Layers, LayerProperties, Precision], middle from y 490 [AddLayer(sub), Eye, Mask, Adjustments, More], bottom [Motion, Ruler(sub)]; unbuilt taskbar entries (Precision, Mask, Adjustments, Motion, Ruler) toast like tools). Tool changes queue in `EditorState` and apply on the next `StrokePhase.Down`. Hover cursor: 1 dp white/black double circle at brush size x zoom.
- [ ] **Step 4: Run** → PASS; `editor-chrome.png` at 1920x1080 reviewed side by side with `docs/research/screens/fresco-editor-windows.png`; fix every visible difference in position, size, colour or icon.
- [ ] **Step 5: Commit** `feat(ui): Fresco Windows editor chrome`.

### Task 5: Eyedropper (engine colour pick, long-press loupe)

**Files:** Modify `engine/.../runtime/{commands.rs,core.rs}`; Create `editor/Loupe.kt`; Modify `canvas/CanvasController.kt`, `input/GestureClassifier.kt` (long-press action), `EngineEvents.kt`, `Commands.kt`; Test `engine/.../tests/engine_runtime.rs`, `commonTest/.../GestureClassifierTest.kt`, `desktopTest/.../EyedropperTest.kt`.

**Interfaces — Produces:** `Command::PickColor { pos: Vec2, sample_all_layers: bool }` → `Event::ColorPicked([f32;4])` (straight RGBA of the composite over the paper, or the active layer); `GestureAction.LongPress(x, y)` after `longPressMs` (default 500, from settings) with < 10 dp movement and finger drawing off; `Commands.pickColor(x, y)`; `EditorState.onEvent(ColorPicked)` sets colour and pushes recent colours.

- [ ] **Step 1: Write failing tests** — engine `pick_color_returns_composite_pixel` (paint red at 50,50 → ColorPicked ≈ [1,0,0,1]); `pick_color_outside_canvas_returns_paper`; classifier `fingerLongPressEmitsLongPress`, `movingFingerCancelsLongPress`; UI `longPressPicksColorAndShowsLoupe`, `eyedropperToolTapPicks`.
- [ ] **Step 2: Run** → FAIL.
- [ ] **Step 3: Implement**; loupe: 96 dp ring, upper half new colour, lower half previous colour, follows the finger 120 dp above it.
- [ ] **Step 4: Run** → PASS (`cargo test -p pesto-engine --test engine_runtime`, `scripts/gw :shared:desktopTest`).
- [ ] **Step 5: Commit** `feat: eyedropper with long-press loupe`.

### Task 6: Stage-1 tablet checkpoint

**Files:** Create `settings/ExperimentalTab.kt` (latency overlay toggle, draw-with-finger, record input start/stop, export report), a minimal `settings/SettingsScreen.kt` shell holding only the Experimental tab, `scripts/make-checkpoint.ps1`, `docs/checkpoints/checkpoint-1.md`; Modify `docs/device-checks.md`, `PestoActivity.kt` (report sharing via `FileProvider`), `androidApp` manifest + `res/xml/file_paths.xml`; Test `desktopTest/.../ExperimentalTabTest.kt`.

**Interfaces — Consumes:** `FrameStatsWindow`, `ReportExporter` (existing), `Commands.startRecording/stopRecording`.

- [ ] **Step 1: Write failing tests** — `latencyOverlayShowsP50AndP95`, `recordingToggleSendsStartThenStopWithPath`, `exportReportCallsHostWithZip`.
- [ ] **Step 2: Run** → FAIL.
- [ ] **Step 3: Implement**; `make-checkpoint.ps1 -Name checkpoint-1` builds the release-optimised debug-signed arm64 APK into `dist/` and prints SHA-256; checklist = drawing-core plan Task 17 Step 2 items plus a UI pass (every chrome button, Touch Shortcut, long-press eyedropper, haptics felt).
- [ ] **Step 4: Run** all suites (`cd engine; cargo test --workspace`, `scripts/gw check :androidApp:assembleDebug`) → PASS; emulator (`-gpu host`) smoke run with screenshots; build the checkpoint APK.
- [ ] **Step 5: Commit** `chore: checkpoint 1 (drawing core + Fresco chrome)`; send the APK and checklist to the owner.

## Stage 2 — brush, colour and layer panels

### Task 7: Engine support for panels

**Files:** Modify `runtime/{commands.rs,core.rs}`, `doc/{document.rs,undo.rs}`; Test `tests/engine_runtime.rs`, `tests/undo.rs`.

**Interfaces — Produces:** `Command::RenderBrushPreview { id: String, width: u32, height: u32, size_px: f32, color: [f32;4] }` → `Event::BrushPreview { id, png }` (fixed S-curve with pressure 0.2→1→0.2, rendered offscreen, transparent background); `LayerCommand::Duplicate { id }`, `LayerCommand::MergeDown { id }`, `LayerCommand::HideOthers { id }` (toggles: if all others hidden, shows all) — each undoable and journaled; `Command::RenameDocument(String)` (renames file + journal, emits DocumentOpened with new path).

- [ ] **Step 1: Write failing tests** — `brush_preview_png_has_stroke_pixels`, `duplicate_layer_copies_pixels_and_props_and_undoes`, `merge_down_combines_with_opacity_and_undoes`, `hide_others_toggles`, `rename_document_moves_file_and_journal`.
- [ ] **Step 2: Run** → FAIL. **Step 3: Implement** (merge down composites the upper layer onto the lower with its opacity via the merge pipeline's Normal mode). **Step 4: Run** → PASS. **Step 5: Commit** `feat(engine): brush previews, duplicate/merge/hide-others, rename`.

### Task 8: Brushes panel

**Files:** Create `panels/BrushesPanel.kt`; Modify `EditorState.kt` (favourites, recents (last 10), hidden brushes, per-category last brush; persisted via `PlatformSettingsStore`), `Commands.kt`, `EngineEvents.kt`; Test `desktopTest/.../BrushesPanelTest.kt`.

**Interfaces — Consumes:** `Event::BrushPreview`, `Event::Brushes`.

- [ ] **Step 1: Write failing tests** — `showsCurrentBrushCardWithStar`, `typeDropdownFiltersPixelBrushes`, `categorySelectionListsItsBrushesWithCount`, `tappingBrushSelectsAndClosesPanel`, `starTogglesFavouriteAndFavouritesSectionCount`, `recentListsLastUsedFirst`, `manageBrushesHidesCategoryButKeepsOne`, `addBrushesImportsPbrush`.
- [ ] **Step 2: Run** → FAIL. **Step 3: Implement** per reference ("Brushes" + `...`; current brush card; left column dropdown (All / Pixel brushes) + Recent + Favorites + "PIXEL BRUSHES" categories; right column "CATEGORY  N" + brush cards with engine previews; "+ Add brushes" footer; popover anchored to the brush tool, 640 x 760 dp). **Step 4: Run** → PASS; screenshot `brushes-panel.png` reviewed against `screens/web/pixel-brush-settings-1.jpg` structure in Windows styling. **Step 5: Commit** `feat(ui): brushes panel`.

### Task 9: Brush settings panel

**Files:** Create `panels/BrushSettingsPanel.kt`; Test `desktopTest/.../BrushSettingsPanelTest.kt`.

**Interfaces — Consumes:** `Commands.requestBrushPreset`, `Commands.upsertBrush`, `EngineEvent.BrushPreset`; the preview pad is a second `CanvasHost` on a scratch engine document (`NewDocument` in the cache dir, cleared by the reset arrow).

- [ ] **Step 1: Write failing tests** — `headerShowsNameAndSize`, `angleSpacingScatterSlidersEditPreset` (spacing 8% → JSON `spacing` 0.08), `subPageShapeDynamicsEditsJitterControls`, `tryThisBrushPadPaints`, `resetRestoresLibraryPreset`, `stylusPressureOpensCurveEditor`.
- [ ] **Step 2: Run** → FAIL. **Step 3: Implement** per `screens/brush-settings-watercolor.png` (floating, drag handle, "Brush settings / Try this brush", pad, name + px + `...`, Angle/Spacing/Scatter sliders, rows Shape dynamics / Pressure dynamics / Velocity dynamics / Texture / Color dynamics / Transfer with `>` sub-pages, "Stylus pressure" button, reset icon). **Step 4: Run** → PASS; screenshot vs the crop. **Step 5: Commit** `feat(ui): brush settings panel`.

### Task 10: Colour panel

**Files:** Create `panels/ColorPanel.kt`, `ui/kit/ColorWheel.kt`; Modify `EditorState.kt` (recent colours ≤ 18, saved swatches); Test `desktopTest/.../ColorPanelTest.kt`.

- [ ] **Step 1: Write failing tests** — `wheelHueDragChangesHue`, `squareDragChangesSaturationAndBrightness`, `opacityBarSetsAlpha`, `hsbSlidersAndFieldsRoundTrip`, `moreMenuSwitchesToRgbAndHex` (hex "#1473E6" → rgb), `plusAddsCurrentColourToRecent`, `accordionKeepsOneOrMoreSectionsOpen`.
- [ ] **Step 2: Run** → FAIL. **Step 3: Implement** per `screens/web/Fresco-Color-Panel-Help.jpg` structure in Windows styling (accordion Color Wheel / HSB Sliders / Recent; hue ring + SB square; checkerboard opacity bar with "100%"). **Step 4: Run** → PASS; screenshot. **Step 5: Commit** `feat(ui): colour panel`.

### Task 11: Layers (thumbnails, properties, actions)

**Files:** Create `panels/{LayerPropertiesPanel,LayerActionsMenu}.kt`; Modify `editor/LayerThumbnails.kt`, `editor/Taskbar.kt`; Test `desktopTest/.../LayersUiTest.kt`.

- [ ] **Step 1: Write failing tests** — `thumbnailLongPressDragReorders` (sends Move with the target index and ticks haptics on drop), `hiddenLayerShowsEyeOffBadge`, `propertiesNameEditRenames`, `opacitySliderSendsPropsOnRelease`, `blendModeDropdownShowsOnlyNormalEnabled`, `layerActionsMenuMatchesFrescoOrder` (Add layer, Show/Hide layer, Hide all other layers, Delete layer | Paste from clipboard, Select multiple, Duplicate layer, Copy layer, Cut layer | Lock layer | Convert to pixel layer, Merge down — entries without engine support disabled), `duplicateMergeHideOthersSendCommands`.
- [ ] **Step 2: Run** → FAIL. **Step 3: Implement** per `screens/layer-actions-menu.png`, `layer-properties.png`. **Step 4: Run** → PASS; screenshots vs crops. **Step 5: Commit** `feat(ui): layers thumbnails, properties and actions`.

## Stage 3 — home, settings, help, share

### Task 12: Home screen and format picker

**Files:** Create `home/{HomeScreen,FormatPicker}.kt`; Modify `docs/DocumentStore.kt` (rename, duplicate, move to `Deleted/`, restore, purge after 30 days), `ui/App.kt`; Delete `ui/DocumentListScreen.kt`; Test `desktopTest/.../HomeTest.kt`, `desktopTest/.../DocumentStoreTest.kt`.

- [ ] **Step 1: Write failing tests** — store: `deleteMovesToDeletedAndRestoreBringsBack`, `purgeRemovesOlderThan30Days`, `duplicateCopiesFileWithCopySuffix`; UI: `homeShowsStartTilesAndRecentGrid`, `newDrawingUsesScreenSize`, `customSizeOpensFormatPicker`, `formatPickerListsFrescoPresets` (Letter 2550x3300, A4 2480x3508, Comic Book 6.625x10.125 in @600 capped to 8192 px, Tabloid, Poster, A3, A2, postcards), `docMoreMenuHasRenameDuplicateExportDelete`, `importAndOpenCreatesDocFromImage`.
- [ ] **Step 2: Run** → FAIL. **Step 3: Implement** per `screens/web/home-screen-panel.jpg` structure minus cloud items, Windows dark styling. **Step 4: Run** → PASS; screenshots. **Step 5: Commit** `feat(ui): home screen and format picker`.

### Task 13: Document settings, share, help and maps

**Files:** Create `panels/{DocumentSettingsMenu,ShareMenu,HelpMenu,TouchShortcutMap,GesturesSheet,KeyboardShortcutsSheet}.kt`; Test `desktopTest/.../MenusTest.kt`.

- [ ] **Step 1: Write failing tests** — `documentSettingsRenamesAndSetsRotationSnap`, `documentSettingsFlipAndRotateCanvas`, `documentSettingsTogglesTouchShortcut`, `shareQuickExportWritesConfiguredFormat`, `exportImageOffersPngJpgQuality`, `helpMenuEntriesInFrescoOrder` (View gestures, Touch Shortcut, Keyboard shortcuts; tutorials/online/forum entries omitted), `touchShortcutMapRowsMatchFresco`, `keyboardShortcutsSheetListsShortcutMap`.
- [ ] **Step 2: Run** → FAIL. **Step 3: Implement.** **Step 4: Run** → PASS; screenshots. **Step 5: Commit** `feat(ui): document settings, share, help and shortcut maps`.

### Task 14: Settings

**Files:** Create `settings/{GeneralTab,InputTab,AboutTab,PressureCurveEditor}.kt`, `platform/SettingsStore.kt` (+ actuals: Android SharedPreferences, desktop `java.util.prefs`); Modify `settings/SettingsScreen.kt`, `ExperimentalTab.kt` (brush lab), `ui/App.kt` (apply settings on start); Test `desktopTest/.../SettingsTest.kt`.

- [ ] **Step 1: Write failing tests** — `appearanceSwitchesToLightPalette`, `toolControlsRightMirrorsColumnAndStrip`, `brushPreviewIndicatorOptions`, `pressureCurvePresetsAndNodeDragSendCurve`, `pressureCurvePersistsAcrossRestart`, `penButtonActionOptions` (none / eraser / eyedropper / undo), `fingerDrawingTapUndoLongPressDurationSnapToShapeApply`, `brushLabEditsLivePreset`.
- [ ] **Step 2: Run** → FAIL. **Step 3: Implement** (General / Input / About / Experimental per the reference's App settings section). **Step 4: Run** → PASS; screenshots. **Step 5: Commit** `feat(ui): app settings`.

### Task 15: Stage-3 checkpoint and review

**Files:** Create `docs/checkpoints/checkpoint-2.md`; Modify `docs/device-checks.md`.

- [ ] **Step 1:** Full suites (`cargo test --workspace`, `scripts/gw check :androidApp:assembleDebug`) → PASS.
- [ ] **Step 2:** Emulator walk-through of every screen; screenshots into `docs/checkpoints/ui/`.
- [ ] **Step 3:** `make-checkpoint.ps1 -Name checkpoint-2`; checklist for the owner.
- [ ] **Step 4: Commit** `chore: checkpoint 2 (Fresco UI complete)`.
