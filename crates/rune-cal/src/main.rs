//! `cargo run -p rune-cal` opens the window; `-- --snap out.png` renders it headless.

use rune::{App, AppSpec, ColorScheme, Titlebar, WindowBackdrop, WindowOptions};
use rune_cal::{State, view};

fn main() {
    let spec = AppSpec::new("rune-cal", (420.0, 720.0), State::default, view);
    rune::set_app_id("dev.runecal.app");
    App::new(spec)
        .color_scheme(ColorScheme::System)
        .window_options(WindowOptions::default().transparent(true).min_size((340.0, 480.0)))
        .window_backdrop(WindowBackdrop::Mica)
        .titlebar(Titlebar::new(44.0))
        .run();
}
