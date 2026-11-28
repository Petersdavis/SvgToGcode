//! Geometry primitives, ported from the Python `svg_to_gcode.geometry` package.
//!
//! The Python package exposes `Vector`, `Matrix`, `IdentityMatrix`,
//! `RotationMatrix`, `Curve`, `Line`, `Chain`, `LineSegmentChain`,
//! `CubicBazier`, `QuadraticBezier`, `CircularArc`, `EllipticalArc` and
//! `SmoothArcChain`. This module mirrors that surface.

pub mod chain;
pub mod circular_arc;
pub mod cubic_bezier;
pub mod curve;
pub mod elliptical_arc;
pub mod line;
pub mod matrix;
pub mod quadratic_bezier;
pub mod vector;

pub use chain::{Chain, LineSegmentChain};
pub use circular_arc::CircularArc;
pub use cubic_bezier::CubicBezier;
pub use curve::{max_distance, Curve};
pub use elliptical_arc::{AffineTransform, EllipticalArc};
pub use line::Line;
pub use matrix::{identity_matrix, rotation_matrix, Matrix};
pub use quadratic_bezier::QuadraticBezier;
pub use vector::Vector;
