//! The abstract `Curve` contract, ported from
//! `svg_to_gcode/geometry/_abstract_curve.py`.
//!
//! Python uses an abstract base class with `point(t)` and `derivative(t)`.
//! In Rust we model this as a trait. `max_distance` is provided as a free
//! function operating on any two `Curve` implementors.

use super::vector::Vector;

/// A parametric curve defined over `t ∈ [0, 1]`.
pub trait Curve {
    /// The point on the curve at parameter `t`.
    fn point(&self, t: f64) -> Vector;

    /// The derivative (tangent) of the curve at parameter `t`.
    fn derivative(&self, t: f64) -> Vector;

    /// The start point of the curve.
    fn start(&self) -> Vector;

    /// The end point of the curve.
    fn end(&self) -> Vector;

    /// Validate the curve's invariants. Implementations may panic on violation,
    /// mirroring the Python `sanity_check` assertions.
    fn sanity_check(&self) {}

    /// Approximate the arc length of the curve by sampling.
    ///
    /// Concrete types that can compute their length exactly (e.g. [`Line`])
    /// should override this. The Python package defines `length()` per class;
    /// this default provides a reasonable fallback for arbitrary curves.
    fn length(&self) -> f64 {
        const SAMPLES: usize = 64;
        let mut length = 0.0;
        let mut previous = self.point(0.0);
        for i in 1..=SAMPLES {
            let t = i as f64 / SAMPLES as f64;
            let current = self.point(t);
            length += (current - previous).magnitude();
            previous = current;
        }
        length
    }
}

/// Compute the maximum distance between two curves over the given parameter
/// ranges, sampled at `samples` interior points.
///
/// Ported from `Curve.max_distance`. The Python version samples at
/// `t = (i + 1) / (samples + 1)` for `i in 0..samples` and linearly maps each
/// sample into the supplied ranges.
pub fn max_distance(
    curve1: &dyn Curve,
    curve2: &dyn Curve,
    t_range1: (f64, f64),
    t_range2: (f64, f64),
    samples: usize,
) -> f64 {
    let mut max = 0.0_f64;
    for i in 0..samples {
        let t = (i as f64 + 1.0) / (samples as f64 + 1.0);
        let t1 = linear_map(t_range1.0, t_range1.1, t);
        let t2 = linear_map(t_range2.0, t_range2.1, t);
        let distance = (curve1.point(t1) - curve2.point(t2)).magnitude();
        if distance > max {
            max = distance;
        }
    }
    max
}

/// Linear map from `t ∈ [0, 1]` to `t' ∈ [min, max]`.
///
/// Duplicated here (rather than importing `formulas`) to keep the geometry
/// module self-contained; `formulas::linear_map` is the canonical definition.
pub fn linear_map(min: f64, max: f64, t: f64) -> f64 {
    (max - min) * t + min
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::line::Line;

    #[test]
    fn linear_map_endpoints() {
        assert_eq!(linear_map(0.0, 10.0, 0.0), 0.0);
        assert_eq!(linear_map(0.0, 10.0, 1.0), 10.0);
        assert_eq!(linear_map(2.0, 4.0, 0.5), 3.0);
    }

    #[test]
    fn max_distance_between_parallel_lines() {
        let a = Line::new(Vector::new(0.0, 0.0), Vector::new(10.0, 0.0));
        let b = Line::new(Vector::new(0.0, 3.0), Vector::new(10.0, 3.0));
        let distance = max_distance(&a, &b, (0.0, 1.0), (0.0, 1.0), 9);
        assert!((distance - 3.0).abs() < 1e-9);
    }

    #[test]
    fn max_distance_identical_curves_is_zero() {
        let a = Line::new(Vector::new(0.0, 0.0), Vector::new(10.0, 5.0));
        let distance = max_distance(&a, &a, (0.0, 1.0), (0.0, 1.0), 9);
        assert!(distance < 1e-12);
    }
}
