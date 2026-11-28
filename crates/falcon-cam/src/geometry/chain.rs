//! Curve chains, ported from `svg_to_gcode/geometry/_abstract_chain.py` and
//! `svg_to_gcode/geometry/_line_segment_chain.py`.
//!
//! A [`Chain`] stores a sequence of consecutive curves and behaves like a single
//! continuous curve. [`LineSegmentChain`] is a chain of straight segments and
//! provides the `line_segment_approximation` algorithm used to flatten arbitrary
//! curves.

use super::curve::{max_distance, Curve};
use super::line::Line;
use super::vector::Vector;
use crate::TOLERANCES;

/// A sequence of consecutive curves treated as one continuous curve.
#[derive(Default)]
pub struct Chain {
    curves: Vec<Box<dyn Curve>>,
}

impl Chain {
    /// Create an empty chain.
    pub fn new() -> Self {
        Chain { curves: Vec::new() }
    }

    /// Create a chain from an existing vector of curves.
    pub fn from_curves(curves: Vec<Box<dyn Curve>>) -> Self {
        Chain { curves }
    }

    /// Iterate over the curves in the chain.
    pub fn iter(&self) -> impl Iterator<Item = &Box<dyn Curve>> {
        self.curves.iter()
    }

    /// Total geometric length of the chain.
    pub fn length(&self) -> f64 {
        self.curves.iter().map(|c| c.length()).sum()
    }

    /// Number of curves in the chain.
    pub fn chain_size(&self) -> usize {
        self.curves.len()
    }

    /// Get a curve by index.
    pub fn get(&self, index: usize) -> &dyn Curve {
        self.curves[index].as_ref()
    }

    /// Append a curve. Base chains simply push; subclasses may add continuity
    /// checks.
    pub fn append(&mut self, new_curve: Box<dyn Curve>) {
        self.curves.push(new_curve);
    }

    /// Extend the chain with an iterator of curves.
    pub fn extend<I: IntoIterator<Item = Box<dyn Curve>>>(&mut self, new_curves: I) {
        for new_curve in new_curves {
            self.append(new_curve);
        }
    }

    /// Merge another chain into this one.
    pub fn merge(&mut self, mut other: Chain) {
        if other.curves.is_empty() {
            return;
        }
        if !self.curves.is_empty() {
            let first = other.curves.remove(0);
            self.append(first);
        }
        self.curves.extend(other.curves);
    }

    /// Remove `number_of_curves` curves from the front.
    pub fn remove_from_first(&mut self, number_of_curves: usize) {
        for _ in 0..number_of_curves {
            if !self.curves.is_empty() {
                self.curves.remove(0);
            }
        }
    }

    /// Remove `number_of_curves` curves from the back.
    pub fn remove_from_last(&mut self, number_of_curves: usize) {
        for _ in 0..number_of_curves {
            self.curves.pop();
        }
    }

    /// Locate the curve containing parameter `t` and the local parameter within
    /// that curve.
    fn get_curve_t(&self, t: f64) -> (&dyn Curve, f64) {
        let lengths: Vec<f64> = self.curves.iter().map(|c| c.length()).collect();
        let total: f64 = lengths.iter().sum();
        let t_position = t * total;

        let mut position = 0.0;
        let mut index = 0;
        for (i, length) in lengths.iter().enumerate() {
            position += length;
            index = i;
            if position > t_position {
                break;
            }
        }

        let curve_t = inv_linear_map(position - lengths[index], position, t_position);
        (self.curves[index].as_ref(), curve_t)
    }
}

impl Curve for Chain {
    fn point(&self, t: f64) -> Vector {
        assert!(
            self.chain_size() != 0,
            "Chain.point was called before adding any curves to the chain."
        );
        let (curve, curve_t) = self.get_curve_t(t);
        curve.point(curve_t)
    }

    fn derivative(&self, t: f64) -> Vector {
        assert!(
            self.chain_size() != 0,
            "Chain.derivative was called before adding any curves to the chain."
        );
        let (curve, curve_t) = self.get_curve_t(t);
        curve.derivative(curve_t)
    }

    fn start(&self) -> Vector {
        self.curves
            .first()
            .map(|c| c.start())
            .unwrap_or_else(Vector::zero)
    }

    fn end(&self) -> Vector {
        self.curves
            .last()
            .map(|c| c.end())
            .unwrap_or_else(Vector::zero)
    }
}

/// A chain of continuous straight line segments.
#[derive(Default)]
pub struct LineSegmentChain {
    lines: Vec<Line>,
}

impl LineSegmentChain {
    /// Create an empty line-segment chain.
    pub fn new() -> Self {
        LineSegmentChain { lines: Vec::new() }
    }

    /// Iterate over the lines.
    pub fn iter(&self) -> impl Iterator<Item = &Line> {
        self.lines.iter()
    }

    /// Number of line segments.
    pub fn chain_size(&self) -> usize {
        self.lines.len()
    }

    /// Get the line at `index`, mirroring Python's `line_chain.get(index)`.
    pub fn get(&self, index: usize) -> Option<&Line> {
        self.lines.get(index)
    }

    /// Total length of the chain.
    pub fn length(&self) -> f64 {
        self.lines.iter().map(|l| l.length()).sum()
    }

    /// Append a line, enforcing continuity and joining it to the previous line.
    ///
    /// # Panics
    /// Panics if the new line does not start where the previous line ended
    /// (within `TOLERANCES.input`), mirroring the Python `ValueError`.
    pub fn append(&mut self, mut line2: Line) {
        if let Some(line1) = self.lines.last() {
            assert!(
                (line1.end - line2.start).magnitude() <= TOLERANCES.input,
                "The end of the last line is different from the start of the new line."
            );
            line2.start = line1.end;
        }
        self.lines.push(line2);
    }

    /// Approximate an arbitrary curve with line segments.
    ///
    /// Ported from `LineSegmentChain.line_segment_approximation`. The increment
    /// starts at 5 and grows/shrinks by `increment_growth` based on the chordal
    /// error relative to `error_cap` / `error_floor`.
    pub fn line_segment_approximation(
        shape: &dyn Curve,
        increment_growth: f64,
        error_cap: Option<f64>,
        error_floor: Option<f64>,
    ) -> LineSegmentChain {
        let error_cap = error_cap.unwrap_or(TOLERANCES.approximation);
        let error_floor = error_floor.unwrap_or((increment_growth - 1.0) * error_cap);

        assert!(
            error_cap > 0.0,
            "This algorithm is approximate. error_cap must be a non-zero positive float."
        );
        assert!(
            increment_growth > 1.0,
            "increment_growth must be > 1."
        );

        let mut lines = LineSegmentChain::new();

        let mut t = 0.0_f64;
        let mut line_start = shape.start();
        let mut increment = 5.0_f64;

        while t < 1.0 {
            let mut new_t = t + increment;
            if new_t > 1.0 {
                new_t = 1.0;
            }

            let line_end = shape.point(new_t);
            let line = Line::new(line_start, line_end);

            let distance = max_distance(shape, &line, (t, new_t), (0.0, 1.0), 9);

            if distance > error_cap {
                increment /= increment_growth;
                continue;
            }

            if distance < error_floor {
                increment *= increment_growth;
            }

            lines.append(line);
            line_start = line_end;
            t = new_t;
        }

        lines
    }
}

impl Curve for LineSegmentChain {
    fn point(&self, t: f64) -> Vector {
        assert!(
            !self.lines.is_empty(),
            "Chain.point was called before adding any curves to the chain."
        );
        let lengths: Vec<f64> = self.lines.iter().map(|l| l.length()).collect();
        let total: f64 = lengths.iter().sum();
        let t_position = t * total;

        let mut position = 0.0;
        let mut index = 0;
        for (i, length) in lengths.iter().enumerate() {
            position += length;
            index = i;
            if position > t_position {
                break;
            }
        }
        let curve_t = inv_linear_map(position - lengths[index], position, t_position);
        self.lines[index].point(curve_t)
    }

    fn derivative(&self, t: f64) -> Vector {
        assert!(
            !self.lines.is_empty(),
            "Chain.derivative was called before adding any curves to the chain."
        );
        let lengths: Vec<f64> = self.lines.iter().map(|l| l.length()).collect();
        let total: f64 = lengths.iter().sum();
        let t_position = t * total;

        let mut position = 0.0;
        let mut index = 0;
        for (i, length) in lengths.iter().enumerate() {
            position += length;
            index = i;
            if position > t_position {
                break;
            }
        }
        let curve_t = inv_linear_map(position - lengths[index], position, t_position);
        self.lines[index].derivative(curve_t)
    }

    fn start(&self) -> Vector {
        self.lines.first().map(|l| l.start).unwrap_or_else(Vector::zero)
    }

    fn end(&self) -> Vector {
        self.lines.last().map(|l| l.end).unwrap_or_else(Vector::zero)
    }

    fn length(&self) -> f64 {
        self.lines.iter().map(|l| l.length()).sum()
    }
}

/// Linear map from `t' ∈ [min, max]` to `t ∈ [0, 1]`.
fn inv_linear_map(min: f64, max: f64, t_p: f64) -> f64 {
    (t_p - min) / (max - min)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::cubic_bezier::CubicBezier;

    #[test]
    fn empty_chain_has_zero_size() {
        let chain = Chain::new();
        assert_eq!(chain.chain_size(), 0);
        assert_eq!(chain.length(), 0.0);
    }

    #[test]
    fn chain_of_lines_point() {
        let mut chain = Chain::new();
        chain.append(Box::new(Line::new(
            Vector::new(0.0, 0.0),
            Vector::new(10.0, 0.0),
        )));
        chain.append(Box::new(Line::new(
            Vector::new(10.0, 0.0),
            Vector::new(10.0, 10.0),
        )));
        assert_eq!(chain.chain_size(), 2);
        // `Chain::length` samples each curve, so allow a small float error.
        assert!((chain.length() - 20.0).abs() < 1e-6);
        let mid = chain.point(0.5);
        assert!((mid.x - 10.0).abs() < 1e-9);
        assert!((mid.y - 0.0).abs() < 1e-9);
    }

    #[test]
    fn line_segment_chain_append_joins() {
        let mut chain = LineSegmentChain::new();
        chain.append(Line::new(Vector::new(0.0, 0.0), Vector::new(5.0, 0.0)));
        chain.append(Line::new(Vector::new(5.0, 0.0), Vector::new(5.0, 5.0)));
        assert_eq!(chain.chain_size(), 2);
        assert!((chain.length() - 10.0).abs() < 1e-9);
    }

    #[test]
    fn approximation_of_line_is_single_segment() {
        let line = Line::new(Vector::new(0.0, 0.0), Vector::new(10.0, 0.0));
        let chain = LineSegmentChain::line_segment_approximation(&line, 1.1, None, None);
        assert_eq!(chain.chain_size(), 1);
    }

    #[test]
    fn approximation_of_cubic_bezier_is_continuous() {
        let curve = CubicBezier::new(
            Vector::new(0.0, 0.0),
            Vector::new(10.0, 0.0),
            Vector::new(0.0, 10.0),
            Vector::new(10.0, 10.0),
        );
        let chain = LineSegmentChain::line_segment_approximation(&curve, 1.1, None, None);
        assert!(chain.chain_size() > 1);
        // Start and end should match the curve's endpoints.
        let start = chain.start();
        let end = chain.end();
        assert!((start - curve.start()).magnitude() < 1e-9);
        assert!((end - curve.end()).magnitude() < 1e-9);
    }
}
