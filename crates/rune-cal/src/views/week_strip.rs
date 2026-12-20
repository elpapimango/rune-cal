//! The S M T W T F S row with the selected day in an accent circle.

use jiff::ToSpan;
use rune::tok::{radius, space, type_};
use rune::{El, TextStyle, col, el, row, text};

use crate::State;
use crate::theme::Tokens;
use rune_cal_core::weeks::{week_start, work_week_start};

pub fn week_strip(s: &State, t: &Tokens) -> El {
    let (start, days) = if s.settings.show_weekends {
        (week_start(s.selected, s.settings.first_day), 7)
    } else {
        (work_week_start(s.selected), 5)
    };
    let cells = (0..days).map(|i| {
        let d = start.checked_add(i.days()).unwrap();
        let selected = d == s.selected;
        let is_today = d == s.today;
        let circle = el()
            .size(34.0, 34.0)
            .radius(17.0)
            .center()
            .fill(if selected { t.accent } else { rune::Color::TRANSPARENT })
            .border(if is_today && !selected { 1.5 } else { 0.0 }, t.accent)
            .child(text(d.day().to_string()).font(TextStyle::new(15.0, 500.0)).color(if selected { rune::Color::BLACK } else { t.text }).a11y_hidden());
        col()
            .key(format!("wk-{d}"))
            .role("button")
            .label(d.to_string())
            .focusable(true)
            .grow(1.0)
            .items_center()
            .gap(space::S1)
            .on_press(move |s: &mut State| {
                s.selected = d;
                s.scroll_pending = true;
            })
            .child(text(crate::fmt::weekday_initial(d)).font(type_::LABEL).color(t.text).a11y_hidden())
            .child(circle)
    });
    let arrow = |key: &'static str, glyph: &'static str, days: i64| {
        el().key(key)
            .role("button")
            .label(key.to_string())
            .focusable(true)
            .size(18.0, 40.0)
            .center()
            .radius(radius::SM)
            .hover(t.hover)
            .on_press(move |s: &mut State| s.selected = s.selected.checked_add(days.days()).unwrap())
            .child(text(glyph).font(type_::LABEL).color(t.muted).a11y_hidden())
    };
    row()
        .key("week-strip")
        .w_full()
        .px(space::S2)
        .py(space::S2)
        .center_y()
        .child(arrow("wk-prev", "<", -7))
        .child(row().grow(1.0).children(cells))
        .child(arrow("wk-next", ">", 7))
}
