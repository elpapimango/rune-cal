//! The month grid that opens from the date title, with a week-number column.

use jiff::ToSpan;
use rune::tok::{radius, space, type_};
use rune::{El, TextStyle, col, el, row, text};

use crate::State;
use crate::theme::Tokens;
use rune_cal_core::weeks::{FirstDay, is_weekend, month_grid, week_number};

const CELL: f32 = 40.0;

pub fn date_picker(s: &State, t: &Tokens) -> El {
    let month = s.picker_month;
    let weekends = s.settings.show_weekends;
    // Without weekends the grid starts on Monday whatever the first-day setting says.
    let grid = month_grid(month, if weekends { s.settings.first_day } else { FirstDay::Monday });
    let shown = |d: &&jiff::civil::Date| weekends || !is_weekend(**d);
    let nav = |key: &'static str, glyph: &'static str, months: i64| {
        el().key(key)
            .role("button")
            .label(key.to_string())
            .focusable(true)
            .size(28.0, 28.0)
            .center()
            .radius(radius::SM)
            .hover(t.hover)
            .on_press(move |s: &mut State| s.picker_month = s.picker_month.checked_add(months.months()).unwrap())
            .child(text(glyph).font(type_::BODY).color(t.muted).a11y_hidden())
    };
    let title = row()
        .w_full()
        .px(space::S3)
        .h(40.0)
        .center_y()
        .justify_between()
        .child(text(month.strftime("%B %Y").to_string()).font(TextStyle::new(15.0, 700.0)).color(t.text))
        .child(row().gap(space::S1).child(nav("pk-prev", "<", -1)).child(nav("pk-next", ">", 1)));
    let head = row()
        .w_full()
        .child(el().size(CELL, 28.0).center().child(text("W").font(type_::LABEL).color(t.muted)))
        .children(grid[0].iter().filter(shown).map(|d| {
            el().grow(1.0).h(28.0).center().child(text(crate::fmt::weekday_initial(*d)).font(type_::LABEL).color(t.text))
        }));
    let rows = grid.iter().enumerate().map(|(i, week)| {
        let wn = week_number(week[0], s.settings.numbering, s.settings.first_day);
        row()
            .w_full()
            .child(
                el().key(format!("pk-wn-{i}"))
                    .size(CELL, CELL)
                    .center()
                    .child(text(wn.to_string()).font(type_::LABEL).color(t.muted)),
            )
            .children(week.iter().filter(shown).map(|d| {
                let d = *d;
                let in_month = d.month() == month.month();
                let selected = d == s.selected;
                el().key(format!("pk-{d}"))
                    .role("button")
                    .label(d.to_string())
                    .focusable(true)
                    .grow(1.0)
                    .h(CELL)
                    .center()
                    .on_press(move |s: &mut State| {
                        s.selected = d;
                        s.picker_open = false;
                        s.scroll_pending = true;
                    })
                    .child(
                        el().size(34.0, 34.0)
                            .radius(17.0)
                            .center()
                            .fill(if selected { t.accent } else { rune::Color::TRANSPARENT })
                            .border(if d == s.today && !selected { 1.5 } else { 0.0 }, t.accent)
                            .child(
                                text(d.day().to_string())
                                    .font(type_::BODY)
                                    .color(if selected { rune::Color::BLACK } else if in_month { t.text } else { t.muted })
                                    .a11y_hidden(),
                            ),
                    )
            }))
    });
    col()
        .key("date-picker")
        .w_full()
        .padding(space::S2)
        .fill(t.surface)
        .radius(radius::MD)
        .border(1.0, t.border)
        .child(title)
        .child(head)
        .children(rows)
}
