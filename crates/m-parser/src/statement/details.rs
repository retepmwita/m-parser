//! Customer metadata, statement period and request date extraction.
//!
//! Parses the header block above the `SUMMARY` section on the first page of an M-Pesa statement,
//! producing [`Details`], [`StatementPeriod`] and [`RequestDate`].

use jiff::civil::Date;
use serde::Serialize;

use crate::{
    Error,
    statement::{clean_label, find, pdf::Chunk},
};

/// Expected date format in the customer details header (for example, `01 Jan 2024`).
const PERIOD_STR: &str = "%d %b %Y";

/// Inclusive date range covered by an M-Pesa statement.
///
/// Parsed from strings formatted as `"<start> - <end>"` using `%d %b %Y`.
#[derive(Clone, Debug, Serialize)]
pub struct StatementPeriod {
    start_date: Date,
    end_date: Date,
}

impl StatementPeriod {
    /// Returns the start date of the statement period.
    pub fn start_date(&self) -> &Date {
        &self.start_date
    }

    /// Returns the end date of the statement period.
    pub fn end_date(&self) -> &Date {
        &self.end_date
    }
}

impl std::fmt::Display for StatementPeriod {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} - {}",
            self.start_date().strftime(PERIOD_STR),
            self.end_date().strftime(PERIOD_STR)
        )
    }
}

impl TryFrom<&str> for StatementPeriod {
    type Error = Error;

    /// Parses a statement period formatted as `"<dd Mon YYYY> - <dd Mon YYYY>"`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::StatementPeriodParseError`] if the input does not contain `" - "` or if
    /// either date fails to parse with `%d %b %Y`.
    fn try_from(period: &str) -> Result<Self, Self::Error> {
        let (start, end) = period
            .split_once(" - ")
            .ok_or_else(|| Error::StatementPeriodParseError(period.to_owned()))?;

        let parse = |date: &str, field: &str| {
            Date::strptime(PERIOD_STR, date).map_err(|_| {
                Error::StatementPeriodParseError(format!(
                    "error parsing statement period {field} date: {date}"
                ))
            })
        };

        Ok(Self {
            start_date: parse(start, "start")?,
            end_date: parse(end, "end")?,
        })
    }
}

/// Date on which the M-Pesa statement was requested.
///
/// Parsed from and formatted with `%d %b %Y` (for example, `01 Feb 2024`).
#[derive(Clone, Debug, Serialize)]
pub struct RequestDate(Date);

impl std::fmt::Display for RequestDate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0.strftime(PERIOD_STR))
    }
}

impl TryFrom<&str> for RequestDate {
    type Error = Error;

    /// Parses a request date formatted as `"<dd Mon YYYY>"`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::StatementRequestDateParseError`] if `request_date` fails to parse with
    /// `%d %b %Y`.
    fn try_from(request_date: &str) -> Result<Self, Self::Error> {
        Ok(Self(Date::strptime(PERIOD_STR, request_date).map_err(
            |_| {
                Error::StatementRequestDateParseError(format!(
                    "error parsing request date: {request_date}"
                ))
            },
        )?))
    }
}

/// Customer and statement metadata extracted from the first page of a statement.
#[derive(Debug, Clone, Serialize)]
pub struct Details {
    customer_name: String,
    customer_mobile_number: String,
    customer_email_address: String,
    statement_period: StatementPeriod,
    statement_request_date: RequestDate,
}

const FIELD_LABELS: [&str; 5] = [
    "Customer Name",
    "Mobile Number",
    "Email Address",
    "Statement Period",
    "Request Date",
];

impl Details {
    /// Extracts customer metadata, statement period and request date from the first page.
    ///
    /// # Errors
    ///
    /// Returns [`Error::StatementDetailsParseError`] if `"SUMMARY"` or any of the required labels
    /// (`"Customer Name"`, `"Mobile Number"`, `"Email Address"`, `"Statement Period"`,
    /// `"Request Date"`) is missing, [`Error::StatementPeriodParseError`] if the period cannot be
    /// parsed or [`Error::StatementRequestDateParseError`] if the request date cannot be parsed.
    pub(crate) fn new(chunks: &[Chunk]) -> Result<Self, Error> {
        let summary = find(chunks, "SUMMARY").ok_or(Error::StatementDetailsParseError(
            "SUMMARY section not found".to_owned(),
        ))?;

        let mut labels: Vec<&Chunk> = chunks
            .iter()
            .filter(|chunk| {
                chunk.x < 100.0 && chunk.y > summary.y && chunk.text.trim_end().ends_with(':')
            })
            .collect();
        // Sort top-to-bottom in PDF coordinates (larger `y` is higher on the page).
        labels.sort_by(|a, b| b.y.total_cmp(&a.y));

        let value_of = |label: &Chunk| {
            let mut values: Vec<&Chunk> = chunks
                .iter()
                .filter(|chunk| {
                    chunk.x >= 150.0 && chunk.x < 400.0 && (chunk.y - label.y).abs() <= 4.0
                })
                .collect();
            values.sort_by(|a, b| a.x.total_cmp(&b.x));
            values
                .iter()
                .map(|chunk| chunk.text.trim())
                .collect::<Vec<_>>()
                .join(" ")
        };

        let field = |name: &str| -> Result<String, Error> {
            labels
                .iter()
                .find(|label| clean_label(&label.text) == name)
                .map(|label| value_of(label))
                .ok_or_else(|| Error::StatementDetailsParseError(name.to_owned()))
        };

        Ok(Self {
            customer_name: field(FIELD_LABELS[0])?,
            customer_mobile_number: field(FIELD_LABELS[1])?,
            customer_email_address: field(FIELD_LABELS[2])?,
            statement_period: field(FIELD_LABELS[3])?.as_str().try_into()?,
            statement_request_date: field(FIELD_LABELS[4])?.as_str().try_into()?,
        })
    }

    /// Returns the customer's name as printed on the statement.
    pub fn customer_name(&self) -> &str {
        &self.customer_name
    }

    /// Returns the customer's M-Pesa registered mobile number.
    pub fn customer_mobile_number(&self) -> &str {
        &self.customer_mobile_number
    }

    /// Returns the customer's email address as printed on the statement.
    pub fn customer_email_address(&self) -> &str {
        &self.customer_email_address
    }

    /// Returns the [`StatementPeriod`] covered by the statement.
    pub fn statement_period(&self) -> &StatementPeriod {
        &self.statement_period
    }

    /// Returns the [`RequestDate`] when the statement was generated.
    pub fn statement_request_date(&self) -> &RequestDate {
        &self.statement_request_date
    }

    /// Returns the statement metadata as `(label, value)` pairs in display order.
    ///
    /// The values are already formatted for output: the period and request date use the same
    /// `dd Mon YYYY` format as the statement. Exporters use this to write the metadata block.
    pub fn fields(&self) -> impl Iterator<Item = (&'static str, String)> {
        let values = [
            self.customer_name.clone(),
            self.customer_mobile_number.clone(),
            self.customer_email_address.clone(),
            self.statement_period.to_string(),
            self.statement_request_date.to_string(),
        ];
        FIELD_LABELS.into_iter().zip(values)
    }
}

#[cfg(test)]
pub(crate) fn sample_details() -> Details {
    Details {
        customer_name: "Jane Doe".to_owned(),
        customer_mobile_number: "0712345678".to_owned(),
        customer_email_address: "jane@example.com".to_owned(),
        statement_period: "01 Jan 2026 - 31 Jan 2026"
            .try_into()
            .expect("sample statement period parses"),
        statement_request_date: "01 Feb 2026"
            .try_into()
            .expect("sample request date parses"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Helper function to build a [`Chunk`] at the given position.
    fn chunk(text: &str, x: f32, y: f32) -> Chunk {
        Chunk {
            x,
            y,
            text: text.to_owned(),
        }
    }

    /// Builds a label/value row.
    fn row(label: &str, value: &str, y: f32) -> [Chunk; 2] {
        [chunk(label, 50.0, y), chunk(value, 200.0, y)]
    }

    fn details_chunks() -> Vec<Chunk> {
        let mut chunks = vec![chunk("SUMMARY", 50.0, 500.0)];
        chunks.extend(row("Customer Name:", "Jane Doe", 700.0));
        chunks.extend(row("Mobile Number:", "0712345678", 680.0));
        chunks.extend(row("Email Address:", "jane@example.com", 660.0));
        chunks.extend(row("Statement Period:", "01 Jan 2024 - 31 Jan 2024", 640.0));
        chunks.extend(row("Request Date:", "01 Feb 2024", 620.0));
        chunks
    }

    #[test]
    fn missing_summary_does_not_parse() {
        let chunks = row("Customer Name:", "Jane Doe", 700.0);

        assert!(matches!(
            Details::new(&chunks),
            Err(Error::StatementDetailsParseError(section)) if section == "SUMMARY section not found"
        ));
    }

    #[test]
    fn valid_statement_period_parses() {
        assert_eq!(
            StatementPeriod::try_from("01 Jan 2024 - 31 Jan 2024")
                .unwrap()
                .to_string(),
            "01 Jan 2024 - 31 Jan 2024"
        );
        let period = StatementPeriod::try_from("01 Jan 2024 - 31 Jan 2024").unwrap();
        assert_eq!(period.start_date().to_string(), "2024-01-01");
        assert_eq!(period.end_date().to_string(), "2024-01-31");
    }

    #[test]
    fn invalid_details_block_does_not_parse() {
        let mut chunks = vec![chunk("SUMMARY", 50.0, 500.0)];
        chunks.extend(row("Customer Name:", "Jane Doe", 700.0));
        chunks.extend(row("Mobile No:", "0712345678", 680.0));

        assert!(matches!(
            Details::new(&chunks),
            Err(Error::StatementDetailsParseError(name)) if name == "Mobile Number"
        ));
    }

    #[test]
    fn invalid_statement_period_does_not_parse() {
        assert!(StatementPeriod::try_from("01 Jan 2024 - Request Date").is_err());
    }

    #[test]
    fn valid_request_date_parses() {
        assert_eq!(
            RequestDate::try_from("01 Jan 2024").unwrap().to_string(),
            "01 Jan 2024"
        );
    }

    #[test]
    fn invalid_request_date_does_not_parse() {
        assert!(RequestDate::try_from("DETAILED STATEMENT").is_err());
    }

    #[test]
    fn valid_details_block_parses() {
        let details = Details::new(&details_chunks()).unwrap();

        assert_eq!(details.customer_name(), "Jane Doe");
        assert_eq!(details.customer_mobile_number(), "0712345678");
        assert_eq!(details.customer_email_address(), "jane@example.com");
        assert_eq!(
            details.statement_period().to_string(),
            "01 Jan 2024 - 31 Jan 2024"
        );
        assert_eq!(details.statement_request_date().to_string(), "01 Feb 2024");
    }

    #[test]
    fn joins_adjacent_value_chunks_left_to_right() {
        let mut chunks = details_chunks();
        chunks.retain(|chunk| chunk.text != "Jane Doe");
        chunks.push(chunk("Jane", 200.0, 700.0));
        chunks.push(chunk("Doe", 220.0, 700.0));

        let details = Details::new(&chunks).unwrap();

        assert_eq!(details.customer_name(), "Jane Doe");
    }
}
