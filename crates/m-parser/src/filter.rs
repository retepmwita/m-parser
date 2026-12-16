use crate::{Error, Money, TransactionCompletionTime, TransactionStatus, Transactions};

/// Selects transaction rows by receipt number, completion time, details,
/// status, and amount.
///
/// Every criterion is optional and active criteria are ANDed. Amount
/// criteria are [`AmountFilter`]s: a row's paid-in amount is compared as
/// is, and its paid-out amount is non-negative, so a paid-out query's
/// bounds have their sign ignored.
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
    /// Paid-in amount query.
    pub paid_in: Option<AmountFilter>,
    /// Paid-out amount query over non-negative amounts.
    pub paid_out: Option<AmountFilter>,
    /// Balance amount query.
    pub balance: Option<AmountFilter>,
}

/// Predicate that matches or compares a [`Money`] amount.
///
/// Supports queries of the form `N` or `=N` (exact match), `>N`, `>=N`, `<N`,
/// and `<=N` (one-sided comparisons), and `LO..HI` (inclusive range). Spaces
/// and ASCII commas are ignored when parsing, so `1 000 .. 2,000` parses
/// identically to `1000..2000`. Bounds are stored as [`Money`], so comparisons
/// are exact.
///
/// # Examples
///
/// ```
/// use m_parser::{AmountFilter, Money};
///
/// let filter = AmountFilter::try_from("100..500")?;
/// assert!(filter.matches(&Money::try_from("250.00")?));
/// assert!(!filter.matches(&Money::try_from("500.01")?));
/// # Ok::<(), m_parser::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum AmountFilter {
    /// The amount equals the bound.
    Equal(Money),
    /// The amount is strictly greater than the bound.
    GreaterThan(Money),
    /// The amount is greater than or equal to the bound.
    AtLeast(Money),
    /// The amount is strictly less than the bound.
    LessThan(Money),
    /// The amount is less than or equal to the bound.
    AtMost(Money),
    /// The amount lies between the start and end bounds, inclusive.
    Between(Money, Money),
}

impl AmountFilter {
    /// Parses `query`, returning [`None`] when it is not a valid amount query.
    ///
    /// Empty or incomplete queries such as `">"` or `"100.."` return [`None`],
    /// allowing callers with live search inputs to treat unfinished text as no
    /// filter.
    ///
    /// # Examples
    ///
    /// ```
    /// use m_parser::{AmountFilter, Money};
    ///
    /// assert_eq!(
    ///     AmountFilter::parse(">=1,000"),
    ///     Some(AmountFilter::AtLeast(Money::try_from("1000.00")?)),
    /// );
    /// assert_eq!(AmountFilter::parse("100.."), None);
    /// # Ok::<(), m_parser::Error>(())
    /// ```
    pub fn parse(query: &str) -> Option<Self> {
        let query: String = query
            .chars()
            .filter(|character| !character.is_whitespace() && *character != ',')
            .collect();
        if query.is_empty() {
            return None;
        }

        if let Some((start, end)) = query.split_once("..") {
            return Some(Self::Between(parse_amount(start)?, parse_amount(end)?));
        }
        // The two-character prefixes lead, so `>=` is not read as `>`.
        if let Some(amount) = query.strip_prefix(">=") {
            return Some(Self::AtLeast(parse_amount(amount)?));
        }
        if let Some(amount) = query.strip_prefix("<=") {
            return Some(Self::AtMost(parse_amount(amount)?));
        }
        if let Some(amount) = query.strip_prefix('>') {
            return Some(Self::GreaterThan(parse_amount(amount)?));
        }
        if let Some(amount) = query.strip_prefix('<') {
            return Some(Self::LessThan(parse_amount(amount)?));
        }
        let amount = query.strip_prefix('=').unwrap_or(&query);
        Some(Self::Equal(parse_amount(amount)?))
    }

    /// Returns `true` if `amount` satisfies this filter.
    ///
    /// # Examples
    ///
    /// ```
    /// use m_parser::{AmountFilter, Money};
    ///
    /// let filter = AmountFilter::AtLeast(Money::try_from("1000.00")?);
    /// assert!(filter.matches(&Money::try_from("1000.00")?));
    /// assert!(!filter.matches(&Money::try_from("999.99")?));
    /// # Ok::<(), m_parser::Error>(())
    /// ```
    pub fn matches(&self, amount: &Money) -> bool {
        match self {
            Self::Equal(value) => amount == value,
            Self::GreaterThan(value) => amount > value,
            Self::AtLeast(value) => amount >= value,
            Self::LessThan(value) => amount < value,
            Self::AtMost(value) => amount <= value,
            Self::Between(start, end) => amount >= start && amount <= end,
        }
    }

    /// Replaces each bound with its absolute value and orders range endpoints.
    ///
    /// Used for non-negative columns such as paid-out amounts, where queries
    /// like `-60` or `-300..-100` normalize to `60` and `100..300`.
    ///
    /// # Examples
    ///
    /// ```
    /// use m_parser::{AmountFilter, Money};
    ///
    /// let filter = AmountFilter::try_from("-300..-100")?.abs();
    /// assert!(filter.matches(&Money::try_from("200.00")?));
    /// # Ok::<(), m_parser::Error>(())
    /// ```
    pub fn abs(self) -> Self {
        match self {
            Self::Equal(value) => Self::Equal(value.abs()),
            Self::GreaterThan(value) => Self::GreaterThan(value.abs()),
            Self::AtLeast(value) => Self::AtLeast(value.abs()),
            Self::LessThan(value) => Self::LessThan(value.abs()),
            Self::AtMost(value) => Self::AtMost(value.abs()),
            Self::Between(start, end) => {
                let (start, end) = (start.abs(), end.abs());
                if start <= end {
                    Self::Between(start, end)
                } else {
                    Self::Between(end, start)
                }
            }
        }
    }
}

impl TryFrom<&str> for AmountFilter {
    type Error = Error;

    /// Parses `query` strictly, failing when it is not a valid amount query.
    ///
    /// Uses the same syntax as [`AmountFilter::parse`], but returns an error
    /// for empty or incomplete queries instead of [`None`].
    ///
    /// # Examples
    ///
    /// ```
    /// use m_parser::{AmountFilter, Money};
    ///
    /// let filter = AmountFilter::try_from(">=500")?;
    /// assert!(filter.matches(&Money::try_from("500.00")?));
    /// assert!(AmountFilter::try_from("100..").is_err());
    /// # Ok::<(), m_parser::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Returns [`Error::AmountFilterParseError`] containing `query` if it is
    /// not an amount query.
    fn try_from(query: &str) -> Result<Self, Self::Error> {
        Self::parse(query).ok_or_else(|| Error::AmountFilterParseError(query.to_owned()))
    }
}

impl From<Money> for AmountFilter {
    /// Converts `amount` into an exact-match [`AmountFilter::Equal`] filter.
    fn from(amount: Money) -> Self {
        Self::Equal(amount)
    }
}

/// Parses a query's amount: `-?digits(.digits)?`, with no other syntax.
///
/// The digits are checked first because an empty amount is [`Money::ZERO`]
/// to [`Money::try_from`], which would make `100..` a range.
fn parse_amount(text: &str) -> Option<Money> {
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    let (whole, fraction) = match unsigned.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (unsigned, None),
    };
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    if !digits(whole) || fraction.is_some_and(|fraction| !digits(fraction)) {
        return None;
    }
    Money::try_from(text).ok()
}

impl TransactionFilter {
    /// Returns the rows that satisfy every active criterion, in input order.
    ///
    /// Criteria set on [`paid_out`](Self::paid_out) are normalized with
    /// [`AmountFilter::abs`] before matching. To keep only rows that paid
    /// money in, set [`paid_out`](Self::paid_out) to `Some(Money::ZERO.into())`.
    ///
    /// # Examples
    ///
    /// ```
    /// use m_parser::{AmountFilter, Money, TransactionFilter, Transactions};
    ///
    /// let filter = TransactionFilter {
    ///     details: Some("pay bill".to_owned()),
    ///     paid_in: AmountFilter::parse(">=1,000"),
    ///     paid_out: Some(Money::ZERO.into()),
    ///     ..TransactionFilter::default()
    /// };
    /// let rows = Transactions::new();
    /// assert!(filter.run(&rows).is_empty());
    /// ```
    pub fn run(&self, rows: &Transactions) -> Transactions {
        let details = self.details.as_deref().map(str::to_lowercase);
        let paid_out = self.paid_out.clone().map(AmountFilter::abs);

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
                    .is_none_or(|paid_in| paid_in.matches(row.paid_in()));
                let paid_out_ok = paid_out
                    .as_ref()
                    .is_none_or(|paid_out| paid_out.matches(row.paid_out()));
                let balance_ok = self
                    .balance
                    .as_ref()
                    .is_none_or(|balance| balance.matches(row.balance()));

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
    fn amount_queries_compare_their_column() {
        let paid_in = |query: &str| TransactionFilter {
            paid_in: AmountFilter::parse(query),
            ..TransactionFilter::default()
        };

        assert_eq!(receipts(paid_in(">500")), ["AAAAAAAAAA"]);
        assert_eq!(receipts(paid_in("<=300")), ["BBBBBBBBBB", "CCCCCCCCCC"]);
        assert_eq!(receipts(paid_in("100..400")), ["CCCCCCCCCC"]);
        assert_eq!(receipts(paid_in("=1,000")), ["AAAAAAAAAA"]);
        // An unfinished query filters nothing.
        assert_eq!(
            receipts(paid_in("100..")),
            ["AAAAAAAAAA", "BBBBBBBBBB", "CCCCCCCCCC"]
        );

        let paid_out = TransactionFilter {
            paid_out: AmountFilter::parse(">100"),
            ..TransactionFilter::default()
        };
        assert_eq!(receipts(paid_out), ["BBBBBBBBBB"]);

        let balance = TransactionFilter {
            balance: AmountFilter::parse(">=5,000"),
            ..TransactionFilter::default()
        };
        assert_eq!(receipts(balance), ["AAAAAAAAAA", "CCCCCCCCCC"]);
    }

    #[test]
    fn parses_every_amount_query_form() {
        let amount = |text: &str| Money::try_from(text).expect(text);
        for (query, want) in [
            ("42", AmountFilter::Equal(amount("42"))),
            ("=42", AmountFilter::Equal(amount("42"))),
            ("= 42", AmountFilter::Equal(amount("42"))),
            ("-60", AmountFilter::Equal(amount("-60"))),
            (">500", AmountFilter::GreaterThan(amount("500"))),
            (">=500", AmountFilter::AtLeast(amount("500"))),
            (">= 1,000", AmountFilter::AtLeast(amount("1000"))),
            ("<10", AmountFilter::LessThan(amount("10"))),
            ("<=10", AmountFilter::AtMost(amount("10"))),
            (
                "100..200",
                AmountFilter::Between(amount("100"), amount("200")),
            ),
            (
                "1 000 .. 2 000",
                AmountFilter::Between(amount("1000"), amount("2000")),
            ),
        ] {
            assert_eq!(AmountFilter::parse(query), Some(want), "query {query:?}");
        }
    }

    #[test]
    fn unfinished_or_malformed_queries_are_not_amount_queries() {
        for query in [
            "", "  ", ">", ">=", "<", "<=", "=", "100..", "..200", "..", "=>5", "abc", ".5", "5.",
            "1e3", "1..2..3", "+5", "1,0.5.5", "--5",
        ] {
            assert_eq!(AmountFilter::parse(query), None, "query {query:?}");
            assert!(AmountFilter::try_from(query).is_err(), "query {query:?}");
        }
    }

    #[test]
    fn comparisons_keep_their_boundaries() {
        let amount = Money::try_from("500").unwrap();
        assert_eq!(amount, Money::try_from("500.00").unwrap());

        assert!(AmountFilter::GreaterThan(Money::try_from("499.99").unwrap()).matches(&amount));
        assert!(!AmountFilter::GreaterThan(amount.clone()).matches(&amount));
        assert!(AmountFilter::AtLeast(amount.clone()).matches(&amount));
        assert!(!AmountFilter::AtMost(Money::try_from("499.99").unwrap()).matches(&amount));
        assert!(AmountFilter::AtMost(amount.clone()).matches(&amount));
        assert!(!AmountFilter::LessThan(amount.clone()).matches(&amount));
        assert!(AmountFilter::LessThan(Money::try_from("500.01").unwrap()).matches(&amount));
        assert!(AmountFilter::Between(amount.clone(), amount.clone()).matches(&amount));
        assert!(
            !AmountFilter::Between(amount.clone(), Money::try_from("400").unwrap())
                .matches(&amount)
        );
        assert!(AmountFilter::Equal(amount.clone()).matches(&amount));
    }

    #[test]
    fn absolute_queries_ignore_their_bounds_signs() {
        let amount = Money::try_from("200").unwrap();
        assert!(
            AmountFilter::Equal(Money::try_from("-200").unwrap())
                .abs()
                .matches(&amount)
        );
        assert!(
            AmountFilter::Between(
                Money::try_from("-300").unwrap(),
                Money::try_from("-100").unwrap()
            )
            .abs()
            .matches(&amount)
        );
        assert!(
            AmountFilter::Between(
                Money::try_from("-100").unwrap(),
                Money::try_from("-300").unwrap()
            )
            .abs()
            .matches(&amount)
        );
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
            paid_out: Some(Money::ZERO.into()),
            ..TransactionFilter::default()
        };
        assert_eq!(receipts(filter), ["AAAAAAAAAA", "CCCCCCCCCC"]);
    }
}
