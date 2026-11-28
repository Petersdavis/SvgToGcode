//! Cubic Bézier curve, ported from `svg_to_gcode/geometry/_cubic_bazier.py`.
//!
//! Note: the Python module is spelled `_cubic_bazier.py` (sic); the Rust type is
//! spelled correctly as `CubicBezier`.

use super::curve::Curve;
use super::vector::Vector;

/// A cubic Bézier curve defined by two endpoints and two control points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CubicBezier {
    pub start: Vector,
    pub end: Vector,
    pub control1: Vector,
    pub control2: Vector,
}

impl CubicBezier {
    /// Construct a cubic Bézier curve.
    pub fn new(start: Vector, end: Vector, control1: Vector, control2: Vector) -> Self {
        CubicBezier {
            start,
            end,
            control1,
            control2,
        }
    }
}

impl Curve for CubicBezier {
    fn point(&self, t: f64) -> Vector {
        let one_minus_t = 1.0 - t;
        let a = one_minus_t.powi(3);
        let b = 3.0 * one_minus_t.powi(2) * t;
        let c = 3.0 * one_minus_t * t.powi(2);
        let d = t.powi(3);
        Vector::new(
            a * self.start.x + b * self.control1.x + c * self.control2.x + d * self.end.x,
            a * self.start.y + b * self.control1.y + c * self.control2.y + d * self.end.y,
        )
    }

    fn derivative(&self, t: f64) -> Vector {
        let one_minus_t = 1.0 - t;
        let a = 3.0 * one_minus_t.powi(2);
        let b = 6.0 * one_minus_t * t;
        let c = 3.0 * t.powi(2);
        Vector::new(
            a * (self.control1.x - self.start.x)
                + b * (self.control2.x - self.control1.x)
                + c * (self.end.x - self.control2.x),
            a * (self.control1.y - self.start.y)
                + b * (self.control2.y - self.control1.y)
                + c * (self.end.y - self.control2.y),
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

    fn sample() -> CubicBezier {
        CubicBezier::new(
            Vector::new(0.0, 0.0),
            Vector::new(10.0, 0.0),
            Vector::new(0.0, 10.0),
            Vector::new(10.0, 10.0),
        )
    }

    #[test]
    fn endpoints_match() {
        let curve = sample();
        assert_eq!(curve.point(0.0), Vector::new(0.0, 0.0));
        assert_eq!(curve.point(1.0), Vector::new(10.0, 0.0));
    }

    #[test]
    fn midpoint_is_symmetric() {
        let curve = sample();
        let mid = curve.point(0.5);
        assert!((mid.x - 5.0).abs() < 1e-12);
        assert!((mid.y - 7.5).abs() < 1e-12);
    }

    #[test]
    fn derivative_at_endpoints() {
        let curve = sample();
        // derivative(0) = 3*(control1 - start)
        let d0 = curve.derivative(0.0);
        assert!((d0.x - 0.0).abs() < 1e-12);
        assert!((d0.y - 30.0).abs() < 1e-12);
        // derivative(1) = 3*(end - control2)
        let d1 = curve.derivative(1.0);
        assert!((d1.x - 0.0).abs() < 1e-12);
        assert!((d1.y - (-30.0)).abs() < 1e-12);
    }
}
