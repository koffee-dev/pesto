# Phase 3.2: vector and Motion fixes

`pesto-phase-3.2-vector-motion.apk` (arm64). Phase 3.1 plus fixes from reviewing the vector and
Motion work.

## Fixed

- **Drawing after switching frames.** Going back to an earlier frame left an internal frame
  container selected, so the next stroke was refused (or a vector stroke vanished). You can now draw
  straight away on any frame you switch to.
- **Play all keeps playing.** Playback used to advance about one frame and stop, because the canvas
  only redraws on demand. It now plays continuously, and changing onion-skin settings shows at once.
- **Smoother playback.** The layer strip and its thumbnails no longer rebuild on every played frame;
  the strip updates when playback stops. With **Once**, pressing Play on the last frame starts over.
- **Merging onto a vector layer.** Merge down onto a vector layer, or Apply mask on one, used to lose
  the merged pixels the next time you erased. Such a layer now becomes a pixel layer (undo brings the
  vector layer back).
- **Dragging layers in Motion.** Dropping a layer at the top of the strip no longer moves it out of
  the frame (where it disappeared).
- **Frame thumbnails** refresh once you pause drawing (quick strokes no longer leave them stale), and
  the frame you leave refreshes when you switch.
- **Many frames:** the frame strip scrolls instead of running off the screen, and keeps the current
  frame in view.
- **Brushes:** Pixel brushes and Vector brushes each remember the brush you used last.
- The vector badge no longer covers the Select multiple checkmark.

## Please check

| Check | OK / Notes |
|---|---|
| Add 2-3 frames, switch back to frame 1 and draw: the stroke appears on frame 1 only | |
| Play all with Loop, Once and Bounce at 12 and 24 fps: plays smoothly until paused | |
| Onion skin on/off and its Frames/Opacity sliders show immediately on the canvas | |
| 15+ frames: the strip scrolls and the current frame stays visible | |
| Vector layer + pixel layer above it, Merge down: both drawings stay; erasing works on the result | |
| In Motion, drag a layer to the top of the strip: it stays in the frame | |
| Switch Pixel brushes > Vector brushes > Pixel brushes: each comes back with your last brush | |
| Pixel drawing feel unchanged | |
