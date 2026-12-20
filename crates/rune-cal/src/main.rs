//! `cargo run -p rune-cal` opens the window; `-- --snap out.png` renders it headless.

use rune::{App, AppSpec, ColorScheme, Titlebar, WindowBackdrop, WindowOptions};
use rune_cal::{State, ViewKind, on_key, poll, view};
use rune_cal_core::weeks::{FirstDay, WeekNumbering};

fn main() {
    let spec = AppSpec {
        poll: Some(poll),
        on_key: Some(on_key),
        scenes: &[
            ("agenda", |s| s.view = ViewKind::Agenda),
            ("picker", |s| s.picker_open = true),
            ("menu", |s| s.view_menu_open = true),
            ("res15", |s| s.settings.resolution_min = 15),
            ("res10", |s| s.settings.resolution_min = 10),
            ("res60", |s| s.settings.resolution_min = 60),
            ("monday", |s| {
                s.settings.first_day = FirstDay::Monday;
                s.settings.numbering = WeekNumbering::Iso;
                s.picker_open = true;
            }),
        ],
        ..AppSpec::new("rune-cal", (420.0, 720.0), State::default, view)
    };
    rune::set_app_id("dev.runecal.app");
    App::new(spec)
        .color_scheme(ColorScheme::System)
        .window_options(WindowOptions::default().transparent(true).min_size((340.0, 480.0)))
        .window_backdrop(WindowBackdrop::Mica)
        .titlebar(Titlebar::new(44.0).controls(false))
        .run();
}
