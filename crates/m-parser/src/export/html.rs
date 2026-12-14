use std::fmt::Write as _;

use crate::{Details, Summary, Transactions};

pub(super) fn export(
    details: Option<Details>,
    summary: Option<Summary>,
    transactions: Option<Transactions>,
) -> Vec<u8> {
    let mut output = String::new();
    writeln!(output, "<!DOCTYPE html>").expect("writing to a String cannot fail");
    writeln!(output, "<html lang=\"en\">").expect("writing to a String cannot fail");
    writeln!(output, "<head>").expect("writing to a String cannot fail");
    writeln!(output, "<meta charset=\"UTF-8\">").expect("writing to a String cannot fail");
    writeln!(output, "<title>MPESA STATEMENT</title>").expect("writing to a String cannot fail");
    writeln!(output, "<style>{STYLE}</style>").expect("writing to a String cannot fail");
    writeln!(output, "</head>").expect("writing to a String cannot fail");
    writeln!(output, "<body>").expect("writing to a String cannot fail");
    writeln!(output, "<h1>MPESA STATEMENT</h1>").expect("writing to a String cannot fail");

    if let Some(details) = details {
        for (label, value) in details.fields() {
            write!(output, "<p><strong>{label}:</strong> <em>")
                .expect("writing to a String cannot fail");
            write_escaped(&mut output, &value);
            writeln!(output, "</em></p>").expect("writing to a String cannot fail");
        }
    }

    if let Some(summary) = summary {
        writeln!(output, "<table class=\"summary-table\">")
            .expect("writing to a String cannot fail");
        writeln!(
        output,
        "<thead><tr><th>Transaction Type</th><th>Paid In</th><th>Paid Out</th></tr></thead><tbody>"
    )
    .expect("writing to a String cannot fail");
        for row in summary.rows() {
            write!(output, "<tr><td>").expect("writing to a String cannot fail");
            write_escaped(&mut output, &row.transaction_type().to_string());
            write!(
                output,
                "</td><td>{}</td><td>{}</td></tr>",
                row.paid_in(),
                row.paid_out()
            )
            .expect("writing to a String cannot fail");
        }
        let total = summary.total();
        writeln!(
            output,
            "<tr><th>TOTAL</th><th>{}</th><th>{}</th></tr>",
            total.paid_in(),
            total.paid_out()
        )
        .expect("writing to a String cannot fail");
        writeln!(output, "</tbody></table>").expect("writing to a String cannot fail");
    }

    if let Some(transactions) = transactions {
        writeln!(output, "<table class=\"transactions-table\">")
            .expect("writing to a String cannot fail");
        writeln!(output, "<thead><tr><th>Receipt No</th><th>Completion Time</th><th>Details</th><th>Status</th><th>Paid In</th><th>Paid Out</th><th>Balance</th></tr></thead><tbody>")
            .expect("writing to a String cannot fail");
        for transaction in transactions {
            output.push_str("<tr><td>");
            write_escaped(&mut output, transaction.receipt_no());
            output.push_str("</td><td>");
            write_escaped(&mut output, &transaction.completion_time().to_string());
            output.push_str("</td><td>");
            write_escaped(&mut output, transaction.details());
            output.push_str("</td><td>");
            write_escaped(&mut output, &transaction.transaction_status().to_string());
            writeln!(
                output,
                "</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                transaction.paid_in(),
                transaction.paid_out(),
                transaction.balance()
            )
            .expect("writing to a String cannot fail");
        }
        writeln!(output, "</tbody></table>").expect("writing to a String cannot fail");
    }

    writeln!(output, "</body>").expect("writing to a String cannot fail");
    writeln!(output, "</html>").expect("writing to a String cannot fail");
    output.into_bytes()
}

fn write_escaped(output: &mut String, text: &str) {
    for character in text.chars() {
        output.push_str(match character {
            '&' => "&amp;",
            '<' => "&lt;",
            '>' => "&gt;",
            '"' => "&quot;",
            '\'' => "&#39;",
            _ => {
                output.push(character);
                continue;
            }
        });
    }
}

const STYLE: &str = r"
body { font-family: Arial, sans-serif; max-width: 960px; margin: 2rem auto; padding: 0 1rem; }
table { width: 100%; border-collapse: collapse; margin: 1rem 0 2rem; }
th, td { border: 1px solid #ccc; padding: 0.5rem 0.75rem; }
th { background: #f2f2f2; }
";

#[cfg(test)]
mod tests {
    use crate::statement::{sample_details, sample_summary, sample_transactions};

    use super::{STYLE, export};

    fn text(bytes: Vec<u8>) -> String {
        String::from_utf8(bytes).expect("HTML export is UTF-8")
    }

    #[test]
    fn exports_details_summary_and_transactions() {
        let output = text(export(
            Some(sample_details()),
            Some(sample_summary()),
            Some(sample_transactions()),
        ));

        let expected = format!(
            r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="UTF-8">
<title>MPESA STATEMENT</title>
<style>{STYLE}</style>
</head>
<body>
<h1>MPESA STATEMENT</h1>
<p><strong>Customer Name:</strong> <em>Jane Doe</em></p>
<p><strong>Mobile Number:</strong> <em>0712345678</em></p>
<p><strong>Email Address:</strong> <em>jane@example.com</em></p>
<p><strong>Statement Period:</strong> <em>01 Jan 2026 - 31 Jan 2026</em></p>
<p><strong>Request Date:</strong> <em>01 Feb 2026</em></p>
<table class="summary-table">
<thead><tr><th>Transaction Type</th><th>Paid In</th><th>Paid Out</th></tr></thead><tbody>
<tr><td>LIPA NA M-PESA (PAYBILL)</td><td>1,000.00</td><td></td></tr><tr><td>SEND MONEY</td><td></td><td>200.00</td></tr><tr><td>RECEIVED MONEY</td><td>300.00</td><td></td></tr><tr><th>TOTAL</th><th>1,300.00</th><th>200.00</th></tr>
</tbody></table>
<table class="transactions-table">
<thead><tr><th>Receipt No</th><th>Completion Time</th><th>Details</th><th>Status</th><th>Paid In</th><th>Paid Out</th><th>Balance</th></tr></thead><tbody>
<tr><td>AAAAAAAAAA</td><td>2026-01-01 10:00:00</td><td>Pay Bill</td><td>Completed</td><td>1,000.00</td><td></td><td>5,000.00</td></tr>
<tr><td>BBBBBBBBBB</td><td>2026-02-01 10:00:00</td><td>Send Money</td><td>Failed</td><td></td><td>200.00</td><td>4,800.00</td></tr>
<tr><td>CCCCCCCCCC</td><td>2026-03-01 10:00:00</td><td>Buy Goods</td><td>Completed</td><td>300.00</td><td></td><td>5,100.00</td></tr>
</tbody></table>
</body>
</html>
"#
        );
        assert_eq!(output, expected);
    }

    #[test]
    fn omits_sections_that_are_not_requested() {
        let output = text(export(Some(sample_details()), None, None));

        assert!(output.contains("<em>Jane Doe</em>"));
        assert!(!output.contains("<table"));
    }
}
