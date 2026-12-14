use crate::{Money, TransactionCompletionTime, TransactionStatus, Transactions};

/// Selects transaction rows by receipt number, completion time, details,
/// status, and amount.
///
/// Every criterion is optional and active criteria are ANDed. Paid-in and
/// paid-out amounts are absolute values; [`paid_out`](Self::paid_out)
/// accepts both positive and negative values.
#[derive(Debug, Default)]
pub struct TransactionFilter {
    /// Receipt numbers to keep. Empty keeps every row.
    pub receipt_nos: Vec<String>,
    /// Keep rows completed strictly before this time.
    pub completion_time_before: Option<TransactionCompletionTime>,
    /// Keep rows completed at or after this time.
    pub completion_time_after: Option<TransactionCompletionTime>,
    /// Case-insensitive substring of the details.
    pub details: Option<String>,
    /// Statuses to keep. Empty keeps every status.
    pub status: Vec<TransactionStatus>,
    /// Exact paid-in amount.
    pub paid_in: Option<Money>,
    /// Exact paid-out amount.
    pub paid_out: Option<Money>,
    /// Exact balance.
    pub balance: Option<Money>,
}

impl TransactionFilter {
    /// Returns the rows that satisfy every active criterion, in input order.
    ///
    /// Paid-in and paid-out amounts are absolute. To keep only paid-in rows,
    /// set [`paid_out`](Self::paid_out) to [`Money::ZERO`].
    ///
    /// # Examples
    ///
    /// ```
    /// use m_parser::{TransactionFilter, Transactions};
    ///
    /// let filter = TransactionFilter {
    ///     details: Some("pay bill".to_owned()),
    ///     ..TransactionFilter::default()
    /// };
    /// let rows = Transactions::new();
    /// assert!(filter.run(&rows).is_empty());
    /// ```
    pub fn run(&self, rows: &Transactions) -> Transactions {
        let details = self.details.as_deref().map(str::to_lowercase);

        rows.iter()
            .filter(|row| {
                let receipt_ok = self.receipt_nos.is_empty()
                    || self
                        .receipt_nos
                        .iter()
                        .any(|receipt_no| receipt_no == row.receipt_no());
                let after_ok = self
                    .completion_time_after
                    .as_ref()
                    .is_none_or(|after| row.completion_time() >= after);
                let before_ok = self
                    .completion_time_before
                    .as_ref()
                    .is_none_or(|before| row.completion_time() < before);
                let details_ok = details
                    .as_deref()
                    .is_none_or(|text| row.details().to_lowercase().contains(text));
                let status_ok =
                    self.status.is_empty() || self.status.contains(row.transaction_status());
                let paid_in_ok = self
                    .paid_in
                    .as_ref()
                    .is_none_or(|paid_in| row.paid_in() == paid_in);
                let paid_out_ok = self
                    .paid_out
                    .as_ref()
                    .is_none_or(|paid_out| row.paid_out() == &paid_out.abs());
                let balance_ok = self
                    .balance
                    .as_ref()
                    .is_none_or(|balance| row.balance() == balance);

                receipt_ok
                    && after_ok
                    && before_ok
                    && details_ok
                    && status_ok
                    && paid_in_ok
                    && paid_out_ok
                    && balance_ok
            })
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::statement::sample_transactions;

    fn receipts(filter: TransactionFilter) -> Vec<String> {
        let rows = sample_transactions();
        filter
            .run(&rows)
            .into_iter()
            .map(|row| row.receipt_no().to_owned())
            .collect()
    }

    #[test]
    fn default_filter_keeps_every_row() {
        let rows = sample_transactions();
        assert_eq!(TransactionFilter::default().run(&rows), rows);
    }

    #[test]
    fn keeps_rows_matching_any_receipt_number() {
        let filter = TransactionFilter {
            receipt_nos: vec!["AAAAAAAAAA".to_owned(), "CCCCCCCCCC".to_owned()],
            ..TransactionFilter::default()
        };
        assert_eq!(receipts(filter), ["AAAAAAAAAA", "CCCCCCCCCC"]);
    }

    #[test]
    fn keeps_rows_matching_any_status() {
        let filter = TransactionFilter {
            status: vec![TransactionStatus::Failed],
            ..TransactionFilter::default()
        };
        assert_eq!(receipts(filter), ["BBBBBBBBBB"]);
    }

    #[test]
    fn matches_details_as_a_case_insensitive_substring() {
        let filter = TransactionFilter {
            details: Some("PAY bill".to_owned()),
            ..TransactionFilter::default()
        };
        assert_eq!(receipts(filter), ["AAAAAAAAAA"]);
    }

    #[test]
    fn before_excludes_the_boundary() {
        let filter = TransactionFilter {
            completion_time_before: Some(
                "2026-02-01 10:00:00"
                    .try_into()
                    .expect("valid completion time"),
            ),
            ..TransactionFilter::default()
        };
        assert_eq!(receipts(filter), ["AAAAAAAAAA"]);
    }

    #[test]
    fn after_includes_the_boundary() {
        let filter = TransactionFilter {
            completion_time_after: Some(
                "2026-02-01 10:00:00"
                    .try_into()
                    .expect("valid completion time"),
            ),
            ..TransactionFilter::default()
        };
        assert_eq!(receipts(filter), ["BBBBBBBBBB", "CCCCCCCCCC"]);
    }

    #[test]
    fn amount_criteria_match_their_own_column_exactly() {
        let paid_in = TransactionFilter {
            paid_in: Some("300.00".try_into().unwrap()),
            ..TransactionFilter::default()
        };
        assert_eq!(receipts(paid_in), ["CCCCCCCCCC"]);

        let paid_out = TransactionFilter {
            paid_out: Some("200.00".try_into().unwrap()),
            ..TransactionFilter::default()
        };
        assert_eq!(receipts(paid_out), ["BBBBBBBBBB"]);

        let negative_paid_out = TransactionFilter {
            paid_out: Some("-200.00".try_into().unwrap()),
            ..TransactionFilter::default()
        };
        assert_eq!(receipts(negative_paid_out), ["BBBBBBBBBB"]);

        let balance = TransactionFilter {
            balance: Some("5,000.00".try_into().unwrap()),
            ..TransactionFilter::default()
        };
        assert_eq!(receipts(balance), ["AAAAAAAAAA"]);
    }

    #[test]
    fn combines_criteria_with_and() {
        let filter = TransactionFilter {
            status: vec![TransactionStatus::Completed],
            paid_in: Some("300.00".try_into().unwrap()),
            ..TransactionFilter::default()
        };
        assert_eq!(receipts(filter), ["CCCCCCCCCC"]);
    }

    #[test]
    fn zero_paid_out_keeps_paid_in_rows() {
        let filter = TransactionFilter {
            paid_out: Some(Money::ZERO),
            ..TransactionFilter::default()
        };
        assert_eq!(receipts(filter), ["AAAAAAAAAA", "CCCCCCCCCC"]);
    }
}
