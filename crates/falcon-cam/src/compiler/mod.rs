//! Compiler pipeline, ported from `svg_to_gcode/compiler`.
//!
//! - [`settings`]: typed settings (`SETTING` / `DEFAULT_SETTING` / `check_setting`).
//! - [`interfaces`]: machine interfaces (`Interface`, `Gcode`, `FanControlledGcode`).
//! - [`pipeline`]: the `Compiler` that assembles header/body/footer G-code.

pub mod interfaces;
pub mod pipeline;
pub mod settings;

pub use interfaces::{FanControlledGcode, Gcode, Interface};
pub use pipeline::{compile_curves, compile_svg, Compiler};
pub use settings::{DistanceMode, LaserMode, Settings, Unit};
