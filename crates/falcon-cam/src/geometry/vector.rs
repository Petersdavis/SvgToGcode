//! 2D vector, ported from `svg_to_gcode/geometry/_vector.py`.
//!
//! The Python `Vector` supports `+`, `-`, `*` (dot product with another vector,
//! scalar product with a number), `/` (scalar division), `abs()` (magnitude) and
//! indexing. In Rust we expose the equivalent operations as inherent methods and
//! operator overloads where it is unambiguous.

use std::ops::{Add, Div, Mul, Neg, Sub};

/// A simple 2D vector.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vector {
    pub x: f64,
    pub y: f64,
}

impl Vector {
    /// Construct a new vector.
    pub fn new(x: f64, y: f64) -> Self {
        Vector { x, y }
    }

    /// The zero vector.
    pub fn zero() -> Self {
        Vector { x: 0.0, y: 0.0 }
    }

    /// Scalar product: `v * n`.
    pub fn scalar_product(v: Vector, n: f64) -> Vector {
        Vector::new(v.x * n, v.y * n)
    }

    /// Dot product of two vectors.
    pub fn dot_product(v1: Vector, v2: Vector) -> f64 {
        v1.x * v2.x + v1.y * v2.y
    }

    /// Cross product, matching the (unusual) Python implementation which returns
    /// a `Vector` rather than a scalar.
    pub fn cross_product(v1: Vector, v2: Vector) -> Vector {
        Vector::new(v1.x * (v2.x + v2.y), v1.y * (v2.x + v2.y))
    }

    /// Euclidean magnitude (`abs(vector)` in Python).
    pub fn magnitude(&self) -> f64 {
        (self.x.powi(2) + self.y.powi(2)).sqrt()
    }

    /// Component access by index, mirroring Python's `vector[0]` / `vector[1]`.
    pub fn get(&self, index: usize) -> f64 {
        match index {
            0 => self.x,
            1 => self.y,
            _ => panic!("Vector index out of range: {index}"),
        }
    }
}

impl Add for Vector {
    type Output = Vector;
    fn add(self, other: Vector) -> Vector {
        Vector::new(self.x + other.x, self.y + other.y)
    }
}

impl Sub for Vector {
    type Output = Vector;
    fn sub(self, other: Vector) -> Vector {
        Vector::new(self.x - other.x, self.y - other.y)
    }
}

impl Neg for Vector {
    type Output = Vector;
    fn neg(self) -> Vector {
        Vector::new(-self.x, -self.y)
    }
}

/// Scalar multiplication: `vector * scalar`.
impl Mul<f64> for Vector {
    type Output = Vector;
    fn mul(self, scalar: f64) -> Vector {
        Vector::scalar_product(self, scalar)
    }
}

/// Scalar multiplication: `scalar * vector`.
impl Mul<Vector> for f64 {
    type Output = Vector;
    fn mul(self, vector: Vector) -> Vector {
        Vector::scalar_product(vector, self)
    }
}

/// Scalar division: `vector / scalar`.
impl Div<f64> for Vector {
    type Output = Vector;
    fn div(self, scalar: f64) -> Vector {
        Vector::scalar_product(self, 1.0 / scalar)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addition_and_subtraction() {
        let a = Vector::new(1.0, 2.0);
        let b = Vector::new(3.0, 5.0);
        assert_eq!(a + b, Vector::new(4.0, 7.0));
        assert_eq!(b - a, Vector::new(2.0, 3.0));
    }

    #[test]
    fn scalar_product_and_division() {
        let a = Vector::new(2.0, -3.0);
        assert_eq!(a * 2.0, Vector::new(4.0, -6.0));
        assert_eq!(2.0 * a, Vector::new(4.0, -6.0));
        assert_eq!(a / 2.0, Vector::new(1.0, -1.5));
    }

    #[test]
    fn dot_product_is_scalar() {
        let a = Vector::new(1.0, 2.0);
        let b = Vector::new(3.0, 4.0);
        assert_eq!(Vector::dot_product(a, b), 11.0);
    }

    #[test]
    fn cross_product_matches_python_quirk() {
        // Python: Vector(v1.x*(v2.x+v2.y), v1.y*(v2.x+v2.y))
        let a = Vector::new(2.0, 3.0);
        let b = Vector::new(4.0, 5.0);
        assert_eq!(Vector::cross_product(a, b), Vector::new(18.0, 27.0));
    }

    #[test]
    fn magnitude() {
        assert_eq!(Vector::new(3.0, 4.0).magnitude(), 5.0);
        assert_eq!(Vector::zero().magnitude(), 0.0);
    }

    #[test]
    fn indexing() {
        let a = Vector::new(7.0, 10.0);
        assert_eq!(a.get(0), 7.0);
        assert_eq!(a.get(1), 10.0);
    }

    #[test]
    fn negation() {
        assert_eq!(-Vector::new(1.0, -2.0), Vector::new(-1.0, 2.0));
    }
}
