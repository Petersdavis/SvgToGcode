use thiserror::Error;

pub type CompileResult<T> = Result<T, CompileError>;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CompileError {
    #[error("invalid configuration: {0}")]
    InvalidConfiguration(String),
    #[error("unsupported primitive: {0}")]
    UnsupportedPrimitive(String),
    #[error("feature not implemented: {0}")]
    FeatureNotImplemented(String),
    #[error("malformed SVG: {0}")]
    MalformedSvg(String),
}

impl CompileError {
    pub fn invalid_configuration(message: impl Into<String>) -> Self {
        Self::InvalidConfiguration(message.into())
    }

    pub fn unsupported_primitive(message: impl Into<String>) -> Self {
        Self::UnsupportedPrimitive(message.into())
    }

    pub fn feature_not_implemented(message: impl Into<String>) -> Self {
        Self::FeatureNotImplemented(message.into())
    }

    pub fn malformed_svg(message: impl Into<String>) -> Self {
        Self::MalformedSvg(message.into())
    }
}

