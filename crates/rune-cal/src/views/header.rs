//! Search box, date title, Today button and the view menu.

use rune::tok::{radius, space, type_};
use rune::{Color, El, TextStyle, col, el, row, text, text_input};

use crate::fmt;
use crate::theme::Tokens;
use crate::{State, ViewKind};

pub fn header(s: &State, t: &Tokens) -> El {
    let search = row()
        .key("search-box")
        .w_full()
        .h(36.0)
        .px(16.0)
        .center_y()
        .radius(18.0)
        .border(1.0, t.border)
        .child(
            text_input(&s.search, type_::BODY)
                .key("search-input")
                .single_line()
                .grow(1.0)
                .min_w(0.0)
                .on_edit(|s: &mut State| &mut s.search),
        );
    let date_title = row()
        .key("date-title")
        .role("button")
        .label("Pick a date")
        .focusable(true)
        .center_y()
        .gap(space::S2)
        .px(space::S2)
        .h(34.0)
        .radius(radius::SM)
        .hover(t.hover)
        .on_press(|s: &mut State| {
            s.picker_open = !s.picker_open;
            s.view_menu_open = false;
            s.picker_month = s.selected.first_of_month();
        })
        .child(text(fmt::date_title(s.selected)).font(TextStyle::new(18.0, 700.0)).color(t.text))
        .child(text(if s.picker_open { "^" } else { "v" }).font(type_::LABEL).color(t.muted));
    let today = button("btn-today", "Today", t).on_press(|s: &mut State| {
        s.selected = s.today;
        s.scroll_pending = true;
    });
    let view_btn = button("view-btn", &format!("{} v", s.view.label()), t).on_press(|s: &mut State| {
        s.view_menu_open = !s.view_menu_open;
        s.picker_open = false;
    });
    let status = s.status().map(|st| {
        el().key("status-line")
            .role("button")
            .label("Refresh calendars")
            .focusable(true)
            .w_full()
            .min_h(20.0)
            .center_y()
            .on_press(|s: &mut State| s.refresh_now())
            .child(
                text(st.text)
                    .font(type_::LABEL)
                    .color(if st.failed { Color::srgb(0xD13438) } else { t.muted })
                    .a11y_hidden(),
            )
    });
    col()
        .w_full()
        .px(16.0)
        .pt(4.0)
        .gap(space::S3)
        .child(search)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(date_title)
                .child(row().center_y().gap(space::S2).child(today).child(view_btn)),
        )
        .children(status)
}

fn button(key: &str, label: &str, t: &Tokens) -> El {
    el().key(key.to_string())
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .h(32.0)
        .px(space::S3)
        .center()
        .radius(radius::SM)
        .fill(t.surface)
        .hover(t.hover)
        .press(t.press)
        .child(text(label.to_string()).font(TextStyle::new(14.0, 600.0)).color(t.text).a11y_hidden())
}

/// The popup listing the views, shown under the view button.
pub fn view_menu(s: &State, t: &Tokens) -> El {
    let item = |kind: ViewKind| {
        el().key(format!("view-{}", kind.label()))
            .role("button")
            .label(kind.label().to_string())
            .focusable(true)
            .w_full()
            .h(32.0)
            .px(space::S3)
            .center_y()
            .radius(radius::SM)
            .fill(if s.view == kind { t.accent.alpha(0.2) } else { rune::Color::TRANSPARENT })
            .hover(t.hover)
            .on_press(move |s: &mut State| {
                s.view = kind;
                s.view_menu_open = false;
                s.scroll_pending = true;
            })
            .child(text(kind.label().to_string()).font(type_::BODY).color(t.text).a11y_hidden())
    };
    col()
        .key("view-menu")
        .w(160.0)
        .padding(space::S1)
        .fill(t.surface)
        .radius(radius::MD)
        .border(1.0, t.border)
        .children(ViewKind::ALL.into_iter().map(item))
        .child(el().w_full().h(1.0).my(space::S1).fill(t.border))
        .child(
            el().key("view-weekends")
                .role("switch")
                .label("Show weekends")
                .checked(s.settings.show_weekends)
                .focusable(true)
                .w_full()
                .h(32.0)
                .px(space::S3)
                .center_y()
                .radius(radius::SM)
                .hover(t.hover)
                .on_press(|s: &mut State| {
                    s.update_app(|a| a.show_weekends = !a.show_weekends);
                    s.view_menu_open = false;
                })
                .child(
                    text(if s.settings.show_weekends { "Work week only" } else { "Show weekends" })
                        .font(type_::BODY)
                        .color(t.text)
                        .a11y_hidden(),
                ),
        )
}
