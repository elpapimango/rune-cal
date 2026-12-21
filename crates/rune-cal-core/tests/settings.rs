#![allow(clippy::field_reassign_with_default)]
use rune_cal_core::settings::{CloseAction, FocusLoss, Settings, ThemeChoice};
use rune_cal_core::weeks::{FirstDay, WeekNumbering};
use std::time::Duration;

#[test]
fn defaults_match_the_spec() {
    let s = Settings::default();
    assert!(!s.show_weekends);
    assert_eq!(s.poll_default, Some(Duration::from_secs(15 * 60)));
    assert_eq!(s.focus_loss, FocusLoss::Stay);
    assert_eq!(s.close_action, CloseAction::Minimize);
    assert_eq!(s.theme, ThemeChoice::System);
    assert_eq!(s.resolution_min, 30);
    assert_eq!((s.day_start_hour, s.day_end_hour), (7, 19));
    assert_eq!(Settings::default_for_first_day(FirstDay::Monday), WeekNumbering::Iso);
    assert_eq!(Settings::default_for_first_day(FirstDay::Sunday), WeekNumbering::Us);
}

#[test]
fn roundtrip_through_toml() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    let mut s = Settings::default();
    s.theme = ThemeChoice::Dark;
    s.first_day = FirstDay::Monday;
    s.week_numbering = WeekNumbering::Iso;
    s.poll_default = None;
    s.focus_loss = FocusLoss::Minimize;
    s.close_action = CloseAction::Quit;
    s.resolution_min = 10;
    s.day_start_hour = 8;
    s.day_end_hour = 17;
    s.all_day_hours = true;
    s.show_weekends = true;
    s.start_with_windows = true;
    s.always_on_top = false;
    s.save(&path).unwrap();
    assert_eq!(Settings::load(&path), s);
}

#[test]
fn missing_file_gives_defaults_and_partial_file_fills_the_rest() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    assert_eq!(Settings::load(&path), Settings::default());
    std::fs::write(&path, "theme = \"dark\"\n").unwrap();
    let s = Settings::load(&path);
    assert_eq!(s.theme, ThemeChoice::Dark);
    assert_eq!(s.resolution_min, 30);
}

#[test]
fn unknown_or_corrupt_file_falls_back_to_defaults_and_keeps_a_backup() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    std::fs::write(&path, "this is [not toml").unwrap();
    assert_eq!(Settings::load(&path), Settings::default());
    let backup = dir.path().join("settings.toml.bad");
    assert_eq!(std::fs::read_to_string(backup).unwrap(), "this is [not toml");
    // an unknown enum value is corrupt too
    std::fs::write(&path, "theme = \"purple\"\n").unwrap();
    assert_eq!(Settings::load(&path), Settings::default());
}

#[test]
fn invalid_values_are_clamped() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    std::fs::write(&path, "resolution_min = 7\nday_start_hour = 30\nday_end_hour = 2\npoll_minutes = 0\n").unwrap();
    let s = Settings::load(&path);
    assert_eq!(s.resolution_min, 30);
    assert!(s.day_start_hour <= 23);
    assert!(s.day_end_hour <= 24 && s.day_start_hour < s.day_end_hour);
    assert_eq!(s.poll_default, None, "0 minutes means manual refresh");
    std::fs::write(&path, "poll_minutes = 1\n").unwrap();
    assert_eq!(Settings::load(&path).poll_default, Some(Duration::from_secs(5 * 60)), "poll has a 5 minute floor");
}

#[test]
fn reminder_mode_defaults_to_the_calendars_own_and_round_trips() {
    use rune_cal_core::settings::ReminderMode;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    assert_eq!(Settings::default().reminder_mode, ReminderMode::Calendar);
    let mut s = Settings::default();
    s.reminder_mode = ReminderMode::Off;
    s.save(&path).unwrap();
    assert_eq!(Settings::load(&path).reminder_mode, ReminderMode::Off);
    std::fs::write(&path, "poll_minutes = 15\n").unwrap();
    assert_eq!(Settings::load(&path).reminder_mode, ReminderMode::Calendar, "an older file has no mode");
}

#[test]
fn always_on_top_defaults_to_on_and_an_old_file_keeps_it() {
    assert!(Settings::default().always_on_top);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    std::fs::write(&path, "poll_minutes = 10\n").unwrap();
    assert!(Settings::load(&path).always_on_top);
}
