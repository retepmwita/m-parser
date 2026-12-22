//! Desktop entry point for M-Parser.
//!
//! The application logic lives in the library crate so the same Slint interface can run in the
//! browser through WebAssembly.

// Prevent console window in addition to Slint window in Windows release builds when, e.g., starting the app via file manager. Ignored on other platforms.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(target_family = "wasm"))]
use std::error::Error;

#[cfg(not(target_family = "wasm"))]
fn main() -> Result<(), Box<dyn Error>> {
    m_parser_gui::run()
}

#[cfg(target_family = "wasm")]
fn main() {}
