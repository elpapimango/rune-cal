use jiff::civil::{Date, date};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan};
use rune::{Env, Mods, Runtime, WheelEvent};
use rune_cal::{State, view};
use rune_cal_core::fake::FakeProvider;
use rune_cal_core::layout::{Offscreen, anchored_scroll, RESOLUTIONS, RowSpec, day_minutes, layout_day, zoom_in, zoom_out};
use rune_cal_core::model::{Event, EventTime};
use rune_cal_core::provider::EventProvider;
use rune_cal_core::weeks::{FirstDay, WeekNumbering};

fn tz() -> TimeZone {
    TimeZone::get("America/Chicago").unwrap()
}
fn today() -> Date {
    date(2026, 12, 21)
}
fn at(d: Date, h: i8, m: i8) -> Timestamp {
    d.at(h, m, 0, 0).to_zoned(tz()).unwrap().timestamp()
}
fn events_on(d: Date) -> Vec<Event> {
    let p = FakeProvider::new(today(), tz());
    let a = at(d, 0, 0);
    let b = at(d.checked_add(1.day()).unwrap(), 0, 0);
    p.events_in(a, b)
}
fn timed(events: &[Event]) -> Vec<Event> {
    events.iter().filter(|e| matches!(e.start, EventTime::Timed(_))).cloned().collect()
}
fn rows(res: u32) -> RowSpec {
    RowSpec { resolution_min: res, start_min: 0, end_min: 24 * 60 }
}
fn title_pos(events: &[Event], placed: &[rune_cal_core::layout::Placed], title: &str) -> rune_cal_core::layout::Placed {
    placed.iter().find(|p| events[p.event_index].title == title).unwrap().clone()
}

#[test]
fn layout_four_overlapping_events_get_four_columns() {
    let ev = timed(&events_on(today()));
    let placed = layout_day(&ev, today(), &tz(), rows(30));
    let four: Vec<_> = ["Lunch", "Inbox triage", "Design review", "Team lunch chat"]
        .iter()
        .map(|t| title_pos(&ev, &placed, t))
        .collect();
    let cols: std::collections::HashSet<usize> = four.iter().map(|p| p.col).collect();
    assert_eq!(cols.len(), 4, "distinct columns");
    assert!(four.iter().all(|p| p.cols >= 4));
}

#[test]
fn layout_zero_length_event_has_minimum_height() {
    let ev = timed(&events_on(today()));
    let placed = layout_day(&ev, today(), &tz(), rows(30));
    assert!(title_pos(&ev, &placed, "Submit report").height_min >= 15);
}

#[test]
fn layout_event_crossing_midnight_is_clipped_to_each_day() {
    let ev: Vec<Event> = timed(&events_on(today())).into_iter().filter(|e| e.title == "Release window").collect();
    let p = layout_day(&ev, today(), &tz(), rows(30));
    assert_eq!((p[0].top_min, p[0].height_min), (23 * 60 + 30, 30));
    let next = today().checked_add(1.day()).unwrap();
    let p = layout_day(&ev, next, &tz(), rows(30));
    assert_eq!((p[0].top_min, p[0].height_min), (0, 30));
}

#[test]
fn layout_event_after_day_end_hour_is_flagged_offscreen_not_dropped() {
    let ev = timed(&events_on(today()));
    let r = RowSpec { resolution_min: 30, start_min: 8 * 60, end_min: 18 * 60 };
    let placed = layout_day(&ev, today(), &tz(), r);
    assert_eq!(placed.len(), ev.len());
    assert_eq!(title_pos(&ev, &placed, "Release window").offscreen, Offscreen::After);
    assert_eq!(title_pos(&ev, &placed, "Lunch").offscreen, Offscreen::No);
}

#[test]
fn dst_spring_forward_day_has_23_hour_rows() {
    assert_eq!(day_minutes(date(2026, 3, 8), &tz()), 23 * 60);
    assert_eq!(day_minutes(date(2026, 11, 1), &tz()), 25 * 60);
    assert_eq!(day_minutes(date(2026, 12, 21), &tz()), 24 * 60);
}

#[test]
fn zoom_steps_walk_5_10_15_20_30_60_and_stop_at_ends() {
    assert_eq!(RESOLUTIONS, [5, 10, 15, 20, 30, 60]);
    assert_eq!(zoom_in(60), 30);
    assert_eq!(zoom_in(30), 20);
    assert_eq!(zoom_in(5), 5);
    assert_eq!(zoom_out(5), 10);
    assert_eq!(zoom_out(60), 60);
}

fn state(selected: Date, first: FirstDay) -> State {
    let mut s = State::fake(today(), at(today(), 10, 7), tz());
    s.selected = selected;
    s.settings.show_weekends = true;
    s.settings.first_day = first;
    s.settings.numbering = if first == FirstDay::Monday { WeekNumbering::Iso } else { WeekNumbering::Us };
    s
}
fn runtime(s: State) -> Runtime<State> {
    let mut rt = Runtime::new(s, view, (420.0, 720.0), Env { system_dark: true, scale: 1.0 });
    rt.frame(0.0);
    rt
}

#[test]
fn day_tree_has_now_line_only_on_today() {
    assert!(runtime(state(today(), FirstDay::Sunday)).find("now-line").is_some());
    let tomorrow = today().checked_add(1.day()).unwrap();
    assert!(runtime(state(tomorrow, FirstDay::Sunday)).find("now-line").is_none());
}

#[test]
fn week_strip_starts_on_first_day_setting() {
    for (first, expect) in [(FirstDay::Sunday, date(2026, 12, 20)), (FirstDay::Monday, date(2026, 12, 21))] {
        let rt = runtime(state(today(), first));
        let xs: Vec<(Date, f32)> = (0..7)
            .map(|i| {
                let d = expect.checked_add(i.days()).unwrap();
                (d, rt.find(&format!("wk-{d}")).unwrap().0)
            })
            .collect();
        let leftmost = xs.iter().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap().0;
        assert_eq!(leftmost, expect);
    }
}

#[test]
fn date_picker_shows_week_number_column() {
    let mut s = state(today(), FirstDay::Monday);
    s.picker_open = true;
    s.picker_month = date(2026, 12, 1);
    let rt = runtime(s);
    for i in 0..6 {
        assert!(rt.find(&format!("pk-wn-{i}")).is_some(), "week number row {i}");
    }
}

fn ctrl() -> Mods {
    Mods { ctrl: true, cmd: true, ..Mods::default() }
}

#[test]
fn ctrl_wheel_zooms_the_day_timeline_and_a_plain_wheel_does_not() {
    let mut rt = runtime(state(today(), FirstDay::Sunday));
    assert_eq!(rt.state.settings.resolution_min, 30);
    rt.wheel_event(WheelEvent::new(0.0, 60.0).at(200.0, 400.0).mods(Mods::default()));
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.settings.resolution_min, 30, "plain wheel scrolls");
    rt.wheel_event(WheelEvent::new(0.0, 60.0).at(200.0, 400.0).mods(ctrl()));
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.settings.resolution_min, 20, "ctrl + wheel up zooms in");
    rt.wheel_event(WheelEvent::new(0.0, -60.0).at(200.0, 400.0).mods(ctrl()));
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.settings.resolution_min, 30, "ctrl + wheel down zooms out");
}

#[test]
fn zoom_keeps_the_time_under_the_pointer_fixed() {
    // 100 px scrolled, pointer 50 px into the viewport, 1 px a minute zooming to 2 px a minute:
    // the minute under the pointer is (100 + 50) / 1 = 150, which must stay at 50 px.
    assert_eq!(anchored_scroll(100.0, 50.0, 1.0, 2.0), 250.0);
    assert_eq!(anchored_scroll(0.0, 0.0, 1.0, 0.5), 0.0);
}

fn work_week_state(selected: Date) -> State {
    let mut s = State::fake(today(), at(today(), 10, 7), tz());
    s.selected = selected;
    assert!(!s.settings.show_weekends, "the work week is the default");
    s
}

#[test]
fn work_week_strip_shows_monday_to_friday_only() {
    let rt = runtime(work_week_state(today())); // Monday 2026-12-21
    for d in 21..=25 {
        assert!(rt.find(&format!("wk-2026-12-{d}")).is_some(), "day {d}");
    }
    assert!(rt.find("wk-2026-12-20").is_none(), "no Sunday");
    assert!(rt.find("wk-2026-12-26").is_none(), "no Saturday");
}

#[test]
fn work_week_strip_on_a_weekend_shows_the_following_work_week() {
    let rt = runtime(work_week_state(date(2026, 12, 20))); // Sunday
    assert!(rt.find("wk-2026-12-21").is_some());
    assert!(rt.find("wk-2026-12-25").is_some());
    assert!(rt.find("wk-2026-12-20").is_none());
}

#[test]
fn date_picker_hides_weekend_columns_in_the_work_week() {
    let mut s = work_week_state(today());
    s.picker_open = true;
    s.picker_month = date(2026, 12, 1);
    let rt = runtime(s);
    assert!(rt.find("pk-2026-12-23").is_some());
    assert!(rt.find("pk-2026-12-26").is_none(), "Saturday");
    assert!(rt.find("pk-2026-12-27").is_none(), "Sunday");
    assert!(rt.find("pk-wn-0").is_some(), "week numbers stay");
}

fn day_state(selected: Date) -> State {
    let mut s = State::fake(today(), at(today(), 10, 7), tz());
    s.selected = selected;
    s
}

#[test]
fn time_that_has_passed_is_shaded_and_the_future_is_not() {
    let yesterday = today().checked_sub(1.day()).unwrap();
    let tomorrow = today().checked_add(1.day()).unwrap();
    assert!(runtime(day_state(today())).find("past-shade").is_some(), "today up to now");
    assert!(runtime(day_state(yesterday)).find("past-shade").is_some(), "a past day entirely");
    assert!(runtime(day_state(tomorrow)).find("past-shade").is_none(), "a future day not at all");
}

#[test]
fn the_now_line_is_thick() {
    let s = day_state(today());
    let rt = runtime(s);
    // 10:07 on a day starting at 07:00, 30 minutes a row: 187 minutes in, y = 187 * 28 / 30.
    let (x, y) = rt.find("now-line").unwrap();
    assert!(x >= 50.0 && y > 150.0, "the line is placed in the timeline, at {x},{y}");
    assert_eq!(rune_cal::views::day::NOW_LINE_PX, 3.0);
}

#[test]
fn an_event_is_past_once_it_has_ended() {
    use rune_cal::views::day::is_past;
    let now = at(today(), 10, 7);
    let ev = |a, b| Event { start: EventTime::Timed(a), end: EventTime::Timed(b), ..events_on(today())[0].clone() };
    assert!(is_past(&ev(at(today(), 8, 0), at(today(), 9, 0)), now, &tz()));
    assert!(!is_past(&ev(at(today(), 9, 30), at(today(), 11, 0)), now, &tz()), "still running");
    assert!(!is_past(&ev(at(today(), 12, 0), at(today(), 13, 0)), now, &tz()));
}

#[test]
fn the_view_menu_switches_between_work_week_and_full_week() {
    let mut rt = runtime(day_state(today()));
    let press = |rt: &mut Runtime<State>, key: &str| {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
    };
    assert!(!rt.state.settings.show_weekends);
    press(&mut rt, "view-btn");
    press(&mut rt, "view-weekends");
    assert!(rt.state.settings.show_weekends && rt.state.app.show_weekends);
    assert!(rt.find("wk-2026-12-26").is_some(), "Saturday is back in the strip");
}

// ---- Week and Month views -------------------------------------------------------------------

fn view_state(view: rune_cal::ViewKind) -> State {
    let mut s = State::fake(today(), at(today(), 10, 7), tz()); // Monday 2026-12-21
    s.view = view;
    s
}

#[test]
fn month_view_hides_saturday_and_sunday_by_default() {
    let rt = runtime(view_state(rune_cal::ViewKind::Month));
    assert!(rt.find("month-view").is_some());
    assert!(rt.find("mo-2026-12-23").is_some());
    assert!(rt.find("mo-2026-12-26").is_none(), "Saturday");
    assert!(rt.find("mo-2026-12-27").is_none(), "Sunday");
    let mut s = view_state(rune_cal::ViewKind::Month);
    s.settings.show_weekends = true;
    let rt = runtime(s);
    assert!(rt.find("mo-2026-12-26").is_some() && rt.find("mo-2026-12-27").is_some());
}

#[test]
fn week_view_shows_five_columns_by_default_and_seven_with_weekends() {
    let rt = runtime(view_state(rune_cal::ViewKind::Week));
    assert!(rt.find("week-view").is_some());
    for d in 21..=25 {
        assert!(rt.find(&format!("wv-head-2026-12-{d}")).is_some(), "day {d}");
    }
    assert!(rt.find("wv-head-2026-12-26").is_none() && rt.find("wv-head-2026-12-20").is_none());
    let mut s = view_state(rune_cal::ViewKind::Week);
    s.settings.show_weekends = true;
    s.settings.first_day = FirstDay::Monday;
    let rt = runtime(s);
    assert!(rt.find("wv-head-2026-12-26").is_some() && rt.find("wv-head-2026-12-27").is_some());
}

#[test]
fn month_grid_has_six_rows_and_a_week_number_column() {
    let rt = runtime(view_state(rune_cal::ViewKind::Month));
    for i in 0..6 {
        assert!(rt.find(&format!("mo-wn-{i}")).is_some(), "row {i}");
    }
    assert!(rt.find("mo-wn-6").is_none());
}

#[test]
fn month_week_numbers_follow_numbering_setting() {
    use rune_cal::views::month::week_numbers;
    let mut s = view_state(rune_cal::ViewKind::Month);
    s.selected = date(2027, 1, 5);
    s.settings.show_weekends = true;
    s.settings.first_day = FirstDay::Sunday;
    s.settings.numbering = WeekNumbering::Us;
    let us = week_numbers(&s);
    s.settings.numbering = WeekNumbering::Iso;
    let iso = week_numbers(&s);
    assert_eq!(us.len(), 6);
    assert_ne!(us, iso, "the first grid row holds Jan 1 2027: week 1 in the US system, week 52 in ISO");
    assert_eq!(iso[0], 52, "Sunday 27 December 2026 is still in ISO week 52");
    assert_eq!(us[0], 1);
}

#[test]
fn week_view_columns_follow_first_day_setting() {
    let mut s = view_state(rune_cal::ViewKind::Week);
    s.settings.show_weekends = true;
    s.settings.first_day = FirstDay::Sunday;
    let rt = runtime(s);
    assert!(rt.find("wv-head-2026-12-20").is_some() && rt.find("wv-head-2026-12-26").is_some());
    assert!(rt.find("wv-head-2026-12-27").is_none());
    let mut s = view_state(rune_cal::ViewKind::Week);
    s.settings.show_weekends = true;
    s.settings.first_day = FirstDay::Monday;
    let rt = runtime(s);
    assert!(rt.find("wv-head-2026-12-20").is_none() && rt.find("wv-head-2026-12-27").is_some());
}

#[test]
fn week_header_shows_week_n_label() {
    use rune_cal::views::week::week_label;
    let mut s = view_state(rune_cal::ViewKind::Week);
    s.settings.first_day = FirstDay::Monday;
    s.settings.numbering = WeekNumbering::Iso;
    assert_eq!(week_label(&s), "Week 52");
    assert!(runtime(s).find("week-label").is_some());
}

#[test]
fn week_view_shares_zoom_and_visible_range_with_day_view() {
    let mut rt = runtime(view_state(rune_cal::ViewKind::Week));
    assert!(rt.find("row-420").is_some(), "starts at 7 AM like the Day view");
    assert!(rt.find("row-1140").is_none(), "ends at 7 PM");
    assert!(rt.find("day-scroll").is_some());
    let before = rt.state.settings.resolution_min;
    let (x, y) = rt.find("zoom-in").expect("zoom buttons are shared");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    assert_ne!(rt.state.settings.resolution_min, before);
}

#[test]
fn agenda_shows_a_join_button_only_for_events_with_a_meeting_link() {
    let s = view_state(rune_cal::ViewKind::Agenda);
    let (from, to) = s.day_range(today());
    let events = s.provider.events_in(from, to);
    let with = events.iter().find(|e| e.meeting_link.is_some()).expect("sample data has a meeting");
    let without = events.iter().find(|e| e.meeting_link.is_none()).unwrap();
    let (with_id, without_id) = (with.id.0.clone(), without.id.0.clone());
    let rt = runtime(s);
    assert!(rt.find(&format!("join-{with_id}")).is_some());
    assert!(rt.find(&format!("join-{without_id}")).is_none());
}

#[test]
fn due_reminders_come_from_the_provider_once() {
    let mut s = State::fake(today(), at(today(), 11, 56), tz());
    s.reminders_on = true;
    let first = s.check_reminders(at(today(), 11, 56));
    assert!(first.iter().any(|r| r.event.title == "Lunch"), "Lunch starts at 12:00");
    assert!(s.check_reminders(at(today(), 11, 57)).is_empty(), "not repeated");
}
