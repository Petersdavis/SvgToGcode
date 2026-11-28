# Svg to Gcode — Flamma project

Convert SVG drawings into G-code for laser cutters and CNC machines.

This repository is a **Rust** implementation. The original Python package
(`svg_to_gcode`) has been fully ported and removed; the Rust workspace is now
the single source of truth.

* [Layout](#layout)
* [Building](#building)
* [Command-line usage](#command-line-usage)
* [Library usage](#library-usage)
* [Approximation tolerance](#approximation-tolerance)
* [Contribution guidelines](CONTRIBUTING.md)

## Layout

The workspace is split into three crates:

| Crate | Purpose |
|---|---|
| `falcon-cam` | Core library: geometry, SVG parsing, and the G-code compiler. |
| `falcon-cli` | Command-line front-end (`falcon-cli`) over `falcon-cam`. |
| `falcon-studio` | Desktop GUI (`falcon-studio`) for laying out SVGs on a laser bed. |

Inside `falcon-cam` the modules mirror the original Python package:

* `geometry` — a general representation of geometric curves (vectors, matrices,
  lines, Bézier curves, circular and elliptical arcs, chains).
* `svg_parser` — parses SVG files into geometric curves.
* `compiler` — transforms geometric curves into G-code, including the machine
  `interfaces` (`Gcode`, `FanControlledGcode`).
* `formulas` — shared mathematical helpers.
* `studio` — headless document model for the GUI: bed, placed SVGs, bounding
  boxes and overlap detection. Unit tested without a display server.

## Building

Requires a stable Rust toolchain.

```bash
cargo build --release
cargo test
```

The CLI binary is produced at `target/release/falcon-cli`.

## Command-line usage

### Quick start with the bundled example

The repository ships [`example/hello_world.svg`](example/hello_world.svg). Build
and run it end to end:

```bash
# 1. Build the workspace (a debug build is enough for trying it out)
cargo build

# 2. Compile the example SVG and print the G-code to stdout
cargo run -p falcon-cli -- example/hello_world.svg \
    --movement-speed 300 \
    --maximum-laser-power 255

# 3. Or write the G-code to a file with the full set of settings
cargo run -p falcon-cli -- example/hello_world.svg \
    --output out/hello_world.gcode \
    --movement-speed 300 \
    --maximum-laser-power 255 \
    --laser-power 1 \
    --pass-depth 2 \
    --passes 2
```

`--movement-speed` and `--maximum-laser-power` are mandatory; the compiler
rejects settings without them.

After `cargo build --release` you can invoke the binary directly instead of
going through `cargo run`:

```bash
./target/release/falcon-cli example/hello_world.svg \
    --output out/hello_world.gcode \
    --movement-speed 300 \
    --maximum-laser-power 255
```

`out/` is git-ignored, so generated G-code never lands in version control.

### General form

```bash
# Compile an SVG to G-code on stdout
falcon-cli drawing.svg

# Write to a file, with machine settings
falcon-cli drawing.svg --output drawing.gcode \
    --movement-speed 300 \
    --maximum-laser-power 255 \
    --laser-power 1 \
    --pass-depth 2 \
    --passes 2
```

Run `falcon-cli --help` for the full list of flags (`--unit`,
`--distance-mode`, `--laser-mode`, `--dwell-time`, `--fan`, `--no-rapid-move`,
`--x-axis-maximum-travel`, `--y-axis-maximum-travel`, …).

## Studio (desktop GUI)

`falcon-studio` is an [iced](https://iced.rs) desktop application for laying
SVGs out on a laser bed before compiling them.

```bash
cargo run -p falcon-studio
```

The window shows a 400 × 400 mm bed on the right and a document list on the
left. From there you can:

* **Load SVGs** — the *Load SVG…* button opens a native file picker (multi-select).
  Each SVG is parsed and centred on the bed.
* **Position SVGs** — click a document on the bed and drag it. The bounding box
  follows the cursor and the sidebar reports the live position.
* **Delete SVGs** — the *Delete* button on each sidebar row removes it.
* **Centre SVGs** — the *Centre* button snaps a document back to the bed centre.
* **Check for overlapping paths** — every pair of documents whose bounding boxes
  intersect is listed under *overlapping pair(s)*, and the offending documents
  are flagged in the list and drawn with a red outline. Documents that fall
  outside the bed are flagged *off bed* and drawn in red as well.

The GUI is a thin shell: all placement, bounding-box and overlap logic lives in
[`falcon_cam::studio`](crates/falcon-cam/src/studio/mod.rs) and is covered by
unit tests that run headlessly (`cargo test -p falcon-cam studio`).

## Library usage

```rust
use falcon_cam::compiler::Compiler;
use falcon_cam::compiler::settings::Settings;
use falcon_cam::svg_parser::parse_string;

let svg = std::fs::read_to_string("drawing.svg")?;

// Parse the SVG into geometric curves.
let curves = parse_string(&svg, true, None, false)?;

// Build a compiler with the desired machine settings.
let mut settings = Settings::default();
settings.movement_speed = Some(300);
settings.maximum_laser_power = Some(255);
settings.laser_power = 1.0;
settings.pass_depth = 2.0;

let mut compiler = Compiler::with_gcode(settings, None, None)?;
compiler.append_curves(&curves);

// Emit G-code, cutting twice.
let gcode = compiler.compile(2);
```

## Approximation tolerance

G-code only supports linear moves and circular arcs, so curves are compiled to
a chain of line segments. Segment length is adjusted dynamically so the
approximation never diverges from the original curve by more than
`TOLERANCES.approximation` (default `0.01`). Smaller values improve accuracy;
larger values produce shorter G-code files.

The tolerances live in `falcon_cam::TOLERANCES`:

```rust
pub const TOLERANCES: Tolerances = Tolerances {
    approximation: 1e-2,
    input: 1e-3,
    operation: 1e-6,
};
```
