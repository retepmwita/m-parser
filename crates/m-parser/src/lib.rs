//! Parser for full Safaricom M-Pesa PDF statements.
//!
//! This crate reads encrypted or unencrypted M-Pesa PDF statements from any [`std::io::Read`]
//! source into a [`Statement`] containing customer and statement metadata ([`Details`]), the
//! transaction summary table ([`Summary`]) and all individual transaction rows
//! ([`Transactions`]). Rows can be narrowed with [`TransactionFilter`] and rendered with the
//! built-in exporters in [`export`].
//!
//! # Design
//!
//! Font `/ToUnicode` CMaps referenced by the PDF are loaded and parsed once, then individual
//! pages are decoded and parsed in parallel using `rayon`. The first page's text chunks are
//! retained after page parsing to extract customer details and the summary table.
//!
//! # Features
//!
//! CSV, Markdown and HTML exports are always available. The optional features add:
//!
//! - `json` — JSON export through `serde_json`.
//! - `xlsx` — Excel workbook export through `rust_xlsxwriter`.
//!
//! # Examples
//!
//! Parse a statement:
//!
//! ```no_run
//! use std::fs::File;
//! use m_parser::Statement;
//!
//! # fn main() -> Result<(), m_parser::Error> {
//! let file = File::open("MPESA_Statement.pdf")?;
//! let statement = Statement::new(file, Some("123456"))?;
//!
//! println!("Customer: {}", statement.details().customer_name());
//! println!("Total paid in: {}", statement.summary().total().paid_in());
//! println!("Transactions: {}", statement.transactions().len());
//! # Ok(())
//! # }
//! ```
//!
//! Filter the transactions and export them as CSV:
//!
//! ```
//! use m_parser::export::{Exporter, FileFormat};
//! use m_parser::{AmountFilter, Details, Summary, TransactionFilter, Transactions};
//!
//! # fn demo(details: Details, summary: Summary, transactions: Transactions)
//! #     -> Result<Vec<u8>, m_parser::export::ExportError> {
//! let filter = TransactionFilter {
//!     details: Some("pay bill".to_owned()),
//!     paid_out: AmountFilter::parse(">=1,000"),
//!     ..TransactionFilter::default()
//! };
//! let transactions = filter.run(&transactions);
//! FileFormat::Csv.export(Some(details), Some(summary), Some(transactions))
//! # }
//! ```
//!
//! Key types exported at the crate root:
//!
//! - [`Statement`] — top-level parsed statement and entry point ([`Statement::new`])
//! - [`Details`], [`StatementPeriod`], [`RequestDate`] — customer metadata and date range
//! - [`Summary`], [`SummaryRow`], [`SummaryTotal`], [`TransactionType`] — summary totals table
//! - [`Transaction`], [`Transactions`], [`TransactionStatus`], [`TransactionCompletionTime`] —
//!   detailed transaction rows
//! - [`TransactionFilter`] — predicate over transaction rows
//! - [`AmountFilter`] — exact, comparison, or range predicate over [`Money`] amounts
//! - [`Money`] — KES fixed-precision monetary amount
//! - [`Error`] — error type returned when loading or parsing fails
//!
//! The [`export`] module provides [`export::FileFormat`] for the built-in formats and
//! [`export::Exporter`] for custom ones.

#![warn(missing_docs)]
#![warn(rustdoc::broken_intra_doc_links)]
#![deny(rustdoc::bare_urls)]
#![forbid(unsafe_code)]

mod errors;
pub mod export;
mod filter;
mod money;
mod statement;

pub use errors::Error;
pub use filter::{AmountFilter, TransactionFilter};
pub use money::Money;
pub use statement::{
    Details, RequestDate, Statement, StatementPeriod, Summary, SummaryRow, SummaryTotal,
    Transaction, TransactionCompletionTime, TransactionStatus, TransactionType, Transactions,
};
