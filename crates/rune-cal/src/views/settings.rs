//! The settings screen: grouped cards; each setting is a label over a segmented control that
//! fills the width, or a switch row.

use rune::tok::{radius, space};
use crate::theme::type_;
use rune::{Color, El, col, el, row, text};
use rune_cal_core::settings::{CloseAction, ColorBy, FocusLoss, ProxyMode, ReminderMode, Settings, TextWeight, ThemeChoice};
use rune_cal_core::model::Busy;
use rune_cal_core::weeks::{FirstDay, default_numbering};
use std::time::Duration;

use crate::State;
use crate::theme::Tokens;

type Setter = fn(&mut Settings);

/// One segment of a segmented control; all segments of a control share the width equally.
fn segment(t: &Tokens, key: &'static str, label: &'static str, selected: bool, set: Setter) -> El {
    el().key(key)
        .role("button")
        .label(label)
        .checked(selected)
        .focusable(true)
        .grow(1.0)
        .min_w(0.0)
        .h(30.0)
        .center()
        .radius(radius::SM)
        .fill(if selected { t.accent } else { Color::TRANSPARENT })
        .hover(if selected { t.accent } else { t.hover })
        .on_press(move |s: &mut State| s.update_app(set))
        .child(text(label).font(type_::label()).color(if selected { Color::WHITE } else { t.text }).a11y_hidden())
}

/// A labelled segmented control.
fn segmented(t: &Tokens, title: &'static str, segments: Vec<El>) -> El {
    col()
        .w_full()
        .gap(space::S1)
        .child(text(title).font(type_::label()).color(t.muted))
        .child(row().w_full().padding(2.0).gap(2.0).radius(radius::MD).fill(t.bg.mix(Color::BLACK, 0.0)).border(1.0, t.border).children(segments))
}

/// A title and short description on the left, an on/off switch on the right.
fn switch_row(t: &Tokens, key: &'static str, title: &'static str, hint: &'static str, on: bool, set: Setter) -> El {
    let knob = el().size(16.0, 16.0).radius(8.0).fill(Color::WHITE);
    let track = row().w(40.0).h(22.0).px(3.0).center_y().radius(11.0).fill(if on { t.accent } else { t.muted.alpha(0.5) }).child(if on { el().grow(1.0) } else { el().w(0.0) }).child(knob);
    row()
        .key(key)
        .role("switch")
        .label(title)
        .checked(on)
        .focusable(true)
        .w_full()
        .min_h(36.0)
        .center_y()
        .gap(space::S3)
        .radius(radius::SM)
        .hover(t.hover)
        .on_press(move |s: &mut State| s.update_app(set))
        .child(col().grow(1.0).min_w(0.0).child(text(title).font(type_::body()).color(t.text).wrap().a11y_hidden()).child(text(hint).font(type_::label()).color(t.muted).wrap().a11y_hidden()))
        .child(track)
}

/// What the status colours mean.
fn legend(t: &Tokens, by: ColorBy) -> El {
    if by != ColorBy::Status {
        return el();
    }
    let entry = |b: Busy, name: &'static str| {
        row().gap(4.0).center_y().child(el().size(10.0, 10.0).radius(3.0).fill(Color::srgb(crate::status_color(b)))).child(text(name).font(type_::label()).color(t.muted))
    };
    row().w_full().gap(space::S3).child(entry(Busy::Busy, "Busy")).child(entry(Busy::Tentative, "Tentative")).child(entry(Busy::Free, "Free")).child(entry(Busy::OutOfOffice, "Away"))
}

fn card(t: &Tokens, heading: &'static str, children: Vec<El>) -> El {
    col()
        .w_full()
        .gap(space::S1)
        .child(text(heading).font(type_::title()).color(t.text).px(space::S1))
        .child(col().w_full().padding(space::S3).gap(space::S3).radius(radius::MD).fill(t.surface).border(1.0, t.border).children(children))
}

fn minutes(d: Option<Duration>) -> u64 {
    d.map_or(0, |d| d.as_secs() / 60)
}

pub fn settings_view(s: &State, t: &Tokens) -> El {
    let a = &s.app;
    let poll = |key, label, m: u64, set: Setter| segment(t, key, label, minutes(a.poll_default) == m, set);
    let res = |key, label, v: u8, set: Setter| segment(t, key, label, a.resolution_min == v, set);

    let back = el()
        .key("settings-back")
        .role("button")
        .label("Back")
        .focusable(true)
        .h(30.0)
        .px(space::S2)
        .center()
        .radius(radius::SM)
        .hover(t.hover)
        .on_press(|s: &mut State| s.settings_open = false)
        .child(text("< Back").font(type_::body()).color(t.accent).a11y_hidden());

    let list = col()
        .w_full()
        .gap(16.0)
        .px(space::S3)
        .pt(space::S2)
        .pb(24.0)
        .child(card(
            t,
            "Appearance",
            vec![segmented(
                t,
                "Theme",
                vec![
                    segment(t, "set-theme-system", "System", a.theme == ThemeChoice::System, |a| a.theme = ThemeChoice::System),
                    segment(t, "set-theme-light", "Light", a.theme == ThemeChoice::Light, |a| a.theme = ThemeChoice::Light),
                    segment(t, "set-theme-dark", "Dark", a.theme == ThemeChoice::Dark, |a| a.theme = ThemeChoice::Dark),
                ],
            ),
            segmented(
                t,
                "Text weight",
                vec![
                    segment(t, "set-weight-thin", "Thin", a.text_weight == TextWeight::Thin, |a| a.text_weight = TextWeight::Thin),
                    segment(t, "set-weight-light", "Light", a.text_weight == TextWeight::Light, |a| a.text_weight = TextWeight::Light),
                    segment(t, "set-weight-regular", "Regular", a.text_weight == TextWeight::Regular, |a| a.text_weight = TextWeight::Regular),
                ],
            ),
            segmented(
                t,
                "Colour items by",
                vec![
                    segment(t, "set-color-status", "Status", a.color_by == ColorBy::Status, |a| a.color_by = ColorBy::Status),
                    segment(t, "set-color-calendar", "Calendar", a.color_by == ColorBy::Calendar, |a| a.color_by = ColorBy::Calendar),
                ],
            ),
            legend(t, a.color_by)],
        ))
        .child(card(
            t,
            "Week",
            vec![
                segmented(
                    t,
                    "First day of the week",
                    vec![
                        segment(t, "set-first-sunday", "Sunday", a.first_day == FirstDay::Sunday, |a| {
                            a.first_day = FirstDay::Sunday;
                            a.week_numbering = default_numbering(FirstDay::Sunday);
                        }),
                        segment(t, "set-first-monday", "Monday", a.first_day == FirstDay::Monday, |a| {
                            a.first_day = FirstDay::Monday;
                            a.week_numbering = default_numbering(FirstDay::Monday);
                        }),
                    ],
                ),
                switch_row(t, "set-weekends", "Show weekends", "Off shows the work week, Monday to Friday", a.show_weekends, |a| a.show_weekends = !a.show_weekends),
            ],
        ))
        .child(card(
            t,
            "Calendars",
            vec![
                el().key("open-sources")
                    .role("button")
                    .label("Manage calendars")
                    .focusable(true)
                    .w_full()
                    .h(36.0)
                    .px(space::S2)
                    .center_y()
                    .radius(radius::SM)
                    .border(1.0, t.border)
                    .hover(t.hover)
                    .on_press(|s: &mut State| s.sources_open = true)
                    .child(text("Manage calendars  >").font(type_::body()).color(t.text).a11y_hidden()),
                segmented(
                    t,
                    "Proxy",
                    vec![
                        segment(t, "set-proxy-system", "As Windows is set", a.proxy == ProxyMode::System, |a| a.proxy = ProxyMode::System),
                        segment(t, "set-proxy-none", "No proxy", a.proxy == ProxyMode::None, |a| a.proxy = ProxyMode::None),
                    ],
                ),
                segmented(
                    t,
                    "Check for changes every",
                    vec![
                        poll("set-poll-manual", "Never", 0, |a| a.poll_default = None),
                        poll("set-poll-5", "5 min", 5, |a| a.poll_default = Some(Duration::from_secs(300))),
                        poll("set-poll-15", "15 min", 15, |a| a.poll_default = Some(Duration::from_secs(900))),
                        poll("set-poll-30", "30 min", 30, |a| a.poll_default = Some(Duration::from_secs(1800))),
                        poll("set-poll-60", "1 hour", 60, |a| a.poll_default = Some(Duration::from_secs(3600))),
                    ],
                ),
            ],
        ))
        .child(card(
            t,
            "Window",
            vec![
                segmented(
                    t,
                    "When it loses focus",
                    vec![
                        segment(t, "set-focus-stay", "Stay open", a.focus_loss == FocusLoss::Stay, |a| a.focus_loss = FocusLoss::Stay),
                        segment(t, "set-focus-minimize", "Minimize", a.focus_loss == FocusLoss::Minimize, |a| a.focus_loss = FocusLoss::Minimize),
                        segment(t, "set-focus-close", "Close to tray", a.focus_loss == FocusLoss::Close, |a| a.focus_loss = FocusLoss::Close),
                    ],
                ),
                switch_row(t, "set-teams-zoom", "Open Teams and Zoom in their apps", "Off opens meeting links in the browser", a.open_teams_zoom_in_app, |a| {
                    a.open_teams_zoom_in_app = !a.open_teams_zoom_in_app
                }),
                switch_row(t, "set-always-on-top", "Always on top", "Keeps the window above all other windows", a.always_on_top, |a| a.always_on_top = !a.always_on_top),
                switch_row(t, "set-start-windows", "Start with Windows", "Starts minimized when you sign in", a.start_with_windows, |a| a.start_with_windows = !a.start_with_windows),
                segmented(
                    t,
                    "When you close it",
                    vec![
                        segment(t, "set-close-minimize", "Minimize", a.close_action == CloseAction::Minimize, |a| a.close_action = CloseAction::Minimize),
                        segment(t, "set-close-quit", "Quit", a.close_action == CloseAction::Quit, |a| a.close_action = CloseAction::Quit),
                    ],
                ),
            ],
        ))
        .child(card(
            t,
            "Day view",
            vec![
                segmented(
                    t,
                    "Minutes per row",
                    vec![
                        res("set-res-5", "5", 5, |a| a.resolution_min = 5),
                        res("set-res-10", "10", 10, |a| a.resolution_min = 10),
                        res("set-res-15", "15", 15, |a| a.resolution_min = 15),
                        res("set-res-20", "20", 20, |a| a.resolution_min = 20),
                        res("set-res-30", "30", 30, |a| a.resolution_min = 30),
                        res("set-res-60", "60", 60, |a| a.resolution_min = 60),
                    ],
                ),
                segmented(
                    t,
                    "Hours shown",
                    vec![
                        segment(t, "set-hours-work", "7 AM - 7 PM", !a.all_day_hours && (a.day_start_hour, a.day_end_hour) == (7, 19), |a| {
                            a.all_day_hours = false;
                            a.day_start_hour = 7;
                            a.day_end_hour = 19;
                        }),
                        segment(t, "set-hours-long", "6 AM - 10 PM", !a.all_day_hours && (a.day_start_hour, a.day_end_hour) == (6, 22), |a| {
                            a.all_day_hours = false;
                            a.day_start_hour = 6;
                            a.day_end_hour = 22;
                        }),
                        segment(t, "set-hours-all", "All day", a.all_day_hours, |a| a.all_day_hours = true),
                    ],
                ),
            ],
        ))
        .child(card(
            t,
            "Reminders",
            vec![
                segmented(
                    t,
                    "Remind me",
                    vec![
                        segment(t, "set-rem-calendar", "Calendar's own", a.reminder_mode == ReminderMode::Calendar, |a| a.reminder_mode = ReminderMode::Calendar),
                        segment(t, "set-rem-mine", "My times", a.reminder_mode == ReminderMode::Mine, |a| a.reminder_mode = ReminderMode::Mine),
                        segment(t, "set-rem-off", "Off", a.reminder_mode == ReminderMode::Off, |a| a.reminder_mode = ReminderMode::Off),
                    ],
                ),
                segmented(
                    t,
                    "My time before the start",
                    vec![
                        segment(t, "set-rem-5", "5 min", a.reminder_rules.before_min == [5], |a| a.reminder_rules.before_min = vec![5]),
                        segment(t, "set-rem-10", "10 min", a.reminder_rules.before_min == [10], |a| a.reminder_rules.before_min = vec![10]),
                        segment(t, "set-rem-15", "15 min", a.reminder_rules.before_min == [15], |a| a.reminder_rules.before_min = vec![15]),
                        segment(t, "set-rem-none", "None", a.reminder_rules.before_min.is_empty(), |a| a.reminder_rules.before_min = vec![]),
                    ],
                ),
                switch_row(t, "set-rem-at-start", "Also at the start", "A second reminder when the event begins", a.reminder_rules.at_start, |a| {
                    a.reminder_rules.at_start = !a.reminder_rules.at_start
                }),
            ],
        ))
        .child(text(concat!("rune-cal ", env!("CARGO_PKG_VERSION"))).key("app-version").font(type_::label()).color(t.muted).px(space::S1));

    col()
        .key("settings-view")
        .w_full()
        .h_full()
        .child(row().w_full().px(space::S2).py(space::S1).center_y().gap(space::S2).child(back).child(text("Settings").font(type_::title()).color(t.text)))
        .child(crate::views::scroll_page(t, "settings-scroll", "settings-scrollbar", list, s.settings_scroll, |s| &mut s.settings_scroll))
}
