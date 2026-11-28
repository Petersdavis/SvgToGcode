//! SVG parsing, ported from the Python `svg_to_gcode.svg_parser` package.
//!
//! The Python package exposes `Transformation`, `Path`, `parse_file`,
//! `parse_string` and `parse_root`. This module mirrors that surface.

pub mod parser_methods;
pub mod path;
pub mod transformation;

pub use parser_methods::{
    add_viewbox_transformation, get_view_box, parse_file, parse_root, parse_string, ViewBox,
};
pub use path::Path;
pub use transformation::{TransformRecord, Transformation};
