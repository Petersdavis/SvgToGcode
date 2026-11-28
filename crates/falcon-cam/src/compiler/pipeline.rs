//! Compiler pipeline, ported from `svg_to_gcode/compiler/_compiler.py`.
//!
//! The Python `Compiler` class assembles header/body/footer command lists and
//! joins them into a G-code program. This port keeps the same structure but
//! uses a generic [`Interface`] implementation so callers can plug in the
//! standard [`Gcode`] interface or a custom one.
//!
//! Raster-image support (`RasterImage`, `image2gcode`, base64 decoding) is not
//! ported here; it depends on image-decoding crates and is out of scope for the
//! core business-logic port.

use crate::compiler::interfaces::{Gcode, Interface};
use crate::compiler::settings::Settings;
use crate::error::{CompileError, CompileResult};
use crate::geometry::{Curve, LineSegmentChain, Vector};
use crate::TOLERANCES;

/// The compiler pipeline, ported from Python's `Compiler`.
pub struct Compiler<I: Interface> {
    interface: I,
    settings: Settings,
    header: Vec<String>,
    footer: Vec<String>,
    /// G-code generated from path curves.
    body: Vec<String>,
    /// Bounding box `[min, max]` accumulated while appending line chains.
    bounding_box: Option<[Vector; 2]>,
    /// Number of decimal places used when emitting coordinates.
    precision: usize,
}

impl Compiler<Gcode> {
    /// Create a compiler using the standard [`Gcode`] interface.
    pub fn with_gcode(
        settings: Settings,
        custom_header: Option<Vec<String>>,
        custom_footer: Option<Vec<String>>,
    ) -> CompileResult<Self> {
        Self::new(Gcode::new(), settings, custom_header, custom_footer)
    }
}

impl<I: Interface> Compiler<I> {
    /// Create a new compiler.
    ///
    /// Mirrors the Python constructor: validates settings, applies machine
    /// parameters to the interface, and builds the header/footer.
    pub fn new(
        mut interface: I,
        settings: Settings,
        custom_header: Option<Vec<String>>,
        custom_footer: Option<Vec<String>>,
    ) -> CompileResult<Self> {
        settings.validate()?;

        interface.set_machine_parameters(&settings);

        let header = vec![
            interface.code_initialize(),
            interface.set_unit(settings.unit.as_str()),
            interface.set_distance_mode(settings.distance_mode.as_str()),
        ]
        .into_iter()
        .chain(custom_header.unwrap_or_default())
        .collect();

        let footer = match custom_footer {
            Some(footer) => footer,
            None => vec![interface.laser_off(), interface.program_end()],
        };

        let precision = TOLERANCES.operation.log10().abs().round() as usize;

        Ok(Self {
            interface,
            settings,
            header,
            footer,
            body: Vec::new(),
            bounding_box: None,
            precision,
        })
    }

    /// Access the underlying interface.
    pub fn interface(&self) -> &I {
        &self.interface
    }

    /// Access the underlying interface mutably.
    pub fn interface_mut(&mut self) -> &mut I {
        &mut self.interface
    }

    /// Access the accumulated body commands.
    pub fn body(&self) -> &[String] {
        &self.body
    }

    /// Access the accumulated bounding box, if any.
    pub fn bounding_box(&self) -> Option<[Vector; 2]> {
        self.bounding_box
    }

    /// Assemble the header, body and footer into a G-code program.
    ///
    /// `passes` repeats the body; between passes (when `pass_depth > 0`) the
    /// tool is moved down by `pass_depth`.
    pub fn compile(&mut self, passes: usize) -> String {
        let mut gcode: Vec<String> = vec![
            "; SvgToGcode (Rust port)".to_string(),
            format!(
                "; GRBL 1.1, unit={}, {} coordinates",
                self.settings.unit.as_str(),
                self.settings.distance_mode.as_str()
            ),
        ];

        if let Some([min, max]) = self.bounding_box {
            gcode.push(format!(
                "; Boundingbox: (X{},Y{}) to (X{},Y{})",
                format_coordinate(min.x, self.precision),
                format_coordinate(min.y, self.precision),
                format_coordinate(max.x, self.precision),
                format_coordinate(max.y, self.precision),
            ));

            if !self.check_bounds() {
                if self.settings.distance_mode.as_str() == "absolute"
                    && self.check_axis_maximum_travel()
                {
                    gcode.push(format!(
                        "; WARNING: Cut is not within machine bounds of X[0,{}], Y[0,{}]",
                        self.settings.x_axis_maximum_travel.unwrap_or(0),
                        self.settings.y_axis_maximum_travel.unwrap_or(0),
                    ));
                } else if !self.check_axis_maximum_travel() {
                    gcode.push(
                        "; WARNING: Please define machine cutting area, set parameter: 'x_axis_maximum_travel' and 'y_axis_maximum_travel'"
                            .to_string(),
                    );
                } else {
                    gcode.push(format!(
                        "; WARNING: distance mode is not absolute: {}",
                        self.settings.distance_mode.as_str()
                    ));
                }
            }
        }

        gcode.extend(self.header.iter().cloned());

        for i in 0..passes {
            gcode.push(format!("; pass #{}", i + 1));
            gcode.extend(self.body.iter().cloned());

            if i < passes - 1 && self.settings.pass_depth > 0.0 {
                gcode.push(self.interface.laser_off());
                gcode.push(self.interface.set_relative_coordinates());
                gcode.push(self.interface.linear_move(None, None, Some(-self.settings.pass_depth)));
                gcode.push(self.interface.set_distance_mode(self.settings.distance_mode.as_str()));
            }
        }

        gcode.extend(self.footer.iter().cloned());

        gcode
            .into_iter()
            .filter(|command| !command.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Append a line chain to the body, emitting moves and tracking bounds.
    pub fn append_line_chain(&mut self, line_chain: &LineSegmentChain) {
        if line_chain.chain_size() == 0 {
            return;
        }

        let mut code: Vec<String> = Vec::new();
        let start = line_chain.get(0).map(|line| line.start).unwrap_or(Vector::zero());

        let needs_move = match self.interface.position() {
            None => true,
            Some(pos) => (pos - start).magnitude() > TOLERANCES.operation,
        };

        if needs_move {
            if self.interface.position().is_none() || self.settings.rapid_move {
                code = vec![
                    self.interface.laser_off(),
                    self.interface.rapid_move(Some(start.x), Some(start.y), None),
                    self.interface.set_movement_speed(self.settings.movement_speed.unwrap_or(0)),
                    self.interface.set_laser_mode(self.settings.laser_mode.as_str()),
                    self.interface.set_laser_power(self.settings.laser_power),
                ];

                if self.bounding_box.is_none() {
                    self.bounding_box = Some([start, start]);
                }
            } else {
                code = vec![
                    self.interface.set_laser_mode(self.settings.laser_mode.as_str()),
                    self.interface.set_laser_power(0.0),
                    self.interface.set_movement_speed(self.settings.movement_speed.unwrap_or(0)),
                    self.interface.linear_move(Some(start.x), Some(start.y), None),
                    self.interface.set_laser_power(self.settings.laser_power),
                ];
            }

            if self.settings.dwell_time > 0.0 {
                code.insert(0, self.interface.dwell(self.settings.dwell_time));
            }
        }

        for line in line_chain.iter() {
            code.push(self.interface.linear_move(Some(line.end.x), Some(line.end.y), None));
            if let Some([min, max]) = self.bounding_box.as_mut() {
                if line.end.x < min.x {
                    min.x = line.end.x;
                }
                if line.end.y < min.y {
                    min.y = line.end.y;
                }
                if line.end.x > max.x {
                    max.x = line.end.x;
                }
                if line.end.y > max.y {
                    max.y = line.end.y;
                }
            }
        }

        self.body.extend(code);
    }

    /// Approximate each curve as a line chain and append it to the body.
    pub fn append_curves(&mut self, curves: &[Box<dyn Curve>]) {
        for curve in curves {
            let approximation = LineSegmentChain::line_segment_approximation(
                curve.as_ref(),
                11.0 / 10.0,
                None,
                None,
            );
            self.append_line_chain(&approximation);
        }
    }

    /// Whether both machine travel limits are defined.
    pub fn check_axis_maximum_travel(&self) -> bool {
        self.settings.has_axis_maximum_travel()
    }

    /// Check whether the accumulated bounding box is within the machine area.
    pub fn check_bounds(&self) -> bool {
        if self.settings.distance_mode.as_str() != "absolute" || !self.check_axis_maximum_travel() {
            return false;
        }

        let Some([min, max]) = self.bounding_box else {
            return false;
        };

        let machine_max = Vector::new(
            self.settings.x_axis_maximum_travel.unwrap_or(0) as f64,
            self.settings.y_axis_maximum_travel.unwrap_or(0) as f64,
        );
        let unit_factor = self.settings.unit.to_mm_factor();

        min.x >= 0.0
            && min.y >= 0.0
            && max.x * unit_factor <= machine_max.x
            && max.y * unit_factor <= machine_max.y
    }
}

/// Format a coordinate, dropping the decimal part when the value is integral.
fn format_coordinate(value: f64, precision: usize) -> String {
    if value.fract() == 0.0 {
        format!("{value:.0}")
    } else {
        format!("{value:.precision$}")
    }
}

/// Convenience: compile a set of curves to G-code using the standard interface.
pub fn compile_curves(
    curves: &[Box<dyn Curve>],
    settings: Settings,
    passes: usize,
) -> CompileResult<String> {
    let mut compiler = Compiler::with_gcode(settings, None, None)?;
    compiler.append_curves(curves);
    Ok(compiler.compile(passes))
}

/// Convenience: compile an SVG string to G-code.
pub fn compile_svg(
    svg: &str,
    settings: Settings,
    passes: usize,
) -> CompileResult<String> {
    let curves = crate::svg_parser::parse_string(svg, true, None, false)
        .map_err(|err| CompileError::malformed_svg(err.to_string()))?;
    compile_curves(&curves, settings, passes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compiler::settings::{DistanceMode, LaserMode, Unit};
    use crate::geometry::Line;

    fn valid_settings() -> Settings {
        Settings {
            maximum_laser_power: Some(1000),
            movement_speed: Some(500),
            ..Settings::default()
        }
    }

    fn line_chain() -> LineSegmentChain {
        let mut chain = LineSegmentChain::new();
        chain.append(Line::new(Vector::new(0.0, 0.0), Vector::new(10.0, 0.0)));
        chain.append(Line::new(Vector::new(10.0, 0.0), Vector::new(10.0, 10.0)));
        chain
    }

    #[test]
    fn rejects_invalid_settings() {
        let result = Compiler::with_gcode(Settings::default(), None, None);
        assert!(result.is_err());
    }

    #[test]
    fn header_contains_initialize_unit_and_distance() {
        let compiler = Compiler::with_gcode(valid_settings(), None, None).unwrap();
        let code = {
            let mut compiler = compiler;
            compiler.compile(1)
        };
        assert!(code.contains("G0 G17 G40 G54 G94"));
        assert!(code.contains("G21"));
        assert!(code.contains("G90"));
    }

    #[test]
    fn empty_body_still_compiles_header_and_footer() {
        let mut compiler = Compiler::with_gcode(valid_settings(), None, None).unwrap();
        let code = compiler.compile(1);
        assert!(code.contains("; pass #1"));
        assert!(code.contains("M2"));
    }

    #[test]
    fn appending_line_chain_emits_moves_and_bounds() {
        let mut compiler = Compiler::with_gcode(valid_settings(), None, None).unwrap();
        compiler.append_line_chain(&line_chain());
        let code = compiler.compile(1);
        assert!(code.contains("G0 X0 Y0"));
        // Only changed coordinates are emitted: the first segment moves in X
        // (Y stays 0), the second moves in Y (X stays 10).
        assert!(code.contains("G1 X10"));
        assert!(code.contains("G1 Y10"));
        let bbox = compiler.bounding_box().unwrap();
        assert_eq!(bbox[0], Vector::new(0.0, 0.0));
        assert_eq!(bbox[1], Vector::new(10.0, 10.0));
    }

    #[test]
    fn multiple_passes_repeat_body() {
        let mut compiler = Compiler::with_gcode(valid_settings(), None, None).unwrap();
        compiler.append_line_chain(&line_chain());
        let code = compiler.compile(2);
        assert!(code.contains("; pass #1"));
        assert!(code.contains("; pass #2"));
    }

    #[test]
    fn pass_depth_inserts_z_move_between_passes() {
        let settings = Settings {
            pass_depth: 1.5,
            ..valid_settings()
        };
        let mut compiler = Compiler::with_gcode(settings, None, None).unwrap();
        compiler.append_line_chain(&line_chain());
        let code = compiler.compile(2);
        // Between passes: laser off, relative coords, Z move, restore distance mode.
        assert!(code.contains("G91"));
        assert!(code.contains("Z-1.5"));
    }

    #[test]
    fn bounds_check_within_machine_area() {
        let settings = Settings {
            x_axis_maximum_travel: Some(200),
            y_axis_maximum_travel: Some(200),
            ..valid_settings()
        };
        let mut compiler = Compiler::with_gcode(settings, None, None).unwrap();
        compiler.append_line_chain(&line_chain());
        assert!(compiler.check_bounds());
    }

    #[test]
    fn bounds_check_outside_machine_area() {
        let settings = Settings {
            x_axis_maximum_travel: Some(5),
            y_axis_maximum_travel: Some(5),
            ..valid_settings()
        };
        let mut compiler = Compiler::with_gcode(settings, None, None).unwrap();
        compiler.append_line_chain(&line_chain());
        assert!(!compiler.check_bounds());
    }

    #[test]
    fn bounds_warning_emitted_when_outside() {
        let settings = Settings {
            x_axis_maximum_travel: Some(5),
            y_axis_maximum_travel: Some(5),
            ..valid_settings()
        };
        let mut compiler = Compiler::with_gcode(settings, None, None).unwrap();
        compiler.append_line_chain(&line_chain());
        let code = compiler.compile(1);
        assert!(code.contains("WARNING: Cut is not within machine bounds"));
    }

    #[test]
    fn custom_header_and_footer_are_used() {
        let mut compiler = Compiler::with_gcode(
            valid_settings(),
            Some(vec!["; custom header".to_string()]),
            Some(vec!["; custom footer".to_string()]),
        )
        .unwrap();
        let code = compiler.compile(1);
        assert!(code.contains("; custom header"));
        assert!(code.contains("; custom footer"));
        assert!(!code.contains("M2"));
    }

    #[test]
    fn compile_curves_approximates_and_emits() {
        let curves: Vec<Box<dyn Curve>> =
            vec![Box::new(Line::new(Vector::new(0.0, 0.0), Vector::new(5.0, 5.0)))];
        let code = compile_curves(&curves, valid_settings(), 1).unwrap();
        assert!(code.contains("G1 X5 Y5"));
    }

    #[test]
    fn compile_svg_parses_and_emits() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">
            <path d="M 0 0 L 10 10" />
        </svg>"#;
        let code = compile_svg(svg, valid_settings(), 1).unwrap();
        assert!(code.contains("G1"));
    }

    #[test]
    fn settings_enums_round_trip_in_header() {
        let settings = Settings {
            unit: Unit::Inch,
            distance_mode: DistanceMode::Incremental,
            laser_mode: LaserMode::Constant,
            ..valid_settings()
        };
        let mut compiler = Compiler::with_gcode(settings, None, None).unwrap();
        let code = compiler.compile(1);
        assert!(code.contains("G20"));
        assert!(code.contains("G91"));
    }
}
