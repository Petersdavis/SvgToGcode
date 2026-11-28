## Port-to-Rust migration (Phase 1: core business logic)

Status: **done**. The Python `svg_to_gcode` core business logic has been ported to
the Rust `falcon-cam` crate with feature parity, and every ported file carries
inline `#[cfg(test)]` unit tests.

### Completed work

- created the Rust workspace scaffold (`falcon-cam`, `falcon-cli`, `falcon-studio`)
- defined the `falcon-cam` core crate and typed error surface (`CompileError`)
- documented the migration boundary and API map (see `plan/done/python-api-map.md`)
- expanded Python unit tests and fixture-backed compiler checks in
  [`testing/unit_tests/test_python_api.py`](../../testing/unit_tests/test_python_api.py)
- added runtime requirements in [`requirements.txt`](../../requirements.txt)

### Ported modules (all with inline unit tests)

- `crates/falcon-cam/src/formulas.rs` — `tolerance_constrain`, `line_slope`,
  `line_offset`, `linear_map`, `inv_linear_map`, `angle_between_vectors`,
  `center_to_endpoint_parameterization`, `endpoint_to_center_parameterization`.
- `crates/falcon-cam/src/geometry/` — `Vector`, `Matrix` (+ identity/rotation),
  `Curve` trait, `Line`, `CubicBezier`, `QuadraticBezier`, `CircularArc`,
  `EllipticalArc`, `Chain`, `LineSegmentChain` (incl. `line_segment_approximation`).
- `crates/falcon-cam/src/svg_parser/` — `Transformation` (all SVG transform
  commands), `Path` (full SVG path command parser incl. implicit/relative
  commands), `parse_root` / `parse_string` / `parse_file`, viewBox handling.
- `crates/falcon-cam/src/compiler/` — typed `Settings` (`Unit`, `LaserMode`,
  `DistanceMode`), `Interface` trait, `Gcode` + `FanControlledGcode` interfaces,
  and the `Compiler` pipeline (`compile`, `append_line_chain`, `append_curves`,
  `check_bounds`, multi-pass with `pass_depth`).

### Validation

- `cargo test -p falcon-cam` — **103 unit tests + 2 integration tests passing**
- `cargo clippy -p falcon-cam --all-targets` — clean (no warnings)
- `python -m unittest discover -s testing/unit_tests -p 'test_*.py'` — passed
  inside the virtual environment

### Known gaps (intentionally deferred, documented in code)

- Raster image support (`RasterImage`, `image2gcode`, base64 decoding) — needs
  image-decoding crates; out of scope for the core logic port.
- `<image>` elements in the SVG parser are skipped.
- Dead-code Python helpers in `formulas.py` that depend on a non-existent
  `Vector.conjugate()` (`line_intersect`, `is_on_mid_perpendicular`,
  `tangent_arc_center`) were not ported.

### Follow-on work

Differential testing (Python vs Rust output comparison) was started and is
recorded in [`plan/stopped/python-vs-rust-differential-testing.md`](../stopped/python-vs-rust-differential-testing.md).
