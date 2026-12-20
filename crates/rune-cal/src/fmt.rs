//! Small text formatters shared by the views.

use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan};

/// "10:00 AM"
pub fn clock(ts: Timestamp, tz: &TimeZone) -> String {
    ts.to_zoned(tz.clone()).strftime("%I:%M %p").to_string().trim_start_matches('0').to_string()
}

/// "9 AM"
pub fn hour_label(ts: Timestamp, tz: &TimeZone) -> String {
    ts.to_zoned(tz.clone()).strftime("%I %p").to_string().trim_start_matches('0').to_string()
}

/// "25 mins", "1 hr", "1 hr 30 mins"
pub fn duration(mins: i64) -> String {
    let (h, m) = (mins / 60, mins % 60);
    let hs = if h == 1 { "1 hr".to_string() } else { format!("{h} hrs") };
    let ms = if m == 1 { "1 min".to_string() } else { format!("{m} mins") };
    match (h, m) {
        (0, m) => format!("{m} mins").replace("1 mins", "1 min"),
        (_, 0) => hs,
        _ => format!("{hs} {ms}"),
    }
}

/// "Monday, Dec 21"
pub fn date_title(d: Date) -> String {
    d.strftime("%A, %b %-d").to_string()
}

/// "Tomorrow . Mon, December 21", "Today . ...", or just the date.
pub fn agenda_heading(d: Date, today: Date) -> String {
    let base = d.strftime("%a, %B %-d").to_string();
    if d == today {
        format!("Today \u{b7} {base}")
    } else if d == today.checked_add(1.day()).unwrap() {
        format!("Tomorrow \u{b7} {base}")
    } else {
        base
    }
}

/// "S", "M", ...
pub fn weekday_initial(d: Date) -> String {
    d.strftime("%a").to_string().chars().take(1).collect()
}
