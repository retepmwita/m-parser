//! Slint callback wiring between UI events and application state.
//!
//! Parsing runs on a worker thread on desktop and on a queued browser task in WebAssembly.
//! Completed work is applied back to the window through [`apply_parse_result`].

use std::sync::{Arc, Mutex};

use slint::ComponentHandle;

use crate::export::export_results;
#[cfg(target_family = "wasm")]
use crate::model::SelectedFile;
use crate::model::{AppState, ParseOutcome, lock_state};
use crate::parsing::{add_files, apply_outcome, parse_files};
use crate::transactions::{default_filters, empty_date, normalize_date, refresh_transactions};
use crate::view::{
    clear_toast, refresh_all, refresh_landing, reset_transaction_controls, show_error,
};
use crate::{LandingState, MainWindow, ResultsState, TransactionsData};

pub(super) fn install_callbacks(ui: &MainWindow, state: &Arc<Mutex<AppState>>) {
    ui.on_quit({
        let weak = ui.as_weak();
        move || {
            if let Some(ui) = weak.upgrade() {
                let _ = ui.hide();
            }
        }
    });

    ui.global::<LandingState>().on_add_files({
        let weak = ui.as_weak();
        let state = Arc::clone(state);
        move || {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            add_files(&ui, &state);
        }
    });

    ui.global::<LandingState>().on_remove_file({
        let weak = ui.as_weak();
        let state = Arc::clone(state);
        move |index| {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let Ok(index) = usize::try_from(index) else {
                return;
            };
            let mut current = lock_state(&state);
            if index < current.files.len() {
                current.files.remove(index);
                refresh_landing(&ui, &current);
                drop(current);
                clear_toast(&ui);
            }
        }
    });

    ui.global::<LandingState>().on_clear_files({
        let weak = ui.as_weak();
        let state = Arc::clone(state);
        move || {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let mut current = lock_state(&state);
            current.files.clear();
            refresh_landing(&ui, &current);
            drop(current);
            clear_toast(&ui);
        }
    });

    ui.global::<LandingState>().on_password_changed({
        let state = Arc::clone(state);
        move |index, value| {
            let Ok(index) = usize::try_from(index) else {
                return;
            };
            let mut current = lock_state(&state);
            if let Some(file) = current.files.get_mut(index) {
                file.password = value.to_string();
            }
        }
    });

    ui.global::<LandingState>().on_submit({
        let weak = ui.as_weak();
        let state = Arc::clone(state);
        move || {
            let Some(ui) = weak.upgrade() else {
                return;
            };

            let snapshot = {
                let mut current = lock_state(&state);
                if current.busy || current.files.is_empty() {
                    return;
                }
                current.busy = true;
                refresh_landing(&ui, &current);
                current.files.clone()
            };
            clear_toast(&ui);

            #[cfg(not(target_family = "wasm"))]
            {
                let weak_for_worker = weak.clone();
                let state_for_worker = Arc::clone(&state);
                std::thread::spawn(move || {
                    let outcome = parse_files(&snapshot);
                    let _ = slint::invoke_from_event_loop(move || {
                        let Some(ui) = weak_for_worker.upgrade() else {
                            return;
                        };
                        apply_parse_result(&ui, &state_for_worker, outcome);
                    });
                });
            }

            #[cfg(target_family = "wasm")]
            schedule_wasm_parse(weak.clone(), Arc::clone(&state), snapshot);
        }
    });

    ui.global::<ResultsState>().on_new_statements({
        let weak = ui.as_weak();
        let state = Arc::clone(state);
        move || {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let mut current = lock_state(&state);
            current.reset();
            refresh_all(&ui, &current);
            drop(current);
            clear_toast(&ui);
        }
    });

    ui.global::<ResultsState>().on_export({
        let weak = ui.as_weak();
        let state = Arc::clone(state);
        move |format| {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            export_results(&ui, &state, format.as_str());
        }
    });

    ui.global::<TransactionsData>().on_filters_changed({
        let weak = ui.as_weak();
        let state = Arc::clone(state);
        move || {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let data = ui.global::<TransactionsData>();
            let filters = data.get_filters();
            let min = data.get_earliest();
            let max = data.get_latest();
            let from = normalize_date(data.get_from(), &min, &max, &min);
            let to = normalize_date(data.get_to(), &min, &max, &max);
            drop(data);

            let mut current = lock_state(&state);
            current.filters = filters;
            current.from = from;
            current.to = to;
            refresh_transactions(&ui, &current);
        }
    });

    ui.global::<TransactionsData>().on_clear_filters({
        let weak = ui.as_weak();
        let state = Arc::clone(state);
        move || {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let mut current = lock_state(&state);
            current.filters = default_filters();
            current.from = empty_date();
            current.to = empty_date();
            reset_transaction_controls(&ui, &current);
            refresh_transactions(&ui, &current);
        }
    });

    ui.global::<TransactionsData>().on_sort_changed({
        let weak = ui.as_weak();
        let state = Arc::clone(state);
        move |key, direction| {
            let Some(ui) = weak.upgrade() else {
                return;
            };
            let mut current = lock_state(&state);
            current.sort_key = key.to_string();
            current.sort_direction = direction;
            refresh_transactions(&ui, &current);
        }
    });
}

#[cfg(target_family = "wasm")]
pub(super) fn schedule_wasm_parse(
    weak: slint::Weak<MainWindow>,
    state: Arc<Mutex<AppState>>,
    snapshot: Vec<SelectedFile>,
) {
    use wasm_bindgen::{JsCast, closure::Closure};

    let Some(window) = web_sys::window() else {
        return;
    };
    let callback = Closure::once_into_js(move || {
        let Some(ui) = weak.upgrade() else {
            return;
        };
        let outcome = parse_files(&snapshot);
        apply_parse_result(&ui, &state, outcome);
    });
    let _ =
        window.set_timeout_with_callback_and_timeout_and_arguments_0(callback.unchecked_ref(), 0);
}

pub(super) fn apply_parse_result(
    ui: &MainWindow,
    state: &Arc<Mutex<AppState>>,
    outcome: Result<ParseOutcome, String>,
) {
    let mut current = lock_state(state);
    let toast = match outcome {
        Ok(outcome) => {
            let failures = apply_outcome(&mut current, outcome);
            if failures.is_empty() {
                None
            } else {
                Some(("Some statements could not be opened", failures))
            }
        }
        Err(error) => {
            current.busy = false;
            current.clear_results();
            Some(("Could not open the statements", error))
        }
    };
    refresh_all(ui, &current);
    drop(current);
    match toast {
        Some((title, message)) => show_error(ui, title, &message),
        None => clear_toast(ui),
    }
}
