//! The window frame: custom title row, pin toggle, menu button and a thin rounded border.
//! Minimize, maximize and close are Rune's own caption buttons (`Titlebar::controls`), which
//! keep Aero Snap, Alt+Space and taskbar minimize/restore working.

use rune::tok::{radius, space, type_};
use rune::{ChromeInsets, El, col, el, row, text};

use crate::State;
use crate::theme::Tokens;

pub struct ChromeState {
    pub tokens: Tokens,
    pub insets: ChromeInsets,
    pub pinned: bool,
}

pub fn frame(content: El, cs: &ChromeState) -> El {
    let t = cs.tokens;
    col()
        .key("frame")
        .w_full()
        .h_full()
        .fill(t.bg)
        .border(1.0, t.border)
        .child(titlebar(cs))
        .child(el().key("content").w_full().grow(1.0).child(content))
}

fn titlebar(cs: &ChromeState) -> El {
    let t = cs.tokens;
    let leading = cs.insets.leading.max(space::S3);
    let trailing = cs.insets.trailing.max(space::S3);
    let icon = el().size(18.0, 18.0).radius(5.0).fill(t.accent);
    let pin = el()
        .key("btn-pin")
        .role("button")
        .label("Keep on top")
        .checked(cs.pinned)
        .focusable(true)
        .h(26.0)
        .px(space::S2)
        .center()
        .radius(radius::SM)
        .fill(if cs.pinned { t.accent.alpha(0.2) } else { rune::Color::TRANSPARENT })
        .hover(t.hover)
        .press(t.press)
        .on_press(|s: &mut State| s.pinned = !s.pinned)
        .child(text("Pin").font(type_::LABEL).color(if cs.pinned { t.accent } else { t.muted }).a11y_hidden());
    let menu = el()
        .key("menu")
        .role("button")
        .label("More")
        .focusable(true)
        .size(28.0, 26.0)
        .center()
        .radius(radius::SM)
        .hover(t.hover)
        .press(t.press)
        .child(text("...").font(type_::TITLE).color(t.muted).a11y_hidden());
    row()
        .key("titlebar")
        .h(44.0)
        .w_full()
        .pl(leading)
        .pr(trailing)
        .center_y()
        .justify_between()
        .window_drag()
        .child(row().center_y().gap(space::S2).child(icon).child(text("rune-cal").font(type_::TITLE).color(t.text)))
        .child(row().center_y().gap(space::S1).child(pin).child(menu))
}
