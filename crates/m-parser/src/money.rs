//! Fixed-precision monetary amount representation and formatting.
//!
//! Used across [`crate::statement`] for summary totals, transaction paid-in/paid-out amounts, and
//! running account balances.

use crate::errors::Error::{self, AmountParseError};
use rust_decimal::Decimal;
use serde::Serialize;

/// Stack buffer capacity used by [`Money`]'s `Display` implementation to avoid heap allocation;
/// holds up to 20 integer digits, a decimal point, and 2 fractional digits (23 bytes) plus sign.
const AMOUNT_BUF_LEN: usize = 24;

/// Monetary amount in Kenyan Shillings (KES) backed by a fixed-precision [`Decimal`].
///
/// When formatted with [`std::fmt::Display`], zero values render as an empty string (`""`) to
/// match blank cells in M-Pesa statements, while non-zero values render with thousands separators
/// and two decimal places.
#[derive(Clone, Debug, Default, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct Money(Decimal);

impl Money {
    /// Zero monetary amount (`0`).
    pub const ZERO: Self = Self(Decimal::ZERO);

    /// Returns the underlying [`Decimal`] amount.
    pub fn amount(&self) -> Decimal {
        self.0
    }

    /// Adds `other` to `self`, returning [`None`] if the [`Decimal`] addition overflows.
    pub fn checked_add(&self, other: &Self) -> Option<Self> {
        self.0.checked_add(other.0).map(Self)
    }

    /// Returns the non-negative absolute value of this amount.
    pub fn abs(&self) -> Self {
        Self(self.0.abs())
    }
}

impl TryFrom<&str> for Money {
    type Error = Error;

    /// Parses a monetary string, treating empty or whitespace-only strings as [`Money::ZERO`].
    ///
    /// Surrounding whitespace is trimmed and ASCII commas (`,`) are stripped before delegating to
    /// [`Decimal::from_str_exact`].
    ///
    /// # Errors
    ///
    /// Returns [`Error::AmountParseError`] containing the trimmed input if it is non-empty and not
    /// a valid exact decimal number.
    fn try_from(amount: &str) -> Result<Self, Self::Error> {
        let amount = amount.trim();
        if amount.is_empty() {
            return Ok(Money::ZERO);
        }
        Decimal::from_str_exact(&amount.trim().replace(',', ""))
            .map(Self)
            .map_err(|_| AmountParseError(amount.to_owned()))
    }
}

impl std::fmt::Display for Money {
    /// Formats the amount with `,` thousands separators and two decimal places, or nothing when
    /// zero.
    ///
    /// # Errors
    ///
    /// Returns [`std::fmt::Error`] if writing to `f` fails or if the formatted absolute value
    /// (`{:.2}`) exceeds 24 bytes (values at or above `10^21`).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use std::io::Write;

        let dec = self.0;
        // Blank M-Pesa statement cells represent zero amounts, so Display omits "0.00".
        if dec.is_zero() {
            return Ok(());
        }

        let mut buf = [0_u8; AMOUNT_BUF_LEN];
        let mut unused = &mut buf[..];
        write!(unused, "{:.2}", dec.abs()).map_err(|_| std::fmt::Error)?;
        let len = AMOUNT_BUF_LEN - unused.len();
        let s = std::str::from_utf8(&buf[..len]).map_err(|_| std::fmt::Error)?;
        let (int_part, frac_part) = s.split_once('.').ok_or(std::fmt::Error)?;

        if dec.is_sign_negative() {
            f.write_str("-")?;
        }

        // Emit the leading 1..=3 digits, then ",DDD" groups across the remaining integer digits.
        let first = (int_part.len() - 1) % 3 + 1;
        f.write_str(&int_part[..first])?;
        for start in (first..int_part.len()).step_by(3) {
            f.write_str(",")?;
            f.write_str(&int_part[start..start + 3])?;
        }

        f.write_str(".")?;
        f.write_str(frac_part)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_formats() {
        for (input, want) in [
            ("0.00", ""),
            ("5", "5.00"),
            ("-0.5", "-0.50"),
            ("999.99", "999.99"),
            ("1000", "1,000.00"),
            (" -1,234.5 ", "-1,234.50"),
            ("-999,999,999,999.99", "-999,999,999,999.99"),
        ] {
            let money = Money::try_from(input).expect(input);
            assert_eq!(money.to_string(), want, "input {input:?}");
        }
    }
}
