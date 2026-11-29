# Device checks (awaiting owner verification on the MovinkPad 11)

Assumptions made without the device. Each is confirmed or corrected at an owner checkpoint.

| # | Assumption | Where | Checkpoint |
|---|---|---|---|
| 1 | Stroke buffer does one full-tile fragment pass per touched tile per input batch; assumed fast enough on Mali-G57 MC2 | stroke_render.rs | 1 |
| 2 | Layer limit = 2 GiB / (w*h*4*1.25), clamped 8..200 (LAYER_BUDGET_BYTES) | doc/document.rs | 1 |
| 3 | Pen-up captures undo tiles with one blocking GPU readback; assumed < 1 frame on Mali-G57 | doc/undo.rs | 1 |
| 4 | One-finger drag pans when finger drawing is off (Fresco behaviour unverified) | input/GestureClassifier.kt | UI project |
| 5 | Swapchain: Fifo, desired_maximum_frame_latency 2 (1 stalled on the emulator); try 1 on Mali for lower latency | runtime/core.rs | 1 |
