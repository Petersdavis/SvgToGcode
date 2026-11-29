//! `falcon-cam` is the headless Rust core for the SvgToGcode migration.
//!
//! The initial scaffold preserves the future package boundary:
//!
//! - SVG ingestion and normalization
//! - geometry and path processing
//! - compiler pipeline and G-code emission
//! - typed configuration and error handling
//!
//! ```mermaid
//! flowchart LR
//!     API[falcon-cam public API] --> SVG[SVG ingest]
//!     API --> GEO[Geometry model]
//!     API --> CMP[Compiler pipeline]
//!     API --> ERR[CompileError]
//! ```

pub mod compiler;
pub mod error;
pub mod formulas;
pub mod geometry;
pub mod studio;
pub mod svg_parser;

pub use compiler::{compile_curves, compile_svg, Compiler, Gcode, Interface, Settings};
pub use error::{CompileError, CompileResult};
pub use studio::{Bed, Bounds, DeviceConfig, Overlap, PlacedSvg};

/// Numerical tolerances, ported from `svg_to_gcode.TOLERANCES`.
///
/// - `approximation`: maximum deviation when flattening curves into segments.
/// - `input`: tolerance for validating input geometry.
/// - `operation`: tolerance for floating-point corrections during operations.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tolerances {
    pub approximation: f64,
    pub input: f64,
    pub operation: f64,
}

/// The default tolerances, matching the Python package.
pub const TOLERANCES: Tolerances = Tolerances {
    approximation: 1e-2,
    input: 1e-3,
    operation: 1e-6,
};

/// Shared compiler configuration used by future SVG-to-G-code stages.
#[derive(Debug, Clone, PartialEq)]
pub struct CompilerConfig {
    pub tolerance_mm: f64,
    pub bed_width_mm: Option<f64>,
    pub bed_height_mm: Option<f64>,
    pub rapid_move_enabled: bool,
}

impl Default for CompilerConfig {
    fn default() -> Self {
        Self {
            tolerance_mm: 0.01,
            bed_width_mm: None,
            bed_height_mm: None,
            rapid_move_enabled: true,
        }
    }
}

/// Top-level compiler facade.
#[derive(Debug, Default)]
pub struct SvgCompiler {
    config: CompilerConfig,
}

impl SvgCompiler {
    pub fn new(config: CompilerConfig) -> Self {
        Self { config }
    }

    pub fn config(&self) -> &CompilerConfig {
        &self.config
    }

    pub fn validate_config(&self) -> CompileResult<()> {
        if !(self.config.tolerance_mm.is_finite() && self.config.tolerance_mm > 0.0) {
            return Err(CompileError::invalid_configuration(
                "tolerance_mm must be finite and greater than zero",
            ));
        }

        if matches!(self.config.bed_width_mm, Some(value) if !value.is_finite() || value <= 0.0) {
            return Err(CompileError::invalid_configuration(
                "bed_width_mm must be finite and greater than zero when provided",
            ));
        }

        if matches!(self.config.bed_height_mm, Some(value) if !value.is_finite() || value <= 0.0) {
            return Err(CompileError::invalid_configuration(
                "bed_height_mm must be finite and greater than zero when provided",
            ));
        }

        Ok(())
    }

    pub fn compile_document(&self) -> CompileResult<String> {
        Err(CompileError::feature_not_implemented(
            "SVG compilation has not been ported yet",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_valid() {
        let compiler = SvgCompiler::default();
        assert!(compiler.validate_config().is_ok());
    }

    #[test]
    fn rejects_zero_tolerance() {
        let compiler = SvgCompiler::new(CompilerConfig {
            tolerance_mm: 0.0,
            ..CompilerConfig::default()
        });

        assert!(matches!(compiler.validate_config(), Err(CompileError::InvalidConfiguration(_))));
    }
}

