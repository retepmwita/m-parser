//! Application state shared between Slint callbacks and background parsing.
//!
//! [`AppState`] holds selected files, parsed statement data, filters, and sort order.
//! [`lock_state`] recovers the state after a panicking thread poisons the mutex so the window
//! can keep running.

use std::sync::{Mutex, MutexGuard};

#[cfg(not(target_family = "wasm"))]
use std::path::PathBuf;
#[cfg(target_family = "wasm")]
use std::sync::Arc;

use m_parser::{Details, Money, Summary, Transaction as ParsedTransaction};

use crate::category::Category;
use crate::transactions::{default_filters, empty_date, status_tone};
use crate::{DateFilter, Filters, SortDirection, Transaction};

#[derive(Clone)]
pub(super) struct SelectedFile {
    pub(super) source: FileSource,
    pub(super) name: String,
    pub(super) size: u64,
    pub(super) password: String,
}

#[derive(Clone)]
pub(super) enum FileSource {
    #[cfg(not(target_family = "wasm"))]
    Path(PathBuf),
    #[cfg(target_family = "wasm")]
    Bytes(Arc<[u8]>),
}

pub(super) struct HostTransaction {
    pub(super) parsed: ParsedTransaction,
    pub(super) receipt: String,
    pub(super) time: String,
    pub(super) details: String,
    pub(super) status: String,
    pub(super) tone: &'static str,
    pub(super) category: Category,
    pub(super) paid_in: Money,
    pub(super) paid_out: Money,
    pub(super) balance: Money,
}

impl HostTransaction {
    pub(super) fn from_parsed(tx: &ParsedTransaction) -> Self {
        let status = tx.transaction_status().to_string();
        let tone = status_tone(&status);
        Self {
            parsed: tx.clone(),
            receipt: tx.receipt_no().to_owned(),
            time: tx.completion_time().to_string(),
            details: tx.details().to_owned(),
            status,
            tone,
            category: Category::from_details(tx.details()),
            paid_in: tx.paid_in().clone(),
            paid_out: tx.paid_out().clone(),
            balance: tx.balance().clone(),
        }
    }

    pub(super) fn to_ui(&self) -> Transaction {
        Transaction {
            receipt: self.receipt.as_str().into(),
            time: self.time.as_str().into(),
            details: self.details.as_str().into(),
            status: self.status.as_str().into(),
            tone: self.tone.into(),
            paid_in: self.paid_in.to_string().into(),
            paid_out: self.paid_out.to_string().into(),
            balance: self.balance.to_string().into(),
        }
    }
}

pub(super) struct StatementSnapshot {
    pub(super) raw_details: Details,
    pub(super) raw_summary: Summary,
    pub(super) details: Vec<(String, String)>,
    pub(super) summary_rows: Vec<(String, Money, Money)>,
    pub(super) total: (Money, Money),
    pub(super) transactions: Vec<HostTransaction>,
}

pub(super) enum ParseOutcome {
    Single {
        name: String,
        statement: StatementSnapshot,
    },
    Merged {
        title: String,
        rows: Vec<HostTransaction>,
        failures: String,
    },
}

pub(super) struct AppState {
    pub(super) files: Vec<SelectedFile>,
    pub(super) busy: bool,
    pub(super) has_results: bool,
    pub(super) merged: bool,
    pub(super) title: String,
    pub(super) raw_details: Option<Details>,
    pub(super) raw_summary: Option<Summary>,
    pub(super) details: Vec<(String, String)>,
    pub(super) summary_rows: Vec<(String, Money, Money)>,
    pub(super) total: (Money, Money),
    pub(super) rows: Vec<HostTransaction>,
    pub(super) filters: Filters,
    pub(super) from: DateFilter,
    pub(super) to: DateFilter,
    pub(super) sort_key: String,
    pub(super) sort_direction: SortDirection,
}

impl AppState {
    pub(super) fn new() -> Self {
        Self {
            files: Vec::new(),
            busy: false,
            has_results: false,
            merged: false,
            title: String::new(),
            raw_details: None,
            raw_summary: None,
            details: Vec::new(),
            summary_rows: Vec::new(),
            total: (Money::ZERO, Money::ZERO),
            rows: Vec::new(),
            filters: default_filters(),
            from: empty_date(),
            to: empty_date(),
            sort_key: String::new(),
            sort_direction: SortDirection::None,
        }
    }

    pub(super) fn reset(&mut self) {
        *self = Self::new();
    }

    pub(super) fn reset_filters(&mut self) {
        self.filters = default_filters();
        self.from = empty_date();
        self.to = empty_date();
        self.sort_key.clear();
        self.sort_direction = SortDirection::None;
    }

    pub(super) fn clear_results(&mut self) {
        self.has_results = false;
        self.merged = false;
        self.title.clear();
        self.raw_details = None;
        self.raw_summary = None;
        self.details.clear();
        self.summary_rows.clear();
        self.total = (Money::ZERO, Money::ZERO);
        self.rows.clear();
        self.reset_filters();
    }
}

pub(super) fn lock_state(state: &Mutex<AppState>) -> MutexGuard<'_, AppState> {
    state
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
