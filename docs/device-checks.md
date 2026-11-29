# Device checks (awaiting owner verification on the MovinkPad 11)

Assumptions made without the device. Each is confirmed or corrected at an owner checkpoint.

| # | Assumption | Where | Checkpoint |
|---|---|---|---|
| 1 | Stroke buffer does one full-tile fragment pass per touched tile per input batch; assumed fast enough on Mali-G57 MC2 | stroke_render.rs | 1 |
