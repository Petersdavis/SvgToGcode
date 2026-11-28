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
| `falcon-studio` | Placeholder for a future GUI/studio front-end. |

Inside `falcon-cam` the modules mirror the original Python package:

* `geometry` — a general representation of geometric curves (vectors, matrices,
  lines, Bézier curves, circular and elliptical arcs, chains).
* `svg_parser` — parses SVG files into geometric curves.
* `compiler` — transforms geometric curves into G-code, including the machine
  `interfaces` (`Gcode`, `FanControlledGcode`).
* `formulas` — shared mathematical helpers.

## Building

Requires a stable Rust toolchain.

```bash
cargo build --release
cargo test
```

The CLI binary is produced at `target/release/falcon-cli`.

## Command-line usage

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
