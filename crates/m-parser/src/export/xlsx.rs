use rust_xlsxwriter::{Format, Workbook};

use crate::{Details, Summary, Transactions};

use super::ExportError;

const TRANSACTION_START_COLUMN: u16 = 4;

pub(super) fn export(
    details: Option<Details>,
    summary: Option<Summary>,
    transactions: Option<Transactions>,
) -> Result<Vec<u8>, ExportError> {
    let mut workbook = Workbook::new();
    let worksheet = workbook.add_worksheet();
    let money_format = Format::new().set_num_format("#,##0.00");
    let details_row_count = details
        .as_ref()
        .map_or(0, |details| details.fields().count());

    worksheet.write_string(0, 0, "MPESA STATEMENT")?;
    if let Some(details) = details {
        for (offset, (label, value)) in details.fields().enumerate() {
            let row = row_index(offset + 1)?;
            worksheet.write_string(row, 0, label)?;
            worksheet.write_string(row, 1, value)?;
        }
    }

    let mut next_section_row = row_index(details_row_count + 2)?;
    if let Some(summary) = summary {
        let summary_start = next_section_row;
        worksheet.write_string(summary_start, 0, "Transaction Type")?;
        worksheet.write_string(summary_start, 1, "Paid In")?;
        worksheet.write_string(summary_start, 2, "Paid Out")?;
        for (offset, summary) in summary.rows().iter().enumerate() {
            let row = add_rows(summary_start, offset + 1)?;
            worksheet.write_string(row, 0, summary.transaction_type().to_string())?;
            worksheet.write_with_format(row, 1, summary.paid_in().to_string(), &money_format)?;
            worksheet.write_with_format(row, 2, summary.paid_out().to_string(), &money_format)?;
        }
        let total_row = add_rows(summary_start, summary.rows().len() + 1)?;
        let total = summary.total();
        worksheet.write_string(total_row, 0, "TOTAL")?;
        worksheet.write_with_format(total_row, 1, total.paid_in().to_string(), &money_format)?;
        worksheet.write_with_format(total_row, 2, total.paid_out().to_string(), &money_format)?;
        next_section_row = add_rows(total_row, 2)?;
    }

    let detail_start = next_section_row;
    if let Some(transactions) = transactions {
        worksheet.write_string(detail_start, TRANSACTION_START_COLUMN, "Receipt No")?;
        worksheet.write_string(
            detail_start,
            TRANSACTION_START_COLUMN + 1,
            "Completion Time",
        )?;
        worksheet.write_string(detail_start, TRANSACTION_START_COLUMN + 2, "Details")?;
        worksheet.write_string(detail_start, TRANSACTION_START_COLUMN + 3, "Status")?;
        worksheet.write_string(detail_start, TRANSACTION_START_COLUMN + 4, "Paid In")?;
        worksheet.write_string(detail_start, TRANSACTION_START_COLUMN + 5, "Paid Out")?;
        worksheet.write_string(detail_start, TRANSACTION_START_COLUMN + 6, "Balance")?;

        for (offset, transaction) in transactions.iter().enumerate() {
            let row = add_rows(detail_start, offset + 1)?;
            worksheet.write_string(row, TRANSACTION_START_COLUMN, transaction.receipt_no())?;
            worksheet.write_string(
                row,
                TRANSACTION_START_COLUMN + 1,
                transaction.completion_time().to_string(),
            )?;
            worksheet.write_string(row, TRANSACTION_START_COLUMN + 2, transaction.details())?;
            worksheet.write_string(
                row,
                TRANSACTION_START_COLUMN + 3,
                transaction.transaction_status().to_string(),
            )?;
            worksheet.write_with_format(
                row,
                TRANSACTION_START_COLUMN + 4,
                transaction.paid_in().to_string(),
                &money_format,
            )?;
            worksheet.write_with_format(
                row,
                TRANSACTION_START_COLUMN + 5,
                transaction.paid_out().to_string(),
                &money_format,
            )?;
            worksheet.write_with_format(
                row,
                TRANSACTION_START_COLUMN + 6,
                transaction.balance().to_string(),
                &money_format,
            )?;
        }
    }

    Ok(workbook.save_to_buffer()?)
}

fn row_index(index: usize) -> Result<u32, ExportError> {
    u32::try_from(index)
        .map_err(|_| ExportError::message("statement has too many rows for an XLSX worksheet"))
}

fn add_rows(base: u32, offset: usize) -> Result<u32, ExportError> {
    let offset = u32::try_from(offset)
        .map_err(|_| ExportError::message("statement has too many rows for an XLSX worksheet"))?;
    base.checked_add(offset)
        .ok_or_else(|| ExportError::message("statement has too many rows for an XLSX worksheet"))
}

#[cfg(test)]
mod tests {
    use std::{
        collections::BTreeMap,
        io::{Cursor, Read},
    };

    use zip::ZipArchive;

    use crate::statement::{sample_details, sample_summary, sample_transactions};

    use super::export;

    fn entry(archive: &mut ZipArchive<Cursor<Vec<u8>>>, name: &str) -> String {
        let mut text = String::new();
        archive
            .by_name(name)
            .unwrap_or_else(|error| panic!("missing {name}: {error}"))
            .read_to_string(&mut text)
            .expect("workbook entry is UTF-8");
        text
    }

    fn shared_strings(xml: &str) -> Vec<String> {
        xml.split("<si>")
            .skip(1)
            .map(|item| {
                let open = item.find("<t").expect("string item has text");
                let start = open + item[open..].find('>').expect("text tag opens") + 1;
                let end = start + item[start..].find("</t>").expect("text tag closes");
                item[start..end].to_owned()
            })
            .collect()
    }

    /// Reads the worksheet as a map of cell reference (`"A1"`) to displayed value.
    fn cells(bytes: Vec<u8>) -> BTreeMap<String, String> {
        let mut archive = ZipArchive::new(Cursor::new(bytes)).expect("export is a zip archive");
        let strings = shared_strings(&entry(&mut archive, "xl/sharedStrings.xml"));
        let sheet = entry(&mut archive, "xl/worksheets/sheet1.xml");

        let mut cells = BTreeMap::new();
        for cell in sheet.split("<c ").skip(1) {
            let reference = cell
                .split('"')
                .nth(1)
                .expect("cell has a reference")
                .to_owned();
            let Some(open) = cell.find("<v>") else {
                continue;
            };
            assert!(cell.contains("t=\"s\""), "unexpected numeric cell {cell}");
            let start = open + "<v>".len();
            let end = start + cell[start..].find("</v>").expect("cell value closes");
            let index: usize = cell[start..end].parse().expect("shared string index");
            cells.insert(reference, strings[index].clone());
        }
        cells
    }

    fn assert_cells(bytes: Vec<u8>, expected: &[(&str, &str)]) {
        let cells = cells(bytes);
        assert_eq!(cells.len(), expected.len(), "unexpected cells: {cells:?}");
        for (reference, value) in expected {
            assert_eq!(
                cells.get(*reference).map(String::as_str),
                Some(*value),
                "cell {reference}"
            );
        }
    }

    #[test]
    fn exports_details_summary_and_transactions() {
        let bytes = export(
            Some(sample_details()),
            Some(sample_summary()),
            Some(sample_transactions()),
        )
        .expect("XLSX export succeeds");

        assert_cells(
            bytes,
            &[
                ("A1", "MPESA STATEMENT"),
                ("A2", "Customer Name"),
                ("B2", "Jane Doe"),
                ("A3", "Mobile Number"),
                ("B3", "0712345678"),
                ("A4", "Email Address"),
                ("B4", "jane@example.com"),
                ("A5", "Statement Period"),
                ("B5", "01 Jan 2026 - 31 Jan 2026"),
                ("A6", "Request Date"),
                ("B6", "01 Feb 2026"),
                ("A8", "Transaction Type"),
                ("B8", "Paid In"),
                ("C8", "Paid Out"),
                ("A9", "LIPA NA M-PESA (PAYBILL)"),
                ("B9", "1,000.00"),
                ("A10", "SEND MONEY"),
                ("C10", "200.00"),
                ("A11", "RECEIVED MONEY"),
                ("B11", "300.00"),
                ("A12", "TOTAL"),
                ("B12", "1,300.00"),
                ("C12", "200.00"),
                ("E14", "Receipt No"),
                ("F14", "Completion Time"),
                ("G14", "Details"),
                ("H14", "Status"),
                ("I14", "Paid In"),
                ("J14", "Paid Out"),
                ("K14", "Balance"),
                ("E15", "AAAAAAAAAA"),
                ("F15", "2026-01-01 10:00:00"),
                ("G15", "Pay Bill"),
                ("H15", "Completed"),
                ("I15", "1,000.00"),
                ("K15", "5,000.00"),
                ("E16", "BBBBBBBBBB"),
                ("F16", "2026-02-01 10:00:00"),
                ("G16", "Send Money"),
                ("H16", "Failed"),
                ("J16", "200.00"),
                ("K16", "4,800.00"),
                ("E17", "CCCCCCCCCC"),
                ("F17", "2026-03-01 10:00:00"),
                ("G17", "Buy Goods"),
                ("H17", "Completed"),
                ("I17", "300.00"),
                ("K17", "5,100.00"),
            ],
        );
    }

    #[test]
    fn omits_sections_that_are_not_requested() {
        let bytes = export(Some(sample_details()), None, None).expect("XLSX export succeeds");

        assert_cells(
            bytes,
            &[
                ("A1", "MPESA STATEMENT"),
                ("A2", "Customer Name"),
                ("B2", "Jane Doe"),
                ("A3", "Mobile Number"),
                ("B3", "0712345678"),
                ("A4", "Email Address"),
                ("B4", "jane@example.com"),
                ("A5", "Statement Period"),
                ("B5", "01 Jan 2026 - 31 Jan 2026"),
                ("A6", "Request Date"),
                ("B6", "01 Feb 2026"),
            ],
        );
    }
}
