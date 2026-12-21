use jiff::civil::date;
use jiff::tz::TimeZone;
use rune::{Env, Runtime};
use rune_cal::{State, view};
use rune_cal_core::settings::{CloseAction, FocusLoss, Settings, ThemeChoice};
use rune_cal_core::weeks::{FirstDay, WeekNumbering};

fn state(path: Option<std::path::PathBuf>) -> State {
    let tz = TimeZone::get("America/Chicago").unwrap();
    let today = date(2026, 12, 21);
    let now = today.at(10, 7, 0, 0).to_zoned(tz.clone()).unwrap().timestamp();
    let mut s = State::fake(today, now, tz);
    s.settings_path = path;
    s
}

fn runtime(s: State) -> Runtime<State> {
    let mut rt = Runtime::new(s, view, (420.0, 1800.0), Env { system_dark: true, scale: 1.0 });
    rt.frame(1.0 / 60.0);
    rt
}

fn press(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no element {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
}

#[test]
fn the_more_menu_opens_settings_and_settings_go_back() {
    let mut rt = runtime(state(None));
    assert!(rt.find("menu-settings").is_none());
    press(&mut rt, "menu");
    assert!(rt.find("menu-minimize").is_some() && rt.find("menu-quit").is_some());
    press(&mut rt, "menu-settings");
    assert!(rt.find("settings-view").is_some());
    assert!(rt.find("menu-quit").is_none(), "the menu closes");
    press(&mut rt, "settings-back");
    assert!(rt.find("settings-view").is_none());
}

#[test]
fn choosing_options_changes_the_app_and_view_settings_and_saves_them() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    let mut st = state(Some(path.clone()));
    st.settings_open = true;
    let mut rt = runtime(st);
    press(&mut rt, "set-theme-dark");
    press(&mut rt, "set-focus-minimize");
    press(&mut rt, "set-close-quit");
    press(&mut rt, "set-weekends");
    press(&mut rt, "set-first-monday");
    assert_eq!(rt.state.app.theme, ThemeChoice::Dark);
    assert_eq!(rt.state.app.focus_loss, FocusLoss::Minimize);
    assert_eq!(rt.state.app.close_action, CloseAction::Quit);
    assert!(rt.state.settings.show_weekends, "the view follows");
    assert_eq!(rt.state.settings.first_day, FirstDay::Monday);
    assert_eq!(rt.state.app.week_numbering, WeekNumbering::Iso, "ISO goes with Monday");
    let saved = Settings::load(&path);
    assert_eq!(saved, rt.state.app, "every change is written to disk");
}

#[test]
fn escape_closes_the_menu_and_settings_before_it_minimizes() {
    let mut s = state(None);
    s.settings_open = true;
    s.menu_open = true;
    assert!(!s.escape(), "first Escape only closes what is open");
    assert!(!s.settings_open && !s.menu_open);
    assert!(s.escape(), "with nothing open, Escape asks to minimize");
}

#[test]
fn clicking_outside_an_open_menu_closes_it() {
    let mut s = state(None);
    s.menu_open = true;
    let mut rt = runtime(s);
    assert!(rt.find("more-menu").is_some());
    rt.pointer_down(60.0, 600.0); // empty part of the window, away from the menu
    rt.pointer_up(60.0, 600.0);
    rt.frame(1.0 / 60.0);
    assert!(!rt.state.menu_open, "a click outside dismisses the menu");
}

#[test]
fn clicking_a_menu_item_still_works_with_the_scrim_behind() {
    let mut s = state(None);
    s.menu_open = true;
    let mut rt = runtime(s);
    press(&mut rt, "menu-settings");
    assert!(rt.state.settings_open);
}

#[test]
fn reminder_settings_change_the_saved_mode_and_times() {
    use rune_cal_core::settings::ReminderMode;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    let mut s = state(Some(path.clone()));
    s.settings_open = true;
    // A tall window, so the card at the end of the list is on screen.
    let mut rt = Runtime::new(s, view, (420.0, 1800.0), Env { system_dark: true, scale: 1.0 });
    rt.frame(1.0 / 60.0);
    press(&mut rt, "set-rem-mine");
    press(&mut rt, "set-rem-15");
    press(&mut rt, "set-rem-at-start");
    let a = &rt.state.app;
    assert_eq!((a.reminder_mode, a.reminder_rules.before_min.clone(), a.reminder_rules.at_start), (ReminderMode::Mine, vec![15], false));
    assert_eq!(rune_cal_core::settings::Settings::load(&path).reminder_mode, ReminderMode::Mine, "saved");
}

#[test]
fn the_teams_zoom_switch_changes_the_setting() {
    let mut s = state(None);
    s.settings_open = true;
    let mut rt = Runtime::new(s, view, (420.0, 1800.0), Env { system_dark: true, scale: 1.0 });
    rt.frame(1.0 / 60.0);
    assert!(rt.state.app.open_teams_zoom_in_app);
    press(&mut rt, "set-teams-zoom");
    assert!(!rt.state.app.open_teams_zoom_in_app);
}

#[test]
fn settings_scroll_so_the_last_row_is_reachable_in_a_short_window() {
    let mut s = state(None);
    s.settings_open = true;
    let mut rt = Runtime::new(s, view, (420.0, 600.0), Env { system_dark: true, scale: 1.0 });
    rt.frame(1.0 / 60.0);
    for _ in 0..40 {
        rt.wheel_event(rune::WheelEvent::new(0.0, -120.0).at(200.0, 400.0));
        rt.frame(1.0 / 60.0);
    }
    for _ in 0..120 {
        rt.frame(1.0 / 60.0);
    }
    let (_, y) = rt.find("set-rem-at-start").expect("the last row");
    assert!(y < 600.0, "the last row is still below the window, at {y}");
    press(&mut rt, "set-rem-at-start");
    assert!(!rt.state.app.reminder_rules.at_start);
}

#[test]
fn a_long_calendar_list_scrolls_in_a_short_window() {
    let mut s = state(None);
    s.sources_open = true;
    s.sources.source = (0..20)
        .map(|i| rune_cal_core::sources::StoredSource { id: format!("s{i}"), name: format!("Calendar {i}"), kind: "ical".into(), poll_minutes: None, enabled: true, visible: true, color: Some(0x2F7AE5) })
        .collect();
    let mut rt = Runtime::new(s, view, (420.0, 600.0), Env { system_dark: true, scale: 1.0 });
    rt.frame(1.0 / 60.0);
    for _ in 0..80 {
        rt.wheel_event(rune::WheelEvent::new(0.0, -120.0).at(200.0, 400.0));
        rt.frame(1.0 / 60.0);
    }
    for _ in 0..120 {
        rt.frame(1.0 / 60.0);
    }
    let (_, y) = rt.find("src-vis-s19").expect("the last calendar");
    assert!(y < 600.0, "the last calendar is still below the window, at {y}");
}

#[test]
fn closing_on_focus_loss_can_be_chosen_and_is_saved() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    let mut s = state(Some(path.clone()));
    s.settings_open = true;
    let mut rt = runtime(s);
    press(&mut rt, "set-focus-close");
    assert_eq!(rt.state.app.focus_loss, FocusLoss::Close);
    assert_eq!(Settings::load(&path).focus_loss, FocusLoss::Close);
}

#[test]
fn colour_and_proxy_choices_are_applied_and_saved() {
    use rune_cal_core::model::Busy;
    use rune_cal_core::settings::{ColorBy, ProxyMode};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    let mut s = state(Some(path.clone()));
    s.settings_open = true;
    let day = s.day_range(s.selected);
    let free = s.provider.events_in(day.0, day.1).into_iter().find(|e| e.busy == Busy::Free).expect("a free item in the sample");
    assert_eq!(s.event_color(&free), rune_cal::status_color(Busy::Free), "status is the default");
    let mut rt = runtime(s);
    press(&mut rt, "set-color-calendar");
    press(&mut rt, "set-proxy-none");
    assert_eq!(rt.state.event_color(&free), rt.state.color_of(&free.calendar));
    let saved = Settings::load(&path);
    assert_eq!((saved.color_by, saved.proxy), (ColorBy::Calendar, ProxyMode::None));
}

#[test]
fn a_scrollbar_shows_only_when_there_is_more_to_see() {
    for (h, expected) in [(600.0, true), (2400.0, false)] {
        let mut s = state(None);
        s.settings_open = true;
        let mut rt = Runtime::new(s, view, (420.0, h), Env { system_dark: true, scale: 1.0 });
        for _ in 0..5 {
            rt.frame(1.0 / 60.0);
        }
        assert_eq!(rt.find("settings-scrollbar").is_some(), expected, "window height {h}");
        assert!(rt.find("app-version").is_some());
    }
}

#[test]
fn the_text_weight_can_be_chosen() {
    let mut st = state(None);
    st.settings_open = true;
    let mut rt = runtime(st);
    press(&mut rt, "set-weight-regular");
    assert_eq!(rt.state.app.text_weight, rune_cal_core::settings::TextWeight::Regular);
    press(&mut rt, "set-weight-thin");
    assert_eq!(rt.state.app.text_weight, rune_cal_core::settings::TextWeight::Thin);
}
