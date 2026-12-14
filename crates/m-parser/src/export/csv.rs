use std::fmt::Write as _;

use crate::{Details, Money, Summary, SummaryRow, Transaction, Transactions};

const TRANSACTIONS_SKIP_CELLS: &str = ",,,,";

pub(super) fn export(
    details: Option<Details>,
    summary: Option<Summary>,
    transactions: Option<Transactions>,
) -> Vec<u8> {
    let mut output = String::new();
    writeln!(output, "MPESA STATEMENT").expect("writing to a String cannot fail");
    writeln!(output).expect("writing to a String cannot fail");

    if let Some(details) = details {
        write_metadata(&mut output, details);
    }

    if let Some(summary) = summary {
        writeln!(output).expect("writing to a String cannot fail");
        writeln!(output).expect("writing to a String cannot fail");
        writeln!(output, "Transaction Type,Paid In,Paid Out")
            .expect("writing to a String cannot fail");
        for row in summary.rows() {
            write_summary_row(&mut output, row);
        }
        let total = summary.total();
        write!(output, "TOTAL,").expect("writing to a String cannot fail");
        write_amount(&mut output, total.paid_in());
        output.push(',');
        write_amount(&mut output, total.paid_out());
        output.push('\n');
    }

    if let Some(transactions) = transactions {
        writeln!(output).expect("writing to a String cannot fail");
        writeln!(output).expect("writing to a String cannot fail");
        writeln!(output, "{TRANSACTIONS_SKIP_CELLS}DETAILED STATEMENT")
            .expect("writing to a String cannot fail");
        writeln!(
            output,
            "{TRANSACTIONS_SKIP_CELLS}Receipt No,Completion Time,Details,Status,Paid In,Paid Out,Balance"
        )
        .expect("writing to a String cannot fail");
        for transaction in transactions {
            write_transaction_row(&mut output, transaction);
        }
    }

    output.into_bytes()
}

fn write_metadata(output: &mut String, details: Details) {
    for (label, value) in details.fields() {
        write!(output, "{label}:").expect("writing to a String cannot fail");
        output.push(',');
        write_csv_field(output, &value);
        output.push('\n');
    }
}

fn write_summary_row(output: &mut String, row: &SummaryRow) {
    write_csv_field(output, &row.transaction_type().to_string());
    output.push(',');
    write_amount(output, row.paid_in());
    output.push(',');
    write_amount(output, row.paid_out());
    output.push('\n');
}

fn write_transaction_row(output: &mut String, transaction: Transaction) {
    output.push_str(TRANSACTIONS_SKIP_CELLS);
    write_csv_field(output, transaction.receipt_no());
    output.push(',');
    write_csv_field(output, &transaction.completion_time().to_string());
    output.push(',');
    write_csv_field(output, transaction.details());
    output.push(',');
    write_csv_field(output, &transaction.transaction_status().to_string());
    output.push(',');
    write_amount(output, transaction.paid_in());
    output.push(',');
    write_amount(output, transaction.paid_out());
    output.push(',');
    write_amount(output, transaction.balance());
    output.push('\n');
}

/// Writes an amount, quoting it when `Display` inserts thousands separators.
fn write_amount(output: &mut String, money: &Money) {
    let amount = money.amount().as_f64();
    if amount >= 1000_f64 || amount <= -1000_f64 {
        output.push('"');
        write!(output, "{}", money).expect("writing to a String cannot fail");
        output.push('"');
    } else {
        write!(output, "{}", money).expect("writing to a String cannot fail");
    }
}

/// Writes one CSV field without allocating, quoting it when necessary and
/// neutralizing spreadsheet formula prefixes in text supplied by the statement.
fn write_csv_field(output: &mut String, field: &str) {
    let needs_quotes = field
        .bytes()
        .any(|byte| matches!(byte, b',' | b'"' | b'\n' | b'\r'));
    let needs_formula_guard = matches!(
        field.as_bytes().first(),
        Some(b'=' | b'+' | b'-' | b'@' | b'\t' | b'\r')
    );

    if needs_quotes {
        output.push('"');
    }
    if needs_formula_guard {
        output.push('\'');
    }
    for character in field.chars() {
        if character == '"' {
            output.push('"');
        }
        output.push(character);
    }
    if needs_quotes {
        output.push('"');
    }
}

#[cfg(test)]
mod tests {
    use crate::statement::{sample_details, sample_summary, sample_transactions};

    use super::export;

    fn text(bytes: Vec<u8>) -> String {
        String::from_utf8(bytes).expect("CSV export is UTF-8")
    }

    #[test]
    fn exports_details_summary_and_transactions() {
        let output = text(export(
            Some(sample_details()),
            Some(sample_summary()),
            Some(sample_transactions()),
        ));

        let expected = "\
MPESA STATEMENT

Customer Name:,Jane Doe
Mobile Number:,0712345678
Email Address:,jane@example.com
Statement Period:,01 Jan 2026 - 31 Jan 2026
Request Date:,01 Feb 2026


Transaction Type,Paid In,Paid Out
LIPA NA M-PESA (PAYBILL),\"1,000.00\",
SEND MONEY,,200.00
RECEIVED MONEY,300.00,
TOTAL,\"1,300.00\",200.00


,,,,DETAILED STATEMENT
,,,,Receipt No,Completion Time,Details,Status,Paid In,Paid Out,Balance
,,,,AAAAAAAAAA,2026-01-01 10:00:00,Pay Bill,Completed,\"1,000.00\",,\"5,000.00\"
,,,,BBBBBBBBBB,2026-02-01 10:00:00,Send Money,Failed,,200.00,\"4,800.00\"
,,,,CCCCCCCCCC,2026-03-01 10:00:00,Buy Goods,Completed,300.00,,\"5,100.00\"
";
        assert_eq!(output, expected);
    }

    #[test]
    fn exports_only_the_sections_that_are_present() {
        let output = text(export(Some(sample_details()), None, None));

        let expected = "\
MPESA STATEMENT

Customer Name:,Jane Doe
Mobile Number:,0712345678
Email Address:,jane@example.com
Statement Period:,01 Jan 2026 - 31 Jan 2026
Request Date:,01 Feb 2026
";
        assert_eq!(output, expected);
    }
}
