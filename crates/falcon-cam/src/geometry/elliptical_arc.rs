//! Elliptical arc, ported from `svg_to_gcode/geometry/_elliptical_arc.py`.
//!
//! The Python version optionally applies an affine `Transformation` to each
//! sampled point. To avoid a dependency cycle between the geometry and parser
//! modules, the transformation is represented here as an optional boxed trait
//! object implementing [`AffineTransform`].

use super::curve::{linear_map, Curve};
use super::matrix::rotation_matrix;
use super::vector::Vector;

/// A minimal affine-transformation contract used by [`EllipticalArc`].
pub trait AffineTransform {
    /// Apply the affine transformation to a point.
    fn apply_affine_transformation(&self, point: Vector) -> Vector;
}

/// An elliptical arc defined by center, radii, rotation and sweep.
pub struct EllipticalArc {
    pub center: Vector,
    pub radii: Vector,
    pub rotation: f64,
    pub start_angle: f64,
    pub sweep_angle: f64,
    pub end_angle: f64,
    pub start: Vector,
    pub end: Vector,
    pub transformation: Option<Box<dyn AffineTransform>>,
}

impl std::fmt::Debug for EllipticalArc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EllipticalArc")
            .field("center", &self.center)
            .field("radii", &self.radii)
            .field("rotation", &self.rotation)
            .field("start_angle", &self.start_angle)
            .field("sweep_angle", &self.sweep_angle)
            .field("end_angle", &self.end_angle)
            .field("start", &self.start)
            .field("end", &self.end)
            .finish()
    }
}

impl EllipticalArc {
    /// Construct an elliptical arc, deriving start/end points and end angle.
    pub fn new(
        center: Vector,
        radii: Vector,
        rotation: f64,
        start_angle: f64,
        sweep_angle: f64,
        transformation: Option<Box<dyn AffineTransform>>,
    ) -> Self {
        let end_angle = start_angle + sweep_angle;
        let mut arc = EllipticalArc {
            center,
            radii,
            rotation,
            start_angle,
            sweep_angle,
            end_angle,
            start: Vector::zero(),
            end: Vector::zero(),
            transformation,
        };
        arc.start = arc.angle_to_point(arc.start_angle);
        arc.end = arc.angle_to_point(arc.end_angle);
        arc
    }

    /// Convert an angle to a point on the arc.
    pub fn angle_to_point(&self, angle: f64) -> Vector {
        let transformed_radii = Vector::new(
            self.radii.x * angle.cos(),
            self.radii.y * angle.sin(),
        );
        let rotation = rotation_matrix(self.rotation, false);
        let mut point = rotation.multiply_vector(transformed_radii) + self.center;
        if let Some(transformation) = &self.transformation {
            point = transformation.apply_affine_transformation(point);
        }
        point
    }

    /// Convert an angle to the derivative value (scalar, stored in both
    /// components to match the Python scalar return).
    pub fn angle_to_derivative(&self, rad: f64) -> Vector {
        let value = -(self.radii.y / self.radii.x) * rad.tan().powi(-1);
        Vector::new(value, value)
    }
}

impl Curve for EllipticalArc {
    fn point(&self, t: f64) -> Vector {
        let angle = linear_map(self.start_angle, self.end_angle, t);
        self.angle_to_point(angle)
    }

    fn derivative(&self, t: f64) -> Vector {
        let angle = linear_map(self.start_angle, self.end_angle, t);
        self.angle_to_derivative(angle)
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
    use std::f64::consts::PI;

    #[test]
    fn circle_as_ellipse_endpoints() {
        let arc = EllipticalArc::new(
            Vector::new(0.0, 0.0),
            Vector::new(1.0, 1.0),
            0.0,
            0.0,
            PI / 2.0,
            None,
        );
        assert!((arc.start.x - 1.0).abs() < 1e-12);
        assert!((arc.start.y - 0.0).abs() < 1e-12);
        assert!((arc.end.x - 0.0).abs() < 1e-12);
        assert!((arc.end.y - 1.0).abs() < 1e-12);
    }

    #[test]
    fn point_midpoint() {
        let arc = EllipticalArc::new(
            Vector::new(0.0, 0.0),
            Vector::new(2.0, 1.0),
            0.0,
            0.0,
            PI,
            None,
        );
        let mid = arc.point(0.5);
        // angle = PI/2 -> (0, 1)
        assert!((mid.x - 0.0).abs() < 1e-12);
        assert!((mid.y - 1.0).abs() < 1e-12);
    }

    #[test]
    fn rotation_applied() {
        let arc = EllipticalArc::new(
            Vector::new(0.0, 0.0),
            Vector::new(1.0, 1.0),
            PI / 2.0,
            0.0,
            PI / 2.0,
            None,
        );
        // start at angle 0 rotated by 90deg -> (0, 1)
        assert!((arc.start.x - 0.0).abs() < 1e-12);
        assert!((arc.start.y - 1.0).abs() < 1e-12);
    }

    #[test]
    fn derivative_value() {
        let arc = EllipticalArc::new(
            Vector::new(0.0, 0.0),
            Vector::new(2.0, 1.0),
            0.0,
            PI / 4.0,
            PI / 2.0,
            None,
        );
        let d = arc.angle_to_derivative(PI / 4.0);
        // -(1/2) * tan(pi/4)^-1 = -0.5
        assert!((d.x - (-0.5)).abs() < 1e-12);
    }
}
