//! The Month view: a six-week grid with week numbers; each day lists its first few events.

use std::collections::HashMap;

use jiff::ToSpan;
use jiff::civil::Date;
use rune::tok::{radius, space};
use crate::theme::type_;
use rune::{Color, El, TextStyle, col, el, row, text};
use rune_cal_core::model::{Event, EventTime};
use rune_cal_core::weeks::{FirstDay, is_weekend, month_grid, week_number};

use crate::theme::Tokens;
use crate::{State, ViewKind};

const SHOWN: usize = 3;

/// Without weekends the grid starts on Monday whatever the first-day setting says (as the date picker does).
pub fn month_rows(s: &State) -> Vec<[Date; 7]> {
    month_grid(s.selected.first_of_month(), if s.settings.show_weekends { s.settings.first_day } else { FirstDay::Monday })
}

pub fn week_numbers(s: &State) -> Vec<u8> {
    month_rows(s).iter().map(|w| week_number(w[0], s.settings.numbering, s.settings.first_day)).collect()
}

/// Events by local day over `[first, last]`; a multi-day event appears on each day it covers.
fn by_day(s: &State, first: Date, last: Date) -> HashMap<Date, Vec<Event>> {
    let from = s.day_range(first).0;
    let to = s.day_range(last).1;
    let mut map: HashMap<Date, Vec<Event>> = HashMap::new();
    for e in s.provider.events_in(from, to) {
        let (a, b) = match (e.start, e.end) {
            (EventTime::Timed(a), EventTime::Timed(b)) => {
                let last_instant = if b > a { jiff::Timestamp::from_second(b.as_second() - 1).unwrap_or(b) } else { a };
                (a.to_zoned(s.tz.clone()).date(), last_instant.to_zoned(s.tz.clone()).date())
            }
            (EventTime::AllDay(a), EventTime::AllDay(b)) => (a, b.checked_sub(1.day()).unwrap_or(b).max(a)),
            _ => continue,
        };
        let mut d = a.max(first);
        let end = b.min(last);
        let mut guard = 0;
        while d <= end && guard < 62 {
            map.entry(d).or_default().push(e.clone());
            d = d.checked_add(1.day()).unwrap();
            guard += 1;
        }
    }
    map
}

pub fn month_view(s: &State, t: &Tokens) -> El {
    let rows = month_rows(s);
    let weekends = s.settings.show_weekends;
    let shown = |d: &&Date| weekends || !is_weekend(**d);
    let events = by_day(s, rows[0][0], rows[5][6]);
    let month = s.selected.first_of_month();
    let nav = |key: &'static str, glyph: &'static str, months: i64| {
        el().key(key)
            .role("button")
            .label(key.to_string())
            .focusable(true)
            .size(28.0, 28.0)
            .center()
            .radius(radius::SM)
            .hover(t.hover)
            .on_press(move |s: &mut State| s.selected = s.selected.first_of_month().checked_add(months.months()).unwrap())
            .child(text(glyph).font(type_::BODY).color(t.muted).a11y_hidden())
    };
    let title = row()
        .w_full()
        .px(space::S3)
        .h(32.0)
        .center_y()
        .gap(space::S2)
        .child(nav("mo-prev", "<", -1))
        .child(el().grow(1.0).center().child(text(month.strftime("%B %Y").to_string()).font(TextStyle::new(14.0, 600.0)).color(t.text)))
        .child(nav("mo-next", ">", 1));
    let head = row()
        .w_full()
        .px(space::S2)
        .child(el().w(28.0).h(22.0).center().child(text("W").font(type_::LABEL).color(t.muted)))
        .children(rows[0].iter().filter(shown).map(|d| el().grow(1.0).min_w(0.0).h(22.0).center().child(text(crate::fmt::weekday_initial(*d)).font(type_::LABEL).color(t.text))));
    let numbers = week_numbers(s);
    let body = rows.iter().enumerate().map(|(i, week)| {
        row()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .border_sides([1.0, 0.0, 0.0, 0.0], t.border.alpha(0.6))
            .child(el().key(format!("mo-wn-{i}")).w(28.0).h_full().pt(6.0).items_center().child(text(numbers[i].to_string()).font(type_::LABEL).color(t.muted)))
            .children(week.iter().filter(shown).map(|&d| cell(s, t, d, month.month(), events.get(&d).map(Vec::as_slice).unwrap_or(&[]))))
    });
    col().key("month-view").w_full().grow(1.0).child(title).child(head).child(col().w_full().grow(1.0).px(space::S2).pb(space::S2).children(body))
}

fn cell(s: &State, t: &Tokens, d: Date, month: i8, events: &[Event]) -> El {
    let in_month = d.month() == month;
    let selected = d == s.selected;
    let number = el().size(22.0, 22.0).radius(11.0).center().fill(if selected { t.accent } else { Color::TRANSPARENT }).border(if d == s.today && !selected { 1.5 } else { 0.0 }, t.accent).child(
        text(d.day().to_string())
            .font(TextStyle::new(12.0, 600.0))
            .color(if selected {
                Color::BLACK
            } else if in_month {
                t.text
            } else {
                t.muted
            })
            .a11y_hidden(),
    );
    let mut c = col().key(format!("mo-{d}")).role("button").label(d.to_string()).focusable(true).grow(1.0).min_w(0.0).h_full().padding(2.0).gap(1.0).hover(t.hover).on_press(move |s: &mut State| {
        s.selected = d;
        s.view = ViewKind::Day;
        s.scroll_pending = true;
    });
    c = c.child(row().w_full().justify_between().child(number));
    for e in events.iter().take(SHOWN) {
        let color = Color::srgb(s.event_color(e));
        c = c.child(
            row()
                .w_full()
                .min_w(0.0)
                .h(14.0)
                .center_y()
                .gap(3.0)
                .child(el().size(5.0, 5.0).radius(2.5).fill(color))
                .child(text(e.title.clone()).font(TextStyle::new(10.0, 500.0)).color(if in_month { t.text } else { t.muted }).truncate().a11y_hidden()),
        );
    }
    if events.len() > SHOWN {
        c = c.child(text(format!("+{} more", events.len() - SHOWN)).font(TextStyle::new(10.0, 500.0)).color(t.muted).a11y_hidden());
    }
    c
}
