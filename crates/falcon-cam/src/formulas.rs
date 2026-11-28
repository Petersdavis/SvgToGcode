//! Mathematical helpers, ported from `svg_to_gcode/formulas.py`.
//!
//! Note: the Python `line_intersect`, `is_on_mid_perpendicular` and
//! `tangent_arc_center` helpers rely on a `Vector.conjugate()` method that does
//! not exist in the shipped `Vector` class (they are effectively dead code in
//! the Python package). They are intentionally omitted here; the actively used
//! helpers are ported faithfully.

use crate::geometry::{rotation_matrix, Vector};
use crate::TOLERANCES;

/// Constrain a value to a limit if it is within operational tolerance of that
/// limit; otherwise return it unchanged.
pub fn tolerance_constrain(value: f64, maximum: f64, minimum: f64, tolerance: f64) -> f64 {
    if value > maximum && value - maximum < tolerance {
        return maximum;
    }
    if value < minimum && minimum - value < tolerance {
        return minimum;
    }
    value
}

/// Slope of the line through `p1` and `p2`. Returns `1` for vertical lines.
pub fn line_slope(p1: Vector, p2: Vector) -> f64 {
    if p1.x == p2.x {
        return 1.0;
    }
    (p1.y - p2.y) / (p1.x - p2.x)
}

/// Offset of the line through `p1` and `p2` from the origin.
pub fn line_offset(p1: Vector, p2: Vector) -> f64 {
    p1.y - line_slope(p1, p2) * p1.x
}

/// Linear map from `t ∈ [0, 1]` to `t' ∈ [min, max]`.
pub fn linear_map(min: f64, max: f64, t: f64) -> f64 {
    (max - min) * t + min
}

/// Linear map from `t' ∈ [min, max]` to `t ∈ [0, 1]`.
pub fn inv_linear_map(min: f64, max: f64, t_p: f64) -> f64 {
    (t_p - min) / (max - min)
}

/// Compute the signed angle between two vectors.
pub fn angle_between_vectors(v1: Vector, v2: Vector) -> f64 {
    let cos_angle = Vector::dot_product(v1, v2) / (v1.magnitude() * v2.magnitude());
    let cos_angle = tolerance_constrain(cos_angle, 1.0, -1.0, TOLERANCES.operation);
    let mut angle = cos_angle.acos();
    angle *= if v1.x * v2.y - v1.y * v2.x > 0.0 {
        1.0
    } else {
        -1.0
    };
    angle
}

/// Convert center parameterization to endpoint parameterization.
///
/// Returns `(start, end, large_arc_flag, sweep_flag)`.
pub fn center_to_endpoint_parameterization(
    center: Vector,
    radii: Vector,
    rotation: f64,
    start_angle: f64,
    sweep_angle: f64,
) -> (Vector, Vector, i32, i32) {
    let rotation_matrix = rotation_matrix(rotation, false);

    let start = rotation_matrix.multiply_vector(Vector::new(
        radii.x * start_angle.cos(),
        radii.y * start_angle.sin(),
    )) + center;

    let end_angle = start_angle + sweep_angle;
    let end = rotation_matrix.multiply_vector(Vector::new(
        radii.x * end_angle.cos(),
        radii.y * end_angle.sin(),
    )) + center;

    let large_arc_flag = if sweep_angle.abs() > std::f64::consts::PI {
        1
    } else {
        0
    };
    let sweep_flag = if sweep_angle > 0.0 { 1 } else { 0 };

    (start, end, large_arc_flag, sweep_flag)
}

/// Convert endpoint parameterization to center parameterization.
///
/// Returns `(radii, center, start_angle, sweep_angle)`.
pub fn endpoint_to_center_parameterization(
    start: Vector,
    end: Vector,
    radii: Vector,
    rotation_rad: f64,
    large_arc_flag: i32,
    sweep_flag: i32,
) -> (Vector, Vector, f64, f64) {
    let rotated_primed_values = (start - end) / 2.0;
    let primed_values = rotation_matrix(rotation_rad, true).multiply_vector(rotated_primed_values);
    let px = primed_values.x;
    let py = primed_values.y;

    let mut rx = radii.x.abs();
    let mut ry = radii.y.abs();

    let delta = px.powi(2) / rx.powi(2) + py.powi(2) / ry.powi(2);

    if delta > 1.0 {
        rx *= delta.sqrt();
        ry *= delta.sqrt();
    }

    let center = if delta.sqrt() > 1.0 {
        Vector::new(0.0, 0.0)
    } else {
        let radicant = ((rx * ry).powi(2) - (rx * py).powi(2) - (ry * px).powi(2))
            / ((rx * py).powi(2) + (ry * px).powi(2));
        let radicant = radicant.max(0.0);

        let mut center = radicant.sqrt() * Vector::new((rx * py) / ry, -(ry * px) / rx);
        if large_arc_flag == sweep_flag {
            center = -center;
        }
        center
    };

    let rotated_center =
        rotation_matrix(rotation_rad, false).multiply_vector(center) + (start + end) / 2.0;

    let cx = center.x;
    let cy = center.y;
    let u = Vector::new((px - cx) / rx, (py - cy) / ry);
    let v = Vector::new((-px - cx) / rx, (-py - cy) / ry);

    let max_angle = 2.0 * std::f64::consts::PI;

    let start_angle = angle_between_vectors(Vector::new(1.0, 0.0), u);
    let sweep_angle_unbounded = angle_between_vectors(u, v);
    let mut sweep_angle = sweep_angle_unbounded % max_angle;

    if sweep_flag == 0 && sweep_angle > 0.0 {
        sweep_angle -= max_angle;
    }
    if sweep_flag != 0 && sweep_angle < 0.0 {
        sweep_angle += max_angle;
    }

    (Vector::new(rx, ry), rotated_center, start_angle, sweep_angle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    #[test]
    fn tolerance_constrain_clamps_within_tolerance() {
        assert_eq!(tolerance_constrain(1.0000001, 1.0, 0.0, 1e-6), 1.0);
        assert_eq!(tolerance_constrain(1.1, 1.0, 0.0, 1e-6), 1.1);
        assert_eq!(tolerance_constrain(-0.0000001, 1.0, 0.0, 1e-6), 0.0);
    }

    #[test]
    fn line_slope_and_offset() {
        // Python: (y1 - y2) / (x1 - x2) = (0 - 4) / (0 - 2) = 2.0
        let p1 = Vector::new(0.0, 0.0);
        let p2 = Vector::new(2.0, 4.0);
        assert_eq!(line_slope(p1, p2), 2.0);
        assert_eq!(line_offset(p1, p2), 0.0);
    }

    #[test]
    fn linear_maps_are_inverse() {
        assert_eq!(linear_map(0.0, 10.0, 0.5), 5.0);
        assert_eq!(inv_linear_map(0.0, 10.0, 5.0), 0.5);
    }

    #[test]
    fn angle_between_orthogonal_vectors() {
        let angle = angle_between_vectors(Vector::new(1.0, 0.0), Vector::new(0.0, 1.0));
        assert!((angle - PI / 2.0).abs() < 1e-9);
    }

    #[test]
    fn angle_between_opposite_vectors() {
        let angle = angle_between_vectors(Vector::new(1.0, 0.0), Vector::new(-1.0, 0.0));
        assert!((angle.abs() - PI).abs() < 1e-9);
    }

    #[test]
    fn center_endpoint_round_trip() {
        let center = Vector::new(5.0, 5.0);
        let radii = Vector::new(3.0, 2.0);
        let rotation = 0.3;
        let start_angle = 0.2;
        let sweep_angle = 1.1;

        let (start, end, large_arc, sweep) =
            center_to_endpoint_parameterization(center, radii, rotation, start_angle, sweep_angle);

        let (r2, c2, sa2, sw2) =
            endpoint_to_center_parameterization(start, end, radii, rotation, large_arc, sweep);

        assert!((r2.x - radii.x).abs() < 1e-6);
        assert!((r2.y - radii.y).abs() < 1e-6);
        assert!((c2.x - center.x).abs() < 1e-6);
        assert!((c2.y - center.y).abs() < 1e-6);
        assert!((sa2 - start_angle).abs() < 1e-6);
        assert!((sw2 - sweep_angle).abs() < 1e-6);
    }
}
