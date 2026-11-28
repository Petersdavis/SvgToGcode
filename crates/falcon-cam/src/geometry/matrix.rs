//! Matrix types, ported from `svg_to_gcode/geometry/_matrix.py`.
//!
//! The Python implementation stores a matrix as a list of rows and supports
//! multiplication by a `Vector` (2-column matrices only) or by another `Matrix`.
//! `IdentityMatrix` and `RotationMatrix` are convenience constructors.

use super::vector::Vector;

/// A dense matrix represented as a list of rows.
#[derive(Debug, Clone, PartialEq)]
pub struct Matrix {
    pub number_of_rows: usize,
    pub number_of_columns: usize,
    pub matrix_list: Vec<Vec<f64>>,
}

impl Matrix {
    /// Build a matrix from a list of rows.
    ///
    /// # Panics
    /// Panics if the matrix is empty or rows have differing lengths, matching the
    /// Python `ValueError` behaviour.
    pub fn new(matrix_list: Vec<Vec<f64>>) -> Self {
        assert!(!matrix_list.is_empty(), "Not a matrix. matrix_list is empty.");
        let number_of_rows = matrix_list.len();
        let number_of_columns = matrix_list[0].len();
        assert!(
            matrix_list.iter().all(|row| row.len() == number_of_columns),
            "Not a matrix. Rows in matrix_list have different lengths."
        );
        Matrix {
            number_of_rows,
            number_of_columns,
            matrix_list,
        }
    }

    /// Access a row by index.
    pub fn row(&self, index: usize) -> &Vec<f64> {
        &self.matrix_list[index]
    }

    /// Access an element by `(row, column)`.
    pub fn get(&self, row: usize, column: usize) -> f64 {
        self.matrix_list[row][column]
    }

    /// Multiply this matrix by a 2D vector. Requires exactly 2 columns.
    pub fn multiply_vector(&self, other_vector: Vector) -> Vector {
        assert_eq!(
            self.number_of_columns, 2,
            "can't multiply matrix with 2D vector. The matrix must have 2 columns, not {}",
            self.number_of_columns
        );
        let x: f64 = (0..self.number_of_columns)
            .map(|k| self.get(0, k) * other_vector.get(k))
            .sum();
        let y: f64 = (0..self.number_of_columns)
            .map(|k| self.get(1, k) * other_vector.get(k))
            .sum();
        Vector::new(x, y)
    }

    /// Multiply this matrix by another matrix.
    pub fn multiply_matrix(&self, other: &Matrix) -> Matrix {
        assert_eq!(
            self.number_of_columns, other.number_of_rows,
            "can't multiply matrices. {}!={}",
            self.number_of_columns, other.number_of_rows
        );
        let mut matrix_list = Vec::with_capacity(self.number_of_rows);
        for i in 0..self.number_of_rows {
            let mut row = Vec::with_capacity(other.number_of_columns);
            for j in 0..other.number_of_columns {
                let value: f64 = (0..self.number_of_columns)
                    .map(|k| self.get(i, k) * other.get(k, j))
                    .sum();
                row.push(value);
            }
            matrix_list.push(row);
        }
        Matrix::new(matrix_list)
    }
}

/// An `n x n` identity matrix.
pub fn identity_matrix(size: usize) -> Matrix {
    let matrix_list = (0..size)
        .map(|i| (0..size).map(|j| if i == j { 1.0 } else { 0.0 }).collect())
        .collect();
    Matrix::new(matrix_list)
}

/// A 2D rotation matrix.
pub fn rotation_matrix(angle: f64, inverse: bool) -> Matrix {
    let matrix_list = if !inverse {
        vec![
            vec![angle.cos(), -angle.sin()],
            vec![angle.sin(), angle.cos()],
        ]
    } else {
        vec![
            vec![angle.cos(), angle.sin()],
            vec![-angle.sin(), angle.cos()],
        ]
    };
    Matrix::new(matrix_list)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::FRAC_PI_2;

    #[test]
    fn identity_multiplies_vector_unchanged() {
        let identity = identity_matrix(2);
        let v = Vector::new(3.0, -4.0);
        assert_eq!(identity.multiply_vector(v), v);
    }

    #[test]
    fn rotation_by_90_degrees() {
        let rotation = rotation_matrix(FRAC_PI_2, false);
        let rotated = rotation.multiply_vector(Vector::new(1.0, 0.0));
        assert!((rotated.x - 0.0).abs() < 1e-12);
        assert!((rotated.y - 1.0).abs() < 1e-12);
    }

    #[test]
    fn inverse_rotation_round_trips() {
        let angle = 0.7;
        let forward = rotation_matrix(angle, false);
        let inverse = rotation_matrix(angle, true);
        let v = Vector::new(2.0, 5.0);
        let round_trip = inverse.multiply_vector(forward.multiply_vector(v));
        assert!((round_trip.x - v.x).abs() < 1e-12);
        assert!((round_trip.y - v.y).abs() < 1e-12);
    }

    #[test]
    fn matrix_multiplication() {
        let a = Matrix::new(vec![vec![1.0, 2.0], vec![3.0, 4.0]]);
        let b = Matrix::new(vec![vec![5.0, 6.0], vec![7.0, 8.0]]);
        let product = a.multiply_matrix(&b);
        assert_eq!(product.matrix_list, vec![vec![19.0, 22.0], vec![43.0, 50.0]]);
    }

    #[test]
    fn identity_matrix_4x4() {
        let identity = identity_matrix(4);
        assert_eq!(identity.number_of_rows, 4);
        assert_eq!(identity.number_of_columns, 4);
        assert_eq!(identity.get(0, 0), 1.0);
        assert_eq!(identity.get(0, 1), 0.0);
        assert_eq!(identity.get(3, 3), 1.0);
    }
}
