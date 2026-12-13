//! Parser for full Safaricom M-Pesa PDF statements.
//!
//! This crate reads encrypted or unencrypted M-Pesa PDF statements from any [`std::io::Read`]
//! source into a [`Statement`] containing customer and statement metadata ([`Details`]), the
//! transaction summary table ([`Summary`]) and all individual transaction rows
//! ([`Transactions`]).
//!
//! # Design
//!
//! Font `/ToUnicode` CMaps referenced by the PDF are loaded and parsed once, then individual
//! pages are decoded and parsed in parallel using `rayon`. The first page's text chunks are
//! retained after page parsing to extract customer details and the summary table.
//!
//! # Examples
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
//! Key types exported at the crate root:
//!
//! - [`Statement`] — top-level parsed statement and entry point ([`Statement::new`])
//! - [`Details`], [`StatementPeriod`], [`RequestDate`] — customer metadata and date range
//! - [`Summary`], [`SummaryRow`], [`SummaryTotal`], [`TransactionType`] — summary totals table
//! - [`Transaction`], [`Transactions`], [`TransactionStatus`], [`TransactionCompletionTime`] —
//!   detailed transaction rows
//! - [`Money`] — KES fixed-precision monetary amount
//! - [`Error`] — error type returned when loading or parsing fails

#![warn(missing_docs)]
#![warn(rustdoc::broken_intra_doc_links)]
#![deny(rustdoc::bare_urls)]
#![forbid(unsafe_code)]

mod errors;
mod money;
mod statement;

pub use errors::Error;
pub use money::Money;
pub use statement::{
    Details, RequestDate, Statement, StatementPeriod, Summary, SummaryRow, SummaryTotal,
    Transaction, TransactionCompletionTime, TransactionStatus, TransactionType, Transactions,
};
