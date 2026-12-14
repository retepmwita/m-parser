//! Errors returned by built-in statement exporters.

use std::{error::Error, io};

/// An error raised while generating a built-in export format.
#[derive(Debug, thiserror::Error)]
#[error("export failed: {0}")]
pub struct ExportError(#[source] Box<dyn Error + Send + Sync>);

#[cfg(feature = "xlsx")]
impl ExportError {
    pub(crate) fn message(message: impl Into<String>) -> Self {
        Self(Box::new(ExportMessage(message.into())))
    }
}

impl From<io::Error> for ExportError {
    fn from(error: io::Error) -> Self {
        Self(Box::new(error))
    }
}

#[cfg(feature = "xlsx")]
impl From<rust_xlsxwriter::XlsxError> for ExportError {
    fn from(error: rust_xlsxwriter::XlsxError) -> Self {
        Self(Box::new(error))
    }
}

#[cfg(feature = "json")]
impl From<serde_json::Error> for ExportError {
    fn from(error: serde_json::Error) -> Self {
        Self(Box::new(error))
    }
}

#[cfg(feature = "xlsx")]
#[derive(Debug)]
struct ExportMessage(String);

#[cfg(feature = "xlsx")]
impl std::fmt::Display for ExportMessage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(feature = "xlsx")]
impl Error for ExportMessage {}
