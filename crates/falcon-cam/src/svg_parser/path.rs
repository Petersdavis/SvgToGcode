//! SVG path parsing, ported from `svg_to_gcode/svg_parser/_path.py`.
//!
//! A [`Path`] parses the `d` attribute of an SVG `<path>` element into a list of
//! geometry curves. The tokenizer handles implicit repeated commands, implicit
//! decimals (`.5`), negative-number adjacency (`1-2`) and scientific notation.

use crate::formulas::endpoint_to_center_parameterization;
use crate::geometry::{
    CubicBezier, Curve, EllipticalArc, Line, QuadraticBezier, Vector,
};
use crate::svg_parser::transformation::Transformation;

/// Number of arguments expected by each SVG path command.
fn command_length(command: char) -> Option<usize> {
    Some(match command {
        'M' | 'm' | 'L' | 'l' => 2,
        'H' | 'h' | 'V' | 'v' => 1,
        'Z' | 'z' => 0,
        'C' | 'c' => 6,
        'Q' | 'q' => 4,
        'S' | 's' => 4,
        'T' | 't' => 2,
        'A' | 'a' => 7,
        _ => return None,
    })
}

fn is_command_key(character: char) -> bool {
    command_length(character).is_some()
}

/// A parsed SVG path: a sequence of curves plus parser state.
pub struct Path {
    pub curves: Vec<Box<dyn Curve>>,
    pub initial_point: Vector,
    pub current_point: Vector,
    pub last_control: Option<Vector>,
    pub transformation: Transformation,
}

impl Path {
    /// Parse a path `d` string, applying `transformation` to all points.
    pub fn new(d: &str, transformation: Transformation) -> Self {
        let mut path = Path {
            curves: Vec::new(),
            initial_point: Vector::zero(),
            current_point: Vector::zero(),
            last_control: None,
            transformation,
        };
        path.parse_commands(d);
        path
    }

    /// Parse the SVG command string into curves.
    fn parse_commands(&mut self, d: &str) {
        let mut chars: Vec<char> = d.chars().collect();
        let mut command_key: Option<char> = None;
        let mut command_arguments: Vec<f64> = Vec::new();
        let mut number_str = String::new();

        let mut i = 0;
        while i < chars.len() {
            let character = chars[i];
            let is_numeric = character.is_ascii_digit() || character == '-' || character == '.' || character == 'e';
            let is_delimiter = character.is_whitespace() || character == ',';
            let is_key = is_command_key(character);
            let is_final = i == chars.len() - 1;

            // If the current command is complete but the next token is numeric,
            // duplicate the command key (M -> L, m -> l).
            if let Some(key) = command_key {
                if let Some(expected) = command_length(key) {
                    if command_arguments.len() == expected && is_numeric {
                        let duplicate = match key {
                            'm' => 'l',
                            'M' => 'L',
                            other => other,
                        };
                        chars.insert(i, duplicate);
                        continue;
                    }
                }
            }

            // Accumulate numeric characters.
            if is_numeric {
                number_str.push(character);

                // Insert a delimiter before an adjacent negative number or an
                // implicit decimal.
                let next_is_negative = !is_final && character != 'e' && chars[i + 1] == '-';
                let next_is_implicit_decimal =
                    !is_final && chars[i + 1] == '.' && number_str.contains('.');
                if next_is_negative || next_is_implicit_decimal {
                    chars.insert(i + 1, ',');
                }
            }

            // Complete the current number when a delimiter/key/final is reached.
            if (is_delimiter || is_key || is_final) && !number_str.is_empty() {
                let mut normalized = number_str.clone();
                if normalized.starts_with('.') {
                    normalized = format!("0{normalized}");
                } else if normalized.starts_with("-.") {
                    normalized = format!("-0{}", &normalized[1..]);
                }
                if let Ok(value) = normalized.parse::<f64>() {
                    command_arguments.push(value);
                }
                number_str.clear();
            }

            // On a command key or the final character, flush the previous
            // command and start the new one.
            if is_key || is_final {
                if let Some(key) = command_key {
                    self.add_svg_curve(key, &command_arguments);
                }
                command_key = Some(character);
                command_arguments.clear();
            }

            // A trailing command key (e.g. Z) still needs to be executed.
            if is_key && is_final {
                if let Some(key) = command_key {
                    self.add_svg_curve(key, &command_arguments);
                }
            }

            i += 1;
        }
    }

    /// Dispatch a single SVG command to the appropriate curve builder.
    fn add_svg_curve(&mut self, command_key: char, args: &[f64]) {
        let curve: Option<Box<dyn Curve>> = match command_key {
            'M' => {
                self.absolute_move(args[0], args[1]);
                None
            }
            'm' => {
                self.relative_move(args[0], args[1]);
                None
            }
            'L' => Some(Box::new(self.absolute_line(args[0], args[1]))),
            'l' => Some(Box::new(self.relative_line(args[0], args[1]))),
            'H' => Some(Box::new(self.absolute_horizontal_line(args[0]))),
            'h' => Some(Box::new(self.relative_horizontal_line(args[0]))),
            'V' => Some(Box::new(self.absolute_vertical_line(args[0]))),
            'v' => Some(Box::new(self.relative_vertical_line(args[0]))),
            'Z' | 'z' => Some(Box::new(self.close_path())),
            'C' => Some(Box::new(self.absolute_cubic_bezier(
                args[0], args[1], args[2], args[3], args[4], args[5],
            ))),
            'c' => Some(Box::new(self.relative_cubic_bezier(
                args[0], args[1], args[2], args[3], args[4], args[5],
            ))),
            'S' => Some(self.absolute_cubic_bezier_extension(
                args[0], args[1], args[2], args[3],
            )),
            's' => Some(self.relative_cubic_bezier_extension(
                args[0], args[1], args[2], args[3],
            )),
            'Q' => Some(Box::new(
                self.absolute_quadratic_bezier(args[0], args[1], args[2], args[3]),
            )),
            'q' => Some(Box::new(
                self.relative_quadratic_bezier(args[0], args[1], args[2], args[3]),
            )),
            'T' => Some(self.absolute_quadratic_bezier_extension(args[0], args[1])),
            't' => Some(self.relative_quadratic_bezier_extension(args[0], args[1])),
            'A' => Some(Box::new(self.absolute_arc(
                args[0], args[1], args[2], args[3], args[4], args[5], args[6],
            ))),
            'a' => Some(Box::new(self.relative_arc(
                args[0], args[1], args[2], args[3], args[4], args[5], args[6],
            ))),
            _ => None,
        };

        if let Some(curve) = curve {
            self.curves.push(curve);
        }
    }

    fn absolute_move(&mut self, x: f64, y: f64) {
        self.initial_point = Vector::new(x, y);
        self.current_point = Vector::new(x, y);
    }

    fn relative_move(&mut self, dx: f64, dy: f64) {
        let point = self.current_point + Vector::new(dx, dy);
        self.absolute_move(point.x, point.y);
    }

    fn absolute_line(&mut self, x: f64, y: f64) -> Line {
        let start = self.current_point;
        let end = Vector::new(x, y);
        let line = Line::new(
            self.transformation.apply_affine_transformation(start),
            self.transformation.apply_affine_transformation(end),
        );
        self.current_point = end;
        line
    }

    fn relative_line(&mut self, dx: f64, dy: f64) -> Line {
        let point = self.current_point + Vector::new(dx, dy);
        self.absolute_line(point.x, point.y)
    }

    fn absolute_horizontal_line(&mut self, x: f64) -> Line {
        self.absolute_line(x, self.current_point.y)
    }

    fn relative_horizontal_line(&mut self, dx: f64) -> Line {
        self.absolute_horizontal_line(self.current_point.x + dx)
    }

    fn absolute_vertical_line(&mut self, y: f64) -> Line {
        self.absolute_line(self.current_point.x, y)
    }

    fn relative_vertical_line(&mut self, dy: f64) -> Line {
        self.absolute_vertical_line(self.current_point.y + dy)
    }

    fn close_path(&mut self) -> Line {
        let initial = self.initial_point;
        self.absolute_line(initial.x, initial.y)
    }

    fn absolute_cubic_bezier(
        &mut self,
        control1_x: f64,
        control1_y: f64,
        control2_x: f64,
        control2_y: f64,
        x: f64,
        y: f64,
    ) -> CubicBezier {
        let trans_start = self
            .transformation
            .apply_affine_transformation(self.current_point);
        let trans_end = self
            .transformation
            .apply_affine_transformation(Vector::new(x, y));
        let trans_control1 = self
            .transformation
            .apply_affine_transformation(Vector::new(control1_x, control1_y));
        let trans_control2 = self
            .transformation
            .apply_affine_transformation(Vector::new(control2_x, control2_y));

        let cubic = CubicBezier::new(trans_start, trans_end, trans_control1, trans_control2);
        self.last_control = Some(Vector::new(control2_x, control2_y));
        self.current_point = Vector::new(x, y);
        cubic
    }

    fn relative_cubic_bezier(
        &mut self,
        dx1: f64,
        dy1: f64,
        dx2: f64,
        dy2: f64,
        dx: f64,
        dy: f64,
    ) -> CubicBezier {
        let cx = self.current_point.x;
        let cy = self.current_point.y;
        self.absolute_cubic_bezier(cx + dx1, cy + dy1, cx + dx2, cy + dy2, cx + dx, cy + dy)
    }

    fn absolute_cubic_bezier_extension(&mut self, x2: f64, y2: f64, x: f64, y: f64) -> Box<dyn Curve> {
        let start = self.current_point;
        let control2 = Vector::new(x2, y2);
        let end = Vector::new(x, y);

        let curve: Box<dyn Curve> = if let Some(last_control) = self.last_control {
            let control1 = start * 2.0 - last_control;
            Box::new(self.absolute_cubic_bezier(control1.x, control1.y, control2.x, control2.y, end.x, end.y))
        } else {
            Box::new(self.absolute_quadratic_bezier(control2.x, control2.y, end.x, end.y))
        };

        self.current_point = end;
        curve
    }

    fn relative_cubic_bezier_extension(&mut self, dx2: f64, dy2: f64, dx: f64, dy: f64) -> Box<dyn Curve> {
        let cx = self.current_point.x;
        let cy = self.current_point.y;
        self.absolute_cubic_bezier_extension(cx + dx2, cy + dy2, cx + dx, cy + dy)
    }

    fn absolute_quadratic_bezier(
        &mut self,
        control1_x: f64,
        control1_y: f64,
        x: f64,
        y: f64,
    ) -> QuadraticBezier {
        let trans_end = self
            .transformation
            .apply_affine_transformation(self.current_point);
        let trans_new_end = self
            .transformation
            .apply_affine_transformation(Vector::new(x, y));
        let trans_control1 = self
            .transformation
            .apply_affine_transformation(Vector::new(control1_x, control1_y));

        let quadratic = QuadraticBezier::new(trans_end, trans_new_end, trans_control1);
        self.last_control = Some(Vector::new(control1_x, control1_y));
        self.current_point = Vector::new(x, y);
        quadratic
    }

    fn relative_quadratic_bezier(
        &mut self,
        dx1: f64,
        dy1: f64,
        dx: f64,
        dy: f64,
    ) -> QuadraticBezier {
        let cx = self.current_point.x;
        let cy = self.current_point.y;
        self.absolute_quadratic_bezier(cx + dx1, cy + dy1, cx + dx, cy + dy)
    }

    fn absolute_quadratic_bezier_extension(&mut self, x: f64, y: f64) -> Box<dyn Curve> {
        let start = self.current_point;
        let end = Vector::new(x, y);

        let curve: Box<dyn Curve> = if let Some(last_control) = self.last_control {
            let control = start * 2.0 - last_control;
            Box::new(self.absolute_quadratic_bezier(control.x, control.y, end.x, end.y))
        } else {
            Box::new(self.absolute_quadratic_bezier(start.x, start.y, end.x, end.y))
        };

        self.current_point = end;
        curve
    }

    fn relative_quadratic_bezier_extension(&mut self, dx: f64, dy: f64) -> Box<dyn Curve> {
        let cx = self.current_point.x;
        let cy = self.current_point.y;
        self.absolute_quadratic_bezier_extension(cx + dx, cy + dy)
    }

    #[allow(clippy::too_many_arguments)]
    fn absolute_arc(
        &mut self,
        rx: f64,
        ry: f64,
        deg_from_horizontal: f64,
        large_arc_flag: f64,
        sweep_flag: f64,
        x: f64,
        y: f64,
    ) -> EllipticalArc {
        let end = Vector::new(x, y);
        let start = self.current_point;
        let radii = Vector::new(rx, ry);
        let rotation_rad = deg_from_horizontal.to_radians();

        assert!(
            (start - end).magnitude() != 0.0,
            "start and end points can't be equal"
        );

        let (radii, center, start_angle, sweep_angle) = endpoint_to_center_parameterization(
            start,
            end,
            radii,
            rotation_rad,
            large_arc_flag as i32,
            sweep_flag as i32,
        );

        let transformation = self.transformation.clone();
        let arc = EllipticalArc::new(
            center,
            radii,
            rotation_rad,
            start_angle,
            sweep_angle,
            Some(Box::new(transformation)),
        );

        self.current_point = end;
        arc
    }

    #[allow(clippy::too_many_arguments)]
    fn relative_arc(
        &mut self,
        rx: f64,
        ry: f64,
        deg_from_horizontal: f64,
        large_arc_flag: f64,
        sweep_flag: f64,
        dx: f64,
        dy: f64,
    ) -> EllipticalArc {
        let cx = self.current_point.x;
        let cy = self.current_point.y;
        self.absolute_arc(
            rx,
            ry,
            deg_from_horizontal,
            large_arc_flag,
            sweep_flag,
            cx + dx,
            cy + dy,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity() -> Transformation {
        Transformation::new()
    }

    #[test]
    fn parses_simple_line() {
        let path = Path::new("M 0 0 L 10 0", identity());
        assert_eq!(path.curves.len(), 1);
        assert!((path.curves[0].start() - Vector::new(0.0, 0.0)).magnitude() < 1e-9);
        assert!((path.curves[0].end() - Vector::new(10.0, 0.0)).magnitude() < 1e-9);
    }

    #[test]
    fn implicit_lineto_after_moveto() {
        // "M 0 0 10 0" -> move then implicit line
        let path = Path::new("M 0 0 10 0", identity());
        assert_eq!(path.curves.len(), 1);
        assert!((path.curves[0].end() - Vector::new(10.0, 0.0)).magnitude() < 1e-9);
    }

    #[test]
    fn parses_horizontal_and_vertical() {
        let path = Path::new("M 0 0 H 10 V 10", identity());
        assert_eq!(path.curves.len(), 2);
        assert!((path.curves[0].end() - Vector::new(10.0, 0.0)).magnitude() < 1e-9);
        assert!((path.curves[1].end() - Vector::new(10.0, 10.0)).magnitude() < 1e-9);
    }

    #[test]
    fn parses_close_path() {
        let path = Path::new("M 0 0 L 10 0 L 10 10 Z", identity());
        assert_eq!(path.curves.len(), 3);
        assert!((path.curves[2].end() - Vector::new(0.0, 0.0)).magnitude() < 1e-9);
    }

    #[test]
    fn parses_cubic_bezier() {
        let path = Path::new("M 0 0 C 0 10 10 10 10 0", identity());
        assert_eq!(path.curves.len(), 1);
        assert!((path.curves[0].end() - Vector::new(10.0, 0.0)).magnitude() < 1e-9);
    }

    #[test]
    fn parses_quadratic_bezier() {
        let path = Path::new("M 0 0 Q 5 10 10 0", identity());
        assert_eq!(path.curves.len(), 1);
        assert!((path.curves[0].end() - Vector::new(10.0, 0.0)).magnitude() < 1e-9);
    }

    #[test]
    fn parses_arc() {
        let path = Path::new("M 1 0 A 1 1 0 0 1 0 1", identity());
        assert_eq!(path.curves.len(), 1);
        assert!((path.curves[0].end() - Vector::new(0.0, 1.0)).magnitude() < 1e-6);
    }

    #[test]
    fn handles_implicit_decimals_and_negatives() {
        let path = Path::new("M0 0L.5-.5", identity());
        assert_eq!(path.curves.len(), 1);
        assert!((path.curves[0].end() - Vector::new(0.5, -0.5)).magnitude() < 1e-9);
    }

    #[test]
    fn applies_transformation() {
        let mut transformation = Transformation::new();
        transformation.add_translation(100.0, 0.0);
        let path = Path::new("M 0 0 L 10 0", transformation);
        assert!((path.curves[0].start() - Vector::new(100.0, 0.0)).magnitude() < 1e-9);
        assert!((path.curves[0].end() - Vector::new(110.0, 0.0)).magnitude() < 1e-9);
    }
}
