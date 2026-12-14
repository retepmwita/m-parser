//! Detailed transaction table parsing for M-Pesa statements.
//!
//! Extracts individual rows from the `DETAILED STATEMENT` table on each page into
//! [`Transaction`] records.

use std::cmp::Ordering;

use jiff::civil::DateTime;
use serde::Serialize;

use crate::{Money, errors::Error, statement::pdf::Chunk};

/// Expected timestamp format in the `Completion Time` column.
const COMPLETION_TIME_STR: &str = "%Y-%m-%d %H:%M:%S";

/// Column x-coordinate boundaries in PDF points for the 7 transaction columns:
/// Receipt No., Completion Time, Details, Transaction Status, Paid In, Paid Out, and Balance.
const DEFAULT_COLS: [f32; 8] = [35.0, 106.0, 175.0, 280.0, 336.0, 421.0, 490.0, 565.0];

/// Maximum vertical distance in PDF points from a row's receipt anchor to any wrapped line in
/// that row.
const MAX_ROW_HEIGHT: f32 = 70.0;

/// Sequence of parsed [`Transaction`] rows in statement order.
pub type Transactions = Vec<Transaction>;

/// Completion status of an M-Pesa transaction.
#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub enum TransactionStatus {
    /// Transaction settled successfully (`"Completed"`).
    Completed,
    /// Transaction failed (`"Failed"`).
    Failed,
    /// Transaction was reversed (`"Reversed"`).
    Reversed,
    /// Transaction is still pending (`"Pending"`).
    Pending,
    /// Transaction was cancelled (`"Cancelled"`).
    Cancelled,
}

impl std::fmt::Display for TransactionStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TransactionStatus::Completed => f.write_str("Completed"),
            TransactionStatus::Failed => f.write_str("Failed"),
            TransactionStatus::Reversed => f.write_str("Reversed"),
            TransactionStatus::Pending => f.write_str("Pending"),
            TransactionStatus::Cancelled => f.write_str("Cancelled"),
        }
    }
}

impl TryFrom<&str> for TransactionStatus {
    type Error = Error;

    /// Parses a trimmed transaction status string.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidTransactionStatus`] containing the trimmed string if it does not
    /// match `"Completed"`, `"Failed"`, `"Reversed"`, `"Pending"`, or `"Cancelled"`.
    fn try_from(s: &str) -> Result<Self, Self::Error> {
        Ok(match s.trim() {
            "Completed" => TransactionStatus::Completed,
            "Failed" => TransactionStatus::Failed,
            "Reversed" => TransactionStatus::Reversed,
            "Pending" => TransactionStatus::Pending,
            "Cancelled" => TransactionStatus::Cancelled,
            other => return Err(Error::InvalidTransactionStatus(other.to_owned())),
        })
    }
}

/// Date and time at which a transaction completed.
///
/// Parsed from and formatted as `%Y-%m-%d %H:%M:%S`.
#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct TransactionCompletionTime(DateTime);

impl TransactionCompletionTime {
    /// Returns the underlying [`DateTime`].
    pub fn datetime(self) -> DateTime {
        self.0
    }
}

impl std::fmt::Display for TransactionCompletionTime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0.strftime(COMPLETION_TIME_STR))
    }
}

impl TryFrom<&str> for TransactionCompletionTime {
    type Error = Error;

    /// Parses a completion timestamp formatted as `%Y-%m-%d %H:%M:%S`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::CompletionTimeParseError`] if the trimmed input fails to parse with
    /// `%Y-%m-%d %H:%M:%S`.
    fn try_from(completion_time: &str) -> Result<Self, Self::Error> {
        DateTime::strptime(COMPLETION_TIME_STR, completion_time.trim())
            .map(Self)
            .map_err(|_| Error::CompletionTimeParseError(completion_time.to_owned()))
    }
}

/// Single transaction row from the `DETAILED STATEMENT` table.
#[derive(Debug, Clone, Hash, PartialEq, Eq, Serialize)]
pub struct Transaction {
    receipt_no: String,
    completion_time: TransactionCompletionTime,
    details: String,
    #[serde(rename = "transaction_status")]
    status: TransactionStatus,
    paid_in: Money,
    paid_out: Money,
    balance: Money,
}

/// Parses all transaction rows from a single page's footer-stripped `chunks`.
///
/// # Errors
///
/// Returns [`Error::CompletionTimeParseError`], [`Error::InvalidTransactionStatus`], or
/// [`Error::AmountParseError`] if any row's timestamp, status or monetary cell fails to parse.
pub(crate) fn parse_transactions(chunks: &[Chunk]) -> Result<Transactions, Error> {
    let cols = &DEFAULT_COLS;

    let mut anchors: Vec<&Chunk> = chunks
        .iter()
        .filter(|chunk| col_of(cols, chunk.x) == Some(0) && is_receipt(&chunk.text))
        .collect();
    anchors.sort_by(|a, b| b.y.total_cmp(&a.y));

    let mut rows = vec![<[String; 7]>::default(); anchors.len()];

    let mut sorted: Vec<&Chunk> = chunks.iter().collect();
    if !sorted.is_sorted_by(|a, b| reading_order(a, b).is_le()) {
        sorted.sort_by(|a, b| reading_order(a, b));
    }

    for chunk in sorted {
        let Some(col) = col_of(cols, chunk.x) else {
            continue;
        };
        let Some(row) = owner_index(&anchors, chunk) else {
            continue;
        };

        let cell = &mut rows[row][col];
        if !cell.is_empty() {
            cell.push(' ');
        }
        cell.push_str(chunk.text.trim());
    }

    rows.into_iter().map(Transaction::from_cells).collect()
}

impl Transaction {
    /// Returns the 10-character M-Pesa receipt number.
    pub fn receipt_no(&self) -> &str {
        &self.receipt_no
    }

    /// Returns the [`TransactionCompletionTime`] for this transaction.
    pub fn completion_time(&self) -> &TransactionCompletionTime {
        &self.completion_time
    }

    /// Returns the transaction description.
    pub fn details(&self) -> &str {
        &self.details
    }

    /// Returns the [`TransactionStatus`] for this transaction.
    pub fn transaction_status(&self) -> &TransactionStatus {
        &self.status
    }

    /// Returns the amount paid in (`Money::ZERO` for outgoing transactions).
    pub fn paid_in(&self) -> &Money {
        &self.paid_in
    }

    /// Returns the non-negative amount paid out (normalized via [`Money::abs`]).
    pub fn paid_out(&self) -> &Money {
        &self.paid_out
    }

    /// Returns the account balance recorded after this transaction.
    pub fn balance(&self) -> &Money {
        &self.balance
    }

    fn from_cells(
        [
            receipt_no,
            completion_time,
            details,
            transaction_status,
            paid_in,
            paid_out,
            balance,
        ]: [String; 7],
    ) -> Result<Self, Error> {
        let paid_out: Money = paid_out.as_str().try_into()?;
        Ok(Self {
            receipt_no: receipt_no.trim().to_owned(),
            completion_time: completion_time.trim().try_into()?,
            details: collapse_whitespace(&details),
            status: transaction_status.trim().try_into()?,
            paid_in: paid_in.as_str().try_into()?,
            // Statements print paid_out amounts as negative values; normalize to non-negative.
            paid_out: paid_out.abs(),
            balance: balance.as_str().try_into()?,
        })
    }
}

/// Joins whitespace-delimited words in `s` with single ASCII spaces.
fn collapse_whitespace(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for word in s.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
}

/// Maps an x-coordinate in PDF points to a 0-based column index, allowing `1.0` pt left-edge
/// jitter.
fn col_of(cols: &[f32; 8], x: f32) -> Option<usize> {
    (0..7).find(|&i| x >= cols[i] - 1.0 && x < cols[i + 1])
}

/// Returns `true` if `s` trims to a 10-character ASCII uppercase alphanumeric M-Pesa receipt code.
fn is_receipt(s: &str) -> bool {
    let s = s.trim();
    s.len() == 10
        && s.bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
}

/// Finds the owning anchor row for `chunk` in descending-`y` `anchors`.
///
/// Allows up to `2.0` pt of upward baseline jitter (`anchor.y >= chunk.y - 2.0`), keeps the first
/// anchor when multiple anchors share the same `y`, and rejects chunks further than
/// [`MAX_ROW_HEIGHT`] below the anchor.
fn owner_index(anchors: &[&Chunk], chunk: &Chunk) -> Option<usize> {
    let end = anchors.partition_point(|anchor| anchor.y >= chunk.y - 2.0);
    let last = end.checked_sub(1)?;

    let y = anchors[last].y;
    let first = anchors[..end].partition_point(|anchor| anchor.y > y);
    (anchors[first].y - chunk.y <= MAX_ROW_HEIGHT).then_some(first)
}

/// Orders chunks top-to-bottom (`y` descending), breaking ties left-to-right (`x` ascending).
fn reading_order(a: &Chunk, b: &Chunk) -> Ordering {
    b.y.total_cmp(&a.y).then_with(|| a.x.total_cmp(&b.x))
}

#[cfg(test)]
pub(crate) fn sample_transactions() -> Transactions {
    [
        [
            "AAAAAAAAAA",
            "2026-01-01 10:00:00",
            "Pay Bill",
            "Completed",
            "1,000.00",
            "",
            "5,000.00",
        ],
        [
            "BBBBBBBBBB",
            "2026-02-01 10:00:00",
            "Send Money",
            "Failed",
            "",
            "200.00",
            "4,800.00",
        ],
        [
            "CCCCCCCCCC",
            "2026-03-01 10:00:00",
            "Buy Goods",
            "Completed",
            "300.00",
            "",
            "5,100.00",
        ],
    ]
    .into_iter()
    .map(|cells| {
        Transaction::from_cells(cells.map(str::to_owned)).expect("sample transaction parses")
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cells(values: [&str; 7]) -> [String; 7] {
        values.map(str::to_owned)
    }

    fn chunk(text: &str, x: f32, y: f32) -> Chunk {
        Chunk {
            x,
            y,
            text: text.to_owned(),
        }
    }

    #[test]
    fn transaction_status_parses_known_values() {
        for (text, expected) in [
            ("Completed", TransactionStatus::Completed),
            ("Failed", TransactionStatus::Failed),
            ("Reversed", TransactionStatus::Reversed),
            ("Pending", TransactionStatus::Pending),
            ("Cancelled", TransactionStatus::Cancelled),
        ] {
            assert_eq!(TransactionStatus::try_from(text).unwrap(), expected);
            assert_eq!(expected.to_string(), text);
        }
    }

    #[test]
    fn transaction_status_rejects_unknown_values() {
        assert!(matches!(
            TransactionStatus::try_from("abcde"),
            Err(Error::InvalidTransactionStatus(_))
        ));
    }

    #[test]
    fn transaction_from_cells_parses_a_row() {
        let transaction = Transaction::from_cells(cells([
            "ABC123XYZ0",
            "2024-01-15 10:30:00",
            "Pay Bill to Acme Ltd.",
            "Completed",
            "1,000.00",
            "",
            "4,321.00",
        ]))
        .unwrap();

        assert_eq!(transaction.receipt_no(), "ABC123XYZ0");
        assert_eq!(
            transaction.completion_time().to_string(),
            "2024-01-15 10:30:00"
        );
        assert_eq!(transaction.details(), "Pay Bill to Acme Ltd.");
        assert_eq!(
            transaction.transaction_status(),
            &TransactionStatus::Completed
        );
        assert_eq!(transaction.paid_in(), &Money::try_from("1,000.00").unwrap());
        assert_eq!(transaction.paid_out(), &Money::ZERO);
        assert_eq!(transaction.balance(), &Money::try_from("4,321.00").unwrap());
    }

    #[test]
    fn paid_out_is_parsed_as_absolute() {
        let transaction = Transaction::from_cells(cells([
            "ABC123XYZ0",
            "2024-01-15 10:30:00",
            "Pay Bill",
            "Completed",
            "",
            "-200.00",
            "4,321.00",
        ]))
        .unwrap();

        assert_eq!(transaction.paid_in(), &Money::ZERO);
        assert_eq!(transaction.paid_out(), &Money::try_from("200.00").unwrap());
    }

    #[test]
    fn transaction_from_cells_collapses_detail_whitespace() {
        let transaction = Transaction::from_cells(cells([
            "ABC123XYZ0",
            "2024-01-15 10:30:00",
            "  Pay   Bill  ",
            "Completed",
            "1.00",
            "",
            "4,321.00",
        ]))
        .unwrap();

        assert_eq!(transaction.details(), "Pay Bill");
    }

    #[test]
    fn transaction_from_cells_rejects_bad_completion_time() {
        assert!(matches!(
            Transaction::from_cells(cells([
                "ABC123XYZ0",
                "abcde",
                "Details",
                "Completed",
                "1.00",
                "",
                "2.00",
            ])),
            Err(
                Error::CompletionTimeParseError(completion_time)) if completion_time == "abcde",
        ));
    }

    #[test]
    fn transaction_from_cells_rejects_bad_status() {
        assert!(matches!(
            Transaction::from_cells(cells([
                "ABC123XYZ0",
                "2024-01-15 10:30:00",
                "Details",
                "Unknown",
                "1.00",
                "",
                "2.00",
            ])),
            Err(Error::InvalidTransactionStatus(_))
        ));
    }

    /// Builds one table row's chunks at height `y`, one per column.
    fn table_row(cells: [&str; 7], y: f32) -> Vec<Chunk> {
        let xs = [38.0, 108.0, 177.0, 282.0, 400.0, 470.0, 535.0];
        cells
            .iter()
            .zip(xs)
            .map(|(text, x)| chunk(text, x, y))
            .collect()
    }

    #[test]
    fn parse_transactions_parses_rows_and_ignores_header() {
        let mut chunks = table_row(
            [
                "Receipt No.",
                "Completion Time",
                "Details",
                "Status",
                "Paid In",
                "paid_out",
                "Balance",
            ],
            700.0,
        );
        chunks.extend(table_row(
            [
                "ABCDE12345",
                "2024-01-01 08:00:00",
                "First",
                "Completed",
                "100.00",
                "0.00",
                "100.00",
            ],
            680.0,
        ));
        chunks.extend(table_row(
            [
                "FGHIJ67890",
                "2024-01-02 09:00:00",
                "Second",
                "Completed",
                "0.00",
                "50.00",
                "50.00",
            ],
            640.0,
        ));
        // Wrapped details line belonging to the second row.
        chunks.push(chunk("continued", 177.0, 630.0));

        let transactions = parse_transactions(&chunks).unwrap();

        assert_eq!(transactions.len(), 2);
        assert_eq!(transactions[0].receipt_no(), "ABCDE12345");
        assert_eq!(transactions[1].receipt_no(), "FGHIJ67890");
        assert_eq!(transactions[1].details(), "Second continued");
    }

    #[test]
    fn parse_transactions_without_rows_is_empty() {
        assert!(parse_transactions(&[]).unwrap().is_empty());
    }

    #[test]
    fn wrapped_line_at_max_row_height_belongs_to_its_row() {
        let mut chunks = table_row(
            [
                "ABCDE12345",
                "2024-01-01 08:00:00",
                "First",
                "Completed",
                "100.00",
                "0.00",
                "100.00",
            ],
            700.0,
        );
        chunks.push(chunk("continued", 177.0, 630.0));
        chunks.push(chunk("too far", 177.0, 629.0));

        let transactions = parse_transactions(&chunks).unwrap();

        assert_eq!(transactions.len(), 1);
        assert_eq!(transactions[0].details(), "First continued");
    }

    #[test]
    fn owner_is_the_closest_anchor_within_the_height_limit() {
        let anchor = chunk("ABCDE12345", 38.0, 700.0);
        let anchors = [&anchor];

        assert_eq!(owner_index(&anchors, &chunk("x", 177.0, 630.0)), Some(0));
        assert_eq!(owner_index(&anchors, &chunk("x", 177.0, 702.0)), Some(0));
        assert_eq!(owner_index(&anchors, &chunk("x", 177.0, 629.0)), None);
        assert_eq!(owner_index(&anchors, &chunk("x", 177.0, 702.1)), None);
        assert_eq!(owner_index(&[], &chunk("x", 177.0, 700.0)), None);
    }

    #[test]
    fn equal_height_anchors_keep_the_first_row() {
        let first = chunk("ABCDE12345", 38.0, 600.0);
        let second = chunk("FGHIJ67890", 38.0, 600.0);
        let anchors = [&first, &second];

        assert_eq!(owner_index(&anchors, &chunk("x", 177.0, 600.0)), Some(0));
    }
}
