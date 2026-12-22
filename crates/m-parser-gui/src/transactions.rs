//! Transaction filtering, sorting, and UI model updates.
//!
//! Filters combine receipt, details, status, amount queries, and a completion-date range.
//! Results keep the active sort order and totals shown by the transactions view.

use std::cmp::Ordering;

use m_parser::{AmountFilter, Money};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use crate::category::Category;
use crate::model::AppState;
use crate::{DateFilter, Filters, MainWindow, SortDirection, Transaction, TransactionsData};

pub(super) fn matching_indices(current: &AppState) -> (bool, Vec<usize>) {
    let filters = &current.filters;
    let receipt = filters.receipt.as_str().trim().to_lowercase();
    let details = filters.details.as_str().trim().to_lowercase();
    let status = filters.status.as_str().trim().to_lowercase();
    let category = filters.category.as_str();
    let paid_in_filter = AmountFilter::parse(filters.paid_in.as_str());
    let paid_out_filter = AmountFilter::parse(filters.paid_out.as_str()).map(AmountFilter::abs);
    let balance_filter = AmountFilter::parse(filters.balance.as_str());
    let from_bound = valid_date(&current.from).then(|| format_date(&current.from));
    let to_bound = valid_date(&current.to).then(|| format_date(&current.to));

    let filtering = !receipt.is_empty()
        || !details.is_empty()
        || !status.is_empty()
        || !category.is_empty()
        || !filters.paid_in.as_str().trim().is_empty()
        || !filters.paid_out.as_str().trim().is_empty()
        || !filters.balance.as_str().trim().is_empty()
        || current.from.set
        || current.to.set;

    let mut matched: Vec<usize> = current
        .rows
        .iter()
        .enumerate()
        .filter_map(|(index, row)| {
            if !category.is_empty() && row.category.label() != category {
                return None;
            }
            if !receipt.is_empty() && !row.receipt.to_lowercase().contains(&receipt) {
                return None;
            }
            if !details.is_empty() && !row.details.to_lowercase().contains(&details) {
                return None;
            }
            if !status.is_empty() && !row.status.to_lowercase().contains(&status) {
                return None;
            }
            if let Some(filter) = &paid_in_filter
                && !filter.matches(&row.paid_in)
            {
                return None;
            }
            if let Some(filter) = &paid_out_filter
                && !filter.matches(&row.paid_out)
            {
                return None;
            }
            if let Some(filter) = &balance_filter
                && !filter.matches(&row.balance)
            {
                return None;
            }
            if !completion_date_matches(&row.time, from_bound.as_deref(), to_bound.as_deref()) {
                return None;
            }
            Some(index)
        })
        .collect();

    let sort_key = current.sort_key.as_str();
    let descending = current.sort_direction == SortDirection::Descending;
    if current.sort_direction != SortDirection::None && !sort_key.is_empty() {
        matched.sort_by(|&left_index, &right_index| {
            let left = &current.rows[left_index];
            let right = &current.rows[right_index];
            let ordering = match sort_key {
                "receiptNo" => left.receipt.cmp(&right.receipt),
                "completionTime" => left.time.cmp(&right.time),
                "details" => left.details.cmp(&right.details),
                "status" => left.status.cmp(&right.status),
                "paidIn" => left.paid_in.cmp(&right.paid_in),
                "paidOut" => left.paid_out.cmp(&right.paid_out),
                "balance" => left.balance.cmp(&right.balance),
                _ => Ordering::Equal,
            };
            if descending {
                ordering.reverse()
            } else {
                ordering
            }
        });
    }

    (filtering, matched)
}

pub(super) fn refresh_transactions(ui: &MainWindow, current: &AppState) {
    let (filtering, matched) = matching_indices(current);

    let mut total_paid_in = Money::ZERO;
    let mut total_paid_out = Money::ZERO;
    for &index in &matched {
        let row = &current.rows[index];
        if let Some(total) = total_paid_in.checked_add(&row.paid_in) {
            total_paid_in = total;
        }
        if let Some(total) = total_paid_out.checked_add(&row.paid_out) {
            total_paid_out = total;
        }
    }

    let total_count = current.rows.len();
    let total_label = format!(
        "{total_count} {}",
        if total_count == 1 {
            "transaction"
        } else {
            "transactions"
        }
    );
    let count_label = if filtering {
        format!("{} of {total_label}", matched.len())
    } else {
        total_label
    };

    let mut earliest: Option<DateFilter> = None;
    let mut latest: Option<DateFilter> = None;
    for row in &current.rows {
        let Some(date) = parse_completion_date(&row.time) else {
            continue;
        };
        if earliest
            .as_ref()
            .is_none_or(|bound| date_key(&date) < date_key(bound))
        {
            earliest = Some(date.clone());
        }
        if latest
            .as_ref()
            .is_none_or(|bound| date_key(&date) > date_key(bound))
        {
            latest = Some(date);
        }
    }

    let rows: Vec<Transaction> = matched
        .iter()
        .map(|&index| current.rows[index].to_ui())
        .collect();

    // Offer only the categories that occur in the loaded statements.
    let categories: Vec<SharedString> = Category::ALL
        .into_iter()
        .filter(|&category| current.rows.iter().any(|row| row.category == category))
        .map(|category| category.label().into())
        .collect();

    let data = ui.global::<TransactionsData>();
    data.set_categories(ModelRc::new(VecModel::from(categories)));
    data.set_rows(ModelRc::new(VecModel::from(rows)));
    data.set_total_paid_in(total_paid_in.to_string().into());
    data.set_total_paid_out(total_paid_out.to_string().into());
    data.set_count_label(count_label.into());
    data.set_filtering(filtering);
    data.set_earliest(earliest.unwrap_or_else(empty_date));
    data.set_latest(latest.unwrap_or_else(empty_date));
}

pub(super) fn default_filters() -> Filters {
    Filters {
        receipt: "".into(),
        details: "".into(),
        status: "".into(),
        category: "".into(),
        paid_in: "".into(),
        paid_out: "".into(),
        balance: "".into(),
    }
}

pub(super) fn empty_date() -> DateFilter {
    DateFilter {
        set: false,
        year: 0,
        month: 0,
        day: 0,
    }
}

pub(super) fn parse_completion_date(value: &str) -> Option<DateFilter> {
    let (date, _) = value.split_once(' ')?;
    let mut date_parts = date.split('-');
    let year = date_parts.next()?.parse::<i32>().ok()?;
    let month = date_parts.next()?.parse::<i32>().ok()?;
    let day = date_parts.next()?.parse::<i32>().ok()?;
    let parsed = DateFilter {
        set: true,
        year,
        month,
        day,
    };
    (date_parts.next().is_none() && valid_date(&parsed)).then_some(parsed)
}

pub(super) fn valid_date(date: &DateFilter) -> bool {
    if !date.set || date.year <= 0 || !(1..=12).contains(&date.month) {
        return false;
    }
    let days = match date.month {
        2 if (date.year % 4 == 0 && date.year % 100 != 0) || date.year % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    (1..=days).contains(&date.day)
}

pub(super) fn normalize_date(
    value: DateFilter,
    min: &DateFilter,
    max: &DateFilter,
    fallback: &DateFilter,
) -> DateFilter {
    if !value.set {
        empty_date()
    } else if valid_date(&value)
        && (!valid_date(min) || date_key(&value) >= date_key(min))
        && (!valid_date(max) || date_key(&value) <= date_key(max))
    {
        value
    } else if valid_date(fallback) {
        fallback.clone()
    } else {
        empty_date()
    }
}

pub(super) fn date_key(value: &DateFilter) -> (i32, i32, i32) {
    (value.year, value.month, value.day)
}

pub(super) fn format_date(value: &DateFilter) -> String {
    format!("{:04}-{:02}-{:02}", value.year, value.month, value.day)
}

pub(super) fn completion_date_matches(value: &str, from: Option<&str>, to: Option<&str>) -> bool {
    if from.is_none() && to.is_none() {
        return true;
    }
    let Some(date) = value.get(..10) else {
        return false;
    };
    from.is_none_or(|bound| date >= bound) && to.is_none_or(|bound| date <= bound)
}

pub(super) fn status_tone(status: &str) -> &'static str {
    let status = status.to_ascii_lowercase();
    if status.contains("completed") || status.contains("success") {
        "success"
    } else if status.contains("fail")
        || status.contains("declin")
        || status.contains("cancel")
        || status.contains("reject")
    {
        "destructive"
    } else {
        "neutral"
    }
}

pub(super) fn format_file_size(bytes: u64) -> String {
    const UNITS: [&str; 9] = ["B", "KB", "MB", "GB", "TB", "PB", "EB", "ZB", "YB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{:.0} {}", value, UNITS[unit])
    } else if value < 10.0 {
        format!("{:.1} {}", value, UNITS[unit])
    } else {
        format!("{:.0} {}", value, UNITS[unit])
    }
}
