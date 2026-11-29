# Checkpoint 1: drawing core + Fresco editor chrome

Build: `dist/pesto-checkpoint-1.apk` (made by `scripts/make-checkpoint.ps1 -Name checkpoint-1`; the
SHA-256 is printed by the script and repeated in the message that sent you the file). arm64 only.

This is the first build for the MovinkPad. It tests two things: **how drawing feels** (the brush
engine, latency, pressure) and **whether the editor looks and behaves like Fresco on Windows**.
Panels from later stages (Fresco's full brushes panel, brush settings, colour panel, home screen,
settings tabs) are not in this build: those buttons show "… arrives in a later Pesto update".

## Install

1. Copy the APK to the tablet (USB, cloud drive, or `adb install -r dist/pesto-checkpoint-1.apk`).
2. Open it in the Files app; allow "Install unknown apps" for that app when Android asks.
3. Open **Pesto**. The home screen is still the interim one: pick a size to start a drawing.

Turn on the measurement tools first: **Settings (gear, top right) > Experimental > Latency overlay**.

## 1. Drawing feel (most important)

Use **Hard Round** and **Pencil** (tap the selected brush tool to open the brush list).

| Check | Yes / No / Notes |
|---|---|
| Fast circles and scribbles: does the ink keep up with the pen tip? | |
| Do fast curves stay round (no corners or polygons)? | |
| Do stroke ends finish cleanly (no blob, hook or gap at lift-off)? | |
| Very light pressure at the start of a stroke: does the line start thin and smooth? | |
| Pencil, pen tilted: does shading get broader and lighter? | |
| Any lag, stutter or dropped segments while drawing? | |

## 2. Latency and frame time (read from the overlay)

| Test | Latency p50 / p95 | Frame p95 |
|---|---|---|
| A4 document (300 dpi), 500 px soft brush, continuous scribbling | | |
| Screen-size document with 20 layers (Add layer button ×19), panning and zooming | | |
| Normal sketching with Pencil | | |

## 3. Pressure

Settings > Experimental > Pressure curve: try **Light**, **Medium**, **Firm**. Which feels closest
to Fresco on your pen? Does full pressure reach the full brush size without pressing too hard?

## 4. Fresco look and behaviour

| Check | OK / What differs |
|---|---|
| Overall: does the editor read as Fresco for Windows (top bar, left tools, strip, right taskbar, layer thumbnails)? | |
| Icons: any that look wrong or unlike Fresco's? | |
| Tool column: tapping Pixel brushes / Eraser selects them; tapping the selected one opens the brush list | |
| Tools not built yet show the "arrives in a later Pesto update" toast | |
| Size well: drag up/down changes the size; tap opens the size slider | |
| Flow and smoothing wells: same | |
| Sliders: tap left/right of the thumb steps by 1; double-tap the thumb resets; tap the number to type | |
| Paint inside: blue "Paint inside on/off" toast; painting stays inside existing pixels when on | |
| Layers: tap a thumbnail to select; ⋯ opens Layer actions; eye hides the layer | |
| Layer properties (sliders icon, right): opacity slider changes the layer | |
| Undo / redo buttons; two-finger tap undo, three-finger tap redo | |
| Touch Shortcut (circle bottom-left): hold + draw = erase with the same brush; slide to the outer ring; double-tap locks (centre turns blue); drag it far to move it | |
| Long-press the canvas with a finger: eyedropper loupe appears (top half new colour, bottom half old) and the colour is picked | |
| Eyedropper tool: tap/drag on the canvas picks colours | |
| Haptics: do you feel ticks on Touch Shortcut changes and when rotation snaps back to upright? | |
| Hover the pen over the canvas: brush-outline circle at the brush size | |
| Full screen (arrows, top right) hides everything but the strip; the corner button brings it back | |
| Portrait orientation: everything still on screen? | |

## 5. Send back

1. Settings > Experimental > **Start recording**, sketch normally for a few minutes, **Stop
   recording**. Do this twice.
2. **Export report**: the share sheet opens; send the zip back (it holds device facts, latency and
   frame statistics, and the two recordings, which become replay tests).
3. Fill in the tables above (or just send notes): anything that feels or looks unlike Fresco.
