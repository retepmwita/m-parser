//! Predefined transaction categories derived from the details text.

/// Kind of transaction, used by the one-click filters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Category {
    Received,
    Send,
    Till,
    Paybill,
    Withdraw,
    Deposit,
    Airtime,
    Savings,
    Fuliza,
    FulizaRepaid,
    Charges,
    Other,
}

impl Category {
    /// Every category, in the order the filters are shown.
    pub(super) const ALL: [Self; 12] = [
        Self::Received,
        Self::Send,
        Self::Till,
        Self::Paybill,
        Self::Withdraw,
        Self::Deposit,
        Self::Airtime,
        Self::Savings,
        Self::Fuliza,
        Self::FulizaRepaid,
        Self::Charges,
        Self::Other,
    ];

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Received => "Received",
            Self::Send => "Sent",
            Self::Till => "Tills",
            Self::Paybill => "Paybills",
            Self::Withdraw => "Withdrawals",
            Self::Deposit => "Deposits",
            Self::Airtime => "Airtime",
            Self::Savings => "Savings",
            Self::Fuliza => "Fuliza",
            Self::FulizaRepaid => "Fuliza repaid",
            Self::Charges => "Charges",
            Self::Other => "Other",
        }
    }

    /// Classifies a details string. The first matching rule wins, so a
    /// "Withdrawal Charge" is a charge rather than a withdrawal.
    pub(super) fn from_details(details: &str) -> Self {
        // Statement details can wrap across lines.
        let text = details
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        let has = |needles: &[&str]| needles.iter().any(|needle| text.contains(needle));
        let followed_by_repay = |word: &str| {
            text.split_once(word)
                .is_some_and(|(_, rest)| rest.contains("repay"))
        };

        if has(&["charge"]) {
            Self::Charges
        } else if has(&["od loan repayment"])
            || followed_by_repay("overdraw")
            || followed_by_repay("fuliza")
        {
            Self::FulizaRepaid
        } else if has(&["overdraft of credit party", "fuliza"]) {
            Self::Fuliza
        } else if has(&[
            "mshwari",
            "m-shwari",
            "lock savings",
            "kcb mpesa",
            "kcb m-pesa",
            "ziidi",
        ]) || text
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .any(|word| word.ends_with("mali"))
        {
            Self::Savings
        } else if has(&["airtime", "bundle"]) {
            Self::Airtime
        } else if has(&["withdraw"]) {
            Self::Withdraw
        } else if has(&["deposit"]) {
            Self::Deposit
        } else if has(&[
            "received from",
            "business payment from",
            "funds received",
            "reversal",
            "salary",
        ]) {
            Self::Received
        } else if has(&["pay bill", "paybill"]) {
            Self::Paybill
        } else if has(&["merchant payment", "buy goods", "till"]) {
            Self::Till
        } else if has(&["customer transfer", "send money", "transfer to", "pochi"]) {
            Self::Send
        } else {
            Self::Other
        }
    }
}
