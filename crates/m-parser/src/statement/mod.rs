//! M-Pesa PDF statement parsing and top-level [`Statement`] representation.
//!
//! Coordinates [`pdf`] text extraction across pages in parallel and feeds the resulting
//! positioned chunks into [`details`], [`summary`] and [`transactions`] parsers.

use rayon::prelude::*;
use serde::Serialize;

use crate::{
    errors::Error,
    statement::pdf::{Chunk, load_fonts, page_text},
    statement::transactions::parse_transactions,
};

mod details;
mod pdf;
mod summary;
mod transactions;

pub use details::{Details, RequestDate, StatementPeriod};
pub use summary::{Summary, SummaryRow, SummaryTotal, TransactionType};
pub use transactions::{Transaction, TransactionCompletionTime, TransactionStatus, Transactions};

/// Returns the first chunk whose trimmed text exactly matches `text`.
fn find<'a>(chunks: &'a [Chunk], text: &str) -> Option<&'a Chunk> {
    chunks.iter().find(|chunk| chunk.text.trim() == text)
}

/// Trims a table label and drops its trailing colon.
fn clean_label(label: &str) -> String {
    label.trim().trim_end_matches(':').trim().to_string()
}

/// Drop the page footer (disclaimer, verification code, contact line).
fn strip_footer(chunks: Vec<Chunk>) -> Vec<Chunk> {
    let footer_top = chunks
        .iter()
        .filter(|chunk| {
            let text = chunk.text.trim_start();
            text.starts_with("Disclaimer") || text.starts_with("Statement Verification Code")
        })
        .map(|chunk| chunk.y)
        .fold(f32::NEG_INFINITY, f32::max);

    if footer_top == f32::NEG_INFINITY {
        return chunks; // no footer on this page
    }
    chunks
        .into_iter()
        .filter(|chunk| chunk.y > footer_top + 2.0)
        .collect()
}

/// Parsed Safaricom M-Pesa PDF statement containing customer metadata, summary totals and
/// transaction rows.
///
/// Construct a statement from any [`std::io::Read`] source with [`Statement::new`].
#[derive(Debug, Clone, Serialize)]
pub struct Statement {
    details: Details,
    summary: Summary,
    transactions: Transactions,
}

impl Statement {
    /// Parses an M-Pesa PDF statement from `source`, decrypting with `password` when provided.
    ///
    /// If `password` is [`None`], an empty password is passed to the PDF loader. Fonts are loaded once
    /// and pages are decoded and parsed in parallel using `rayon`.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use std::fs::File;
    /// use m_parser::Statement;
    ///
    /// # fn main() -> Result<(), m_parser::Error> {
    /// let file = File::open("MPESA_Statement.pdf")?;
    /// let statement = Statement::new(file, Some("123456"))?;
    ///
    /// println!("Customer: {}", statement.details().customer_name());
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Errors
    ///
    /// Returns an [`Error`] if parsing fails at any stage:
    ///
    /// - [`Error::Lopdf`]: reading, decrypting, or decoding the PDF or any page stream failed.
    /// - [`Error::Io`]: error reading or writing any file.
    /// - [`Error::StatementParseError`]: the PDF contains no pages.
    /// - [`Error::StatementDetailsParseError`], [`Error::StatementPeriodParseError`] or
    ///   [`Error::StatementRequestDateParseError`]: the customer details block on the first page is
    ///   missing or malformed.
    /// - [`Error::StatementSummaryParseError`] or [`Error::AmountParseError`]: the summary table on
    ///   the first page is missing, lacks a unique `TOTAL` row or contains an invalid amount.
    /// - [`Error::CompletionTimeParseError`], [`Error::InvalidTransactionStatus`], or
    ///   [`Error::AmountParseError`]: a transaction row on any page contains an invalid timestamp,
    ///   status or amount.
    pub fn new<R: std::io::Read>(source: R, password: Option<&str>) -> Result<Self, Error> {
        let doc = lopdf::Document::load_from_with_options(
            source,
            lopdf::LoadOptions::with_password(password.unwrap_or_default()),
        )?;

        // Fonts are shared by every page; load each object once, then extract
        // and parse pages in parallel. Keeping only the first page's chunks
        // alive avoids holding the whole document's text in memory.
        let fonts = load_fonts(&doc);
        let page_ids = doc.get_pages().into_values().collect::<Vec<_>>();
        let (first_page, transactions) = page_ids
            .par_iter()
            .enumerate()
            .map(|(i, &page_id)| {
                let page = strip_footer(page_text(&doc, page_id, &fonts)?);
                let rows = parse_transactions(&page)?;
                Ok(if i == 0 {
                    (Some(page), rows)
                } else {
                    (None, rows)
                })
            })
            .collect::<Result<Vec<_>, Error>>()?
            .into_iter()
            .fold(
                (None, Vec::new()),
                |(first, mut transactions), (page, rows)| {
                    transactions.extend(rows);
                    (first.or(page), transactions)
                },
            );

        // Statement details and the summary table are on the first page.
        let first_page = first_page.ok_or(Error::StatementParseError)?;

        Ok(Self {
            details: Details::new(&first_page)?,
            summary: Summary::new(&first_page)?,
            transactions,
        })
    }

    /// Returns the customer metadata, statement period, and request date from the first page.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use std::fs::File;
    /// # use m_parser::Statement;
    /// # fn main() -> Result<(), m_parser::Error> {
    /// let statement = Statement::new(File::open("MPESA_Statement.pdf")?, None)?;
    /// println!("Mobile: {}", statement.details().customer_mobile_number());
    /// # Ok(())
    /// # }
    /// ```
    pub fn details(&self) -> &Details {
        &self.details
    }

    /// Returns the per-category and total summary amounts from the first page.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use std::fs::File;
    /// # use m_parser::Statement;
    /// # fn main() -> Result<(), m_parser::Error> {
    /// let statement = Statement::new(File::open("MPESA_Statement.pdf")?, None)?;
    /// println!("Total paid out: {}", statement.summary().total().paid_out());
    /// # Ok(())
    /// # }
    /// ```
    pub fn summary(&self) -> &Summary {
        &self.summary
    }

    /// Returns all parsed transaction rows across all pages.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use std::fs::File;
    /// # use m_parser::Statement;
    /// # fn main() -> Result<(), m_parser::Error> {
    /// let statement = Statement::new(File::open("MPESA_Statement.pdf")?, None)?;
    /// for tx in statement.transactions() {
    ///     println!("{}: {}", tx.receipt_no(), tx.details());
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn transactions(&self) -> &Transactions {
        &self.transactions
    }
}

#[cfg(test)]
pub(crate) use {
    details::sample_details, summary::sample_summary, transactions::sample_transactions,
};
