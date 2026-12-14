//! Exports parsed statements to built-in or user-defined formats.
//!
//! [`FileFormat`] selects one of the built-in exporters: CSV, Markdown and HTML
//! are always available, while JSON and XLSX require the `json` and `xlsx`
//! features because their dependencies are comparatively heavy. Implement
//! [`Exporter`] to add another format without changing the parser crate.
//!
//! # Examples
//!
//! ```
//! use m_parser::export::{ExportError, Exporter, FileFormat};
//! # use m_parser::{Details, Summary, Transactions};
//! # fn demo(
//! #     details: Details,
//! #     summary: Summary,
//! #     transactions: Transactions,
//! # ) -> Result<Vec<u8>, ExportError> {
//! let format = FileFormat::Markdown;
//! assert_eq!(format.extension(), "md");
//! format.export(Some(details), Some(summary), Some(transactions))
//! # }
//! ```

use std::{error::Error, fmt, str::FromStr};

use crate::{Details, Summary, Transactions};

pub use errors::ExportError;

mod csv;
mod errors;
mod html;
#[cfg(feature = "json")]
mod json;
mod markdown;
#[cfg(feature = "xlsx")]
mod xlsx;

/// Exports parsed statement sections to bytes using a selected format.
///
/// Implement this trait to add an exporter without changing the parser crate.
/// Any section may be absent: callers that filter a statement can pass only the
/// parts they want to include.
///
/// # Examples
///
/// ```
/// use m_parser::{export::Exporter, Details, Summary, Transactions};
///
/// struct ReceiptCount;
///
/// impl Exporter for ReceiptCount {
///     type Error = std::convert::Infallible;
///
///     fn export(
///         &self,
///         _details: Option<Details>,
///         _summary: Option<Summary>,
///         transactions: Option<Transactions>,
///     ) -> Result<Vec<u8>, Self::Error> {
///         let count = transactions.map_or(0, |transactions| transactions.len());
///         Ok(count.to_string().into_bytes())
///     }
/// }
/// ```
pub trait Exporter {
    /// The error returned when this exporter cannot produce output.
    type Error: Error + Send + Sync + 'static;

    /// Converts `details`, `summary` and `transactions` to the exporter's output bytes.
    ///
    /// # Errors
    ///
    /// Returns the exporter's error if it cannot produce output.
    fn export(
        &self,
        details: Option<Details>,
        summary: Option<Summary>,
        transactions: Option<Transactions>,
    ) -> Result<Vec<u8>, Self::Error>;
}

/// A built-in output format for a parsed [`crate::Statement`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FileFormat {
    /// Comma-separated values.
    #[default]
    Csv,
    /// Markdown table document.
    Markdown,
    /// HTML document.
    Html,
    /// JSON document.
    #[cfg(feature = "json")]
    Json,
    /// Excel workbook.
    #[cfg(feature = "xlsx")]
    Xlsx,
}

impl FileFormat {
    /// Returns whether this format must be written to a named output file.
    ///
    /// XLSX workbooks are the only built-in format that requires a path; the others can be
    /// written to standard output.
    pub const fn requires_output_path(self) -> bool {
        match self {
            #[cfg(feature = "xlsx")]
            Self::Xlsx => true,
            _ => false,
        }
    }

    /// Returns the conventional file extension for this format.
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Csv => "csv",
            Self::Markdown => "md",
            Self::Html => "html",
            #[cfg(feature = "json")]
            Self::Json => "json",
            #[cfg(feature = "xlsx")]
            Self::Xlsx => "xlsx",
        }
    }
}

impl Exporter for FileFormat {
    type Error = ExportError;

    fn export(
        &self,
        details: Option<Details>,
        summary: Option<Summary>,
        transactions: Option<Transactions>,
    ) -> Result<Vec<u8>, Self::Error> {
        match self {
            Self::Csv => Ok(csv::export(details, summary, transactions)),
            Self::Markdown => Ok(markdown::export(details, summary, transactions)),
            Self::Html => Ok(html::export(details, summary, transactions)),
            #[cfg(feature = "json")]
            Self::Json => json::export(details, summary, transactions),
            #[cfg(feature = "xlsx")]
            Self::Xlsx => xlsx::export(details, summary, transactions),
        }
    }
}

impl FromStr for FileFormat {
    type Err = ParseFileFormatError;

    /// Parses a format name such as `"csv"`, `"markdown"`, `"md"` or `"html"`.
    ///
    /// Matching is ASCII case-insensitive. The `"json"` and `"xlsx"` names are accepted only when
    /// the corresponding feature is enabled.
    ///
    /// # Errors
    ///
    /// Returns [`ParseFileFormatError`] if the name does not identify a supported format.
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            value if value.eq_ignore_ascii_case("csv") => Ok(Self::Csv),
            value if value.eq_ignore_ascii_case("markdown") || value.eq_ignore_ascii_case("md") => {
                Ok(Self::Markdown)
            }
            value if value.eq_ignore_ascii_case("html") => Ok(Self::Html),
            #[cfg(feature = "json")]
            value if value.eq_ignore_ascii_case("json") => Ok(Self::Json),
            #[cfg(feature = "xlsx")]
            value if value.eq_ignore_ascii_case("xlsx") => Ok(Self::Xlsx),
            _ => Err(ParseFileFormatError(value.to_owned())),
        }
    }
}

/// Error returned when a format name is not recognized.
///
/// Returned by [`FileFormat`]'s [`FromStr`] implementation.
///
/// # Examples
///
/// ```
/// use m_parser::export::FileFormat;
///
/// assert!("markdown".parse::<FileFormat>().is_ok());
/// assert!("pdf".parse::<FileFormat>().is_err());
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseFileFormatError(String);

impl ParseFileFormatError {
    /// Returns the unrecognized format name.
    pub fn input(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ParseFileFormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown export format: {}", self.0)
    }
}

impl Error for ParseFileFormatError {}
