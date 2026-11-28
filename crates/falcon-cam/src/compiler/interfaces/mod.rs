//! Machine interfaces, ported from `svg_to_gcode/compiler/interfaces`.
//!
//! The Python package defines an abstract `Interface` class and a concrete
//! `Gcode` implementation (plus a `FanControlledGcode` variant). In Rust the
//! abstract class becomes the [`Interface`] trait and the concrete classes
//! become [`Gcode`] and [`FanControlledGcode`].

mod gcode;

pub use gcode::{FanControlledGcode, Gcode};

use crate::compiler::settings::Settings;

/// A machine interface: turns high-level drawing operations into
/// machine-specific command strings.
///
/// This mirrors the Python `Interface` abstract class. Methods that are
/// optional in Python (`program_end`, `dwell`, `set_origin_at_position`,
/// `home_axes`) have default implementations returning an empty string.
pub trait Interface {
    /// The current tool position in 2D, if known.
    fn position(&self) -> Option<crate::geometry::Vector>;

    /// Set machine parameters (the full settings dictionary in Python).
    fn set_machine_parameters(&mut self, params: &Settings);

    /// Initialize the machine.
    fn code_initialize(&mut self) -> String;

    /// Change the speed at which the tool moves.
    fn set_movement_speed(&mut self, speed: i64) -> String;

    /// Move the tool in rapid motion.
    fn rapid_move(&mut self, x: Option<f64>, y: Option<f64>, z: Option<f64>) -> String;

    /// Move the tool in a straight line.
    fn linear_move(&mut self, x: Option<f64>, y: Option<f64>, z: Option<f64>) -> String;

    /// Power off the laser beam.
    fn laser_off(&mut self) -> String;

    /// Set the laser power (0..=1).
    fn set_laser_power(&mut self, power: f64) -> String;

    /// Set the laser mode to `constant` or `dynamic`.
    fn set_laser_mode(&mut self, mode: &str) -> String;

    /// Set the distance mode to `absolute` or `incremental`.
    fn set_distance_mode(&mut self, distance_mode: &str) -> String;

    /// Make the coordinate space absolute.
    fn set_absolute_coordinates(&mut self) -> String;

    /// Make the coordinate space relative.
    fn set_relative_coordinates(&mut self) -> String;

    /// Specify the unit of measurement.
    fn set_unit(&mut self, unit: &str) -> String;

    /// Optional: program end command.
    fn program_end(&mut self) -> String {
        String::new()
    }

    /// Optional: dwell for a number of milliseconds.
    fn dwell(&mut self, _milliseconds: f64) -> String {
        String::new()
    }

    /// Optional: set the current position as the new origin.
    fn set_origin_at_position(&mut self) -> String {
        String::new()
    }

    /// Optional: home all axes.
    fn home_axes(&mut self) -> String {
        String::new()
    }
}
