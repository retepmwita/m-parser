use crate::{Details, Summary, Transactions};

use super::ExportError;

#[derive(serde::Serialize)]
struct JsonStatement {
    #[serde(skip_serializing_if = "Option::is_none")]
    details: Option<Details>,
    #[serde(skip_serializing_if = "Option::is_none")]
    summary: Option<Summary>,
    #[serde(skip_serializing_if = "Option::is_none")]
    transactions: Option<Transactions>,
}

pub(super) fn export(
    details: Option<Details>,
    summary: Option<Summary>,
    transactions: Option<Transactions>,
) -> Result<Vec<u8>, ExportError> {
    let statement = JsonStatement {
        details,
        summary,
        transactions,
    };

    Ok(serde_json::to_vec(&statement)?)
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use crate::statement::{sample_details, sample_summary, sample_transactions};

    use super::export;

    fn value(bytes: Vec<u8>) -> Value {
        serde_json::from_slice(&bytes).expect("JSON export is valid JSON")
    }

    #[test]
    fn exports_details_summary_and_transactions() {
        let output = value(
            export(
                Some(sample_details()),
                Some(sample_summary()),
                Some(sample_transactions()),
            )
            .expect("JSON export succeeds"),
        );

        let expected = json!({
            "details": {
                "customer_name": "Jane Doe",
                "customer_mobile_number": "0712345678",
                "customer_email_address": "jane@example.com",
                "statement_period": {
                    "start_date": "2026-01-01",
                    "end_date": "2026-01-31"
                },
                "statement_request_date": "2026-02-01"
            },
            "summary": {
                "rows": [
                    {
                        "transaction_type": "PayBill",
                        "paid_in": "1000.00",
                        "paid_out": "0"
                    },
                    {
                        "transaction_type": "SendMoney",
                        "paid_in": "0",
                        "paid_out": "200.00"
                    },
                    {
                        "transaction_type": "ReceivedMoney",
                        "paid_in": "300.00",
                        "paid_out": "0"
                    }
                ],
                "total": {
                    "paid_in": "1300.00",
                    "paid_out": "200.00"
                }
            },
            "transactions": [
                {
                    "receipt_no": "AAAAAAAAAA",
                    "completion_time": "2026-01-01T10:00:00",
                    "details": "Pay Bill",
                    "transaction_status": "Completed",
                    "paid_in": "1000.00",
                    "paid_out": "0",
                    "balance": "5000.00"
                },
                {
                    "receipt_no": "BBBBBBBBBB",
                    "completion_time": "2026-02-01T10:00:00",
                    "details": "Send Money",
                    "transaction_status": "Failed",
                    "paid_in": "0",
                    "paid_out": "200.00",
                    "balance": "4800.00"
                },
                {
                    "receipt_no": "CCCCCCCCCC",
                    "completion_time": "2026-03-01T10:00:00",
                    "details": "Buy Goods",
                    "transaction_status": "Completed",
                    "paid_in": "300.00",
                    "paid_out": "0",
                    "balance": "5100.00"
                }
            ]
        });
        assert_eq!(output, expected);
    }

    #[test]
    fn omits_sections_that_are_not_requested() {
        let output =
            value(export(None, None, Some(sample_transactions())).expect("JSON export succeeds"));

        let keys: Vec<_> = output
            .as_object()
            .expect("JSON export is an object")
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(keys, ["transactions"]);
    }
}
