//! `cargo run -p rune-cal` opens the window; `-- --snap out.png` renders it headless.

use rune::{App, AppHandle, AppSpec, ColorScheme, Titlebar, Tray, TrayEvent, TrayIcon, TraySpec, WindowBackdrop, WindowOptions};
use rune_cal::{State, ViewKind, on_close_request, on_key, on_window_event, poll, view};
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
            // Where the window was last left, if that is still on a screen.
            if let Some(g) = State::default_settings_path().and_then(|p| rune_cal::window_state::load_geometry(&p)).and_then(|g| rune_cal::window_state::usable(g, work)) {
                return base.position((g.x, g.y)).physical_size((g.w as u32, g.h as u32));
            }
            // Prefer the taskbar button's own position; the pointer only if it is on the taskbar.
            let anchor = win::taskbar_icon().map(|r| ((r.left + r.right) / 2, (r.top + r.bottom) / 2)).or_else(win::cursor);
            let (x, y, w, h) = place(work, anchor, size, (12.0 * k) as i32);
            return base.position((x, y)).physical_size((w as u32, h as u32));
        }
    }
    base
}

/// The real calendars, unless `--fake` (or a screenshot) asks for the sample data. A screenshot
/// never reads the owner's calendars, so one can be shared.
fn initial_state() -> State {
    let fake = std::env::args().any(|a| a == "--fake" || a == "--snap");
    let Some(dir) = State::default_data_dir().filter(|_| !fake) else { return State::default() };
    let now = jiff::Zoned::now();
    #[cfg(windows)]
    let secrets: Box<dyn rune_cal_core::secrets::SecretStore> = Box::new(rune_cal_core::secrets::WindowsCredentialStore);
    #[cfg(not(windows))]
    let secrets: Box<dyn rune_cal_core::secrets::SecretStore> = Box::new(rune_cal_core::secrets::InMemoryStore::default());
    let mut s = State::real(now.date(), now.timestamp(), now.time_zone().clone(), dir, secrets);
    s.settings_path = State::default_settings_path();
    #[cfg(windows)]
    if let Ok(exe) = std::env::current_exe() {
        s.autostart = Some((Box::new(rune_cal::autostart::HkcuRun), exe));
    }
    if let Some(p) = &s.settings_path {
        s.app = rune_cal_core::settings::Settings::load(p);
        s.apply_settings();
        if let Some(m) = &s.manager {
            m.set_default_poll(s.app.poll_default);
        }
    }
    s
}

fn main() {
    #[cfg(windows)]
    if std::env::args().any(|a| a == "--print-taskbar-icon") {
        rune_cal::placement::win::make_dpi_aware();
        println!("{:?}", rune_cal::placement::win::taskbar_icon());
        return;
    }
    // One window only: a second launch brings the running one forward and exits.
    if !std::env::args().skip(1).any(|a| a.starts_with("--") && a != "--minimized") && !rune::single_instance("dev.runecal.app") {
        return;
    }
    let spec = AppSpec {
        poll: Some(poll),
        on_key: Some(on_key),
        scenes: &[
            ("agenda", |s| s.view = ViewKind::Agenda),
            ("week", |s| s.view = ViewKind::Week),
            ("month", |s| s.view = ViewKind::Month),
            ("picker", |s| s.picker_open = true),
            ("menu", |s| s.view_menu_open = true),
            ("settings", |s| s.settings_open = true),
            ("more", |s| s.menu_open = true),
            ("sources", |s| s.sources_open = true),
            ("sources-list", |s| {
                s.sources_open = true;
                s.sources.source = vec![
                    rune_cal_core::sources::StoredSource { id: "a".into(), name: "Work".into(), kind: "ical".into(), poll_minutes: None, enabled: true, visible: true, color: Some(0x2F7AE5) },
                    rune_cal_core::sources::StoredSource { id: "b".into(), name: "Family".into(), kind: "ical".into(), poll_minutes: Some(30), enabled: true, visible: false, color: Some(0xD6428A) },
                ];
            }),
            ("sources-add", |s| {
                s.sources_open = true;
                s.start_edit(None);
            }),
            ("res15", |s| s.settings.resolution_min = 15),
            ("res10", |s| s.settings.resolution_min = 10),
            ("res60", |s| s.settings.resolution_min = 60),
            ("monday", |s| {
                s.settings.first_day = FirstDay::Monday;
                s.settings.numbering = WeekNumbering::Iso;
                s.picker_open = true;
            }),
        ],
        ..AppSpec::new("rune-cal", (420.0, 720.0), initial_state, view)
    };
    rune::set_app_id("dev.runecal.app");
    if !std::env::args().any(|a| a == "--fake" || a == "--snap") {
        rune_cal::toast::register();
    }
    let app = App::new(spec)
        .color_scheme(ColorScheme::System)
        .window_options(window_options())
        .window_backdrop(WindowBackdrop::Mica)
        .on_close_request(on_close_request)
        .on_window_event(on_window_event)
        .titlebar(Titlebar::new(44.0).controls(false));
    let handle = app.handle();
    app.on_ready(move |_| {
        install_tray(handle.clone());
        // Started by Windows at sign-in: stay out of the way until the taskbar icon is clicked.
        if std::env::args().any(|a| a == "--minimized") {
            handle.minimize();
        }
        install_toast_clicks(handle.clone());
    })
    .run();
}

/// Shows the panel (above the tray, when the click came from there) or minimizes it.
fn toggle(h: &AppHandle<State>, from_click: bool) {
    if h.is_minimized() == Some(true) || !h.is_visible() {
        if rune_cal::window_state::just_minimized_by_focus_loss() {
            return; // this click is what took the focus away; it meant to close the panel
        }
        #[cfg(windows)]
        if from_click {
            use rune_cal::placement::{place, win};
            if let Some(work) = win::work_area() {
                let k = win::scale();
                let (x, y, ..) = place(work, win::cursor(), ((420.0 * k) as i32, (720.0 * k) as i32), (12.0 * k) as i32);
                h.set_position((x, y));
            }
        }
        let _ = from_click;
        h.open();
    } else {
        h.minimize();
    }
}

fn install_tray(h: AppHandle<State>) {
    use rune_cal::tray::{QUIT, TOGGLE, icon_rgba, menu};
    let spec = TraySpec::new("dev.runecal.app", "rune-cal", TrayIcon::rgba(32, 32, icon_rgba(32))).tooltip("rune-cal").menu(menu());
    let result = Tray::new(spec, move |ev| match ev {
        TrayEvent::Activate { .. } => toggle(&h, true),
        TrayEvent::Menu(id) if id == TOGGLE => toggle(&h, false),
        TrayEvent::Menu(id) if id == QUIT => h.quit(),
        _ => {}
    });
    match result {
        // The icon lives as long as the app does.
        Ok(tray) => std::mem::forget(tray),
        Err(e) => eprintln!("rune-cal: no tray icon: {e:?}"),
    }
}

/// A click on a reminder toast: the Join button opens the link, the toast itself shows the panel.
fn install_toast_clicks(h: AppHandle<State>) {
    rune_notify::on_click(move |click| match rune_cal::toast::activation(&click) {
        rune_cal::toast::Activation::Join(link) => {
            let in_app = State::default_settings_path().map(|p| rune_cal_core::settings::Settings::load(&p).open_teams_zoom_in_app).unwrap_or(true);
            rune_cal::sources_state::open_link(&link, in_app);
        }
        rune_cal::toast::Activation::Show => h.open(),
    });
}
