# Fresco UI reference (Windows 5.7.1, captured 2026-11-29)

Measured from captures of Fresco on a 1920x1080 monitor at 100% scale (`screens/raw/`, crops in
`screens/`). Pixel values are Fresco's; Pesto converts 1 px here to 1 dp on Android, then checks
proportions on the MovinkPad (2200x1440, ~240 dpi).

## Colours (sampled)

| Role | Value |
|---|---|
| Top bar, left toolbar, right taskbar, tool-options strip | `#323232` (strip `#313131`) |
| Canvas surround / workspace | `#252525` |
| Popover / panel background | `#252525`-`#2C2C2C` with a 1 px `#3A3A3A` border, 4 px radius |
| Dropdown field | `#2F2F2F` |
| Zoom-percent chip | `#4A4A4A`, 2 px radius |
| Selected tool / primary button / selected row text | `#1473E6` (Spectrum blue) |
| Selected layer thumbnail border | 2 px `#1473E6`, light inner edge `#B5D3F7` |
| Icons | light grey `#D8D8D8`-`#E6E6E6`, 18-20 px line icons |
| Text | `#E6E6E6` primary, `#9A9A9A` secondary, Adobe Clean / Segoe-like sans |

## Editor layout (1920x1080 window)

- **Top bar** (y 28-76, 48 px): left `<` back-to-home (x 22). Centre: document title
  ("Untitled - November 29, 2026 8.33.49*", `*` = unsaved), a chevron that opens document
  settings, then a zoom chip ("39%"). Right, from x 1611: Undo, Redo, Help `?`, Invite/user
  (cloud: omit), Share/export, Settings gear, Full-screen arrows (x 1897).
- **Left toolbar** (x 0-48): tools at 48 px pitch from y 108. A small triangle at the bottom-right
  of an icon means it has a sub-menu (long-press or tap the selected tool). Order:
  1. Pixel brushes (selected: blue fill) 2. Live brushes 3. Vector brushes 4. Eraser
  5. Smudge 6. Move & transform 7. Selection (lasso) 8. Fill 9. Shapes / basic shapes
  10. Type `T` 11. Eyedropper 12. Place image 13. Colour chip (circle, blue ring).
- **Tool-options strip** (floating, x 58-98, from y 85, rounded, drag handle on top): brush
  colour chip, size value box ("6"), brush preview/flow square, smoothing `~`, Paint Inside,
  Brush settings. Contents change with the tool.
- **Right taskbar** (x 1874-1920): top group: Layers (stacked squares, selected = raised
  square `#3C3C3C`), Layer properties (sliders), Precision/grid, Comments (cloud: omit).
  Middle group (from y ~490): Add layer `+` (with sub-menu triangle), Visibility eye,
  Mask/clip, Adjustments (three circles), More `...` (layer actions). Bottom: Motion
  (character + play), Drawing aids / ruler (with triangle).
- **Layer thumbnails** float left of the taskbar (x 1777-1856): 62x62 checkerboard thumbnails
  stacked top = topmost layer; selected has a blue border; the background/paper layer shows a
  small image badge on its left edge.
- **Side panel** (Layer properties, Comments, Layers expanded): docks between the thumbnails and
  the taskbar, ~255 px wide, full height, `#252525`.

## Panels and menus captured

- **Layer actions** (`...`): title "Layer actions"; groups separated by dividers:
  Add layer, Show/Hide layer, Hide all other layers, Delete layer | Paste from clipboard,
  Select multiple, Duplicate layer, Copy layer, Cut layer | Lock layer | Convert to pixel layer,
  Merge down. Each row: 16 px icon + label, ~40 px row height.
- **Layer properties**: "Layer properties" title; thumbnail + layer name field; "Blend mode"
  dropdown (Normal); "Layer opacity" label with value right-aligned (100) and a slider below
  (round 16 px thumb, thin track).
- **Brush settings** (floating, draggable handle): "Brush settings" / "Try this brush" live
  preview pad; brush name ("Watercolor wash soft", "180 px") with `...`; Angle (0°),
  Spacing (8%), Scatter (0%) sliders with values right-aligned; rows with `>`: Shape dynamics,
  Pressure dynamics, Velocity dynamics; "Stylus pressure" button; reset icon at the bottom.
- **Selection tools** (sub-menu): Lasso, Magic wand, Paint selection, Rectangle, Ellipse,
  Polygon (with - / + sides stepper). Selected row = blue text + blue outline box.
- **Drawing aids** (ruler sub-menu, bottom right): Ruler, Circle, Square, Polygon (- / +).
- **Shapes panel** (floating): "Shapes"; "Learn to use shapes" card (dismissable); 2x2 grid of
  recent shapes (light grey tiles, selected = blue outline); "LIBRARY SHAPES" section
  (Comics, 20 >); `+` at bottom. Placed shape gets a cyan bounding box with 8 handles and a
  bottom action bar: Fill, Erase, Mask, Select.
- **Basic shapes coach-mark**: "Basic shapes / Looking for basic shapes? Long press the ruler
  icon to trace or fill circles, squares and polygons." + "OK" pill button.
- **Motion bar** (bottom centre when Motion is on): frame thumbnails, frame counter, `+`;
  below: Play all, Path, Settings. **Motion settings** popover: Frames/second (12) slider,
  Playback dropdown (Loop), Onion skin toggle, Frames (3) slider, Opacity (40%) slider,
  Document timeline toggle.
- **Paint inside toast**: blue pill "Paint inside on" / "Paint inside off" near the top right.
- **Hidden-layer warning toast**: blue "Cannot edit paths on a hidden layer".

## Still to capture

Brush panel (categories and brush list), colour panel (wheel/sliders/palettes), tool-options
popovers (size, flow, smoothing), eraser / smudge / transform / fill / type / eyedropper option
strips, add-layer sub-menu, adjustments menu, mask menu, Help menu and gestures / Touch Shortcut
maps, document settings dropdown, share/export, app settings tabs, home screen, new-document
format picker, Touch Shortcut circle (bottom left, appears when enabled), full-screen mode.
