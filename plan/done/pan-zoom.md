# Pan & zoom for the bed canvas

Status: **done**

## Original request

```
Now the bed is cut off.  there is no way to pan or zoom the bed.  can you add
those features.
```

## Design

The canvas previously fit the bed to the viewport with a fixed scale, so a bed
larger than the viewport was clipped with no way to reach the rest of it. A view
transform now sits on top of that fit:

* `zoom: f32` — multiplier on the fit-to-viewport scale, clamped to
  `[MIN_ZOOM, MAX_ZOOM]` (`0.2 ..= 20.0`).
* `pan: Vector` — screen-space offset in pixels applied after scaling.

`BedCanvas` keeps `fit_rect` (the unzoomed fit, preserving aspect ratio) and a
new `bed_rect` that applies zoom about the viewport centre plus the pan offset.
`to_screen` / `to_bed` both use `bed_rect`, so hit-testing, dragging and the
grid stay correct at any zoom.

## Interactions

* **Scroll wheel** — zooms in/out about the cursor position. The `Scrolled`
  message carries the cursor's screen position; `zoom_by` compensates the pan
  offset by the zoom ratio so the point under the pointer stays put.
* **Middle- or right-button drag** — pans the view. `PanStarted` records the
  screen origin and current pan; `PanMoved` applies the screen-space delta;
  `PanEnded` clears the drag.
* **Sidebar controls** — *Zoom −*, *Reset view* and *Zoom +* buttons, plus a
  live zoom-percentage label. Button zoom is anchored on the viewport centre.

## Verification

* `cargo build -p falcon-studio` — clean
* `cargo clippy --workspace --all-targets` — no warnings
* `cargo test --workspace` — 127 + 7 + 2 + 7 tests pass
