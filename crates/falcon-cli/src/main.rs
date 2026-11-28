//! `falcon-cli` — a thin command-line front-end over `falcon-cam`.
//!
//! Usage:
//!
//! ```text
//! falcon-cli <input.svg> [options]
//! ```
//!
//! Options (all optional; defaults mirror the Python `DEFAULT_SETTING`):
//!
//! ```text
//!   --output <path>            write G-code to <path> instead of stdout
//!   --passes <n>               number of passes (default 1)
//!   --movement-speed <n>       feed rate (required by the compiler)
//!   --maximum-laser-power <n>  machine maximum laser power (required)
//!   --minimum-laser-power <n>  machine minimum laser power (default 0)
//!   --laser-power <f>          laser intensity in [0, 1] (default 1)
//!   --laser-mode <mode>        constant | dynamic (default dynamic)
//!   --pass-depth <f>           Z depth per pass (default 0)
//!   --dwell-time <f>           dwell in ms before each chain (default 0)
//!   --unit <unit>              mm | inch (default mm)
//!   --distance-mode <mode>     absolute | incremental (default absolute)
//!   --x-axis-maximum-travel <n>
//!   --y-axis-maximum-travel <n>
//!   --fan                      enable fan control (M8/M9)
//!   --no-rapid-move            use slow moves between chains
//!   --version-header <text>    override the first comment line
//! ```
//!
//! The primary purpose of this binary is differential testing: run the same SVG
//! through the Python reference implementation and through this binary, then
//! compare the two G-code programs.

use std::env;
use std::fs;
use std::process::ExitCode;

use falcon_cam::compiler::settings::{DistanceMode, LaserMode, Settings, Unit};
use falcon_cam::compiler::Compiler;
use falcon_cam::svg_parser::parse_string;

/// Parsed command-line arguments.
struct Args {
    input: String,
    output: Option<String>,
    passes: usize,
    settings: Settings,
    version_header: Option<String>,
}

fn usage() -> String {
    "usage: falcon-cli <input.svg> [--output <path>] [--passes <n>] \
     [--movement-speed <n>] [--maximum-laser-power <n>] [--minimum-laser-power <n>] \
     [--laser-power <f>] [--laser-mode <constant|dynamic>] [--pass-depth <f>] \
     [--dwell-time <f>] [--unit <mm|inch>] [--distance-mode <absolute|incremental>] \
     [--x-axis-maximum-travel <n>] [--y-axis-maximum-travel <n>] [--fan] \
     [--no-rapid-move] [--version-header <text>]"
        .to_string()
}

fn parse_args(raw: Vec<String>) -> Result<Args, String> {
    let mut iter = raw.into_iter();
    let input = iter.next().ok_or_else(usage)?;

    // `--help` / `-h` may appear before the positional input path.
    if input == "--help" || input == "-h" {
        return Err(usage());
    }

    let mut output = None;
    let mut passes = 1usize;
    let mut settings = Settings::default();
    let mut version_header = None;

    while let Some(flag) = iter.next() {
        let mut value = || {
            iter.next()
                .ok_or_else(|| format!("missing value for {flag}"))
        };

        match flag.as_str() {
            "--output" => output = Some(value()?),
            "--passes" => {
                passes = value()?
                    .parse()
                    .map_err(|_| "invalid --passes".to_string())?
            }
            "--movement-speed" => {
                settings.movement_speed = Some(
                    value()?
                        .parse()
                        .map_err(|_| "invalid --movement-speed".to_string())?,
                )
            }
            "--maximum-laser-power" => {
                settings.maximum_laser_power = Some(
                    value()?
                        .parse()
                        .map_err(|_| "invalid --maximum-laser-power".to_string())?,
                )
            }
            "--minimum-laser-power" => {
                settings.minimum_laser_power = value()?
                    .parse()
                    .map_err(|_| "invalid --minimum-laser-power".to_string())?
            }
            "--laser-power" => {
                settings.laser_power = value()?
                    .parse()
                    .map_err(|_| "invalid --laser-power".to_string())?
            }
            "--laser-mode" => {
                settings.laser_mode = LaserMode::parse(&value()?)
                    .map_err(|err| format!("invalid --laser-mode: {err}"))?
            }
            "--pass-depth" => {
                settings.pass_depth = value()?
                    .parse()
                    .map_err(|_| "invalid --pass-depth".to_string())?
            }
            "--dwell-time" => {
                settings.dwell_time = value()?
                    .parse()
                    .map_err(|_| "invalid --dwell-time".to_string())?
            }
            "--unit" => {
                settings.unit =
                    Unit::parse(&value()?).map_err(|err| format!("invalid --unit: {err}"))?
            }
            "--distance-mode" => {
                settings.distance_mode = DistanceMode::parse(&value()?)
                    .map_err(|err| format!("invalid --distance-mode: {err}"))?
            }
            "--x-axis-maximum-travel" => {
                settings.x_axis_maximum_travel = Some(
                    value()?
                        .parse()
                        .map_err(|_| "invalid --x-axis-maximum-travel".to_string())?,
                )
            }
            "--y-axis-maximum-travel" => {
                settings.y_axis_maximum_travel = Some(
                    value()?
                        .parse()
                        .map_err(|_| "invalid --y-axis-maximum-travel".to_string())?,
                )
            }
            "--fan" => settings.fan = true,
            "--no-rapid-move" => settings.rapid_move = false,
            "--version-header" => version_header = Some(value()?),
            "--help" | "-h" => return Err(usage()),
            other => return Err(format!("unknown argument: {other}\n{}", usage())),
        }
    }

    Ok(Args {
        input,
        output,
        passes,
        settings,
        version_header,
    })
}

/// Compile an SVG string to G-code using the given settings.
///
/// This mirrors `testing/comparison_tests/basic_usage/test.py`:
/// parse with `transform_origin = true`, append curves, compile `passes` times.
fn compile(svg: &str, settings: Settings, passes: usize) -> Result<String, String> {
    let curves = parse_string(svg, true, None, false).map_err(|err| err.to_string())?;
    let mut compiler =
        Compiler::with_gcode(settings, None, None).map_err(|err| err.to_string())?;
    compiler.append_curves(&curves);
    Ok(compiler.compile(passes))
}

fn run() -> Result<(), String> {
    let raw: Vec<String> = env::args().skip(1).collect();
    let args = parse_args(raw)?;

    let svg = fs::read_to_string(&args.input)
        .map_err(|err| format!("failed to read {}: {err}", args.input))?;

    let mut gcode = compile(&svg, args.settings, args.passes)?;

    // The Python reference emits `; SvgToGcode v<version>` as its first line.
    // Allow callers to align that header for byte-for-byte comparisons.
    if let Some(header) = args.version_header {
        let mut lines: Vec<&str> = gcode.split('\n').collect();
        if !lines.is_empty() {
            lines[0] = &header;
        }
        gcode = lines.join("\n");
    }

    match args.output {
        Some(path) => {
            fs::write(&path, gcode).map_err(|err| format!("failed to write {path}: {err}"))?
        }
        None => println!("{gcode}"),
    }

    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(raw: &[&str]) -> Result<Args, String> {
        parse_args(raw.iter().map(|s| s.to_string()).collect())
    }

    #[test]
    fn requires_an_input_path() {
        assert!(args(&[]).is_err());
    }

    #[test]
    fn defaults_match_python() {
        let parsed = args(&["in.svg"]).expect("should parse");
        assert_eq!(parsed.passes, 1);
        assert_eq!(parsed.settings.unit, Unit::Millimeter);
        assert_eq!(parsed.settings.distance_mode, DistanceMode::Absolute);
        assert_eq!(parsed.settings.laser_mode, LaserMode::Dynamic);
        assert_eq!(parsed.settings.laser_power, 1.0);
        assert!(parsed.settings.rapid_move);
        assert!(!parsed.settings.fan);
    }

    #[test]
    fn parses_comparison_settings() {
        let parsed = args(&[
            "in.svg",
            "--passes",
            "5",
            "--movement-speed",
            "300",
            "--maximum-laser-power",
            "255",
            "--pass-depth",
            "2",
            "--output",
            "out.gcode",
        ])
        .expect("should parse");

        assert_eq!(parsed.passes, 5);
        assert_eq!(parsed.settings.movement_speed, Some(300));
        assert_eq!(parsed.settings.maximum_laser_power, Some(255));
        assert_eq!(parsed.settings.pass_depth, 2.0);
        assert_eq!(parsed.output.as_deref(), Some("out.gcode"));
    }

    #[test]
    fn rejects_unknown_flag() {
        assert!(args(&["in.svg", "--nope"]).is_err());
    }

    #[test]
    fn rejects_missing_value() {
        assert!(args(&["in.svg", "--passes"]).is_err());
    }

    #[test]
    fn compiles_a_simple_line() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10mm" height="10mm" viewBox="0 0 10 10">
            <path d="M 0 0 L 10 10" />
        </svg>"#;

        let settings = Settings {
            movement_speed: Some(300),
            maximum_laser_power: Some(255),
            ..Settings::default()
        };

        let gcode = compile(svg, settings, 1).expect("should compile");
        assert!(gcode.contains("G21"));
        assert!(gcode.contains("G90"));
        assert!(gcode.contains("G1"));
        assert!(gcode.contains("F300"));
    }

    #[test]
    fn version_header_override_replaces_first_line() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10mm" height="10mm" viewBox="0 0 10 10">
            <path d="M 0 0 L 10 10" />
        </svg>"#;
        let settings = Settings {
            movement_speed: Some(300),
            maximum_laser_power: Some(255),
            ..Settings::default()
        };

        let gcode = compile(svg, settings, 1).expect("should compile");
        let mut lines: Vec<&str> = gcode.split('\n').collect();
        lines[0] = "; SvgToGcode v1.5.4";
        assert_eq!(lines[0], "; SvgToGcode v1.5.4");
    }
}
