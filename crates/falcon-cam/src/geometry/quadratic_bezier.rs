//! Quadratic Bézier curve, ported from
//! `svg_to_gcode/geometry/_quadratic_bazier.py`.

use super::curve::Curve;
use super::vector::Vector;

/// A quadratic Bézier curve defined by two endpoints and one control point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuadraticBezier {
    pub start: Vector,
    pub end: Vector,
    pub control: Vector,
}

impl QuadraticBezier {
    /// Construct a quadratic Bézier curve.
    pub fn new(start: Vector, end: Vector, control: Vector) -> Self {
        QuadraticBezier {
            start,
            end,
            control,
        }
    }
}

impl Curve for QuadraticBezier {
    fn point(&self, t: f64) -> Vector {
        let one_minus_t = 1.0 - t;
        let a = one_minus_t.powi(2);
        let b = t.powi(2);
        Vector::new(
            self.control.x + a * (self.start.x - self.control.x) + b * (self.end.x - self.control.x),
            self.control.y + a * (self.start.y - self.control.y) + b * (self.end.y - self.control.y),
        )
    }

    fn derivative(&self, t: f64) -> Vector {
        let one_minus_t = 1.0 - t;
        let a = 2.0 * one_minus_t;
        let b = 2.0 * t;
        Vector::new(
            a * (self.control.x - self.start.x) + b * (self.end.x - self.control.x),
            a * (self.control.y - self.start.y) + b * (self.end.y - self.control.y),
        )
    }

    fn start(&self) -> Vector {
        self.start
    }

    fn end(&self) -> Vector {
        self.end
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> QuadraticBezier {
        QuadraticBezier::new(
            Vector::new(0.0, 0.0),
            Vector::new(10.0, 0.0),
            Vector::new(5.0, 10.0),
        )
    }

    #[test]
    fn endpoints_match() {
        let curve = sample();
        assert_eq!(curve.point(0.0), Vector::new(0.0, 0.0));
        assert_eq!(curve.point(1.0), Vector::new(10.0, 0.0));
    }

    #[test]
    fn midpoint() {
        let curve = sample();
        let mid = curve.point(0.5);
        assert!((mid.x - 5.0).abs() < 1e-12);
        assert!((mid.y - 5.0).abs() < 1e-12);
    }

    #[test]
    fn derivative_at_endpoints() {
        let curve = sample();
        let d0 = curve.derivative(0.0);
        assert!((d0.x - 10.0).abs() < 1e-12);
        assert!((d0.y - 20.0).abs() < 1e-12);
        let d1 = curve.derivative(1.0);
        assert!((d1.x - 10.0).abs() < 1e-12);
        assert!((d1.y - (-20.0)).abs() < 1e-12);
    }
}
