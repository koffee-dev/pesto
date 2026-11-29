# Pesto — Project 2: Fresco UI (Windows layout) — Design

Date: 2026-11-29
Status: draft, awaiting approval

## 1. Intent

Replace Pesto's placeholder editor shell with a 1:1 recreation of Adobe Fresco's **Windows 5.7**
interface: the same layout, panels, menus, controls, spacing, colours, icons and behaviours, so that
someone who uses Fresco on Windows feels at home on the MovinkPad. The owner rejected anything that
reads as an "off brand" approximation and chose the Windows layout (left tool column, dark theme)
over the iPad 8.x layout.

The reference is `docs/research/fresco-ui-reference.md` plus the captures in
`docs/research/screens/` (Windows editor captures and crops; Adobe help screenshots in
`screens/web/`, which show the same panels in the iPad styling).

## 2. Goals, non-goals, anti-goals

### Goals
- Editor chrome identical to the Windows capture: top bar, left tool column with all 13 tools and
  sub-menu triangles, floating tool-options strip, right taskbar with its three groups, floating
  layer thumbnails, docked side panels, popovers, toasts.
- Every panel and menu documented in the reference, working for the features the engine has:
  brushes panel, tool-option wells with their popovers, brush settings (pixel brush sections that
  map to the engine's brush model), colour panel (wheel, HSB sliders, recent), layers (thumbnails,
  layer properties, layer actions), help menu, Touch Shortcut map, gestures sheet, keyboard
  shortcut map, share/export menu, document settings, app settings, home screen, format picker.
- Fresco behaviours: drag-to-adjust wells, tap-either-side and double-tap-reset sliders, numeric
  keypad entry, dockable/floating panels that remember their position, Touch Shortcut (hold =
  primary, outer ring = secondary, double-tap = lock), long-press eyedropper (engine colour pick),
  Paint Inside toast, hidden/locked-layer toasts, haptic ticks (Android vibrator) on snaps and
  Touch Shortcut state changes, hover brush-outline cursor.
- Dark theme by default; Light theme through Settings > General > Interface > Appearance (the same
  setting Fresco has).
- Debug tools (brush lab, pressure curve test pad, latency overlay, input recording, report export)
  live in Settings > Experimental, the tab Fresco itself has.

### Non-goals
- Cloud and Adobe-account features: comments, invite, share for collaboration, Creative Cloud
  libraries, Discover, Learn content, What's New feed, Shared with you, sign-in, Send to
  Photoshop/Illustrator/Premiere. Their buttons are omitted (the layout closes the gap the way
  Fresco does when a feature is unavailable), except where noted.
- Building the engine features of later projects (vector, live brushes, selection, transform,
  fill, shapes, text, liquify, motion, place image, precision tools). Their UI is built when their
  project is.
- Copying Adobe's image assets, icons or fonts.

### Anti-goals
- Anything that looks like a generic Material/Compose app: Material ripples, Material sliders,
  Material typography, default dialogs.
- Spacing, sizes or colours "close enough" instead of measured.
- Panels that exist visually but do nothing when the feature behind them exists in the engine.

## 3. Approaches considered

| Approach | Trade-off | Verdict |
|---|---|---|
| **Custom Compose component kit modelled on Fresco/Spectrum** (own sliders, wells, popovers, menus, toggles, dropdowns; no Material) | Most code, but every pixel and behaviour is ours to match | **Chosen** |
| Material 3 themed to Fresco colours | Fast, but Material's components, motion and metrics show through | Rejected (anti-goal) |
| Render the whole UI in the Rust/wgpu engine | One render path, but no text input, accessibility or IME without rebuilding them | Rejected |

## 4. Design

### 4.1 Visual system
- **Colours**: sampled values from the reference (chrome `#323232`, workspace `#252525`, panels
  `#252525`-`#2C2C2C` with `#3A3A3A` borders, accent `#1473E6`, zoom chip `#4A4A4A`, text
  `#E6E6E6` / `#9A9A9A`). A Light palette mirrors Fresco's light theme from the help screenshots.
- **Type**: Source Sans 3 (Adobe's open-source family, OFL) bundled as the app font; it is the
  closest free match to Adobe Clean. Sizes from the captures (panel titles 15-16 px semibold,
  rows 14 px, secondary 12 px).
- **Icons**: vector icons drawn for Pesto at Fresco's 18-20 px line style. Where Adobe's
  open-source Spectrum Workflow icon set (Apache-2.0) has the same glyph (undo, redo, help, share,
  settings, full screen, layers, eye, lock, trash, add, more, chevrons) Pesto uses it; Fresco-only
  glyphs (pixel/live/vector brush, smudge, fill, shapes, motion, touch shortcut) are redrawn to
  match. Nothing is copied from the Fresco install.
- **Units**: 1 px in the Windows captures = 1 dp. On the MovinkPad (density 1.5) the window is
  ~1467 x 960 dp, close to the 1920 x 1080 capture, so proportions carry over; panel positions
  are anchored to the same edges as Fresco.

### 4.2 Component kit (`ui/kit/`)
IconButton (selected = blue fill, sub-menu triangle), ToolColumn, OptionsStrip with Well, SliderRow
(label, value right-aligned, track, 16 px thumb, tap-side step, double-tap reset, tap value to
type), Toggle (Spectrum switch), Dropdown, Popover (arrow, 4 px radius, border, shadow), Menu with
icon rows and dividers, Accordion section, SegmentedControl, Toast (blue pill and dark pill
variants), NumericKeypad, FloatingPanel (drag handle; dock/float; remembers position per panel),
SidePanel (docked right, 255 dp), ColorWheel, HueRing+SBSquare, CheckerboardBar.

### 4.3 Screens and panels
- **Editor** exactly per the reference: top bar (back, title + `*` + chevron to document settings,
  zoom chip, undo, redo, help, share, settings, full screen; the cloud "invite" button omitted),
  left column (13 tools; unbuilt tools see 4.5), options strip per tool, right taskbar (Layers,
  Layer properties, Precision; Add layer, Visibility, Mask/clip, Adjustments, More; Motion and
  Drawing aids at the bottom; Comments omitted), layer thumbnails, Touch Shortcut circle.
- **Brushes panel** (Windows styling of the documented structure): current brush card, type
  dropdown, Recent/Favorites, categories, brush cards with live stroke previews rendered by the
  engine, Add brushes (imports `.pbrush`; `.abr` import arrives in project 7), manage brushes
  (show/hide, reorder favourites).
- **Brush settings**: preview pad ("Try this brush") that paints with the real engine, name/size,
  sliders and sub-pages for the engine's model (Hardness, Spacing, Angle, Roundness, Scatter, Blend
  mode, Shape/Pressure/Velocity dynamics, Texture, Color dynamics, Transfer), Stylus pressure,
  reset.
- **Colour panel**: accordion Color Wheel / HSB Sliders (`...` for RGB and hex) / Recent with `+`.
  Colour chip in the column and in the options strip open it.
- **Layers**: thumbnails with selection, visibility and mask badges, drag to reorder, long-press;
  Layer properties side panel (name, blend mode dropdown with Normal only enabled until project 5,
  opacity slider); Layer actions menu (entries whose engine support exists are active: Add, Show/
  Hide, Hide all other layers, Delete, Duplicate, Lock, Merge down, Clear; the rest appear in their
  project).
- **Home**: Fresco's home without cloud items: left nav (Home, Your files, Deleted), "Start a new
  document" tiles (New drawing, Custom size, Start from your content), Recent grid with `...` menu
  (rename, duplicate, export, delete), Create new / Import and open.
- **Format picker**: Fresco's presets from the install's `documentFormatPresets.json` values
  (sizes only), Recent/Saved/Custom sections.
- **Help menu**, **Touch Shortcut map**, **gestures sheet**, **keyboard shortcuts** dialogs.
- **Share menu**: Quick export, Export image (PNG/JPG/PSD later), Export motion/timelapse shown
  when their projects land.
- **Settings**: General (Interface: tool controls left/right, appearance; Brushes: preview
  indicator; Quick export format; Restore), Input (Stylus: pressure curve editor with presets and
  test pad, pen button action; Touch: draw with finger, Touch Shortcut, tap undo/redo, long-press
  eyedropper + duration, snap to shape), About, Experimental (debug tools).

### 4.4 Behaviours
Wells: vertical drag adjusts, tap opens slider popover with numeric box; sliders: tap either side
steps, double-tap thumb resets, tap value opens keypad. Panels: floating ones drag by the handle
and stay put across full-screen toggles. Touch Shortcut: hold = primary (brush: erase with the same
brush), drag to the outer ring = secondary, double-tap locks (centre turns blue), map per tool as
Fresco's. Long-press on canvas with a finger = eyedropper with loupe (needs an engine colour-pick
command, added here). Haptics: tick on Touch Shortcut state changes, rotation snap to 0°, layer
reorder drops. Hover: brush-outline cursor at the current size and zoom. Full screen hides all
chrome except the floating strip.

### 4.5 Tools whose engine feature doesn't exist yet
Their buttons stay in the column so the layout is exact. Tapping one shows Fresco's dark toast with
"<Tool> arrives in a later Pesto update" and keeps the current tool. *(Claude's call: keeps the
layout 1:1 without fake panels.)*

### 4.6 Engine additions needed by the UI
Colour pick at a canvas point (eyedropper), brush stroke preview rendering for brush cards and the
settings pad (offscreen render of a fixed stroke per preset), layer duplicate / merge down /
hide-others, document rename. Each is a small runtime command with tests.

### 4.7 Panels without a Windows capture *(Claude's call)*
The brushes panel, colour panel, non-brush option strips, add-layer/adjustment menus, document
settings, settings tabs, home screen and format picker have no Windows capture. They are built now
from the structure documented in the reference (Adobe's iPad screenshots and the install's view
names) rendered with the Windows visual system (dark tokens, Windows spacing and control styles seen
in the captured Windows panels). If the owner later captures the Windows versions, those panels are
adjusted to match; their screenshot goldens are approved by the owner's review, not by pixel diff.

### 4.8 Orientation and platforms *(Claude's call)*
Layout is anchored to edges exactly like Fresco (column left, taskbar right, top bar, thumbnails
right of centre), so it works in landscape and portrait without a separate layout. When height is
short (the MovinkPad landscape is ~120 dp shorter than the 1080 capture), the tool column scrolls
instead of compressing spacing, and floating panels clamp to the visible area. The UI is shared
Compose code: the Windows desktop build gets the same UI; platform differences (haptics, hover,
pen buttons, keyboard shortcuts) sit behind small platform hooks.

### 4.9 Delivery in stages *(Claude's call)*
1. Component kit + editor chrome (top bar, tool column, options strip with wells, right taskbar,
   layer thumbnails, toasts) -> **first tablet APK** with the drawing-core checklist (feel,
   latency, pressure) so device feedback starts early.
2. Brushes panel, brush settings, colour panel, layers (properties, actions).
3. Home, format picker, document settings, share menu, help/maps, settings incl. Experimental
   debug tools -> second APK.

## 5. Verification
- Every screen and panel has a headless screenshot test (Compose `ImageComposeScene` at 1920 x 1080,
  as already used for the editor shell) saved next to the matching Fresco crop; the review compares
  them side by side, and the screenshot doubles as a regression golden once approved.
- Interaction tests for the kit (slider stepping/reset, wells, popover dismissal, Touch Shortcut
  state machine).
- Emulator run of the full flow (home > new > draw > panels > settings > back).
- Owner checkpoint on the MovinkPad: the first APK goes out after this project, together with the
  drawing-core checkpoint list (feel, latency, pressure).

## 6. Decided by the owner
- Windows 5.7 layout and dark theme; light theme only as the Appearance option.
- 1:1 fidelity is the bar; cloud features excluded.

## 7. Claude's calls (correctable)
- Source Sans 3 as the font; Spectrum Workflow icons where they match, redrawn icons elsewhere.
- Unbuilt tools stay visible and toast (4.5).
- Debug tools under Settings > Experimental.
- Delivery in three stages, first tablet APK after stage 1 (4.9).
- Panels without Windows captures built from documented structure in Windows styling (4.7).
- Edge-anchored layout for both orientations; shared UI on desktop (4.8).
