//! The calendars screen: the list of sources, and the form to add or change one.

use rune::tok::{radius, space};
use crate::theme::type_;
use rune::{Color, El, col, el, row, text, text_input};
use rune_cal_core::sync::palette_color;

use crate::State;
use crate::sources_state::{Editor, PollChoice};
use crate::theme::Tokens;
use rune::Tx;

fn rgb(c: u32) -> Color {
    Color::srgb(c)
}

fn button(t: &Tokens, key: &str, label: &str, primary: bool) -> El {
    el().key(key.to_string())
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .h(32.0)
        .px(space::S3)
        .center()
        .radius(radius::SM)
        .fill(if primary { t.accent } else { Color::TRANSPARENT })
        .border(1.0, if primary { t.accent } else { t.border })
        .hover(if primary { t.accent } else { t.hover })
        .child(text(label.to_string()).font(type_::label()).color(if primary { Color::WHITE } else { t.text }).a11y_hidden())
}

pub fn sources_view(s: &State, t: &Tokens) -> El {
    let back = el()
        .key("sources-back")
        .role("button")
        .label("Back")
        .focusable(true)
        .h(30.0)
        .px(space::S2)
        .center()
        .radius(radius::SM)
        .hover(t.hover)
        .on_press(|s: &mut State| {
            if s.editor.is_some() {
                s.cancel_edit();
            } else {
                s.sources_open = false;
            }
        })
        .child(text("< Back").font(type_::body()).color(t.accent).a11y_hidden());
    let mut head = row().w_full().px(space::S2).py(space::S1).center_y().gap(space::S2).child(back).child(text("Calendars").font(type_::title()).color(t.text));
    if s.editor.is_none() && !s.sources.source.is_empty() {
        head = head.child(el().grow(1.0)).child(button(t, "add-calendar", "Add", true).on_press(|s: &mut State, tx: &mut Tx| {
            s.start_edit(None);
            tx.focus("edit-name", false);
        }));
    }
    let body = match &s.editor {
        Some(ed) => form(s, t, ed),
        None if s.sources.source.is_empty() => empty(t),
        None => list(s, t),
    };
    col().key("sources-view").w_full().h_full().child(head).child(crate::views::scroll_page(t, "sources-scroll", "sources-scrollbar", body, s.sources_scroll, |s| &mut s.sources_scroll))
}

fn empty(t: &Tokens) -> El {
    col()
        .key("sources-empty")
        .w_full()
        .px(24.0)
        .pt(48.0)
        .gap(space::S3)
        .child(text("No calendars yet").font(crate::theme::strong(18.0)).color(t.text))
        .child(text("Add a calendar from its iCal address. Google, Apple and Microsoft 365 calendars can all publish one.").font(type_::body()).color(t.muted).wrap())
        .child(row().child(button(t, "add-calendar", "Add a calendar", true).on_press(|s: &mut State, tx: &mut Tx| {
            s.start_edit(None);
            tx.focus("edit-name", false);
        })))
}

fn list(s: &State, t: &Tokens) -> El {
    let mut c = col().w_full().px(space::S3).pt(space::S2).pb(24.0).gap(space::S2);
    for src in &s.sources.source {
        let id = src.id.clone();
        let (id_edit, id_vis) = (id.clone(), id.clone());
        let visible = src.visible;
        let status = s.manager.as_ref().map(|m| m.status(&rune_cal_core::model::SourceId(id.clone())));
        let line = match &status {
            Some(st) if st.refreshing => "Updating...".to_string(),
            Some(st) if st.last_error.is_some() => format!("Failed: {}", st.last_error.clone().unwrap_or_default()),
            Some(st) => st.last_ok.map_or("Not updated yet".to_string(), |ts| format!("Updated {}", crate::fmt::clock(ts, &s.tz))),
            None => String::new(),
        };
        let failed = status.as_ref().is_some_and(|st| st.last_error.is_some());
        let name = if src.name.is_empty() { "Calendar".to_string() } else { src.name.clone() };
        c = c.child(
            row()
                .key(format!("src-{id}"))
                .w_full()
                .padding(space::S3)
                .gap(space::S3)
                .center_y()
                .radius(radius::MD)
                .fill(t.surface)
                .border(1.0, t.border)
                .child(el().size(14.0, 14.0).radius(7.0).fill(rgb(src.color.unwrap_or_else(|| palette_color(0)))).opacity(if visible { 1.0 } else { 0.3 }))
                .child(col().grow(1.0).min_w(0.0).child(text(name).font(type_::body()).color(if visible { t.text } else { t.muted }).wrap()).child(text(line).font(type_::label()).color(if failed {
                    Color::srgb(0xD13438)
                } else {
                    t.muted
                }).wrap()))
                .child(
                    el().key(format!("src-vis-{id}"))
                        .role("switch")
                        .label("Show on calendar")
                        .checked(visible)
                        .focusable(true)
                        .h(30.0)
                        .px(space::S2)
                        .center()
                        .radius(radius::SM)
                        .hover(t.hover)
                        .on_press(move |s: &mut State| s.set_source_visible(&id_vis, !visible))
                        .child(text(if visible { "Shown" } else { "Hidden" }).font(type_::label()).color(t.muted).a11y_hidden()),
                )
                .child(button(t, &format!("src-edit-{id}"), "Edit", false).on_press(move |s: &mut State| s.start_edit(Some(&id_edit)))),
        );
    }
    c
}

/// A labelled box around the input keyed `key`; a press anywhere in the box gives it the keyboard.
fn field(t: &Tokens, key: &'static str, label: &str, input: El) -> El {
    col()
        .w_full()
        .gap(space::S1)
        .child(text(label.to_string()).font(type_::label()).color(t.muted).wrap())
        .child(
            row()
                .w_full()
                .px(space::S3)
                .min_h(36.0)
                .center_y()
                .radius(radius::SM)
                .border(1.0, t.border)
                .fill(t.surface)
                .on_press(move |_: &mut State, tx: &mut Tx| tx.focus(key, false))
                .child(input.key(key).label(label.to_string()).grow(1.0).min_w(0.0)),
        )
}

fn form(s: &State, t: &Tokens, ed: &Editor) -> El {
    let adding = ed.id.is_none();
    let style = crate::theme::regular(14.0);
    let mut c = col().key("edit-form").w_full().px(space::S3).pt(space::S2).pb(24.0).gap(space::S3);
    c = c.child(text(if adding { "Add a calendar" } else { "Edit calendar" }).font(type_::title()).color(t.text));
    if adding {
        let kinds = [("edit-kind-link", "Calendar link", false, false), ("edit-kind-caldav", "CalDAV account", true, false), ("edit-kind-rss", "News feed", false, true)].into_iter().map(
            |(key, label, caldav, rss)| {
                let on = ed.caldav == caldav && ed.rss == rss;
                el().key(key)
                    .role("button")
                    .label(label)
                    .checked(on)
                    .focusable(true)
                    .grow(1.0)
                    .min_w(0.0)
                    .h(30.0)
                    .center()
                    .radius(radius::SM)
                    .fill(if on { t.accent } else { Color::TRANSPARENT })
                    .hover(if on { t.accent } else { t.hover })
                    .on_press(move |s: &mut State| {
                        if let Some(e) = &mut s.editor {
                            e.caldav = caldav;
                            e.rss = rss;
                            e.error = None;
                        }
                    })
                    .child(text(label).font(type_::label()).color(if on { Color::WHITE } else { t.text }).a11y_hidden())
            },
        );
        c = c.child(row().w_full().padding(2.0).gap(2.0).radius(radius::MD).border(1.0, t.border).children(kinds));
    }
    c = c.child(field(t, "edit-name", "Name (optional)", text_input(&s.edit_name, style).single_line().on_edit(|s: &mut State| &mut s.edit_name)));
    c = c.child(field(
        t,
        "edit-url",
        match (ed.caldav, adding) {
            (false, true) => "Address (https:// or webcal://)",
            (false, false) => "Address (saved; type a new one to replace it)",
            (true, true) => "Server address (https://...)",
            (true, false) => "Server address (saved; fill all three to replace)",
        },
        text_input(&s.edit_url, style).single_line().on_edit(|s: &mut State| &mut s.edit_url),
    ));
    if ed.caldav {
        c = c.child(field(t, "edit-user", "User name", text_input(&s.edit_user, style).single_line().on_edit(|s: &mut State| &mut s.edit_user)));
        c = c.child(field(t, "edit-password", "Password (app-specific for iCloud)", text_input(&s.edit_password, style).single_line().on_edit(|s: &mut State| &mut s.edit_password)));
    }
    let polls = PollChoice::ALL.iter().map(|&p| {
        let on = ed.poll == p;
        el().key(format!("edit-poll-{}", p.label().replace(' ', "-")))
            .role("button")
            .label(p.label())
            .checked(on)
            .focusable(true)
            .grow(1.0)
            .min_w(0.0)
            .h(30.0)
            .center()
            .radius(radius::SM)
            .fill(if on { t.accent } else { Color::TRANSPARENT })
            .hover(if on { t.accent } else { t.hover })
            .on_press(move |s: &mut State| {
                if let Some(e) = &mut s.editor {
                    e.poll = p;
                }
            })
            .child(text(p.label()).font(type_::label()).color(if on { Color::WHITE } else { t.text }).a11y_hidden())
    });
    c = c.child(
        col()
            .w_full()
            .gap(space::S1)
            .child(text("Check for changes every").font(type_::label()).color(t.muted))
            .child(row().w_full().padding(2.0).gap(2.0).radius(radius::MD).border(1.0, t.border).children(polls)),
    );
    let swatches = (0..8).map(|n| {
        let color = palette_color(n);
        let on = ed.color == color;
        el().key(format!("edit-color-{n}"))
            .role("button")
            .label(format!("Colour {}", n + 1))
            .checked(on)
            .focusable(true)
            .size(28.0, 28.0)
            .radius(14.0)
            .fill(rgb(color))
            .border(if on { 3.0 } else { 0.0 }, t.text)
            .on_press(move |s: &mut State| {
                if let Some(e) = &mut s.editor {
                    e.color = color;
                }
            })
    });
    c = c.child(col().w_full().gap(space::S1).child(text("Colour").font(type_::label()).color(t.muted)).child(row().w_full().gap(space::S2).children(swatches)));
    if let Some(err) = &ed.error {
        c = c.child(text(err.clone()).key("edit-error").font(type_::label()).color(Color::srgb(0xD13438)).wrap());
    }
    let mut actions = row().w_full().gap(space::S2).child(button(t, "edit-save", "Save", true).on_press(|s: &mut State| {
        let _ = s.save_edit();
    }));
    actions = actions.child(button(t, "edit-cancel", "Cancel", false).on_press(|s: &mut State| s.cancel_edit()));
    if let Some(id) = ed.id.clone() {
        actions = actions.child(el().grow(1.0)).child(button(t, "edit-remove", "Remove", false).on_press(move |s: &mut State| s.remove_source(&id)));
    }
    c.child(actions)
}
