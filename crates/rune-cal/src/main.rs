//! `cargo run -p rune-cal` opens the window; `-- --snap out.png` renders it headless.

use rune::{App, AppSpec, ColorScheme, Titlebar, WindowBackdrop, WindowOptions};
use rune_cal::{State, ViewKind, on_key, poll, view};
use rune_cal_core::weeks::{FirstDay, WeekNumbering};

/// Opens above the taskbar (centred on the pointer when launched from the taskbar button).
fn window_options() -> WindowOptions {
    let base = WindowOptions::default().transparent(true).min_size((340.0, 480.0));
    #[cfg(windows)]
    {
        use rune_cal::placement::{place, win};
        win::make_dpi_aware();
        if let Some(work) = win::work_area() {
            let k = win::scale();
            let size = ((420.0 * k) as i32, (720.0 * k) as i32);
            // Prefer the taskbar button's own position; the pointer only if it is on the taskbar.
            let anchor = win::taskbar_icon().map(|r| ((r.left + r.right) / 2, (r.top + r.bottom) / 2)).or_else(win::cursor);
            let (x, y, w, h) = place(work, anchor, size, (12.0 * k) as i32);
            return base.position((x, y)).physical_size((w as u32, h as u32));
        }
    }
    base
}

fn main() {
    #[cfg(windows)]
    if std::env::args().any(|a| a == "--print-taskbar-icon") {
        rune_cal::placement::win::make_dpi_aware();
        println!("{:?}", rune_cal::placement::win::taskbar_icon());
        return;
    }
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
        .window_options(window_options())
        .window_backdrop(WindowBackdrop::Mica)
        .titlebar(Titlebar::new(44.0).controls(false))
        .run();
}
