//! File selection and statement parsing for desktop and WebAssembly builds.
//!
//! Desktop builds select paths with `rfd` and parse files from the filesystem. WebAssembly
//! builds keep selected file bytes in memory. Multiple statements are merged with duplicates
//! removed, and per-file failures are returned alongside the successful rows.

use std::{
    collections::HashSet,
    path::Path,
    sync::{Arc, Mutex},
};

#[cfg(target_family = "wasm")]
use slint::ComponentHandle;
#[cfg(target_family = "wasm")]
use std::io::Cursor;

#[cfg(not(target_family = "wasm"))]
use std::fs::{self, File};

use m_parser::{Money, Statement};

use crate::MainWindow;
use crate::model::{
    AppState, FileSource, HostTransaction, ParseOutcome, SelectedFile, StatementSnapshot,
    lock_state,
};
use crate::view::{clear_toast, refresh_landing, show_error};

#[cfg(not(target_family = "wasm"))]
pub(super) fn add_files(ui: &MainWindow, state: &Arc<Mutex<AppState>>) {
    let Some(paths) = rfd::FileDialog::new()
        .add_filter("PDF statements", &["pdf"])
        .set_title("Choose M-Pesa PDF statements")
        .pick_files()
    else {
        return;
    };
    if paths.is_empty() {
        return;
    }

    let mut errors = Vec::new();
    let mut added = Vec::new();
    for path in paths {
        match selected_file_from_path(&path) {
            Ok(file) => added.push(file),
            Err(message) => errors.push(message),
        }
    }

    let mut current = lock_state(state);
    current.files.extend(added);
    refresh_landing(ui, &current);
    drop(current);
    if errors.is_empty() {
        clear_toast(ui);
    } else {
        show_error(ui, "Could not add statements", &errors.join("\n"));
    }
}

#[cfg(target_family = "wasm")]
pub(super) fn add_files(ui: &MainWindow, state: &Arc<Mutex<AppState>>) {
    let weak = ui.as_weak();
    let state = Arc::clone(state);
    wasm_bindgen_futures::spawn_local(async move {
        let Some(handles) = rfd::AsyncFileDialog::new()
            .add_filter("PDF statements", &["pdf"])
            .set_title("Choose M-Pesa PDF statements")
            .pick_files()
            .await
        else {
            return;
        };
        if handles.is_empty() {
            return;
        }

        let mut errors = Vec::new();
        let mut added = Vec::new();
        for handle in handles {
            let name = handle.file_name();
            if !is_pdf_name(&name) {
                errors.push(format!("{name} is not a PDF."));
                continue;
            }
            let bytes = handle.read().await;
            let size = bytes.len() as u64;
            added.push(SelectedFile {
                source: FileSource::Bytes(Arc::from(bytes)),
                name,
                size,
                password: String::new(),
            });
        }

        let Some(ui) = weak.upgrade() else {
            return;
        };
        let mut current = lock_state(&state);
        current.files.extend(added);
        refresh_landing(&ui, &current);
        drop(current);
        if errors.is_empty() {
            clear_toast(&ui);
        } else {
            show_error(&ui, "Could not add statements", &errors.join("\n"));
        }
    });
}

pub(super) fn is_pdf_name(name: &str) -> bool {
    Path::new(name)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("pdf"))
}

#[cfg(not(target_family = "wasm"))]
pub(super) fn selected_file_from_path(path: &Path) -> Result<SelectedFile, String> {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string());

    if !is_pdf_name(&name) {
        return Err(format!("{name} is not a PDF."));
    }

    let metadata =
        fs::metadata(path).map_err(|error| format!("{name} could not be added: {error}"))?;
    if !metadata.is_file() {
        return Err(format!("{name} could not be added."));
    }

    Ok(SelectedFile {
        source: FileSource::Path(path.to_path_buf()),
        name,
        size: metadata.len(),
        password: String::new(),
    })
}

pub(super) fn parse_files(files: &[SelectedFile]) -> Result<ParseOutcome, String> {
    if files.is_empty() {
        return Err("Choose at least one statement.".to_owned());
    }

    if files.len() == 1 {
        let file = &files[0];
        let statement = parse_file(file)?;
        return Ok(ParseOutcome::Single {
            name: file.name.clone(),
            statement: snapshot_statement(&statement),
        });
    }

    let mut seen = HashSet::new();
    let mut merged = Vec::new();
    let mut names = Vec::new();
    let mut failures = Vec::new();

    for file in files {
        match parse_file(file) {
            Ok(statement) => {
                names.push(file.name.clone());
                for transaction in statement.transactions() {
                    if seen.insert(transaction.clone()) {
                        merged.push(transaction.clone());
                    }
                }
            }
            Err(error) => failures.push(format!("{}: {error}", file.name)),
        }
    }

    if names.is_empty() {
        return Err(failures.join("\n"));
    }

    merged.sort_by(|left, right| right.completion_time().cmp(left.completion_time()));
    let rows = merged.iter().map(HostTransaction::from_parsed).collect();
    let noun = if names.len() == 1 {
        "statement"
    } else {
        "statements"
    };
    let title = format!("{} {noun} · {}", names.len(), names.join(" · "));

    Ok(ParseOutcome::Merged {
        title,
        rows,
        failures: failures.join("\n"),
    })
}

pub(super) fn parse_file(file: &SelectedFile) -> Result<Statement, String> {
    let password = (!file.password.is_empty()).then_some(file.password.as_str());
    match &file.source {
        #[cfg(not(target_family = "wasm"))]
        FileSource::Path(path) => {
            let source = File::open(path).map_err(|error| error.to_string())?;
            Statement::new(source, password).map_err(|error| error.to_string())
        }
        #[cfg(target_family = "wasm")]
        FileSource::Bytes(bytes) => {
            let source = Cursor::new(bytes.as_ref());
            Statement::new(source, password).map_err(|error| error.to_string())
        }
    }
}

pub(super) fn snapshot_statement(statement: &Statement) -> StatementSnapshot {
    let details = statement.details();
    let detail_rows = vec![
        (
            "Customer name".to_owned(),
            details.customer_name().to_owned(),
        ),
        (
            "Mobile number".to_owned(),
            details.customer_mobile_number().to_owned(),
        ),
        (
            "Email address".to_owned(),
            details.customer_email_address().to_owned(),
        ),
        (
            "Statement period".to_owned(),
            details.statement_period().to_string(),
        ),
        (
            "Request date".to_owned(),
            details.statement_request_date().to_string(),
        ),
    ];
    let summary = statement.summary();
    let summary_rows = summary
        .rows()
        .iter()
        .map(|row| {
            (
                row.transaction_type().to_string(),
                row.paid_in().clone(),
                row.paid_out().clone(),
            )
        })
        .collect();
    let total = (
        summary.total().paid_in().clone(),
        summary.total().paid_out().clone(),
    );
    let transactions = statement
        .transactions()
        .iter()
        .map(HostTransaction::from_parsed)
        .collect();

    StatementSnapshot {
        raw_details: details.clone(),
        raw_summary: summary.clone(),
        details: detail_rows,
        summary_rows,
        total,
        transactions,
    }
}

pub(super) fn apply_outcome(current: &mut AppState, outcome: ParseOutcome) -> String {
    current.busy = false;
    current.has_results = true;
    current.reset_filters();

    match outcome {
        ParseOutcome::Single { name, statement } => {
            current.merged = false;
            current.title = name;
            current.raw_details = Some(statement.raw_details);
            current.raw_summary = Some(statement.raw_summary);
            current.details = statement.details;
            current.summary_rows = statement.summary_rows;
            current.total = statement.total;
            current.rows = statement.transactions;
            String::new()
        }
        ParseOutcome::Merged {
            title,
            rows,
            failures,
        } => {
            current.merged = true;
            current.title = title;
            current.raw_details = None;
            current.raw_summary = None;
            current.details.clear();
            current.summary_rows.clear();
            current.total = (Money::ZERO, Money::ZERO);
            current.rows = rows;
            failures
        }
    }
}
