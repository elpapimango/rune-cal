//! rune-cal: a read-only calendar panel built with Rune.
//! `cargo run -p rune-cal` opens the window; `-- --snap out.png` renders it headless.

use rune::tok::{self, type_};
use rune::{AppSpec, Cx, El, col, text};

#[derive(Default)]
struct State;

fn view(_: &State, _: &mut Cx<State>) -> El {
    let t = tok::theme(true);
    col().w_full().h_full().center().fill(t.bg)
        .child(text("rune-cal").font(type_::TITLE).color(t.text))
}

fn main() {
    rune::run(AppSpec::<State>::new("rune-cal", (420.0, 720.0), State::default, view));
}
