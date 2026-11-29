# Phase 1 build: layers like Fresco + Photoshop brushes

`pesto-phase-1.apk` (arm64, sideload like earlier builds). Everything from stage 2, plus:

## New
- **Blend modes:** all 24 of Fresco's (Layer properties > Blend mode), from Multiply and Screen to
  Hue, Color and Luminosity.
- **Layer masks** (Layer actions `…`): *Create empty mask* or *Mask layer contents*. Tap the mask
  thumbnail in the Layers panel to paint on the mask: painting hides, erasing reveals. Disable,
  apply or delete the mask from the same menu.
- **Clipping masks:** *Create clipping mask* makes a layer show only inside the layer below.
- **Groups:** *Group layer*, or Select multiple > Group. Groups collapse in the Layers panel; their
  opacity, blend mode and visibility apply to everything inside. Drag a layer onto a group to put it
  inside.
- **Layers panel:** the Layers button (top of the right taskbar) opens the expanded list. Rows show
  thumbnail, mask, name and visibility; long-press and drag to reorder; **Select multiple** to
  group, merge, hide or delete several layers at once.
- **Copy / cut / paste layers** (Layer actions).
- **Paper colour:** tap the Background thumbnail.
- **Photoshop brushes:** *Add brushes* now accepts `.abr` files. Each file's brushes appear in their
  own category. Brush textures (grain) from `.abr` files are not imported yet.

## Fixed
- Changing a layer's opacity or name no longer resets other layer settings.

## Please check
- Do blend modes, masks, clipping and groups behave like Fresco's?
- Painting on a mask: in Fresco, does painting hide or reveal? (Pesto: painting hides.)
- Import one of your `.abr` brush sets: do the brushes feel right apart from missing grain?
- Drawing speed with a few blend-mode layers above the one you draw on.
