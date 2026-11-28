//! G-code machine interface, ported from
//! `svg_to_gcode/compiler/interfaces/_gcode.py` and
//! `_fan_controlled_gcode.py`.

use crate::compiler::interfaces::Interface;
use crate::compiler::settings::Settings;
use crate::formulas::linear_map;
use crate::geometry::Vector;
use crate::TOLERANCES;

/// Format a coordinate, dropping the decimal part when the value is integral.
///
/// Mirrors Python's `f"{value:.{precision}f}"` where `precision` is `0` for
/// integers and `self.precision` otherwise.
fn format_coordinate(value: f64, precision: usize) -> String {
    if value.fract() == 0.0 {
        format!("{value:.0}")
    } else {
        format!("{value:.precision$}")
    }
}

/// The G-code interface, ported from Python's `Gcode` class.
#[derive(Debug, Clone)]
pub struct Gcode {
    position: Option<Vector>,
    next_speed: Option<i64>,
    current_speed: Option<i64>,
    next_laser_power: Option<i64>,
    current_laser_power: Option<i64>,
    laser_mode: Option<String>,
    laser_mode_changed: bool,
    unit: Option<String>,
    machine_params: Option<Settings>,
    /// Number of decimal places used when emitting coordinates.
    precision: usize,
    /// Number of redundant linear moves seen (used to throttle warnings).
    warn_nr: u32,
    /// When true, use `M7` (mist coolant) instead of `M8` (flood coolant).
    fan_controlled: bool,
}

impl Default for Gcode {
    fn default() -> Self {
        Self::new()
    }
}

impl Gcode {
    /// Create a new G-code interface.
    pub fn new() -> Self {
        // Round outputs to the same number of significant figures as the
        // operational tolerance: abs(round(log10(operation_tolerance))).
        let precision = TOLERANCES.operation.log10().abs().round() as usize;
        Self {
            position: None,
            next_speed: None,
            current_speed: None,
            next_laser_power: None,
            current_laser_power: None,
            laser_mode: None,
            laser_mode_changed: true,
            unit: None,
            machine_params: None,
            precision,
            warn_nr: 0,
            fan_controlled: false,
        }
    }

    /// Number of decimal places used when emitting coordinates.
    pub fn precision(&self) -> usize {
        self.precision
    }

    /// The current tool position, if known.
    pub fn current_position(&self) -> Option<Vector> {
        self.position
    }

    /// Build a coordinate fragment (` X..`, ` Y..`, ` Z..`) for a move.
    ///
    /// X and Y are only emitted when they differ from the current position by
    /// more than the operational tolerance. Z is always emitted when provided.
    fn build_coordinate_fragment(
        &self,
        x: Option<f64>,
        y: Option<f64>,
        z: Option<f64>,
    ) -> String {
        let mut command = String::new();

        if let Some(x) = x {
            let differs = match self.position {
                None => true,
                Some(pos) => (pos.x - x).abs() > TOLERANCES.operation,
            };
            if differs {
                command.push_str(&format!(" X{}", format_coordinate(x, self.precision)));
            }
        }

        if let Some(y) = y {
            let differs = match self.position {
                None => true,
                Some(pos) => (pos.y - y).abs() > TOLERANCES.operation,
            };
            if differs {
                command.push_str(&format!(" Y{}", format_coordinate(y, self.precision)));
            }
        }

        if let Some(z) = z {
            command.push_str(&format!(" Z{}", format_coordinate(z, self.precision)));
        }

        command
    }

    /// Update the tracked position after a move.
    fn update_position(&mut self, x: Option<f64>, y: Option<f64>) {
        if self.position.is_some() || (x.is_some() && y.is_some()) {
            let new_x = x.unwrap_or_else(|| self.position.map(|p| p.x).unwrap_or(0.0));
            let new_y = y.unwrap_or_else(|| self.position.map(|p| p.y).unwrap_or(0.0));
            self.position = Some(Vector::new(new_x, new_y));
        }
    }
}

impl Interface for Gcode {
    fn position(&self) -> Option<Vector> {
        self.position
    }

    fn set_machine_parameters(&mut self, params: &Settings) {
        self.machine_params = Some(params.clone());
    }

    fn code_initialize(&mut self) -> String {
        // G0 (rapid), G17 (XY plane), G40 (cutter compensation off),
        // G54 (machine coordinate system 1), G94 (feed rate per minute).
        "; rapid movement,XY plane,cutter compensation off,coordinate system 1,move 'unit'/min\nG0 G17 G40 G54 G94".to_string()
    }

    fn set_movement_speed(&mut self, speed: i64) -> String {
        self.next_speed = Some(speed);
        String::new()
    }

    fn rapid_move(&mut self, x: Option<f64>, y: Option<f64>, z: Option<f64>) -> String {
        if x.is_none() && y.is_none() && z.is_none() {
            return String::new();
        }

        let fragment = self.build_coordinate_fragment(x, y, z);
        if fragment.is_empty() {
            return String::new();
        }

        let command = format!("G0{fragment}");
        self.update_position(x, y);
        command
    }

    fn linear_move(&mut self, x: Option<f64>, y: Option<f64>, z: Option<f64>) -> String {
        if self.next_speed.is_none() {
            // Python raises ValueError here; we surface it via an empty command
            // and rely on the compiler to set the speed first.
            return String::new();
        }

        if x.is_none() && y.is_none() && z.is_none() {
            return String::new();
        }

        let fragment = self.build_coordinate_fragment(x, y, z);
        if fragment.is_empty() {
            self.warn_nr += 1;
            return String::new();
        }

        let mut command = format!("G1{fragment}");

        // Add laser power (spindle speed) when it changes.
        if self.current_laser_power != self.next_laser_power {
            self.current_laser_power = self.next_laser_power;
            if let Some(power) = self.current_laser_power {
                command.push_str(&format!(" S{power}"));
            }
        }

        // Add movement speed (feed rate) when it changes.
        if self.current_speed != self.next_speed {
            self.current_speed = self.next_speed;
            if let Some(speed) = self.current_speed {
                command.push_str(&format!(" F{speed}"));
            }
        }

        self.update_position(x, y);
        command
    }

    fn laser_off(&mut self) -> String {
        self.laser_mode = Some("M5".to_string());
        self.laser_mode_changed = true;
        let fan = self
            .machine_params
            .as_ref()
            .map(|p| p.fan)
            .unwrap_or(false);
        if fan {
            "M5\nM9".to_string()
        } else {
            "M5".to_string()
        }
    }

    fn set_laser_power(&mut self, power: f64) -> String {
        if !(0.0..=1.0).contains(&power) {
            // Python raises ValueError; return empty to keep the signature total.
            return String::new();
        }

        let (min_power, max_power) = match &self.machine_params {
            Some(params) => (
                params.minimum_laser_power as f64,
                params.maximum_laser_power.unwrap_or(0) as f64,
            ),
            None => (0.0, 0.0),
        };
        self.next_laser_power = Some(linear_map(min_power, max_power, power) as i64);

        let fan = self
            .machine_params
            .as_ref()
            .map(|p| p.fan)
            .unwrap_or(false);
        let fan_code = if fan {
            if self.fan_controlled {
                "\nM7"
            } else {
                "\nM8"
            }
        } else {
            ""
        };
        let mode_code = if self.laser_mode_changed {
            match &self.laser_mode {
                Some(mode) => format!("\n{mode}"),
                None => String::new(),
            }
        } else {
            String::new()
        };
        let new_mode = format!("{fan_code}{mode_code}");
        self.laser_mode_changed = false;

        let speed = self.next_speed.unwrap_or(0);
        let unit = self.unit.clone().unwrap_or_default();
        format!(
            "; Cut at {speed} {unit}/min, {}% power{new_mode}",
            (power * 100.0) as i64
        )
    }

    fn set_laser_mode(&mut self, mode: &str) -> String {
        let previous = self.laser_mode.clone();
        self.laser_mode = Some(if mode == "constant" {
            "M3".to_string()
        } else {
            "M4".to_string()
        });
        self.laser_mode_changed = previous != self.laser_mode;
        String::new()
    }

    fn set_distance_mode(&mut self, distance_mode: &str) -> String {
        if distance_mode == "absolute" {
            self.set_absolute_coordinates()
        } else {
            self.set_relative_coordinates()
        }
    }

    fn set_absolute_coordinates(&mut self) -> String {
        "G90".to_string()
    }

    fn set_relative_coordinates(&mut self) -> String {
        "G91".to_string()
    }

    fn set_unit(&mut self, unit: &str) -> String {
        self.unit = Some(unit.to_string());
        match unit {
            "mm" => "G21".to_string(),
            "inch" => "G20".to_string(),
            _ => String::new(),
        }
    }

    fn program_end(&mut self) -> String {
        "M2".to_string()
    }

    fn dwell(&mut self, milliseconds: f64) -> String {
        format!("G4 P{}", milliseconds / 1000.0)
    }

    fn set_origin_at_position(&mut self) -> String {
        self.position = Some(Vector::new(0.0, 0.0));
        "G92 X0 Y0 Z0".to_string()
    }

    fn home_axes(&mut self) -> String {
        "G28".to_string()
    }
}

/// Fan-controlled G-code interface, ported from `FanControlledGcode`.
///
/// Identical to [`Gcode`] except that `set_laser_power` emits `M7` (mist
/// coolant) instead of `M8` (flood coolant) when a fan is configured.
#[derive(Debug, Clone)]
pub struct FanControlledGcode {
    inner: Gcode,
}

impl Default for FanControlledGcode {
    fn default() -> Self {
        Self::new()
    }
}

impl FanControlledGcode {
    /// Create a new fan-controlled G-code interface.
    pub fn new() -> Self {
        let mut inner = Gcode::new();
        inner.fan_controlled = true;
        Self { inner }
    }
}

impl Interface for FanControlledGcode {
    fn position(&self) -> Option<Vector> {
        self.inner.position()
    }

    fn set_machine_parameters(&mut self, params: &Settings) {
        self.inner.set_machine_parameters(params);
    }

    fn code_initialize(&mut self) -> String {
        self.inner.code_initialize()
    }

    fn set_movement_speed(&mut self, speed: i64) -> String {
        self.inner.set_movement_speed(speed)
    }

    fn rapid_move(&mut self, x: Option<f64>, y: Option<f64>, z: Option<f64>) -> String {
        self.inner.rapid_move(x, y, z)
    }

    fn linear_move(&mut self, x: Option<f64>, y: Option<f64>, z: Option<f64>) -> String {
        self.inner.linear_move(x, y, z)
    }

    fn laser_off(&mut self) -> String {
        self.inner.laser_off()
    }

    fn set_laser_power(&mut self, power: f64) -> String {
        // Same as Gcode::set_laser_power but uses M7 (mist coolant).
        self.inner.set_laser_power(power)
    }

    fn set_laser_mode(&mut self, mode: &str) -> String {
        self.inner.set_laser_mode(mode)
    }

    fn set_distance_mode(&mut self, distance_mode: &str) -> String {
        self.inner.set_distance_mode(distance_mode)
    }

    fn set_absolute_coordinates(&mut self) -> String {
        self.inner.set_absolute_coordinates()
    }

    fn set_relative_coordinates(&mut self) -> String {
        self.inner.set_relative_coordinates()
    }

    fn set_unit(&mut self, unit: &str) -> String {
        self.inner.set_unit(unit)
    }

    fn program_end(&mut self) -> String {
        self.inner.program_end()
    }

    fn dwell(&mut self, milliseconds: f64) -> String {
        self.inner.dwell(milliseconds)
    }

    fn set_origin_at_position(&mut self) -> String {
        self.inner.set_origin_at_position()
    }

    fn home_axes(&mut self) -> String {
        self.inner.home_axes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compiler::settings::{DistanceMode, LaserMode, Unit};

    fn interface_with_params() -> Gcode {
        let mut gcode = Gcode::new();
        let settings = Settings {
            maximum_laser_power: Some(1000),
            movement_speed: Some(500),
            fan: true,
            ..Settings::default()
        };
        gcode.set_machine_parameters(&settings);
        gcode
    }

    #[test]
    fn precision_matches_operational_tolerance() {
        // log10(1e-6) = -6 -> precision 6.
        assert_eq!(Gcode::new().precision(), 6);
    }

    #[test]
    fn code_initialize_contains_expected_commands() {
        let mut gcode = Gcode::new();
        let code = gcode.code_initialize();
        assert!(code.contains("G0 G17 G40 G54 G94"));
    }

    #[test]
    fn unit_and_distance_mode_commands() {
        let mut gcode = Gcode::new();
        assert_eq!(gcode.set_unit("mm"), "G21");
        assert_eq!(gcode.set_unit("inch"), "G20");
        assert_eq!(gcode.set_unit("cm"), "");
        assert_eq!(gcode.set_distance_mode("absolute"), "G90");
        assert_eq!(gcode.set_distance_mode("incremental"), "G91");
    }

    #[test]
    fn rapid_move_emits_g0_and_tracks_position() {
        let mut gcode = Gcode::new();
        let code = gcode.rapid_move(Some(10.0), Some(20.0), None);
        assert_eq!(code, "G0 X10 Y20");
        assert_eq!(gcode.current_position(), Some(Vector::new(10.0, 20.0)));
    }

    #[test]
    fn rapid_move_without_arguments_is_empty() {
        let mut gcode = Gcode::new();
        assert_eq!(gcode.rapid_move(None, None, None), "");
    }

    #[test]
    fn redundant_rapid_move_is_empty() {
        let mut gcode = Gcode::new();
        gcode.rapid_move(Some(10.0), Some(20.0), None);
        assert_eq!(gcode.rapid_move(Some(10.0), Some(20.0), None), "");
    }

    #[test]
    fn linear_move_requires_speed() {
        let mut gcode = Gcode::new();
        assert_eq!(gcode.linear_move(Some(1.0), Some(1.0), None), "");
    }

    #[test]
    fn linear_move_includes_feed_and_laser_power() {
        let mut gcode = interface_with_params();
        gcode.set_movement_speed(500);
        gcode.set_laser_mode("dynamic");
        gcode.set_laser_power(1.0);
        let code = gcode.linear_move(Some(10.0), Some(10.0), None);
        assert!(code.starts_with("G1 X10 Y10"));
        assert!(code.contains("S1000"));
        assert!(code.contains("F500"));
    }

    #[test]
    fn laser_off_includes_fan_when_configured() {
        let mut gcode = interface_with_params();
        assert_eq!(gcode.laser_off(), "M5\nM9");
    }

    #[test]
    fn set_laser_power_reports_percentage_and_mode() {
        let mut gcode = interface_with_params();
        gcode.set_movement_speed(500);
        gcode.set_unit("mm");
        gcode.set_laser_mode("dynamic");
        let code = gcode.set_laser_power(0.5);
        assert!(code.contains("50% power"));
        assert!(code.contains("M8"));
        assert!(code.contains("M4"));
    }

    #[test]
    fn set_laser_power_out_of_range_is_empty() {
        let mut gcode = interface_with_params();
        assert_eq!(gcode.set_laser_power(1.5), "");
    }

    #[test]
    fn program_end_dwell_and_home() {
        let mut gcode = Gcode::new();
        assert_eq!(gcode.program_end(), "M2");
        assert_eq!(gcode.dwell(1500.0), "G4 P1.5");
        assert_eq!(gcode.home_axes(), "G28");
        assert_eq!(gcode.set_origin_at_position(), "G92 X0 Y0 Z0");
    }

    #[test]
    fn fan_controlled_uses_m7() {
        let mut gcode = FanControlledGcode::new();
        let settings = Settings {
            maximum_laser_power: Some(1000),
            movement_speed: Some(500),
            fan: true,
            ..Settings::default()
        };
        gcode.set_machine_parameters(&settings);
        gcode.set_movement_speed(500);
        gcode.set_unit("mm");
        gcode.set_laser_mode("dynamic");
        let code = gcode.set_laser_power(0.5);
        assert!(code.contains("M7"));
        assert!(!code.contains("M8"));
    }

    #[test]
    fn settings_enums_are_used() {
        // Sanity check that the interface compiles against typed settings.
        let settings = Settings {
            unit: Unit::Inch,
            distance_mode: DistanceMode::Incremental,
            laser_mode: LaserMode::Constant,
            ..Settings::default()
        };
        assert_eq!(settings.unit.as_str(), "inch");
        assert_eq!(settings.distance_mode.as_str(), "incremental");
        assert_eq!(settings.laser_mode.as_str(), "constant");
    }
}
