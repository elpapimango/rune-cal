//! The window frame: custom title row, pin toggle, menu button and a thin rounded border.
//! Minimize, maximize and close are Rune's own caption buttons (`Titlebar::controls`), which
//! keep Aero Snap, Alt+Space and taskbar minimize/restore working.

use rune::tok::{radius, space, type_};
use rune::{ChromeInsets, El, Tx, col, el, row, text};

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
        .on_press(|s: &mut State| {
            s.pinned = !s.pinned;
            #[cfg(windows)]
            crate::placement::win::set_foreground_topmost(s.pinned);
        })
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
        .on_press(|s: &mut State| s.menu_open = !s.menu_open)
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

/// The "..." menu: Settings, Minimize, Quit.
pub fn more_menu(t: &Tokens) -> El {
    let item = |key: &'static str, label: &'static str, f: fn(&mut State, &mut Tx)| {
        el().key(key)
            .role("button")
            .label(label)
            .focusable(true)
            .w_full()
            .h(32.0)
            .px(space::S3)
            .center_y()
            .radius(radius::SM)
            .hover(t.hover)
            .on_press(move |s: &mut State, tx: &mut Tx| {
                s.menu_open = false;
                f(s, tx);
            })
            .child(text(label).font(type_::BODY).color(t.text).a11y_hidden())
    };
    col()
        .key("more-menu")
        .w(160.0)
        .padding(space::S1)
        .fill(t.surface)
        .radius(radius::MD)
        .border(1.0, t.border)
        .child(item("menu-settings", "Settings", |s, _| s.settings_open = true))
        .child(item("menu-minimize", "Minimize", |_, tx| tx.minimize()))
        .child(item("menu-quit", "Quit", |_, tx| tx.quit()))
}
