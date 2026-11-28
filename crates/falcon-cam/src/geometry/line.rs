//! Straight line segment, ported from `svg_to_gcode/geometry/_line.py`.

use super::curve::Curve;
use super::vector::Vector;

/// A straight line segment between `start` and `end`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    pub start: Vector,
    pub end: Vector,
    pub slope: f64,
    pub offset: f64,
}

impl Line {
    /// Construct a line, computing slope and offset like the Python class.
    pub fn new(start: Vector, end: Vector) -> Self {
        let slope = line_slope(start, end);
        let offset = start.y - slope * start.x;
        Line {
            start,
            end,
            slope,
            offset,
        }
    }

}

/// Slope of the line through `p1` and `p2`. Returns `1` for vertical lines,
/// matching the Python implementation.
pub fn line_slope(p1: Vector, p2: Vector) -> f64 {
    if p1.x == p2.x {
        return 1.0;
    }
    (p1.y - p2.y) / (p1.x - p2.x)
}

impl Curve for Line {
    fn point(&self, t: f64) -> Vector {
        let x = (self.end.x - self.start.x) * t + self.start.x;
        let y = self.slope * x + self.offset;
        Vector::new(x, y)
    }

    fn derivative(&self, _t: f64) -> Vector {
        Vector::new(self.slope, self.slope)
    }

    fn start(&self) -> Vector {
        self.start
    }

    fn end(&self) -> Vector {
        self.end
    }

    fn length(&self) -> f64 {
        (self.end - self.start).magnitude()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slope_and_offset() {
        // Python: (y1 - y2) / (x1 - x2) = (0 - 4) / (0 - 2) = 2.0
        let line = Line::new(Vector::new(0.0, 0.0), Vector::new(2.0, 4.0));
        assert_eq!(line.slope, 2.0);
        assert_eq!(line.offset, 0.0);
    }

    #[test]
    fn vertical_line_slope_is_one() {
        let line = Line::new(Vector::new(3.0, 0.0), Vector::new(3.0, 5.0));
        assert_eq!(line.slope, 1.0);
    }

    #[test]
    fn point_interpolates() {
        let line = Line::new(Vector::new(0.0, 0.0), Vector::new(10.0, 10.0));
        assert_eq!(line.point(0.0), Vector::new(0.0, 0.0));
        assert_eq!(line.point(1.0), Vector::new(10.0, 10.0));
        assert_eq!(line.point(0.5), Vector::new(5.0, 5.0));
    }

    #[test]
    fn length_is_euclidean() {
        let line = Line::new(Vector::new(0.0, 0.0), Vector::new(3.0, 4.0));
        assert_eq!(line.length(), 5.0);
    }

    #[test]
    fn derivative_is_constant() {
        let line = Line::new(Vector::new(0.0, 0.0), Vector::new(2.0, 4.0));
        assert_eq!(line.derivative(0.0), line.derivative(1.0));
    }
}
