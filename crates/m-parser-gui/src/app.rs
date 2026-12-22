//! Application startup and initial window configuration.

use std::{
    error::Error,
    sync::{Arc, Mutex},
};

use slint::ComponentHandle;

use crate::callbacks::install_callbacks;
use crate::model::{AppState, lock_state};
use crate::theme::{load_theme, save_theme};
use crate::view::refresh_all;
use crate::{AppInfo, MainWindow, Theme};

/// Creates the main window and runs the Slint event loop until it closes.
///
/// Restores the saved theme and connects all Slint callbacks before blocking the current thread.
///
/// # Errors
///
/// Returns an error if Slint cannot create the main window or the event loop fails.
pub fn run() -> Result<(), Box<dyn Error>> {
    let ui = MainWindow::new()?;
    let state = Arc::new(Mutex::new(AppState::new()));

    {
        let current = lock_state(&state);
        refresh_all(&ui, &current);
    }

    let dark = load_theme();
    ui.global::<AppInfo>()
        .set_version(env!("CARGO_PKG_VERSION").into());
    ui.global::<Theme>().set_dark(dark);
    ui.global::<Theme>().on_dark_changed(save_theme);

    install_callbacks(&ui, &state);

    ui.run()?;

    Ok(())
}
