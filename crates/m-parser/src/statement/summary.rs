//! Summary table parsing for M-Pesa statements.
//!
//! Extracts the `SUMMARY` section between `TRANSACTION TYPE` and `DETAILED STATEMENT` on the first
//! page into [`SummaryRow`]s and [`SummaryTotal`].

use serde::Serialize;

use crate::{
    Error, Money,
    statement::{clean_label, find, pdf::Chunk},
};

/// Transaction category shown in the statement's summary table.
///
/// Unrecognized category labels are preserved in [`TransactionType::Other`] rather than failing
/// parsing.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[non_exhaustive]
pub enum TransactionType {
    /// Outgoing transfers (`"SEND MONEY"`).
    SendMoney,
    /// Incoming transfers (`"RECEIVED MONEY"`).
    ReceivedMoney,
    /// Cash deposits at M-Pesa agents (`"AGENT DEPOSIT"`).
    AgentDeposit,
    /// Cash withdrawals at M-Pesa agents (`"AGENT WITHDRAWAL"`).
    AgentWithdrawal,
    /// Lipa na M-Pesa PayBill payments (`"LIPA NA M-PESA (PAYBILL)"`).
    PayBill,
    /// Lipa na M-Pesa Buy Goods till payments (`"LIPA NA M-PESA (BUY GOODS)"`).
    BuyGoods,
    /// Catch-all category printed by M-Pesa (`"OTHERS"`).
    Others,
    /// Any unrecognized category label `:`.
    Other(String),
}

impl std::fmt::Display for TransactionType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TransactionType::SendMoney => f.write_str("SEND MONEY"),
            TransactionType::ReceivedMoney => f.write_str("RECEIVED MONEY"),
            TransactionType::AgentDeposit => f.write_str("AGENT DEPOSIT"),
            TransactionType::AgentWithdrawal => f.write_str("AGENT WITHDRAWAL"),
            TransactionType::PayBill => f.write_str("LIPA NA M-PESA (PAYBILL)"),
            TransactionType::BuyGoods => f.write_str("LIPA NA M-PESA (BUY GOODS)"),
            TransactionType::Others => f.write_str("OTHERS"),
            TransactionType::Other(label) => f.write_str(label),
        }
    }
}

impl From<&str> for TransactionType {
    /// Converts a summary row label into a [`TransactionType`].
    ///
    /// Unrecognized labels map to [`TransactionType::Other`], so this conversion is infallible.
    fn from(s: &str) -> Self {
        let s = s.trim();
        match s {
            "SEND MONEY" => TransactionType::SendMoney,
            "RECEIVED MONEY" => TransactionType::ReceivedMoney,
            "AGENT DEPOSIT" => TransactionType::AgentDeposit,
            "AGENT WITHDRAWAL" => TransactionType::AgentWithdrawal,
            "LIPA NA M-PESA (PAYBILL)" => TransactionType::PayBill,
            "LIPA NA M-PESA (BUY GOODS)" => TransactionType::BuyGoods,
            "OTHERS" => TransactionType::Others,
            other => TransactionType::Other(other.to_owned()),
        }
    }
}

/// Parsed `SUMMARY` table containing per-category rows and the statement total.
#[derive(Clone, Debug, Serialize)]
pub struct Summary {
    rows: Vec<SummaryRow>,
    total: SummaryTotal,
}

/// Single category row in the statement's [`Summary`] table.
#[derive(Clone, Debug, Serialize)]
pub struct SummaryRow {
    transaction_type: TransactionType,
    paid_in: Money,
    paid_out: Money,
}

impl SummaryRow {
    /// Returns the transaction category for this summary row.
    pub fn transaction_type(&self) -> &TransactionType {
        &self.transaction_type
    }

    /// Returns the total amount paid in for this category.
    pub fn paid_in(&self) -> &Money {
        &self.paid_in
    }

    /// Returns the total amount paid out for this category.
    pub fn paid_out(&self) -> &Money {
        &self.paid_out
    }
}

/// Final `TOTAL` row from the statement's [`Summary`] table.
#[derive(Clone, Debug, Serialize)]
pub struct SummaryTotal {
    paid_in: Money,
    paid_out: Money,
}

impl SummaryTotal {
    /// Returns the total amount paid in across all summary categories.
    pub fn paid_in(&self) -> &Money {
        &self.paid_in
    }

    /// Returns the total amount paid out across all summary categories.
    pub fn paid_out(&self) -> &Money {
        &self.paid_out
    }
}

impl Summary {
    /// Parses the summary table from first-page `chunks`.
    ///
    /// Expects `"SUMMARY"` and `"DETAILED STATEMENT"` boundary markers.
    ///
    /// # Errors
    ///
    /// Returns [`Error::StatementSummaryParseError`] if `"SUMMARY"` or `"DETAILED STATEMENT"` is
    /// missing, or if the table does not end with a unique `"TOTAL"` row. Returns
    /// [`Error::AmountParseError`] if any cell fails to parse as [`Money`].
    pub(crate) fn new(chunks: &[Chunk]) -> Result<Self, Error> {
        let (Some(top), Some(bottom)) =
            (find(chunks, "SUMMARY"), find(chunks, "DETAILED STATEMENT"))
        else {
            return Err(Error::StatementSummaryParseError(
                "SUMMARY and DETAILED STATEMENT sections not found".to_owned(),
            ));
        };

        let header_y = find(chunks, "TRANSACTION TYPE")
            .map(|chunk| chunk.y)
            .unwrap_or(top.y - 8.0);
        let mid = match (find(chunks, "PAID IN"), find(chunks, "PAID OUT")) {
            (Some(a), Some(b)) => (a.x + b.x) / 2.0,
            _ => 440.0,
        };
        // Restrict to the vertical band strictly between the table header and DETAILED STATEMENT.
        let in_band = |chunk: &Chunk| chunk.y < header_y - 2.0 && chunk.y > bottom.y + 2.0;

        let mut anchors: Vec<&Chunk> = chunks
            .iter()
            .filter(|chunk| {
                chunk.x < 100.0 && in_band(chunk) && chunk.text.trim_end().ends_with(':')
            })
            .collect();
        anchors.sort_by(|a, b| b.y.total_cmp(&a.y));

        let mut rows: Vec<[String; 3]> = anchors
            .iter()
            .map(|anchor| [clean_label(&anchor.text), String::new(), String::new()])
            .collect();

        for chunk in chunks
            .iter()
            .filter(|chunk| chunk.x >= 300.0 && in_band(chunk))
        {
            let nearest = anchors
                .iter()
                .enumerate()
                .map(|(index, anchor)| (index, (anchor.y - chunk.y).abs()))
                .filter(|(_, distance)| *distance <= 4.0)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((index, _)) = nearest {
                rows[index][if chunk.x < mid { 1 } else { 2 }].push_str(chunk.text.trim());
            }
        }

        let mut parsed_rows: Vec<(String, Money, Money)> = rows
            .into_iter()
            .map(|[label, paid_in, paid_out]| {
                Ok((
                    label,
                    paid_in.as_str().try_into()?,
                    paid_out.as_str().try_into()?,
                ))
            })
            .collect::<Result<_, Error>>()?;

        // Require TOTAL to appear once and as the last row so partial tables fail loudly.
        let Some((_, total_paid_in, total_paid_out)) = parsed_rows
            .pop_if(|(label, _, _)| *label == "TOTAL")
            .filter(|_| !parsed_rows.iter().any(|(label, _, _)| *label == "TOTAL"))
        else {
            return Err(Error::StatementSummaryParseError(format!(
                "{parsed_rows:#?}"
            )));
        };

        let rows = parsed_rows
            .into_iter()
            .map(|(label, paid_in, paid_out)| {
                Ok(SummaryRow {
                    transaction_type: label.as_str().into(),
                    paid_in,
                    paid_out,
                })
            })
            .collect::<Result<Vec<_>, Error>>()?;
        let total = SummaryTotal {
            paid_in: total_paid_in,
            paid_out: total_paid_out,
        };

        Ok(Self { rows, total })
    }

    /// Returns the parsed per-category rows.
    pub fn rows(&self) -> &[SummaryRow] {
        &self.rows
    }

    /// Returns the statement's [`SummaryTotal`] row.
    pub const fn total(&self) -> &SummaryTotal {
        &self.total
    }
}

#[cfg(test)]
pub(crate) fn sample_summary() -> Summary {
    let money = |amount: &str| Money::try_from(amount).expect("sample amount parses");
    let row = |transaction_type, paid_in, paid_out| SummaryRow {
        transaction_type,
        paid_in,
        paid_out,
    };

    Summary {
        rows: vec![
            row(TransactionType::PayBill, money("1,000.00"), Money::ZERO),
            row(TransactionType::SendMoney, Money::ZERO, money("200.00")),
            row(TransactionType::ReceivedMoney, money("300.00"), Money::ZERO),
        ],
        total: SummaryTotal {
            paid_in: money("1,300.00"),
            paid_out: money("200.00"),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(text: &str, x: f32, y: f32) -> Chunk {
        Chunk {
            x,
            y,
            text: text.to_owned(),
        }
    }

    fn summary_chunks(rows: &[(&str, &str, &str)]) -> Vec<Chunk> {
        let mut chunks = vec![
            chunk("SUMMARY", 50.0, 620.0),
            chunk("TRANSACTION TYPE", 50.0, 600.0),
            chunk("PAID IN", 350.0, 600.0),
            chunk("PAID OUT", 500.0, 600.0),
        ];
        let mut y = 580.0;
        for (label, paid_in, paid_out) in rows {
            chunks.push(chunk(label, 50.0, y));
            if !paid_in.is_empty() {
                chunks.push(chunk(paid_in, 350.0, y));
            }
            if !paid_out.is_empty() {
                chunks.push(chunk(paid_out, 500.0, y));
            }
            y -= 20.0;
        }
        chunks.push(chunk("DETAILED STATEMENT", 50.0, 400.0));
        chunks
    }

    #[test]
    fn valid_transaction_type_parses() {
        assert!(matches!(
            TransactionType::from("SEND MONEY"),
            TransactionType::SendMoney
        ));
    }

    #[test]
    fn unknown_transaction_type_is_preserved() {
        assert_eq!(
            TransactionType::from("ABCDE"),
            TransactionType::Other("ABCDE".to_owned())
        );
    }

    #[test]
    fn parses_rows_between_header_and_detailed_statement() {
        let chunks = summary_chunks(&[
            ("SEND MONEY:", "100.00", ""),
            ("RECEIVED MONEY:", "", "50.00"),
            ("TOTAL:", "100.00", "50.00"),
        ]);

        let summary = Summary::new(&chunks).unwrap();

        assert_eq!(summary.rows().len(), 2);
        assert_eq!(
            summary.rows()[0].transaction_type(),
            &TransactionType::SendMoney
        );
        assert_eq!(summary.rows()[0].paid_in(), &"100.00".try_into().unwrap());
        assert_eq!(
            summary.rows()[1].transaction_type(),
            &TransactionType::ReceivedMoney
        );
        assert_eq!(summary.rows()[1].paid_out(), &"50.00".try_into().unwrap());
        assert_eq!(summary.total().paid_in(), &"100.00".try_into().unwrap());
        assert_eq!(summary.total().paid_out(), &"50.00".try_into().unwrap());
    }

    #[test]
    fn split_amount_chunks_are_joined() {
        let mut chunks = summary_chunks(&[("SEND MONEY:", "", ""), ("TOTAL:", "", "")]);
        chunks.push(chunk("1,234", 350.0, 580.0));
        chunks.push(chunk(".50", 380.0, 580.0));
        chunks.push(chunk("0.00", 500.0, 580.0));
        chunks.push(chunk("1,234.50", 350.0, 560.0));
        chunks.push(chunk("0.00", 500.0, 560.0));

        let summary = Summary::new(&chunks).unwrap();

        assert_eq!(summary.rows()[0].paid_in(), &"1,234.50".try_into().unwrap());
    }

    #[test]
    fn blank_summary_cells_are_zero() {
        let chunks = summary_chunks(&[("SEND MONEY:", "", ""), ("TOTAL:", "", "")]);

        let summary = Summary::new(&chunks).unwrap();

        assert_eq!(summary.rows()[0].paid_in(), &Money::ZERO);
        assert_eq!(summary.rows()[0].paid_out(), &Money::ZERO);
        assert_eq!(summary.total().paid_in(), &Money::ZERO);
        assert_eq!(summary.total().paid_out(), &Money::ZERO);
    }

    #[test]
    fn preserves_unknown_transaction_categories() {
        let chunks = summary_chunks(&[
            ("NEW CATEGORY:", "1.00", "0.00"),
            ("TOTAL:", "1.00", "0.00"),
        ]);

        let summary = Summary::new(&chunks).unwrap();

        assert_eq!(
            summary.rows()[0].transaction_type(),
            &TransactionType::Other("NEW CATEGORY".to_owned())
        );
    }

    #[test]
    fn summary_without_summary_block_is_invalid() {
        assert!(matches!(
            Summary::new(&[]),
            Err(
                Error::StatementSummaryParseError(section)) if section ==
                "SUMMARY and DETAILED STATEMENT sections not found"
        ));
    }
}
