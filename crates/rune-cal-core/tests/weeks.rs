use jiff::civil::date;
use rune_cal_core::weeks::{FirstDay, WeekNumbering, is_weekend, month_grid, week_number, week_start, work_week_start};

#[test]
fn iso_week_of_2026_12_21_is_52() {
    assert_eq!(week_number(date(2026, 12, 21), WeekNumbering::Iso, FirstDay::Monday), 52);
}
#[test]
fn iso_week_of_2026_01_01_is_1() {
    assert_eq!(week_number(date(2026, 1, 1), WeekNumbering::Iso, FirstDay::Monday), 1);
}
#[test]
fn iso_dec_31_2026_is_53() {
    assert_eq!(week_number(date(2026, 12, 31), WeekNumbering::Iso, FirstDay::Monday), 53);
}
#[test]
fn us_week_of_2026_01_01_is_1() {
    assert_eq!(week_number(date(2026, 1, 1), WeekNumbering::Us, FirstDay::Sunday), 1);
}
#[test]
fn us_dec_31_2026_is_1_because_its_week_holds_2027_01_01() {
    assert_eq!(week_number(date(2026, 12, 31), WeekNumbering::Us, FirstDay::Sunday), 1);
}
#[test]
fn week_start_sunday_of_2026_12_21_is_2026_12_20() {
    assert_eq!(week_start(date(2026, 12, 21), FirstDay::Sunday), date(2026, 12, 20));
}
#[test]
fn week_start_monday_of_2026_12_20_is_2026_12_14() {
    assert_eq!(week_start(date(2026, 12, 20), FirstDay::Monday), date(2026, 12, 14));
}
#[test]
fn month_grid_is_six_rows_of_seven_starting_on_the_first_day() {
    let g = month_grid(date(2026, 12, 1), FirstDay::Monday);
    assert_eq!(g.len(), 6);
    assert_eq!(g[0][0], date(2026, 11, 30));
    assert_eq!(g[5][6], date(2027, 1, 10));
    let g = month_grid(date(2026, 12, 1), FirstDay::Sunday);
    assert_eq!(g[0][0], date(2026, 11, 29));
}

#[test]
fn work_week_starts_on_monday_and_weekends_roll_forward() {
    assert_eq!(work_week_start(date(2026, 12, 23)), date(2026, 12, 21)); // Wednesday
    assert_eq!(work_week_start(date(2026, 12, 21)), date(2026, 12, 21)); // Monday
    assert_eq!(work_week_start(date(2026, 12, 25)), date(2026, 12, 21)); // Friday
    assert_eq!(work_week_start(date(2026, 12, 26)), date(2026, 12, 28)); // Saturday
    assert_eq!(work_week_start(date(2026, 12, 20)), date(2026, 12, 21)); // Sunday
}

#[test]
fn weekends_are_saturday_and_sunday() {
    assert!(is_weekend(date(2026, 12, 20)) && is_weekend(date(2026, 12, 26)));
    assert!(!is_weekend(date(2026, 12, 21)) && !is_weekend(date(2026, 12, 25)));
}
