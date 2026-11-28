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

| Example | Result |
|---|---|
| `cubic_bazier` | PASS |
| `quadratic_bazier` | PASS |
| `ellipse` | FAIL — 120 lines differ by 1 ULP in the last decimal (e.g. `Y89.644872` vs `Y89.644871`) |
| `line` | FAIL — line count differs (python=121, rust=151) |
| `hello_world` | FAIL — line count differs (python=2021, rust=2241) |
| `hiking` | FAIL — line count differs (python=14516, rust=14706) |
| `parser_challenge` | FAIL — line count differs (python=3441, rust=3681) |

### Open questions / next steps

1. **Line-count differences** (`line`, `hello_world`, `hiking`,
   `parser_challenge`): Rust emits ~30–240 extra lines. Likely causes to check:
   - redundant `linear_move` emission (Python suppresses moves within
     `TOLERANCES["operation"]`; verify the Rust `build_coordinate_fragment`
     path is reached identically),
   - `laser_off` / `set_laser_power` comment lines emitted per chain,
   - empty-command filtering differences.
   Inspect `out/line.python.gcode` vs `out/line.rust.gcode` first — it is the
   smallest reproducer.
2. **1-ULP numeric drift** (`ellipse`): the last decimal differs by one unit.
   This is below the 1e-6 operational tolerance in magnitude but the comparison
   currently flags it because the *string* differs and the float delta is
   `1e-6`-adjacent. Decide whether to (a) loosen the comparison to a relative
   tolerance, or (b) align the arc/ellipse math (e.g. `angle_to_point` /
   `endpoint_to_center_parameterization`) to match Python's rounding.
3. Once `line` matches, re-run the full set and document any remaining
   intentional divergences.

### How to resume

```bash
cargo build -p falcon-cli
.venv/bin/python testing/comparison_tests/compare_python_vs_rust.py --verbose
# outputs land in out/<name>.{python,rust}.gcode
```
