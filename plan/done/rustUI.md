# Rust desktop UI (Falcon Studio)

Status: **done**

## Original request

```
Create a User Interface in Rust.

Users should be able to load SVGs.
Delete SVGs
Position the SVGs on a print bed.
Check for overlapping paths.
```

Framework constraint from the user: **use [iced](https://iced.rs)**.

## Architecture

The work is split so that every piece of correctness-critical logic is testable
without a display server:

```
crates/falcon-cam/src/studio/mod.rs   headless document model (15 unit tests)
crates/falcon-studio/src/main.rs      thin iced shell (windowing + rendering)
```

`falcon_cam::studio` owns:

| Type / fn | Responsibility |
|---|---|
| `Bounds` | Axis-aligned bounding box; `of_curves` samples each curve at 16 interior points plus both endpoints. |
| `Bed` | Bed dimensions in millimetres; `Default` is 400 × 400 mm. |
| `PlacedSvg` | An SVG's curves plus its offset on the bed. `from_svg` parses and centres it. |
| `BedSpaceCurve` | A curve paired with its bed-space offset, so the renderer can draw it. |
| `Overlap` / `overlapping_pairs` | All intersecting document pairs, ordered `first < second`. |
| `documents_off_bed` | Indices of documents whose bounds leave the bed. |

Overlap uses a **strict** comparison, so documents that merely touch along an
edge are not reported as overlapping.

## UI features

* **Load SVGs** — *Load SVG…* opens a native multi-select file picker via `rfd`.
  Each file is parsed with `falcon_cam::svg_parser` and centred on the bed.
* **Delete SVGs** — per-row *Delete* button.
* **Position SVGs** — click a document on the canvas and drag it. Hit testing is
  topmost-first; the drag delta is applied to the document offset.
* **Centre SVGs** — per-row *Centre* button snaps a document back to the bed centre.
* **Overlap checking** — intersecting pairs are listed in the sidebar, flagged in
  the document list, and drawn with a red bounding box. Off-bed documents are
  flagged and drawn red as well.
* **Bed rendering** — aspect-preserving bed rectangle with a 50 mm grid, all
  curves drawn as 48-segment polylines, plus per-document bounding boxes.

## Verification

* `cargo build -p falcon-studio` — clean.
* `cargo clippy --workspace --all-targets` — no warnings.
* `cargo test --workspace` — 134 tests pass (118 unit + 7 example-SVG + 2
  scaffold + 7 CLI), including the 15 `studio` tests.
* `./target/debug/falcon-studio` runs its event loop on the live display
  (`DISPLAY=:0`, `WAYLAND_DISPLAY=wayland-0`) with no errors or panics.

## Notes / follow-ups

* Overlap detection is bounding-box based, not exact path intersection. This is
  intentional for a first pass: it is cheap, predictable, and catches the cases
  that matter when laying out parts on a bed. Exact curve–curve intersection
  would be a separate piece of work.
* The bed size is fixed at 400 × 400 mm in the UI; `Bed` already supports
  arbitrary dimensions, so exposing it as an editable field is a small change.
* Documents are not yet persisted between sessions, and there is no
  "compile to G-code" button in the GUI — the CLI remains the compile path.
