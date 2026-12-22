//! Translation of application state into Slint properties and models.
//!
//! Refreshing the window copies files, results, filters, totals, and sorted transactions into
//! Slint globals. These functions never parse files or write to disk.

use slint::{ComponentHandle, ModelRc, VecModel};

use crate::model::AppState;
use crate::transactions::{format_file_size, refresh_transactions};
use crate::{
    DetailRow, DetailsData, LandingState, MainWindow, PickedFile, ResultsState, SummaryRow,
    ToastState, TransactionsData,
};

pub(super) fn show_error(ui: &MainWindow, title: &str, message: &str) {
    let toast = ui.global::<ToastState>();
    toast.set_title(title.into());
    toast.set_message(message.into());
    toast.set_visible(true);
}

pub(super) fn clear_toast(ui: &MainWindow) {
    let toast = ui.global::<ToastState>();
    toast.set_visible(false);
    toast.set_title("".into());
    toast.set_message("".into());
}

pub(super) fn refresh_landing(ui: &MainWindow, current: &AppState) {
    let files: Vec<PickedFile> = current
        .files
        .iter()
        .map(|file| PickedFile {
            name: file.name.as_str().into(),
            size: format_file_size(file.size).into(),
            password: file.password.as_str().into(),
        })
        .collect();
    let total_size = current
        .files
        .iter()
        .fold(0_u64, |total, file| total.saturating_add(file.size));
    let noun = if current.files.len() == 1 {
        "file"
    } else {
        "files"
    };
    let summary = format!(
        "{} {noun} · {}",
        current.files.len(),
        format_file_size(total_size)
    );

    let landing = ui.global::<LandingState>();
    landing.set_files(ModelRc::new(VecModel::from(files)));
    landing.set_files_summary(summary.into());
    landing.set_busy(current.busy);
}

pub(super) fn refresh_results(ui: &MainWindow, current: &AppState) {
    let results = ui.global::<ResultsState>();
    results.set_has_results(current.has_results);
    results.set_merged(current.merged);
    results.set_title(current.title.as_str().into());

    let details: Vec<DetailRow> = current
        .details
        .iter()
        .map(|(label, value)| DetailRow {
            label: label.as_str().into(),
            value: value.as_str().into(),
        })
        .collect();
    let summary: Vec<SummaryRow> = current
        .summary_rows
        .iter()
        .map(|(kind, paid_in, paid_out)| SummaryRow {
            kind: kind.as_str().into(),
            paid_in: paid_in.to_string().into(),
            paid_out: paid_out.to_string().into(),
        })
        .collect();
    let total = SummaryRow {
        kind: "Total".into(),
        paid_in: current.total.0.to_string().into(),
        paid_out: current.total.1.to_string().into(),
    };

    let data = ui.global::<DetailsData>();
    data.set_details(ModelRc::new(VecModel::from(details)));
    data.set_summary(ModelRc::new(VecModel::from(summary)));
    data.set_total(total);
}

pub(super) fn refresh_all(ui: &MainWindow, current: &AppState) {
    refresh_landing(ui, current);
    refresh_results(ui, current);
    reset_transaction_controls(ui, current);
    refresh_transactions(ui, current);
}

pub(super) fn reset_transaction_controls(ui: &MainWindow, current: &AppState) {
    let data = ui.global::<TransactionsData>();
    data.set_filters(current.filters.clone());
    data.set_from(current.from.clone());
    data.set_to(current.to.clone());
    data.set_sort_key(current.sort_key.as_str().into());
    data.set_sort_direction(current.sort_direction);
}
