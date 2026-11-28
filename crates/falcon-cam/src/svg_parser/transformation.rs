//! SVG transform handling, ported from
//! `svg_to_gcode/svg_parser/_transformation.py`.
//!
//! A [`Transformation`] accumulates a 4x4 affine matrix from SVG transform
//! commands (`matrix`, `translate`, `scale`, `rotate`, `skewX`, `skewY`) and can
//! apply it to points and vectors.

use crate::geometry::{identity_matrix, AffineTransform, Matrix, Vector};

/// A single recorded transform command and its arguments.
#[derive(Debug, Clone, PartialEq)]
pub struct TransformRecord {
    pub command: String,
    pub arguments: Vec<f64>,
}

/// Accumulates and applies SVG affine transformations.
#[derive(Debug, Clone)]
pub struct Transformation {
    pub translation_matrix: Matrix,
    pub transformation_record: Vec<TransformRecord>,
}

impl Default for Transformation {
    fn default() -> Self {
        Self::new()
    }
}

impl Transformation {
    /// Create an identity transformation.
    pub fn new() -> Self {
        Transformation {
            translation_matrix: identity_matrix(4),
            transformation_record: Vec::new(),
        }
    }

    /// Parse and apply an SVG `transform` attribute string, e.g.
    /// `"translate(10,20) scale(2)"`.
    pub fn add_transform(&mut self, transform_string: &str) {
        for transformation in transform_string.split(')') {
            let transformation = transformation.trim();
            if transformation.is_empty() || !transformation.contains('(') {
                continue;
            }

            let mut parts = transformation.splitn(2, '(');
            let command = parts.next().unwrap_or("").replace(',', "");
            let command = command.trim();
            let arguments_str = parts.next().unwrap_or("");
            let arguments: Vec<f64> = arguments_str
                .replace(',', " ")
                .split_whitespace()
                .filter_map(|s| s.parse::<f64>().ok())
                .collect();

            match command {
                "matrix" => {
                    if arguments.len() >= 6 {
                        self.add_matrix(
                            arguments[0], arguments[1], arguments[2], arguments[3], arguments[4],
                            arguments[5],
                        );
                    }
                }
                "translate" => {
                    let x = arguments.first().copied().unwrap_or(0.0);
                    let y = arguments.get(1).copied().unwrap_or(0.0);
                    self.add_translation(x, y);
                }
                "scale" => {
                    let factor = arguments.first().copied().unwrap_or(1.0);
                    let factor_y = arguments.get(1).copied();
                    self.add_scale(factor, factor_y);
                }
                "rotate" => {
                    let angle = arguments.first().copied().unwrap_or(0.0);
                    let cx = arguments.get(1).copied().unwrap_or(0.0);
                    let cy = arguments.get(2).copied().unwrap_or(0.0);
                    self.add_rotation(angle, cx, cy);
                }
                "skewX" => {
                    let angle = arguments.first().copied().unwrap_or(0.0);
                    self.add_skew_x(angle);
                }
                "skewY" => {
                    let angle = arguments.first().copied().unwrap_or(0.0);
                    self.add_skew_y(angle);
                }
                _ => {}
            }
        }
    }

    /// Apply a `matrix(a,b,c,d,e,f)` transform.
    pub fn add_matrix(&mut self, a: f64, b: f64, c: f64, d: f64, e: f64, f: f64) {
        self.transformation_record.push(TransformRecord {
            command: "matrix".to_string(),
            arguments: vec![a, b, c, d, e, f],
        });
        let matrix = Matrix::new(vec![
            vec![a, c, 0.0, e],
            vec![b, d, 0.0, f],
            vec![0.0, 0.0, 1.0, 0.0],
            vec![0.0, 0.0, 0.0, 1.0],
        ]);
        self.translation_matrix = self.translation_matrix.multiply_matrix(&matrix);
    }

    /// Apply a `translate(x, y)` transform.
    pub fn add_translation(&mut self, x: f64, y: f64) {
        self.transformation_record.push(TransformRecord {
            command: "translate".to_string(),
            arguments: vec![x, y],
        });
        let translation_matrix = Matrix::new(vec![
            vec![1.0, 0.0, 0.0, x],
            vec![0.0, 1.0, 0.0, y],
            vec![0.0, 0.0, 1.0, 0.0],
            vec![0.0, 0.0, 0.0, 1.0],
        ]);
        self.translation_matrix = self.translation_matrix.multiply_matrix(&translation_matrix);
    }

    /// Apply a `scale(factor_x, factor_y)` transform.
    pub fn add_scale(&mut self, factor: f64, factor_y: Option<f64>) {
        let factor_x = factor;
        let factor_y = factor_y.unwrap_or(factor);
        self.transformation_record.push(TransformRecord {
            command: "scale".to_string(),
            arguments: vec![factor_x, factor_y],
        });
        let scale_matrix = Matrix::new(vec![
            vec![factor_x, 0.0, 0.0, 0.0],
            vec![0.0, factor_y, 0.0, 0.0],
            vec![0.0, 0.0, 1.0, 0.0],
            vec![0.0, 0.0, 0.0, 1.0],
        ]);
        self.translation_matrix = self.translation_matrix.multiply_matrix(&scale_matrix);
    }

    /// Apply a `rotate(angle, center_x, center_y)` transform (angle in degrees).
    pub fn add_rotation(&mut self, angle: f64, center_x: f64, center_y: f64) {
        self.transformation_record.push(TransformRecord {
            command: "rotate".to_string(),
            arguments: vec![angle, center_x, center_y],
        });
        let angle = angle.to_radians();
        let rotation_matrix = Matrix::new(vec![
            vec![
                angle.cos(),
                -angle.sin(),
                -center_x * angle.cos() + center_y * angle.sin() + center_x,
                0.0,
            ],
            vec![
                angle.sin(),
                angle.cos(),
                -center_x * angle.sin() - center_y * angle.cos() + center_y,
                0.0,
            ],
            vec![0.0, 0.0, 1.0, 0.0],
            vec![0.0, 0.0, 0.0, 1.0],
        ]);
        self.translation_matrix = self.translation_matrix.multiply_matrix(&rotation_matrix);
    }

    /// Apply a `skewX(angle)` transform (angle in degrees).
    pub fn add_skew_x(&mut self, angle: f64) {
        self.transformation_record.push(TransformRecord {
            command: "skewX".to_string(),
            arguments: vec![angle],
        });
        let angle = angle.to_radians();
        let mut skew_matrix = identity_matrix(4);
        skew_matrix.matrix_list[0][1] = angle.tan();
        self.translation_matrix = self.translation_matrix.multiply_matrix(&skew_matrix);
    }

    /// Apply a `skewY(angle)` transform (angle in degrees).
    pub fn add_skew_y(&mut self, angle: f64) {
        self.transformation_record.push(TransformRecord {
            command: "skewY".to_string(),
            arguments: vec![angle],
        });
        let angle = angle.to_radians();
        let mut skew_matrix = identity_matrix(4);
        skew_matrix.matrix_list[1][0] = angle.tan();
        self.translation_matrix = self.translation_matrix.multiply_matrix(&skew_matrix);
    }

    /// Compose this transformation with another.
    pub fn extend(&mut self, other: &Transformation) {
        self.translation_matrix = self
            .translation_matrix
            .multiply_matrix(&other.translation_matrix);
        self.transformation_record
            .extend(other.transformation_record.clone());
    }

    /// Apply the full affine transformation (linear + translation) to a point.
    pub fn apply_affine_transformation(&self, vector: Vector) -> Vector {
        let vector_4d = Matrix::new(vec![
            vec![vector.x],
            vec![vector.y],
            vec![1.0],
            vec![1.0],
        ]);
        let result = self.translation_matrix.multiply_matrix(&vector_4d);
        Vector::new(result.matrix_list[0][0], result.matrix_list[1][0])
    }

    /// Apply only the linear component (no translation) to a vector.
    pub fn apply_linear_transformation(&self, vector: Vector) -> Vector {
        let a = self.translation_matrix.get(0, 0);
        let b = self.translation_matrix.get(1, 0);
        let c = self.translation_matrix.get(0, 1);
        let d = self.translation_matrix.get(1, 1);

        let linear_transformation = Matrix::new(vec![vec![a, c], vec![b, d]]);
        linear_transformation.multiply_vector(vector)
    }
}

impl AffineTransform for Transformation {
    fn apply_affine_transformation(&self, point: Vector) -> Vector {
        Transformation::apply_affine_transformation(self, point)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_leaves_points_unchanged() {
        let transformation = Transformation::new();
        let point = Vector::new(3.0, 4.0);
        assert_eq!(transformation.apply_affine_transformation(point), point);
    }

    #[test]
    fn translation() {
        let mut transformation = Transformation::new();
        transformation.add_translation(10.0, 5.0);
        let point = transformation.apply_affine_transformation(Vector::new(1.0, 2.0));
        assert_eq!(point, Vector::new(11.0, 7.0));
    }

    #[test]
    fn scale() {
        let mut transformation = Transformation::new();
        transformation.add_scale(2.0, Some(3.0));
        let point = transformation.apply_affine_transformation(Vector::new(1.0, 2.0));
        assert_eq!(point, Vector::new(2.0, 6.0));
    }

    #[test]
    fn rotation_90_degrees() {
        let mut transformation = Transformation::new();
        transformation.add_rotation(90.0, 0.0, 0.0);
        let point = transformation.apply_affine_transformation(Vector::new(1.0, 0.0));
        assert!((point.x - 0.0).abs() < 1e-9);
        assert!((point.y - 1.0).abs() < 1e-9);
    }

    #[test]
    fn parse_transform_string() {
        let mut transformation = Transformation::new();
        transformation.add_transform("translate(10,20) scale(2)");
        let point = transformation.apply_affine_transformation(Vector::new(1.0, 1.0));
        // scale first (applied to point), then translate: (2,2) + (10,20) = (12,22)
        assert_eq!(point, Vector::new(12.0, 22.0));
    }

    #[test]
    fn linear_transformation_ignores_translation() {
        let mut transformation = Transformation::new();
        transformation.add_translation(100.0, 100.0);
        transformation.add_scale(2.0, Some(2.0));
        let vector = transformation.apply_linear_transformation(Vector::new(1.0, 1.0));
        assert_eq!(vector, Vector::new(2.0, 2.0));
    }

    #[test]
    fn extend_composes() {
        let mut a = Transformation::new();
        a.add_translation(5.0, 0.0);
        let mut b = Transformation::new();
        b.add_scale(2.0, Some(2.0));
        a.extend(&b);
        let point = a.apply_affine_transformation(Vector::new(1.0, 0.0));
        // scale then translate: 2 + 5 = 7
        assert_eq!(point, Vector::new(7.0, 0.0));
    }
}
