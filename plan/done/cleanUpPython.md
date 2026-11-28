## Clean up legacy Python code and tests

Status: **done**

### Goal

The core business logic has been ported to Rust (`falcon-cam` + `falcon-cli`).
Remove the now-redundant Python implementation and every test that exercises it,
leaving only the Rust workspace plus documentation.

### Decision

Delete the Python package **and** the whole `testing/` tree, including the
differential harness (`compare_python_vs_rust.py`). Keep only Rust + docs.

### Inventory (what exists today)

Functional Python logic — to delete:

- `svg_to_gcode/__init__.py` (TOLERANCES, SETTING, DEFAULT_SETTING, check_setting)
- `svg_to_gcode/formulas.py`
- `svg_to_gcode/geometry/` — `_vector`, `_matrix`, `_abstract_curve`, `_line`,
  `_circular_arc`, `_elliptical_arc`, `_quadratic_bazier`, `_cubic_bazier`,
  `_raster_image`, `_abstract_chain`, `_line_segment_chain`, `_smooth_arc_chain`,
  `__init__`
- `svg_to_gcode/svg_parser/` — `_transformation`, `_path`, `_parser_methods`,
  `debug_methods`, `__init__`
- `svg_to_gcode/compiler/` — `_compiler`, `__init__`
- `svg_to_gcode/compiler/interfaces/` — `_abstract_interface`, `_gcode`,
  `_fan_controlled_gcode`, `__init__`

Python tests / harnesses — to delete (whole `testing/` tree):

- `testing/unit_tests/` (`test_python_api.py`, `ellipse_parameterization.py`)
- `testing/comparison_tests/` (`_run_tests.py`, `compare_python_vs_rust.py`,
  `basic_usage/`, `custom_interface/`, reference `*.gcode` files)
- `testing/other_tests/` (`linear_approximation/`, `svg_parser_consistancy/`)
- `testing/automated_testing.py`, `testing/debug_example.py`
- `testing/examples/*.svg` (only consumed by the deleted harnesses)

Python packaging metadata — to delete:

- `setup.py`
- `requirements.txt`
- `svg_to_gcode.egg-info/` (already git-ignored, remove from disk)

### Kept

- `crates/falcon-cam/` — Rust core (geometry, svg_parser, compiler, formulas)
- `crates/falcon-cli/` — Rust CLI
- `crates/falcon-studio/` — placeholder
- `Cargo.toml`, `Cargo.lock`
- `README.md` (rewritten to describe the Rust implementation)
- `AGENTS.md`, `CONTRIBUTING.md`, `LICENSE`, `.gitignore`, `.gitattributes`
- `example/hello_world.svg` — retained as a test fixture and README example
- `plan/` documents

### Steps

1. Delete `svg_to_gcode/` package.
2. Delete `testing/` tree.
3. Delete `setup.py`, `requirements.txt`, and the stale `svg_to_gcode.egg-info/`.
4. Rewrite `README.md` for the Rust implementation (build/run/test, CLI usage).
5. Verify no remaining references: `grep -rn "svg_to_gcode"` outside `plan/`.
6. Verify the Rust workspace still builds and tests pass.
7. Move this document to `plan/done/`.

### Outcome

All steps completed.

- Deleted `svg_to_gcode/`, `testing/`, `setup.py`, `requirements.txt`,
  `svg_to_gcode.egg-info/`, and the stale `.venv/`.
- `find . -name '*.py'` (excluding `target/`) returns **0** files.
- `grep -rn "svg_to_gcode"` finds only Rust doc-comment provenance headers
  (`//! ... ported from svg_to_gcode/...`) and historical `plan/` documents.
- `README.md` rewritten for Rust, including a verified quick-start that compiles
  `example/hello_world.svg` via `cargo run -p falcon-cli --`.
- `.gitignore` trimmed to Rust/Cargo, `/out/`, editors/OS, plus a small
  `/.venv/` + `__pycache__/` guard so a local virtualenv never shows up.
- New integration suite `crates/falcon-cam/tests/example_svgs.rs` (7 tests)
  exercises the real pipeline over `example/hello_world.svg`.
- `cargo test --workspace`: **119 tests pass** (103 unit + 7 example-SVG +
  2 scaffold + 7 CLI). `cargo clippy --workspace --all-targets`: clean.

### Notes

- `plan/done/python-api-map.md` and `plan/stopped/python-vs-rust-differential-testing.md`
  reference the deleted Python files. They are historical records; leave them as
  written but note in this doc that their links are now dead.
- The original `testing/examples/*.svg` fixtures were deleted with the `testing/`
  tree and were never git-tracked, so they are unrecoverable. `example/hello_world.svg`
  was re-added by hand and is now the canonical fixture.
- Two behavioural gaps found during differential testing remain open and are
  recorded in `plan/stopped/python-vs-rust-differential-testing.md`: the missing
  `Line` fast-path in `line_segment_approximation`, and 1-ULP drift in the
  elliptical-arc math.
