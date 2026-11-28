## Python vs Rust differential testing

Status: **stopped** (paused for the night; resumable).

### Goal

Run the same SVG through the Python reference implementation and the Rust port,
then compare the two G-code programs to validate feature parity beyond unit
tests.

### Work completed before pausing

- Extended [`crates/falcon-cli/src/main.rs`](../../crates/falcon-cli/src/main.rs)
  from a scaffold into a real CLI: it now reads an SVG file, applies settings
  via flags (`--passes`, `--movement-speed`, `--maximum-laser-power`,
  `--laser-power`, `--pass-depth`, `--unit`, `--distance-mode`, `--fan`,
  `--no-rapid-move`, `--version-header`, `--output`, …), and emits G-code.
  7 inline unit tests added; `cargo test -p falcon-cli` passes.
- Added [`testing/comparison_tests/compare_python_vs_rust.py`](../../testing/comparison_tests/compare_python_vs_rust.py):
  - discovers every `testing/examples/*.svg`
  - compiles each with Python (`basic_usage/test.py` settings: `laser_power=1`,
    `movement_speed=300`, `maximum_laser_power=255`, `pass_depth=2`, `passes=5`)
  - compiles each with the Rust CLI using the same settings
  - writes both outputs to `out/<name>.python.gcode` and `out/<name>.rust.gcode`
  - compares line-by-line with numeric tolerance `TOLERANCES["operation"]` (1e-6)
- Installed the package editable into `.venv` (`pip install -e . --no-deps`) so
  `importlib.metadata.version('svg_to_gcode')` resolves (currently `1.5.3`).

### Current results

| Example | python lines | rust lines | delta | Result |
|---|---|---|---|---|
| `cubic_bazier` | 3575 | 3576 | +1 | PASS (only trailing-newline difference) |
| `quadratic_bazier` | 4160 | 4161 | +1 | PASS (only trailing-newline difference) |
| `ellipse` | 4055 | 4056 | +1 | FAIL — 242 lines differ by 1 ULP in the last decimal |
| `line` | 120 | 151 | +31 | FAIL — chain breaks |
| `hello_world` | 2020 | 2241 | +221 | FAIL — chain breaks |
| `hiking` | 14515 | 14706 | +191 | FAIL — chain breaks |
| `parser_challenge` | 3440 | 3681 | +241 | FAIL — chain breaks |

### Root-cause analysis (confirmed)

There are exactly **two** independent divergences.

#### 1. Missing `Line` fast-path in `line_segment_approximation` (the big one)

Python's [`LineSegmentChain.line_segment_approximation`](../../svg_to_gcode/geometry/_line_segment_chain.py:55)
short-circuits straight lines:

```python
if isinstance(shape, Line):
    lines.append(shape)
    return lines
```

The Rust port in [`crates/falcon-cam/src/geometry/chain.rs`](../../crates/falcon-cam/src/geometry/chain.rs:201)
has **no such branch** (no `is_line`/downcast exists anywhere in the crate).
So every straight `Line` from the parser is fed through the generic
increment-growth loop instead of being emitted as one segment.

Consequence: a single SVG line becomes a *separate* `LineSegmentChain` per
approximation, and — because the compiler starts a new chain whenever the
current position is more than `TOLERANCES.operation` from the chain start —
each straight segment triggers a chain-start block. Each break costs 4 extra
lines (`M5`, `G0 …`, `; Cut at …`, `M4`).

Smallest reproducer, `testing/examples/line.svg`
(`d="m 0,100 m 0,0 100,100 h 50 v -50 z m 0,0 150,100"`):

```
python (continuous)          rust (broken at Y60)
G1 X150                      G1 X150
G1 Y60                       M5
G1 X0 Y210                   G0 Y60
G1 X150 Y110                 ; Cut at 300 mm/min, 100% power
M5                           M4
G0 X0                        G1 X0 Y210
                             G1 X150 Y110
```

The delta pattern matches: `line` +31 ≈ 7–8 breaks × 4 lines; `hello_world`
+221 ≈ 55 breaks; `hiking` +191 ≈ 48; `parser_challenge` +241 ≈ 60.

**Fix:** add the `Line` fast-path. Because `Curve` is a trait object, this
needs either a `Curve::as_line(&self) -> Option<&Line>` hook (default `None`,
overridden in `Line`) or a `TypeId`/`Any` downcast, then:

```rust
if let Some(line) = shape.as_line() {
    let mut chain = LineSegmentChain::new();
    chain.append(line.clone());
    return chain;
}
```

#### 2. 1-ULP numeric drift in elliptical-arc math (`ellipse` only)

`ellipse` has 242 lines whose last decimal differs by one unit, e.g.
`Y89.644872` (python) vs `Y89.644871` (rust), `X29.171503` vs `X29.171504`.
This is sub-`1e-6` in magnitude but changes the formatted string. It comes from
floating-point evaluation order in the arc/ellipse path
(`angle_to_point` / `endpoint_to_center_parameterization`), not from the chain
logic. Options: (a) loosen the comparison to a relative tolerance, or (b)
reorder the Rust math to match Python's evaluation order.

#### 3. Trailing newline (cosmetic)

`cubic_bazier` / `quadratic_bazier` differ only in that Python's file has no
trailing newline after `M2` while Rust's does. Not a real divergence; the
comparison should ignore a single trailing newline.

### Next steps

1. Add the `Line` fast-path to `line_segment_approximation` (fixes `line`,
   `hello_world`, `hiking`, `parser_challenge`).
2. Make the comparison ignore a single trailing newline (clears
   `cubic_bazier` / `quadratic_bazier`).
3. Decide on the ellipse 1-ULP policy (relative tolerance vs. math reorder).
4. Re-run the full set and document any remaining intentional divergences.

### How to resume

```bash
cargo build -p falcon-cli
.venv/bin/python testing/comparison_tests/compare_python_vs_rust.py --verbose
# outputs land in out/<name>.{python,rust}.gcode
```
