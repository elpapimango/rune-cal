//! First day of the week, week numbers and month grids.

use jiff::ToSpan;
use jiff::civil::Date;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FirstDay {
    Sunday,
    Monday,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WeekNumbering {
    /// ISO 8601: weeks start on Monday, week 1 holds the year's first Thursday.
    Iso,
    /// Week 1 is the week containing January 1; weeks start on the first day setting.
    Us,
}

/// ISO when Monday is the first day, US when Sunday (the spec's default pairing).
pub fn default_numbering(first: FirstDay) -> WeekNumbering {
    match first {
        FirstDay::Monday => WeekNumbering::Iso,
        FirstDay::Sunday => WeekNumbering::Us,
    }
}

pub fn week_start(d: Date, first: FirstDay) -> Date {
    let back = match first {
        FirstDay::Sunday => d.weekday().to_sunday_zero_offset(),
        FirstDay::Monday => d.weekday().to_monday_zero_offset(),
    };
    d.checked_sub(i64::from(back).days()).unwrap()
}

pub fn week_number(d: Date, numbering: WeekNumbering, first: FirstDay) -> u8 {
    match numbering {
        WeekNumbering::Iso => d.iso_week_date().week() as u8,
        WeekNumbering::Us => {
            let ws = week_start(d, first);
            let we = ws.checked_add(6.days()).unwrap();
            if ws.year() != we.year() {
                return 1;
            }
            let week1 = week_start(Date::new(ws.year(), 1, 1).unwrap(), first);
            (ws.since(week1).unwrap().get_days() / 7 + 1) as u8
        }
    }
}

/// Six rows of seven days covering the month that contains `month_first`.
pub fn month_grid(month_first: Date, first: FirstDay) -> Vec<[Date; 7]> {
    let start = week_start(month_first.first_of_month(), first);
    (0..6)
        .map(|r| std::array::from_fn(|c| start.checked_add((r * 7 + c as i64).days()).unwrap()))
        .collect()
}

pub fn is_weekend(d: Date) -> bool {
    matches!(d.weekday(), jiff::civil::Weekday::Saturday | jiff::civil::Weekday::Sunday)
}

/// The Monday of `d`'s work week; a Saturday or Sunday belongs to the work week that follows.
pub fn work_week_start(d: Date) -> Date {
    let monday = week_start(d, FirstDay::Monday);
    if is_weekend(d) { monday.checked_add(7.days()).unwrap() } else { monday }
}
