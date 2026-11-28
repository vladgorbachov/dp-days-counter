//! Local-timezone calendar helpers. Storage keys are `YYYY-MM-DD`.

use crate::storage::DpDays;
use chrono::{Datelike, Local, NaiveDate};

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

const MONTHS_SHORT: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

#[derive(Clone, Debug)]
pub struct Cell {
    pub day: i32,
    pub hours: i32,
    pub logged: bool,
    pub today: bool,
    pub empty: bool,
    pub key: String,
}

pub fn today() -> NaiveDate {
    Local::now().date_naive()
}

pub fn format_key(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
}

pub fn parse_key(key: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(key, "%Y-%m-%d").ok()
}

pub fn month_name(month: u32) -> &'static str {
    MONTHS
        .get(month.saturating_sub(1) as usize)
        .copied()
        .unwrap_or("")
}

pub fn display_date(date: NaiveDate) -> String {
    format!(
        "{} {} {}",
        date.day(),
        MONTHS_SHORT.get(date.month0() as usize).copied().unwrap_or(""),
        date.year()
    )
}

pub fn weekday_long(date: NaiveDate) -> String {
    date.format("%A").to_string()
}

/// Monday = 0 … Sunday = 6.
pub fn monday_index(date: NaiveDate) -> u32 {
    date.weekday().num_days_from_monday()
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    let first = NaiveDate::from_ymd_opt(year, month, 1).expect("valid month");
    if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    }
    .expect("valid next month")
    .signed_duration_since(first)
    .num_days() as u32
}

pub fn shift_month(year: i32, month: u32, delta: i32) -> (i32, u32) {
    let mut y = year;
    let mut m = month as i32 + delta;
    while m < 1 {
        m += 12;
        y -= 1;
    }
    while m > 12 {
        m -= 12;
        y += 1;
    }
    (y, m as u32)
}

pub fn month_grid(year: i32, month: u32, today: NaiveDate, days: &DpDays) -> Vec<Cell> {
    let first = NaiveDate::from_ymd_opt(year, month, 1).expect("valid month");
    let lead = monday_index(first) as usize;
    let count = days_in_month(year, month) as i32;
    let mut cells = Vec::with_capacity(42);
    for _ in 0..lead {
        cells.push(empty_cell());
    }
    for day in 1..=count {
        let date = NaiveDate::from_ymd_opt(year, month, day as u32).expect("valid day");
        let key = format_key(date);
        let hours = days.get(&key).copied().unwrap_or(0);
        cells.push(Cell {
            day,
            hours,
            logged: hours > 0,
            today: date == today,
            empty: false,
            key,
        });
    }
    while cells.len() < 42 {
        cells.push(empty_cell());
    }
    cells
}

fn empty_cell() -> Cell {
    Cell {
        day: 0,
        hours: 0,
        logged: false,
        today: false,
        empty: true,
        key: String::new(),
    }
}

pub fn month_totals(year: i32, month: u32, days: &DpDays) -> (i32, i32) {
    let mut hours_sum = 0;
    let mut day_count = 0;
    for (key, hours) in days {
        if *hours <= 0 {
            continue;
        }
        let Some(date) = parse_key(key) else {
            continue;
        };
        if date.year() == year && date.month() == month {
            hours_sum += hours;
            day_count += 1;
        }
    }
    (hours_sum, day_count)
}

pub fn range_totals(start: NaiveDate, end: NaiveDate, days: &DpDays) -> (i32, i32) {
    let (from, to) = if start <= end { (start, end) } else { (end, start) };
    let mut hours_sum = 0;
    let mut day_count = 0;
    let mut cursor = from;
    while cursor <= to {
        if let Some(hours) = days.get(&format_key(cursor)) {
            if *hours > 0 {
                hours_sum += hours;
                day_count += 1;
            }
        }
        cursor = cursor.succ_opt().unwrap_or(cursor);
        if cursor == from {
            break;
        }
    }
    (day_count, hours_sum)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::DpDays;

    #[test]
    fn monday_first_grid_november_2026() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 28).unwrap();
        let cells = month_grid(2026, 11, today, &DpDays::new());
        assert_eq!(cells.len(), 42);
        assert!(cells[0].empty);
        assert_eq!(cells[6].day, 1); // Sunday 1 Nov 2026
        assert_eq!(cells[33].day, 28);
        assert!(cells[33].today);
    }

    #[test]
    fn range_counts_logged_days_only() {
        let mut days = DpDays::new();
        days.insert("2026-11-03".into(), 12);
        days.insert("2026-11-04".into(), 8);
        days.insert("2026-11-10".into(), 12);
        let start = NaiveDate::from_ymd_opt(2026, 11, 3).unwrap();
        let end = NaiveDate::from_ymd_opt(2026, 11, 18).unwrap();
        let (n, hours) = range_totals(start, end, &days);
        assert_eq!(n, 3);
        assert_eq!(hours, 32);
    }
}
