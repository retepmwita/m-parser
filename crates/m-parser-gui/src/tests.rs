//! Unit tests for application logic that does not require a Slint window.

use m_parser::export::FileFormat;
use std::path::{Path, PathBuf};

use crate::DateFilter;
use crate::export::{default_export_name, ensure_export_extension, export_payload};
use crate::model::{AppState, FileSource, SelectedFile};
use crate::parsing::parse_files;
use crate::transactions::{
    completion_date_matches, date_key, empty_date, format_date, format_file_size, normalize_date,
    parse_completion_date, status_tone,
};

#[test]
fn formats_file_sizes_like_the_rest_of_the_app() {
    assert_eq!(format_file_size(0), "0 B");
    assert_eq!(format_file_size(850 * 1024), "850 KB");
    assert_eq!(format_file_size(2_516_582), "2.4 MB");
}

#[test]
fn parses_completion_dates_without_time_precision() {
    let date = parse_completion_date("2024-01-15 09:30:00").expect("valid timestamp");
    assert!(date.set);
    assert_eq!(date_key(&date), (2024, 1, 15));
    assert_eq!(format_date(&date), "2024-01-15");
    assert!(parse_completion_date("2024-02-30 09:30:00").is_none());
    assert!(parse_completion_date("not a time").is_none());
}

#[test]
fn date_bounds_include_every_time_on_the_selected_days() {
    assert!(completion_date_matches(
        "2024-01-15 23:59:59",
        Some("2024-01-15"),
        Some("2024-01-15"),
    ));
    assert!(!completion_date_matches(
        "2024-01-14 23:59:59",
        Some("2024-01-15"),
        Some("2024-01-20"),
    ));
    assert!(!completion_date_matches(
        "2024-01-21 00:00:00",
        Some("2024-01-15"),
        Some("2024-01-20"),
    ));
}

#[test]
fn invalid_or_out_of_range_dates_fall_back_to_their_boundary() {
    let min = DateFilter {
        set: true,
        year: 2024,
        month: 1,
        day: 1,
    };
    let max = DateFilter {
        set: true,
        year: 2024,
        month: 1,
        day: 31,
    };
    let empty = empty_date();
    let invalid = DateFilter {
        set: true,
        year: 2024,
        month: 2,
        day: 30,
    };
    let outside = DateFilter {
        set: true,
        year: 2024,
        month: 2,
        day: 1,
    };

    assert!(!normalize_date(empty, &min, &max, &min).set);
    assert_eq!(normalize_date(invalid, &min, &max, &min), min);
    assert_eq!(normalize_date(outside, &min, &max, &max), max);
}

#[test]
fn maps_statuses_to_badge_tones() {
    assert_eq!(status_tone("Completed"), "success");
    assert_eq!(status_tone("Failed"), "destructive");
    assert_eq!(status_tone("Cancelled"), "destructive");
    assert_eq!(status_tone("Pending"), "neutral");
    assert_eq!(status_tone("Reversed"), "neutral");
}

#[test]
fn merged_parse_reports_failures_and_keeps_empty_batches_as_errors() {
    let missing = SelectedFile {
        source: FileSource::Path(PathBuf::from("/nonexistent/missing.pdf")),
        name: "missing.pdf".to_owned(),
        size: 0,
        password: String::new(),
    };
    let error = parse_files(&[missing.clone(), missing])
        .err()
        .expect("a batch with no readable statements fails");
    assert!(error.contains("missing.pdf:"));
}

#[test]
fn ensures_export_extension_matches_selected_format() {
    assert_eq!(
        ensure_export_extension(Path::new("out/report"), FileFormat::Markdown),
        PathBuf::from("out/report.md")
    );
    assert_eq!(
        ensure_export_extension(Path::new("out/report.csv"), FileFormat::Markdown),
        PathBuf::from("out/report.md")
    );
    assert_eq!(
        ensure_export_extension(Path::new("out/report.markdown"), FileFormat::Markdown),
        PathBuf::from("out/report.markdown")
    );
    assert_eq!(
        ensure_export_extension(Path::new("out/report.htm"), FileFormat::Html),
        PathBuf::from("out/report.htm")
    );
    assert_eq!(
        ensure_export_extension(Path::new("out/report.xlsx"), FileFormat::Xlsx),
        PathBuf::from("out/report.xlsx")
    );
}

#[test]
fn builds_default_export_filenames() {
    let mut state = AppState::new();
    state.title = "statement-january.pdf".to_owned();
    assert_eq!(
        default_export_name(&state, FileFormat::Csv),
        "statement-january.csv"
    );
    assert_eq!(
        default_export_name(&state, FileFormat::Markdown),
        "statement-january.md"
    );

    state.merged = true;
    assert_eq!(
        default_export_name(&state, FileFormat::Xlsx),
        "transactions.xlsx"
    );
}

#[test]
fn export_payload_omits_details_and_summary_when_filtered_or_merged() {
    let mut state = AppState::new();
    state.merged = true;
    let (details, summary, transactions) = export_payload(&state);
    assert!(details.is_none());
    assert!(summary.is_none());
    assert!(transactions.is_empty());

    state.merged = false;
    state.filters.receipt = "TAB".into();
    let (details, summary, _) = export_payload(&state);
    assert!(details.is_none());
    assert!(summary.is_none());
}

#[test]
fn classifies_details_into_predefined_categories() {
    use crate::category::Category;

    for (details, expected) in [
        ("Pay Bill to KPLC PREPAID", Category::Paybill),
        ("Pay Bill Charge", Category::Charges),
        ("Merchant Payment to CORNER SHOP", Category::Till),
        ("Customer Withdrawal At Agent Till 1234", Category::Withdraw),
        (
            "OD Loan Repayment to M-PESA Overdraw",
            Category::FulizaRepaid,
        ),
        ("OverDraft of Credit Party", Category::Fuliza),
        ("Customer Transfer to\nMARY A.", Category::Send),
        ("Funds received from JOHN DOE", Category::Received),
        ("Something else", Category::Other),
    ] {
        assert_eq!(Category::from_details(details), expected, "{details:?}");
    }
}
