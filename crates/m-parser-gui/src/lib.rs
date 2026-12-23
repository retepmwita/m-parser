//! Desktop and browser application for reading, filtering, and exporting M-Pesa statements.
//!
//! The crate wraps [`m_parser`] with a Slint interface. Desktop builds open PDF files from the
//! local filesystem, while WebAssembly builds read files chosen in the browser, parse them on
//! the device, and download exports through the browser.
//!
//! The crate is licensed under GPL-3.0-only because it uses Slint under its GPL-3.0 option.
//!
//! # Examples
//!
//! ```no_run
//! m_parser_gui::run()?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

slint::include_modules!();

mod app;
mod callbacks;
mod category;
mod export;
mod model;
mod parsing;
mod theme;
mod transactions;
mod view;

pub use app::run;

/// Starts the browser application when the WebAssembly module loads.
///
/// # Panics
///
/// Panics if the main window or Slint event loop fails to start.
#[cfg(target_family = "wasm")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();
    if let Err(error) = run() {
        panic!("m-parser-gui failed to start: {error}");
    }
}

#[cfg(test)]
mod tests;
