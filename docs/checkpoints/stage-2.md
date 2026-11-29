# Stage 2 build: Fresco panels

`pesto-stage-2.apk` (arm64, sideload like checkpoint 1). Everything from checkpoint 1, plus:

## New
- **Brushes panel** (tap the selected brush tool): current brush card with star, Recent and
  Favorites with counts, categories, brush cards with real stroke previews, **Add brushes**
  (imports `.pbrush` files), **Manage brushes** (`…`: hide categories). Favourites and recents are
  remembered.
- **Brush settings** (sliders icon at the bottom of the tool strip): floating panel you can drag and
  keep open while drawing. "Try this brush" pad, Angle / Spacing / Scatter, and sub-pages for
  Shape, Pressure and Velocity dynamics, Texture, Color dynamics and Transfer. Edits apply to your
  next stroke; the reset arrow restores the brush. **Stylus pressure** opens a pressure curve editor
  (presets + draggable curve), remembered between launches.
- **Color panel** (colour chip): hue ring with saturation/brightness square, opacity bar, HSB
  sliders with typed values, RGB and Hex from `…`, Recent colours with `+`.
- **Layers**: long-press a thumbnail and drag to reorder; Layer actions now has Duplicate, Merge
  down and Hide all other layers; rename a layer in Layer properties.

## Fixed
- Undo/redo from the top bar (and layer menu changes) now show immediately; before, the canvas only
  updated on the next touch.
- Layer thumbnails list the top layer first, like Fresco (new layers appeared at the bottom).

## Please check
- Brushes panel and Brush settings: does it look and behave like Fresco? Anything missing?
- Brush settings edits: do Spacing, Scatter, the dynamics and the pressure curve feel right?
- Long-press drag of layer thumbnails.
- The checkpoint 1 checklist still applies (drawing feel, latency, pressure).
