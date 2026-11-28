//! Compiler settings, ported from `svg_to_gcode/__init__.py`.
//!
//! The Python package stores settings in a loosely typed dictionary and
//! validates them with [`check_setting`]. In Rust we model the same data with a
//! strongly typed [`Settings`] struct plus enums for the constrained values
//! (`unit`, `laser_mode`, `distance_mode`). The [`Settings::validate`] method
//! mirrors the range/type checks performed by the Python `check_setting`.

use crate::error::{CompileError, CompileResult};

/// Machine unit, ported from `UNITS`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    /// Millimetres (`G21`).
    Millimeter,
    /// Inches (`G20`).
    Inch,
}

impl Unit {
    /// Parse a unit from its Python string representation (`"mm"` / `"inch"`).
    pub fn parse(value: &str) -> CompileResult<Self> {
        match value {
            "mm" => Ok(Unit::Millimeter),
            "inch" => Ok(Unit::Inch),
            other => Err(CompileError::invalid_configuration(format!(
                "Unknown 'unit' value '{other}'. Please specify one of the following: {{mm, inch}}"
            ))),
        }
    }

    /// The Python string representation of this unit.
    pub fn as_str(&self) -> &'static str {
        match self {
            Unit::Millimeter => "mm",
            Unit::Inch => "inch",
        }
    }

    /// Conversion factor from this unit to millimetres.
    pub fn to_mm_factor(&self) -> f64 {
        match self {
            Unit::Millimeter => 1.0,
            Unit::Inch => 25.4,
        }
    }
}

/// Laser power mode, ported from `LASERMODE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaserMode {
    /// Constant laser power (`M3`).
    Constant,
    /// Dynamic laser power (`M4`).
    Dynamic,
}

impl LaserMode {
    /// Parse a laser mode from its Python string representation.
    pub fn parse(value: &str) -> CompileResult<Self> {
        match value {
            "constant" => Ok(LaserMode::Constant),
            "dynamic" => Ok(LaserMode::Dynamic),
            other => Err(CompileError::invalid_configuration(format!(
                "Unknown 'laser_mode' '{other}'. Please specify one of the following: {{constant, dynamic}}"
            ))),
        }
    }

    /// The Python string representation of this laser mode.
    pub fn as_str(&self) -> &'static str {
        match self {
            LaserMode::Constant => "constant",
            LaserMode::Dynamic => "dynamic",
        }
    }
}

/// Distance mode, ported from `DISTANCEMODE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DistanceMode {
    /// Absolute coordinates (`G90`).
    Absolute,
    /// Incremental / relative coordinates (`G91`).
    Incremental,
}

impl DistanceMode {
    /// Parse a distance mode from its Python string representation.
    pub fn parse(value: &str) -> CompileResult<Self> {
        match value {
            "absolute" => Ok(DistanceMode::Absolute),
            "incremental" => Ok(DistanceMode::Incremental),
            other => Err(CompileError::invalid_configuration(format!(
                "Unknown 'distance_mode' value '{other}'. Please specify one of the following: {{absolute, incremental}}"
            ))),
        }
    }

    /// The Python string representation of this distance mode.
    pub fn as_str(&self) -> &'static str {
        match self {
            DistanceMode::Absolute => "absolute",
            DistanceMode::Incremental => "incremental",
        }
    }
}

/// Typed compiler settings, ported from `DEFAULT_SETTING` / `SETTING`.
///
/// Fields that are optional in Python (`None`) are modelled as `Option`.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    // Machine parameters
    pub laser_mode_enable: Option<bool>,
    pub minimum_laser_power: i64,
    pub maximum_laser_power: Option<i64>,
    pub x_axis_maximum_rate: Option<i64>,
    pub y_axis_maximum_rate: Option<i64>,
    pub x_axis_maximum_travel: Option<i64>,
    pub y_axis_maximum_travel: Option<i64>,
    pub fan: bool,
    // Tool parameters
    pub pass_depth: f64,
    pub dwell_time: f64,
    pub movement_speed: Option<i64>,
    pub laser_power: f64,
    pub laser_mode: LaserMode,
    pub maximum_image_laser_power: Option<i64>,
    pub image_movement_speed: Option<i64>,
    // Configuration
    pub unit: Unit,
    pub distance_mode: DistanceMode,
    pub rapid_move: bool,
    pub pixel_size: f64,
    pub showimage: bool,
}

impl Default for Settings {
    /// The Python `DEFAULT_SETTING` dictionary.
    fn default() -> Self {
        Self {
            laser_mode_enable: None,
            minimum_laser_power: 0,
            maximum_laser_power: None,
            x_axis_maximum_rate: None,
            y_axis_maximum_rate: None,
            x_axis_maximum_travel: None,
            y_axis_maximum_travel: None,
            fan: false,
            pass_depth: 0.0,
            dwell_time: 0.0,
            movement_speed: None,
            laser_power: 1.0,
            laser_mode: LaserMode::Dynamic,
            maximum_image_laser_power: None,
            image_movement_speed: None,
            unit: Unit::Millimeter,
            distance_mode: DistanceMode::Absolute,
            rapid_move: true,
            pixel_size: 0.1,
            showimage: false,
        }
    }
}

impl Settings {
    /// Validate the settings, mirroring Python's `check_setting`.
    ///
    /// The Python version requires at least `maximum_laser_power` and
    /// `movement_speed` to be set; the same mandatory fields are enforced here.
    pub fn validate(&self) -> CompileResult<()> {
        if self.maximum_laser_power.is_none() {
            return Err(CompileError::invalid_configuration(
                "Please set at least 'maximum_laser_power' and 'movement_speed'",
            ));
        }
        if self.movement_speed.is_none() {
            return Err(CompileError::invalid_configuration(
                "Please set at least 'maximum_laser_power' and 'movement_speed'",
            ));
        }

        if let Some(value) = self.maximum_laser_power {
            if value < 0 {
                return Err(CompileError::invalid_configuration(
                    "'maximum_laser_power' must have a value >= 0",
                ));
            }
        }
        if let Some(value) = self.movement_speed {
            if value < 0 {
                return Err(CompileError::invalid_configuration(
                    "'movement_speed' must have a value >= 0",
                ));
            }
        }
        if self.minimum_laser_power < 0 {
            return Err(CompileError::invalid_configuration(
                "'minimum_laser_power' must have a value >= 0",
            ));
        }

        if self.pass_depth < 0.0 {
            return Err(CompileError::invalid_configuration(
                "'pass_depth' must have a value >= 0",
            ));
        }
        if self.dwell_time < 0.0 {
            return Err(CompileError::invalid_configuration(
                "'dwell_time' must have a value >= 0",
            ));
        }

        if !(0.0..=1.0).contains(&self.laser_power) {
            return Err(CompileError::invalid_configuration(
                "'laser_power' value is not in range [0..1]",
            ));
        }

        if self.pixel_size <= 0.0 {
            return Err(CompileError::invalid_configuration(
                "'pixel_size' must have a value > 0.0",
            ));
        }

        Ok(())
    }

    /// Whether both machine travel limits are defined.
    pub fn has_axis_maximum_travel(&self) -> bool {
        self.x_axis_maximum_travel.is_some() && self.y_axis_maximum_travel.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_settings() -> Settings {
        Settings {
            maximum_laser_power: Some(1000),
            movement_speed: Some(500),
            ..Settings::default()
        }
    }

    #[test]
    fn defaults_match_python() {
        let settings = Settings::default();
        assert_eq!(settings.minimum_laser_power, 0);
        assert_eq!(settings.maximum_laser_power, None);
        assert_eq!(settings.laser_power, 1.0);
        assert_eq!(settings.laser_mode, LaserMode::Dynamic);
        assert_eq!(settings.unit, Unit::Millimeter);
        assert_eq!(settings.distance_mode, DistanceMode::Absolute);
        assert!(settings.rapid_move);
        assert_eq!(settings.pixel_size, 0.1);
        assert!(!settings.fan);
        assert!(!settings.showimage);
    }

    #[test]
    fn valid_settings_pass_validation() {
        assert!(valid_settings().validate().is_ok());
    }

    #[test]
    fn missing_mandatory_fields_fail() {
        let settings = Settings::default();
        assert!(settings.validate().is_err());
    }

    #[test]
    fn laser_power_out_of_range_fails() {
        let settings = Settings {
            laser_power: 1.5,
            ..valid_settings()
        };
        assert!(settings.validate().is_err());
    }

    #[test]
    fn negative_pass_depth_fails() {
        let settings = Settings {
            pass_depth: -1.0,
            ..valid_settings()
        };
        assert!(settings.validate().is_err());
    }

    #[test]
    fn unit_round_trips() {
        assert_eq!(Unit::parse("mm").unwrap(), Unit::Millimeter);
        assert_eq!(Unit::parse("inch").unwrap(), Unit::Inch);
        assert!(Unit::parse("cm").is_err());
        assert_eq!(Unit::Inch.to_mm_factor(), 25.4);
    }

    #[test]
    fn laser_and_distance_mode_parse() {
        assert_eq!(LaserMode::parse("constant").unwrap(), LaserMode::Constant);
        assert_eq!(LaserMode::parse("dynamic").unwrap(), LaserMode::Dynamic);
        assert!(LaserMode::parse("pulse").is_err());
        assert_eq!(
            DistanceMode::parse("absolute").unwrap(),
            DistanceMode::Absolute
        );
        assert_eq!(
            DistanceMode::parse("incremental").unwrap(),
            DistanceMode::Incremental
        );
        assert!(DistanceMode::parse("relative").is_err());
    }

    #[test]
    fn axis_travel_detection() {
        let mut settings = valid_settings();
        assert!(!settings.has_axis_maximum_travel());
        settings.x_axis_maximum_travel = Some(200);
        assert!(!settings.has_axis_maximum_travel());
        settings.y_axis_maximum_travel = Some(200);
        assert!(settings.has_axis_maximum_travel());
    }
}
