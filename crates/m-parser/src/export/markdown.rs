use std::fmt::Write as _;

use crate::{Details, Summary, Transactions};

pub(super) fn export(
    details: Option<Details>,
    summary: Option<Summary>,
    transactions: Option<Transactions>,
) -> Vec<u8> {
    let mut output = String::new();
    writeln!(output, "# MPESA STATEMENT").expect("writing to a String cannot fail");
    writeln!(output).expect("writing to a String cannot fail");

    if let Some(details) = details {
        for (label, value) in details.fields() {
            write!(output, "**{label}:** *").expect("writing to a String cannot fail");
            write_md_text(&mut output, &value);
            writeln!(output, "*  ").expect("writing to a String cannot fail");
        }
    }

    if let Some(summary) = summary {
        writeln!(output).expect("writing to a String cannot fail");
        writeln!(output, "---").expect("writing to a String cannot fail");
        writeln!(output).expect("writing to a String cannot fail");
        writeln!(output, "| Transaction Type | Paid In | Paid Out |")
            .expect("writing to a String cannot fail");
        writeln!(output, "| :---------------- | ------: | -------: |")
            .expect("writing to a String cannot fail");
        for row in summary.rows() {
            write!(output, "| ").expect("writing to a String cannot fail");
            write_md_text(&mut output, &row.transaction_type().to_string());
            writeln!(output, " | {} | {} |", row.paid_in(), row.paid_out())
                .expect("writing to a String cannot fail");
        }
        let total = summary.total();
        writeln!(
            output,
            "| TOTAL | {} | {} |",
            total.paid_in(),
            total.paid_out()
        )
        .expect("writing to a String cannot fail");
    }

    if let Some(transactions) = transactions {
        writeln!(output).expect("writing to a String cannot fail");
        writeln!(output, "---").expect("writing to a String cannot fail");
        writeln!(output).expect("writing to a String cannot fail");
        writeln!(
            output,
            "| Receipt No | Completion Time | Details | Status | Paid In | Paid Out | Balance |"
        )
        .expect("writing to a String cannot fail");
        writeln!(
            output,
            "| :--------: | :-------------: | :------ | :----: | ------: | --------: | ------: |"
        )
        .expect("writing to a String cannot fail");
        for transaction in transactions {
            write!(output, "| ").expect("writing to a String cannot fail");
            write_md_text(&mut output, transaction.receipt_no());
            write!(output, " | ").expect("writing to a String cannot fail");
            write_md_text(&mut output, &transaction.completion_time().to_string());
            write!(output, " | ").expect("writing to a String cannot fail");
            write_md_text(&mut output, transaction.details());
            write!(output, " | ").expect("writing to a String cannot fail");
            write_md_text(&mut output, &transaction.transaction_status().to_string());
            writeln!(
                output,
                " | {} | {} | {} |",
                transaction.paid_in(),
                transaction.paid_out(),
                transaction.balance()
            )
            .expect("writing to a String cannot fail");
        }
    }

    output.into_bytes()
}

/// Writes table-safe Markdown text without allocating.
///
/// `<` and `>` are HTML-escaped so a statement detail cannot inject raw HTML
/// when the document is rendered with inline HTML enabled.
fn write_md_text(output: &mut String, text: &str) {
    for character in text.chars() {
        match character {
            '\\' | '|' | '*' | '_' | '`' => {
                output.push('\\');
                output.push(character);
            }
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            '\n' | '\r' => output.push(' '),
            _ => output.push(character),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::statement::{sample_details, sample_summary, sample_transactions};

    use super::export;

    fn text(bytes: Vec<u8>) -> String {
        String::from_utf8(bytes).expect("Markdown export is UTF-8")
    }

    #[test]
    fn exports_details_summary_and_transactions() {
        let output = text(export(
            Some(sample_details()),
            Some(sample_summary()),
            Some(sample_transactions()),
        ));

        let expected = "\
# MPESA STATEMENT

**Customer Name:** *Jane Doe*  
**Mobile Number:** *0712345678*  
**Email Address:** *jane@example.com*  
**Statement Period:** *01 Jan 2026 - 31 Jan 2026*  
**Request Date:** *01 Feb 2026*  

---

| Transaction Type | Paid In | Paid Out |
| :---------------- | ------: | -------: |
| LIPA NA M-PESA (PAYBILL) | 1,000.00 |  |
| SEND MONEY |  | 200.00 |
| RECEIVED MONEY | 300.00 |  |
| TOTAL | 1,300.00 | 200.00 |

---

| Receipt No | Completion Time | Details | Status | Paid In | Paid Out | Balance |
| :--------: | :-------------: | :------ | :----: | ------: | --------: | ------: |
| AAAAAAAAAA | 2026-01-01 10:00:00 | Pay Bill | Completed | 1,000.00 |  | 5,000.00 |
| BBBBBBBBBB | 2026-02-01 10:00:00 | Send Money | Failed |  | 200.00 | 4,800.00 |
| CCCCCCCCCC | 2026-03-01 10:00:00 | Buy Goods | Completed | 300.00 |  | 5,100.00 |
";
        assert_eq!(output, expected);
    }

    #[test]
    fn omits_sections_that_are_not_requested() {
        let output = text(export(Some(sample_details()), None, None));

        assert!(output.contains("**Customer Name:** *Jane Doe*"));
        assert!(!output.contains("Transaction Type"));
        assert!(!output.contains("Receipt No"));
    }
}
