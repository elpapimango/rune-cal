//! Search results, shown in place of the day while the search box has text.

use jiff::ToSpan;
use rune::tok::{radius, space, type_};
use rune::{Color, El, ScrollSpec, TextStyle, col, el, row, text};
use rune_cal_core::model::{Event, EventTime};
use rune_cal_core::query::search;

use crate::theme::Tokens;
use crate::{State, ViewKind, fmt};

const LIMIT: usize = 100;

/// The events a search matches: one year back to one year forward from today.
pub fn results(s: &State) -> Vec<Event> {
    let from = s.day_range(s.today.checked_add((-365).days()).unwrap_or(s.today)).0;
    let to = s.day_range(s.today.checked_add(365.days()).unwrap_or(s.today)).1;
    search(s.provider.as_ref(), &s.search.text, from, to, LIMIT)
}

pub fn active(s: &State) -> bool {
    !s.search.text.trim().is_empty()
}

pub fn search_results(s: &State, t: &Tokens) -> El {
    let events = results(s);
    let mut list = col().key("search-results").w_full().grow(1.0).px(16.0).gap(space::S2).scroll(ScrollSpec { stick_bottom: false });
    if events.is_empty() {
        return list.child(text("No events match").key("search-none").font(type_::BODY).color(t.muted).py(space::S3));
    }
    let mut last = None;
    for (n, e) in events.iter().enumerate() {
        let day = match e.start {
            EventTime::Timed(ts) => ts.to_zoned(s.tz.clone()).date(),
            EventTime::AllDay(d) => d,
        };
        if last != Some(day) {
            last = Some(day);
            list = list.child(text(fmt::agenda_heading(day, s.today)).font(TextStyle::new(16.0, 700.0)).color(t.text).pt(space::S2));
        }
        let when = match e.start {
            EventTime::Timed(ts) => fmt::clock(ts, &s.tz),
            EventTime::AllDay(_) => "All day".to_string(),
        };
        let color = s.color_of(&e.calendar);
        list = list.child(
            row()
                .key(format!("search-result-{n}"))
                .role("button")
                .label(e.title.clone())
                .focusable(true)
                .w_full()
                .padding(space::S2)
                .gap(space::S3)
                .center_y()
                .radius(radius::SM)
                .hover(t.hover)
                .on_press(move |s: &mut State| {
                    s.selected = day;
                    s.picker_month = day.first_of_month();
                    s.view = ViewKind::Day;
                    s.search = rune::TextEdit::new("");
                    s.scroll_pending = true;
                })
                .child(el().size(4.0, 28.0).radius(2.0).fill(Color::srgb(color)))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(text(e.title.clone()).font(type_::BODY).color(t.text).a11y_hidden())
                        .child(text(when).font(type_::LABEL).color(t.muted).a11y_hidden()),
                ),
        );
    }
    list
}
