//! End-to-end integration tests over the SVG files in `example/`.
//!
//! These exercise the real pipeline — `parse_string` → `Compiler::append_curves`
//! → `Compiler::compile` — rather than the placeholder `SvgCompiler` scaffold
//! covered by `scaffold.rs`.
//!
//! `example/hello_world.svg` is an Inkscape text-outline export: a single
//! `<path>` inside a translated `<g>`, using only relative `m`/`h`/`v`/`z`
//! commands. That makes it a good smoke test for the line-only code path.

use std::path::PathBuf;

use falcon_cam::compiler::pipeline::compile_svg;
use falcon_cam::compiler::settings::{DistanceMode, LaserMode, Settings, Unit};
use falcon_cam::compiler::Compiler;
use falcon_cam::svg_parser::parse_string;

/// Absolute path to a file in the repository's `example/` directory.
fn example_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("example")
        .join(name)
}

/// Read an example SVG, failing with a helpful message if it is missing.
fn read_example(name: &str) -> String {
    let path = example_path(name);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", path.display()))
}

/// Settings that mirror the CLI invocation used in the README example.
fn readme_settings() -> Settings {
    Settings {
        movement_speed: Some(300),
        maximum_laser_power: Some(255),
        laser_power: 1.0,
        pass_depth: 2.0,
        ..Settings::default()
    }
}

#[test]
fn hello_world_example_exists() {
    let path = example_path("hello_world.svg");
    assert!(
        path.is_file(),
        "expected example SVG at {}",
        path.display()
    );
}

#[test]
fn hello_world_parses_into_curves() {
    let svg = read_example("hello_world.svg");
    let curves = parse_string(&svg, true, None, false).expect("hello_world.svg should parse");

    assert!(
        !curves.is_empty(),
        "expected at least one curve from hello_world.svg"
    );

    // Every curve must be finite and non-degenerate in its endpoints.
    for (index, curve) in curves.iter().enumerate() {
        let start = curve.start();
        let end = curve.end();
        for (label, value) in [
            ("start.x", start.x),
            ("start.y", start.y),
            ("end.x", end.x),
            ("end.y", end.y),
        ] {
            assert!(
                value.is_finite(),
                "curve {index} has non-finite {label}: {value}"
            );
        }
    }
}

#[test]
fn hello_world_compiles_to_gcode() {
    let svg = read_example("hello_world.svg");
    let gcode = compile_svg(&svg, readme_settings(), 1).expect("hello_world.svg should compile");

    assert!(!gcode.is_empty(), "expected non-empty G-code");

    let lines: Vec<&str> = gcode.lines().collect();
    assert!(lines.len() > 10, "expected a substantial program, got {}", lines.len());

    // Header: initialization, unit and distance mode.
    assert!(
        lines.iter().any(|line| line.starts_with("G21")),
        "expected a G21 (millimetres) unit command in:\n{gcode}"
    );
    assert!(
        lines.iter().any(|line| line.starts_with("G90")),
        "expected a G90 (absolute distance) command in:\n{gcode}"
    );

    // Body: the text outline is made of straight segments, so there must be
    // linear moves with both X and Y coordinates.
    let linear_moves = lines.iter().filter(|line| line.starts_with("G1 ")).count();
    assert!(
        linear_moves > 20,
        "expected many G1 moves for the text outline, got {linear_moves}"
    );

    // Footer: laser off then program end.
    assert!(
        lines.iter().any(|line| line.starts_with("M5")),
        "expected an M5 laser-off command in:\n{gcode}"
    );
    assert_eq!(
        lines.last().copied(),
        Some("M2"),
        "expected the program to end with M2"
    );
}

#[test]
fn hello_world_compiles_through_the_compiler_api() {
    let svg = read_example("hello_world.svg");
    let curves = parse_string(&svg, true, None, false).expect("hello_world.svg should parse");

    let mut compiler =
        Compiler::with_gcode(readme_settings(), None, None).expect("settings should be valid");
    compiler.append_curves(&curves);

    assert!(
        !compiler.body().is_empty(),
        "expected the compiler to accumulate body commands"
    );

    let bounds = compiler
        .bounding_box()
        .expect("expected a bounding box after appending curves");
    let [min, max] = bounds;
    assert!(min.x <= max.x, "bounding box min.x must not exceed max.x");
    assert!(min.y <= max.y, "bounding box min.y must not exceed max.y");

    let gcode = compiler.compile(1);
    assert!(gcode.contains("M2"), "expected M2 terminator in:\n{gcode}");
}

#[test]
fn hello_world_multiple_passes_repeat_the_body() {
    let svg = read_example("hello_world.svg");
    let settings = readme_settings();

    let single = compile_svg(&svg, settings.clone(), 1).expect("single pass should compile");
    let double = compile_svg(&svg, settings, 2).expect("two passes should compile");

    let single_moves = single.lines().filter(|line| line.starts_with("G1 ")).count();
    let double_moves = double.lines().filter(|line| line.starts_with("G1 ")).count();

    assert!(
        double_moves > single_moves,
        "two passes ({double_moves} moves) should emit more moves than one ({single_moves})"
    );
}

#[test]
fn hello_world_respects_unit_and_distance_mode_settings() {
    let svg = read_example("hello_world.svg");

    let mut settings = readme_settings();
    settings.unit = Unit::Inch;
    settings.distance_mode = DistanceMode::Incremental;
    settings.laser_mode = LaserMode::Dynamic;

    let gcode = compile_svg(&svg, settings, 1).expect("hello_world.svg should compile");

    assert!(gcode.contains("G20"), "expected G20 (inches) in:\n{gcode}");
    assert!(gcode.contains("G91"), "expected G91 (relative) in:\n{gcode}");
}

#[test]
fn hello_world_output_is_deterministic() {
    let svg = read_example("hello_world.svg");
    let first = compile_svg(&svg, readme_settings(), 1).expect("first compile");
    let second = compile_svg(&svg, readme_settings(), 1).expect("second compile");

    assert_eq!(first, second, "compilation should be deterministic");
}
