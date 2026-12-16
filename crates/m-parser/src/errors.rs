//! Error types returned while loading and parsing M-Pesa PDF statements.
//!
//! [`Error`] is the crate-wide error enum returned by [`crate::Statement::new`] and internal
//! parsing helpers in [`crate::statement`] and [`crate::money`].

/// Errors that can occur while loading or parsing an M-Pesa statement PDF.
///
/// Implements [`std::error::Error`] and [`std::fmt::Display`].
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// Underlying PDF loading, decryption or content-stream decoding failure from [`lopdf`].
    #[error(transparent)]
    Lopdf(#[from] lopdf::Error),

    /// Failed to read or write a file.
    #[error(transparent)]
    Io(#[from] std::io::Error),

    /// The PDF document contained no pages from which statement metadata could be read.
    #[error("could not parse statement. please ensure it is an untampered statement")]
    StatementParseError,

    /// The statement period string did not match `"<start> - <end>"` or contained an invalid date.
    ///
    /// Expected date format is `%d %b %Y` (for example, `01 Jan 2024 - 31 Jan 2024`).
    #[error("could not parse statement period: {0}")]
    StatementPeriodParseError(String),

    /// The statement request date string could not be parsed with `%d %b %Y`.
    #[error("could not parse statement request date: {0}")]
    StatementRequestDateParseError(String),

    /// The `SUMMARY` boundary or a required customer details label was missing.
    #[error("could not parse details field: {0}")]
    StatementDetailsParseError(String),

    /// The summary table bounds (`SUMMARY` / `DETAILED STATEMENT`) or unique `TOTAL` row was
    /// missing or malformed.
    #[error("could not parse summary table: {0}")]
    StatementSummaryParseError(String),

    /// A monetary cell could not be parsed into a decimal amount.
    #[error("could not parse amount: {0}")]
    AmountParseError(String),

    /// A transaction completion timestamp could not be parsed with `%Y-%m-%d %H:%M:%S`.
    #[error("could not parse transaction completion time: {0}")]
    CompletionTimeParseError(String),

    /// A transaction status cell did not match any known M-Pesa status value.
    #[error("invalid transaction status: {0}")]
    InvalidTransactionStatus(String),

    /// An [`AmountFilter`](crate::AmountFilter) query was not `N`, `=N`, `>N`, `>=N`, `<N`,
    /// `<=N`, or `LO..HI`.
    #[error("could not parse amount filter: {0}")]
    AmountFilterParseError(String),
}
