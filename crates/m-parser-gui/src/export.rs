//! Export payload assembly and format-specific output delivery.
//!
//! Details and summary are included only for an unfiltered single statement. Desktop builds
//! ask for a destination with a file dialog and write the file there. WebAssembly builds create
//! a Blob download and trigger it through a temporary link.

use std::{
    path::Path,
    sync::{Arc, Mutex},
};

#[cfg(not(target_family = "wasm"))]
use std::path::PathBuf;

#[cfg(not(target_family = "wasm"))]
use std::fs;

use m_parser::{
    Details, Summary, Transactions,
    export::{Exporter, FileFormat},
};

use crate::MainWindow;
use crate::model::{AppState, lock_state};
use crate::transactions::matching_indices;
use crate::view::{clear_toast, show_error};

pub(super) fn default_export_name(current: &AppState, format: FileFormat) -> String {
    let ext = format.extension();
    if current.merged || current.title.is_empty() {
        return format!("transactions.{ext}");
    }
    let stem = Path::new(&current.title)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty())
        .unwrap_or("statement");
    format!("{stem}.{ext}")
}

#[cfg(not(target_family = "wasm"))]
pub(super) fn export_filter(format: FileFormat) -> (&'static str, &'static [&'static str]) {
    match format {
        FileFormat::Csv => ("CSV (.csv)", &["csv"]),
        FileFormat::Markdown => ("Markdown (.md)", &["md", "markdown"]),
        FileFormat::Html => ("HTML (.html)", &["html", "htm"]),
        FileFormat::Json => ("JSON (.json)", &["json"]),
        FileFormat::Xlsx => ("Excel Workbook (.xlsx)", &["xlsx"]),
        _ => ("All files", &["*"]),
    }
}

#[cfg(not(target_family = "wasm"))]
pub(super) fn ensure_export_extension(path: &Path, format: FileFormat) -> PathBuf {
    let matches = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| match format {
            FileFormat::Markdown => {
                ext.eq_ignore_ascii_case("md") || ext.eq_ignore_ascii_case("markdown")
            }
            FileFormat::Html => ext.eq_ignore_ascii_case("html") || ext.eq_ignore_ascii_case("htm"),
            other => ext.eq_ignore_ascii_case(other.extension()),
        });
    if matches {
        return path.to_path_buf();
    }
    let mut path = path.to_path_buf();
    path.set_extension(format.extension());
    path
}

pub(super) fn export_payload(
    current: &AppState,
) -> (Option<Details>, Option<Summary>, Transactions) {
    let (filtering, matched) = matching_indices(current);
    let transactions: Transactions = matched
        .iter()
        .map(|&index| current.rows[index].parsed.clone())
        .collect();

    if filtering || current.merged {
        (None, None, transactions)
    } else {
        (
            current.raw_details.clone(),
            current.raw_summary.clone(),
            transactions,
        )
    }
}

#[cfg(not(target_family = "wasm"))]
pub(super) fn export_results(ui: &MainWindow, state: &Arc<Mutex<AppState>>, format_name: &str) {
    let format = match format_name.parse::<FileFormat>() {
        Ok(format) => format,
        Err(error) => {
            show_error(ui, "Could not export statement", &error.to_string());
            return;
        }
    };

    let (has_results, default_name) = {
        let current = lock_state(state);
        (current.has_results, default_export_name(&current, format))
    };
    if !has_results {
        return;
    }

    let (filter_label, filter_exts) = export_filter(format);
    let Some(selected) = rfd::FileDialog::new()
        .set_title("Export statement")
        .set_file_name(&default_name)
        .add_filter(filter_label, filter_exts)
        .save_file()
    else {
        return;
    };

    let path = ensure_export_extension(&selected, format);
    let (details, summary, transactions) = {
        let current = lock_state(state);
        export_payload(&current)
    };
    let result = format
        .export(details, summary, Some(transactions))
        .map_err(|error| error.to_string())
        .and_then(|bytes| {
            fs::write(&path, bytes).map_err(|error| format!("{}: {error}", path.display()))
        });

    match result {
        Ok(()) => clear_toast(ui),
        Err(error) => show_error(ui, "Could not export statement", &error),
    }
}

#[cfg(target_family = "wasm")]
pub(super) fn export_results(ui: &MainWindow, state: &Arc<Mutex<AppState>>, format_name: &str) {
    let format = match format_name.parse::<FileFormat>() {
        Ok(format) => format,
        Err(error) => {
            show_error(ui, "Could not export statement", &error.to_string());
            return;
        }
    };

    let (has_results, filename, payload) = {
        let current = lock_state(state);
        (
            current.has_results,
            default_export_name(&current, format),
            export_payload(&current),
        )
    };
    if !has_results {
        return;
    }

    let (details, summary, transactions) = payload;
    let result = format
        .export(details, summary, Some(transactions))
        .map_err(|error| error.to_string())
        .and_then(|bytes| download_bytes(&filename, format, &bytes));

    match result {
        Ok(()) => clear_toast(ui),
        Err(error) => show_error(ui, "Could not export statement", &error),
    }
}

#[cfg(target_family = "wasm")]
fn mime_type(format: FileFormat) -> &'static str {
    match format {
        FileFormat::Csv => "text/csv;charset=utf-8",
        FileFormat::Markdown => "text/markdown;charset=utf-8",
        FileFormat::Html => "text/html;charset=utf-8",
        FileFormat::Json => "application/json;charset=utf-8",
        FileFormat::Xlsx => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        _ => "application/octet-stream",
    }
}

#[cfg(target_family = "wasm")]
fn download_bytes(filename: &str, format: FileFormat, bytes: &[u8]) -> Result<(), String> {
    use wasm_bindgen::JsCast;

    let window = web_sys::window().ok_or_else(|| "browser window is unavailable".to_owned())?;
    let document = window
        .document()
        .ok_or_else(|| "browser document is unavailable".to_owned())?;

    let parts = js_sys::Array::new();
    let data = js_sys::Uint8Array::new_from_slice(bytes);
    parts.push(&data.buffer());

    let options = web_sys::BlobPropertyBag::new();
    options.set_type(mime_type(format));
    let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &options)
        .map_err(js_error)?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(js_error)?;

    let result = (|| -> Result<(), String> {
        let anchor: web_sys::HtmlAnchorElement = document
            .create_element("a")
            .map_err(js_error)?
            .dyn_into()
            .map_err(|_| "could not create a download link".to_owned())?;
        anchor.set_href(&url);
        anchor.set_download(filename);

        let body = document
            .body()
            .ok_or_else(|| "browser document has no body".to_owned())?;
        body.append_child(&anchor).map_err(js_error)?;
        anchor.click();
        anchor.remove();
        Ok(())
    })();

    let _ = web_sys::Url::revoke_object_url(&url);
    result
}

#[cfg(target_family = "wasm")]
fn js_error(error: wasm_bindgen::JsValue) -> String {
    error
        .as_string()
        .unwrap_or_else(|| format!("browser error: {error:?}"))
}
