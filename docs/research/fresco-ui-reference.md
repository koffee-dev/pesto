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

## From Adobe's help screenshots (iPad 8.x, light theme; saved in `screens/web/`, git-ignored)

**Two layouts exist.** Windows 5.7 (the owner's install) puts tools in a left column on a dark
theme. Current iPad Fresco (8.x) puts tools in a horizontal row in the top bar (home | undo redo |
tools centred | share, settings, full-screen) on a light theme, with the tool-options strip
floating on the left edge. Fresco also has an Appearance setting (light / dark).

- **Brushes panel** (popover under the brush tool, drag handle on top): header "Brushes" + `...`
  (manage brushes); current-brush card (icon, name in blue, stroke preview, star). Left column:
  type dropdown (All / Pixel / Live / Vector / Library brushes), "Recent", section label
  "PIXEL BRUSHES", categories (Basic, Charcoal, Comics, Dry media, FX, Ink, Lettering, Marker,
  Mixer, Painting, Rakes, Sketching; selected = grey pill). Right column: "BASIC  8" header, then
  cards each with the brush name and a stroke preview. Footer "+ Add brushes". The 8.1 redesign
  adds Favorites (star, count) and Recent (clock, count) rows with counts and a segmented
  All / Pixel / Live / Vector filter.
- **Tool-option wells** (floating strip, drag handle): stacked pill wells, top half shows the value
  ("7px", "54%", "51%"), bottom half the icon (size = target, flow = half-filled circle,
  smoothing = wave); then Paint Inside and Brush settings icons. Pressing a well shows a vertical
  slider beside it plus a "Brush size [7]" box with a live size preview. Undo/redo can also live
  at the strip's bottom.
- **Colour panel** (popover): "Color" title; three accordion sections: Color Wheel (hue ring
  around an SB square, small fg/bg chips, opacity bar with checkerboard and "100%"), HSB Sliders
  (Hue / Saturation / Brightness rows with numeric fields and gradient tracks, `...` for RGB),
  Recent (`+` add swatch, then colour squares).
- **Home screen**: left nav (Home, Learn, Discover, What's New; FILES: Your files, Shared with you,
  Deleted; bottom: "+ Create new", "Import and open"). Main: "Start a new document" card with
  4 tiles (New drawing, Custom size, Start from your content, Follow a tutorial) on a painterly
  gradient; "Recent" grid of document cards (thumbnail on grey, name, date, `...`).
- **Help menu** (from settings gear > Help): Browse all tutorials, Take the tour | View gestures,
  Touch Shortcut, Keyboard shortcuts | Online help, Support forum, Suggest a feature.
- **Touch shortcut map** (dialog): columns TOOL / PRIMARY / SECONDARY; e.g. Pixel brush - Erase
  with brush - None; Live brush - Paint with clear color - None; Vector brush - Erase with brush -
  Trim Strokes.
- **Share menu**: Quick export; Share for collaboration (omit) | Export image (All image formats),
  Export motion (GIF, MP4, and more), Export timelapse | Photoshop / Illustrator / Premiere (omit).
- **Motion**: frame scrubber bar across the bottom, frame strip ("1/24", `+`), bar with Play all,
  Path, Settings.
- **Pixel brush settings** (iPad): preview pad, name + size, Blend mode dropdown, Pressure
  dynamics >, Velocity dynamics >, Stylus pressure button, reset.
- **Layer actions** (iPad 8.x): Add layer, Hide layer, Delete layer | Select multiple, Duplicate,
  Copy, Cut | Create empty mask, Mask layer contents, Lock layer | Convert to pixel layer,
  Merge down.
- **Precision panel** (grid icon, docked right): accordion Snapping, Grids, Create perspective
  grid, Symmetry (toggle; Reflective presets x7, Rotational presets x6 as icon tiles; Move guides
  toggle + reset), Drawing aids (toggle). Guides draw in teal.
- **Fill tool options**: a "Margin" well with numeric box (255) and vertical slider.
- **Touch Shortcut**: translucent circle (about 76 px) near the bottom-left of the canvas.

## App settings (structure from the install's views and help pages; no screenshot found)

General: Interface (tool controls left/right, appearance, East Asian type, auto colour palette),
Canvas, Brushes (brush preview indicator: off / outline / brush stamp), Quick export (file
format), Timelapse, Restore (reset learn content). Input: Stylus (pressure curve editor with
presets, nodes and a test pad; pen double-tap / button action), Touch (finger settings: draw vs
gestures only, Touch Shortcut on/off, two- and three-finger tap undo/redo, long-press eyedropper
+ duration, snap to shape, snapline). Account (local storage: clear brush cache), About, Help,
Experimental.

## Still to capture (Windows look)

Windows-specific visuals for: brush panel, colour panel, eraser / smudge / transform / type /
eyedropper option strips, add-layer and adjustment menus, gestures sheet, document settings
dropdown, app settings tabs, home screen and format picker. Structure is known for all of these;
only exact Windows styling is missing.
