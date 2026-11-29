# Fresco feature inventory (research notes for Pesto)

Sources: the installed Fresco 5.7.1 package on this PC (file and folder names, view names, JSON
config) and Adobe's Fresco help pages read on 2026-11-29. All text below is paraphrased notes, not
copied documentation. Adobe's own assets (brush .abr files, icons, fonts, videos) are reference only
and are not to be copied into Pesto.

## 1. What the install tells us

- Windows build is WinUI 3 / C# (`Fresco.dll`) on top of a native C++ core codenamed **Gemini**
  (`gemini_ui.dll`, `gemini_core_resources`, `gemini_uwp_bridge`). Photoshop engine pieces ship too
  (`AGM`, `CoolType`, `BIB`, `ACE` color engine with ICC profiles), which is how PSD/ABR fidelity works.
- Oil brush tips are plain PNG bristle maps (`Assets/OilAssets`: round, flat, filbert, detail,
  glaze, blocky, slab + a canvas texture). Live oil = height-map/impasto sim driven by a bristle tip.
- Pixel brushes are stored as Photoshop `.abr` files (170 built-in) with a side table
  `auxiliaryData.json` (per-brush smudge spacing, e.g. 0.01–0.06). So the pixel engine **is** a
  Photoshop-style stamp engine; Pesto should be too, and can import user-owned `.abr` files.
- Built-in pixel categories (internal ids): BASIC, SKETCHING, DRY_MEDIA, FRESCO_CHARCOALS, INK,
  COMICS, LETTERING, PAINTING, MIXER_BRUSHES, RAKES, FX, JAPAN, ERASERS (+ MARKER listed in docs).
  Multicolor brushes (16, e.g. rainbow string, ivy, tree bark) ship separately as DCX zips.
- Basic shapes: circle, square, polygon 3–8, banner, comic bubble, flourish, flower (SVG).
- Document presets live in `documentFormatPresets.json`: print (Letter, postcards, Comic Book
  6.625x10.125in @600ppi, A4/A3/A2, Tabloid, Poster 18x24…) and digital groups, plus custom/saved/recent.
- `pie-resources/Default Patterns.pat` → pattern support exists in the engine.
- UI module map (from compiled view names) — every one of these is a surface Pesto needs:
  - Home/gallery: new-document tiles, format picker (Recent / Saved / Digital / Print / Custom size),
    document browser with sort, rename, batch top/bottom bars, learn/tutorial browser.
  - Editor chrome: TopBar, ToolBar (left, movable to right), ToolBar option area (brush size / flow /
    smoothing widgets, stamp preview), TaskBar (right, layer stack + actions), BottomHud,
    QuickActionsBar, rotation HUD (angle readout), toast view, numeric keypad popup.
  - Panels can **dock or float** (DockingAndFloatingPanels).
  - Brush panel: brush list, selected-brush header, footer (+ add brushes), manage/move/duplicate,
    import options. Brush settings sections: Pressure dynamics, Velocity dynamics, Shape dynamics,
    Live shape dynamics, PS Color dynamics, PS Mixer, PS Scattering, PS Shape dynamics, PS Transfer,
    blend mode, live stroke preview, pressure-curve editor.
  - Color panel: accordion with Color wheel, Color picker (square + sliders), Palettes; circular
    slider, opacity slider, color history, color-space toggle.
  - Layers: stack view with thumbnails, count badge (multi-select), pagination dots, properties panel
    (Blending options, Mask properties, Adjustment properties, Motion effects), layer actions view,
    "add appearances" list (adjustment layers).
  - Tools: eyedropper (with colour preview loupe), nudge tool, touch modifier (Touch Shortcut),
    selection tools + popup, lasso bar, selection bar "more options", fill options, paint-inside
    options, liquify toolbar/options, transform toolbar.
  - Precision panel: Guides (grids), Perspective capture, Snapping, Symmetry; overlay grid.
  - Shapes panel + shapes HUD bar, stencil/drawing-aid options with polygon counter.
  - Motion: document timeline, frames stack, motion bar settings, motion-path transform dialog.
  - Text: properties view, font browser.
  - Share/export page: Export as, Motion export, Timelapse export.
  - Help: gestures help sheet, touch-shortcut map, keyboard-shortcut map.
  - App settings: General (Interface, Canvas, Brushes, Quick export, Restore, Timelapse),
    Input (Surface pen + pressure-curve editor, Touch), Account (local storage…), About, Help,
    Experimental.
- Tutorial video names reveal small features worth matching: brush **Reload**, oil **thickness**,
  watercolor **water flow**, drawing aids (straight lines, outline aid), touch shortcut actions,
  full-screen, layer group/reorder, masks, capture shapes (select / move / stamp / erase / fill-mask).

## 2. Layer model

- Layer kinds: **Pixel**, **Vector**, **Live** (watercolor / oil — pixel-based but simulated; paint
  stays wet forever, even after reopen), **Group**, **Adjustment** (Brightness/Contrast,
  Hue/Saturation with per-colour-range, Color Balance with shadows/mids/highlights), **Text**,
  shape layers (basic shapes = their own vector layer).
- Fresco auto-routes strokes: drawing with a vector brush on a pixel layer (or vice versa) creates a
  new layer of the right kind automatically. Thumbnail badge shows the kind.
- Layer actions: add, hide/show, delete, duplicate, copy/paste, merge down (irreversible except undo),
  clear (hidden when locked/hidden), lock, group (or long-press-drag one layer onto another),
  convert vector→pixel, set as reference (fill/paint-inside use reference boundaries), hide/show all
  other layers (double-tap layer while secondary Touch Shortcut held), select multiple (count badge;
  then move/duplicate/copy/merge/lock/delete/transform all at once), create mask / empty mask,
  invert mask, link/unlink mask, clipping mask, load as selection, transform.
- Layer properties: opacity, full Photoshop blend-mode list.
- Masks: black dot on thumbnail shows mask; swipe on thumbnail to switch between layer and mask
  editing; paint with Reveal/Hide.
- Reorder: long-press then drag.

## 3. Brushes (core priority)

### Common tool options (left toolbar, under the tools)
- Brush size, Flow, Smoothing as **vertical drag-to-adjust** controls; tap the value to type an
  exact number. Paint-inside toggle and Brush-settings button in the same area.
- Sliders everywhere: tap either side of the thumb to step, double-tap thumb to reset to default,
  tap to open numeric keypad.
- Optional brush **stamp preview** (off by default; settings: Brushes → preview indicator = Brush
  stamp) shows the tip on touch-down.

### Pixel brushes (Photoshop-style stamp engine)
- Settings: Hardness, Spacing, Angle, Roundness, Blend mode, Scattering (both axes, count, jitter),
  Shape dynamics (size/angle/roundness jitter + control source: off/fade/pressure/tilt/rotation/roll),
  Transfer (opacity/flow jitter + control), Color dynamics (fg/bg mix control, hue/sat/brightness
  jitter, purity −100..100, apply per tip), Texture (pattern), Mixer settings for mixer brushes
  (Wet, Load, Mix, Flow, sample all layers, clean/load after stroke), smudge spacing.
- Live preview pad in the settings panel; reset-to-default button.
- Mixer brushes mix colour on canvas and on the brush.
- Smudge tool can use any pixel brush as tip; has Strength.
- Brush management: favourites (star), reorder favourites by drag, Recent, hide brushes/categories
  (at least one must stay visible), import `.abr`, "last used brush per collection" memory.

### Live brushes
- Watercolor: Round Detail, Wash Soft, Wash Flat, Wet Spatter. Settings: size, **Flow** (pigment
  load), **Water flow** (spread/mixing). Painting with colour opacity 0% = blend with water only.
  Colour blooms into neighbouring wet areas; paper texture shows.
- Oil: Flat, Round, Filbert, Detail, Glaze, Chunky (blocky), Short (slab). Settings: size, Flow,
  **Paint mix** (how much new colour dominates at stroke start before mixing with wet paint),
  **Reload color** (only matters when painting over existing wet oil with mixing), thickness/impasto
  shown with lighting.
- Live layers never dry on their own; there's an explicit action to dry/convert them to pixel.

### Vector brushes
- Basic: Round, Taper, Flat, Chisel, Terminal, Begin taper, End taper, Velocity taper.
  Jitter: light/medium/heavy. Manga: G-pen, Mapping pen, Drawing pen. Outline family: light/medium/
  heavy outline, pressure outlines, begin/end taper outline, jitter outlines, chisel fixed/tilt/
  pressure outline.
- Settings: Roundness (0–100%), Angle, Begin taper / End taper (0–100%), Shape dynamics (outline
  thickness, size jitter, jitter distance), Pressure dynamics, Velocity dynamics, Tilt & rotation toggle.
- Strokes are editable paths; output is resolution independent (exports to Illustrator-style vector).
- **Vector trimmer**: with the secondary Touch Shortcut held, swipe across a vector segment to cut it
  at intersections; scribble over it ~3 times to delete the whole stroke (applied on lift).
- Vector eraser removes geometry (not pixels).

### Pressure
- One global pressure curve (App settings → Input → Adjust stylus pressure): presets + draggable
  nodes, with a test pad to try it. Applies to every brush.

## 4. Tools (left toolbar)

Brushes panel button, Eraser (double-tap → eraser brush list; pixel vs vector eraser follows layer),
Smudge, Move & Transform (Scale / Perspective / Distort / free; flip H/V; Done/Cancel; nudge pad
with 8 directions, 1px per tap and 10px with Touch Shortcut held; multi-layer transform), Liquify
(Warp, Reconstruct, Smooth, Twirl (both directions), Pucker, Bloat, Push; options size, density,
pressure, rate), Selection (Lasso freehand/polygon, Magic wand with Color margin + Contiguous,
selection brush; selection bar: Transform selection, Erase, Fill, Mask, Copy/Paste, Invert,
Deselect, more options), Fill (Color margin tolerance, Contiguous, Preserve transparency/recolor,
vector or pixel fill, fill inside drawing aids/shapes), Eyedropper (loupe preview; multicolour
sampler), Shapes (basic shapes as vector layers; recent shapes; libraries), Type (horizontal;
font, style, size, leading, tracking, all/small caps, align), Place image (photos, files, elements),
Pose tool (drag strokes with an organic falloff; pin/unpin), Color chip (opens Color panel; can be
**dragged onto the canvas to fill** — drag-and-drop fill).

Global keyboard shortcuts (Windows build): Ctrl+Z / Ctrl+Shift+Z undo/redo, Ctrl+D deselect,
Ctrl+Shift+I invert selection, Ctrl+Shift+H home, Alt+Shift+S export, Ctrl+Shift+S quick export,
P pixel, H live, V vector, B last brush, E eraser, Ctrl+T transform, L lasso, W wand, I eyedropper,
G fill, F6 colour panel, Ctrl+N new layer, Ctrl+Shift+Del clear layer, Ctrl+, hide layer, Ctrl+L lock,
Alt+[ / Alt+] previous/next layer, arrows nudge 1px, Shift+arrows 10px, Ctrl+Shift+arrows rotate,
Ctrl+± zoom, Space pan, R rotate canvas, Shift+F full screen, Shift+H / Shift+V flip canvas.

## 5. Gestures, Touch Shortcut, haptics

- Two-finger tap = undo, three-finger tap = redo (can be disabled in Input → Touch). Holding the
  undo tap repeats undo (rapid undo) — to verify in app.
- Pinch zoom, two-finger rotate (with rotation snapping, angle configurable in document settings),
  pan; quick pinch-out/in to fit canvas — to verify in app.
- Long-press on canvas with a finger = eyedropper (toggle + duration slider in Input → Touch).
- Finger drawing can be disabled (stylus-only), palm rejection.
- **Touch Shortcut** (circle, bottom-left, draggable): press-and-hold = primary state, drag outward
  to the outer ring = secondary state, double-tap = lock primary (centre turns blue). Per-tool map:
  pixel/vector brush → primary erase with same brush; live → paint with clear colour (water/ dilute);
  vector → secondary trim strokes; transform → constrain / 10px nudge; selection → add/subtract;
  layers → multi-select / show-hide-others; shapes/aids → constrain. Full map lives in Help → Touch
  Shortcut.
- **Snap to shape** (Input → Touch): finish a stroke and hold → it snaps to a clean line, circle,
  rectangle, polygon, which you can then rotate/scale before lifting.
- Haptics (Fresco on Apple Pencil Pro): ticks when transform snaps/aligns, when snap-to-shape fires,
  when scrubbing animation frames, when the Touch Shortcut changes state. On Android we map these to
  the vibrator (CLOCK_TICK / CONFIRM style effects) and to stylus button events.
- Stylus: configurable double-tap / button action (switch to eraser, last brush, colour, etc.).

## 6. Colour

- Colour chip shows current colour incl. opacity (no fg/bg pair exposed to the user).
- Colour panel: wheel (hue ring + SB square), HSB and RGB sliders, hex, opacity, colour history
  (recent colours), palettes (saved swatches; auto palette extracted from imported images/elements,
  can be disabled), multicolour swatch via eyedropper multicolour sampler.

## 7. Precision panel (taskbar grid icon)

- Drawing aids: ruler (pin, 1-finger move, 2-finger rotate with angle readout, 45° snap, shows
  stroke length in px), circle/square/polygon stencils (trace or fill inside/outside), edit via nudge.
- Grids: Graph (spacing px, opacity) or Perspective (1/2/3-point, edit vanishing points, density,
  opacity, colour, snap to grid axis, auto perspective capture from an image).
- Snapping: rotation snapping, alignment guides (snap to canvas centre/middle).
- Symmetry: reflective or rotational presets, move/rotate guides, reset; works with every brush,
  erasers, smudge, masks, fills, motion.

## 8. Motion and timelapse

- Frame-by-frame per layer: timeline with n/total readout, tap frame for duplicate/copy/delete,
  drag to reorder, onion skin (colours, opacity, frame count), Play all, playback loop/boomerang/once,
  fps speed, document timeline view, frames can be reference layers for fill.
- Motion path presets applied to a layer (path, plus property animation) with transform dialog.
- Exports: GIF, MP4, PNG sequence, transparent video. Timelapse recording with export settings.

## 9. Document, export, settings

- Home: create new (format picker incl. custom size, orientation, saved/recent formats), import and
  open (photos, PSD), document grid with rename/duplicate/delete/export, deleted kept 30 days.
- Document settings (in editor): rename, rotation-snap angle, flip/rotate canvas, enable/disable
  Touch Shortcut.
- Export: PNG, JPG (low/med/high), PSD (layered), PDF; quick export with configurable format.
- App settings: Tool controls left/right (left-handed), appearance theme, quick export format,
  reset learn content, timelapse settings, pressure curve, stylus double-tap action, touch settings
  (finger drawing, undo/redo taps, long-press eyedropper + duration, Touch Shortcut options, snap to
  shape, snapline), brush preview indicator, East Asian type, auto colour palette.

## 10. Out of scope for Pesto

Cloud sync/documents, sharing links/comments/invite, Creative Cloud Libraries, Adobe Fonts,
Content Credentials, paywall/premium, Behance/livestreams, Send to Photoshop/Premiere/Illustrator,
"Discover new brushes" store, Elements stock library (could ship our own small set later).
