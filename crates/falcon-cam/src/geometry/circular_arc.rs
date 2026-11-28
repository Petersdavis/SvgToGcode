//! Circular arc, ported from `svg_to_gcode/geometry/_circular_arc.py`.

use super::curve::{linear_map, Curve};
use super::vector::Vector;
use crate::TOLERANCES;

/// A circular arc defined by its start, end and center points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CircularArc {
    pub start: Vector,
    pub end: Vector,
    pub center: Vector,
    pub radius: f64,
    pub start_angle: f64,
    pub end_angle: f64,
}

impl CircularArc {
    /// Construct a circular arc, deriving radius and angles from the points.
    pub fn new(start: Vector, end: Vector, center: Vector) -> Self {
        let radius = (start - center).magnitude();
        let mut arc = CircularArc {
            start,
            end,
            center,
            radius,
            start_angle: 0.0,
            end_angle: 0.0,
        };
        arc.start_angle = arc.point_to_angle(start);
        arc.end_angle = arc.point_to_angle(end);
        arc
    }

    /// Arc length.
    pub fn length(&self) -> f64 {
        (self.start_angle - self.end_angle).abs() * self.radius
    }

    /// Convert an angle (radians) to a point on the arc.
    pub fn angle_to_point(&self, rad: f64) -> Vector {
        let at_origin = Vector::new(self.radius * rad.cos(), self.radius * rad.sin());
        at_origin + self.center
    }

    /// Convert a point to an angle relative to the center.
    pub fn point_to_angle(&self, point: Vector) -> f64 {
        let translated = (point - self.center) / self.radius;
        translated.x.acos()
    }

    /// Validate the arc invariants, panicking on violation (mirrors Python
    /// `sanity_check` which raises `ValueError`).
    pub fn validate(&self) {
        let input_tol = TOLERANCES.input;
        assert!(
            (self.start - self.end).magnitude() > input_tol,
            "Arc is a point. The start and the end points are equivalent."
        );
        assert!(
            (self.start - self.center).magnitude() > input_tol,
            "Arc is a line. The start and the center points are equivalent."
        );
        assert!(
            (self.end - self.center).magnitude() > input_tol,
            "Arc is a line. The end and the center points are equivalent."
        );
        assert!(
            ((self.start - self.center).magnitude() - (self.end - self.center).magnitude()).abs()
                < input_tol,
            "Center is not equidistant to the start and end points within tolerance."
        );
    }
}

impl Curve for CircularArc {
    fn point(&self, t: f64) -> Vector {
        let angle = linear_map(self.start_angle, self.end_angle, t);
        self.angle_to_point(angle)
    }

    fn derivative(&self, t: f64) -> Vector {
        let position = self.point(t);
        let value = (self.center.x - position.x) / (position.y - self.center.y);
        Vector::new(value, value)
    }

    fn start(&self) -> Vector {
        self.start
    }

    fn end(&self) -> Vector {
        self.end
    }

    fn sanity_check(&self) {
        self.validate();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    #[test]
    fn radius_and_angles() {
        let arc = CircularArc::new(
            Vector::new(1.0, 0.0),
            Vector::new(0.0, 1.0),
            Vector::new(0.0, 0.0),
        );
        assert!((arc.radius - 1.0).abs() < 1e-12);
        assert!((arc.start_angle - 0.0).abs() < 1e-12);
        assert!((arc.end_angle - PI / 2.0).abs() < 1e-12);
    }

    #[test]
    fn length_is_quarter_circle() {
        let arc = CircularArc::new(
            Vector::new(1.0, 0.0),
            Vector::new(0.0, 1.0),
            Vector::new(0.0, 0.0),
        );
        assert!((arc.length() - PI / 2.0).abs() < 1e-12);
    }

    #[test]
    fn point_endpoints() {
        let arc = CircularArc::new(
            Vector::new(1.0, 0.0),
            Vector::new(0.0, 1.0),
            Vector::new(0.0, 0.0),
        );
        let p0 = arc.point(0.0);
        assert!((p0.x - 1.0).abs() < 1e-12);
        assert!((p0.y - 0.0).abs() < 1e-12);
        let p1 = arc.point(1.0);
        assert!((p1.x - 0.0).abs() < 1e-12);
        assert!((p1.y - 1.0).abs() < 1e-12);
    }

    #[test]
    fn validate_accepts_valid_arc() {
        let arc = CircularArc::new(
            Vector::new(1.0, 0.0),
            Vector::new(0.0, 1.0),
            Vector::new(0.0, 0.0),
        );
        arc.validate();
    }
}
