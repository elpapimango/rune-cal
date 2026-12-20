//! rune-cal: a read-only calendar panel built with Rune.

pub mod chrome;
pub mod theme;

use rune::tok::type_;
use rune::{Cx, El, WindowBackdrop, col, text};

#[derive(Default)]
pub struct State {
    pub pinned: bool,
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let dark = cx.system_dark();
    let backdrop_active = cx.window_backdrop() != WindowBackdrop::None;
    let tokens = theme::tokens(dark, backdrop_active);
    let cs = chrome::ChromeState { tokens, insets: cx.chrome_insets(), pinned: s.pinned };
    let body = col().w_full().h_full().center().child(text("Calendar").font(type_::TITLE).color(tokens.muted));
    chrome::frame(body, &cs)
}
