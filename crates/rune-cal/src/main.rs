//! `cargo run -p rune-cal` opens the window; `-- --snap out.png` renders it headless.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use rune::{App, AppHandle, AppSpec, ColorScheme, Titlebar, Tray, TrayEvent, TrayIcon, TraySpec, WindowBackdrop, WindowOptions};
use rune_cal::{State, ViewKind, on_close_request, on_key, on_window_event, poll, view};
use rune_cal_core::weeks::{FirstDay, WeekNumbering};

/// Opens above the taskbar button (never at a remembered position: where it last stood is not
/// where the button is now). Started with `--minimized` it is not created visible at all.
fn window_options() -> WindowOptions {
    let mut base = WindowOptions::default().transparent(true).min_size((340.0, 480.0));
    if std::env::args().any(|a| a == "--minimized") {
        base.visible = false;
        rune_cal::window_state::mark_hidden();
    }
    #[cfg(windows)]
    {
        use rune_cal::placement::win;
        win::make_dpi_aware();
        // Placed again once it has focus, when its frame can be measured.
        rune_cal::window_state::mark_hidden();
        let k = win::scale();
        // The size it was last left at, if sensible.
        let size = State::default_settings_path()
            .and_then(|p| rune_cal::window_state::load_geometry(&p))
            .filter(|g| g.w >= 340 && g.h >= 480)
            .map_or(((420.0 * k) as i32, (720.0 * k) as i32), |g| (g.w, g.h));
        if let Some((x, y, w, h)) = win::panel_placement(size) {
            return base.position((x, y)).physical_size((w as u32, h as u32));
        }
    }
    base
}

/// The real calendars, unless `--fake` (or a screenshot) asks for the sample data. A screenshot
/// never reads the owner's calendars, so one can be shared.
fn initial_state() -> State {
    let fake = std::env::args().any(|a| a == "--fake" || a == "--snap");
    let Some(dir) = State::default_data_dir().filter(|_| !fake) else {
        let mut s = State::default();
        // `--theme dark|light` picks the colours of a screenshot or a `--fake` window.
        let args: Vec<String> = std::env::args().collect();
        if let Some(t) = args.windows(2).find(|w| w[0] == "--theme").map(|w| w[1].as_str()) {
            s.app.theme = match t {
                "dark" => rune_cal_core::settings::ThemeChoice::Dark,
                "light" => rune_cal_core::settings::ThemeChoice::Light,
                _ => s.app.theme,
            };
        }
        return s;
    };
    let now = jiff::Zoned::now();
    #[cfg(windows)]
    let secrets: Box<dyn rune_cal_core::secrets::SecretStore> = Box::new(rune_cal_core::secrets::WindowsCredentialStore);
    #[cfg(not(windows))]
    let secrets: Box<dyn rune_cal_core::secrets::SecretStore> = Box::new(rune_cal_core::secrets::InMemoryStore::default());
    // Before the first fetch starts.
    if let Some(p) = State::default_settings_path() {
        let proxy = rune_cal_core::settings::Settings::load(&p).proxy;
        rune_cal_core::net::set_use_system_proxy(proxy == rune_cal_core::settings::ProxyMode::System);
    }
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
    // The release build is a windowed program (no console of its own); when run from a terminal
    // for `--snap` or `--print-taskbar-icon`, print into that terminal.
    #[cfg(windows)]
    if std::env::args().any(|a| a == "--snap" || a == "--print-taskbar-icon" || a == "--print-proxy" || a == "--version") {
        unsafe { windows_sys::Win32::System::Console::AttachConsole(windows_sys::Win32::System::Console::ATTACH_PARENT_PROCESS) };
    }
    #[cfg(windows)]
    if std::env::args().any(|a| a == "--print-taskbar-icon") {
        rune_cal::placement::win::make_dpi_aware();
        println!("{:?}", rune_cal::placement::win::taskbar_icon());
        return;
    }
    if std::env::args().any(|a| a == "--version") {
        println!("rune-cal {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    // Shows which proxy an address would go through (to sort out a company network).
    let args: Vec<String> = std::env::args().collect();
    if let Some(w) = args.windows(2).find(|w| w[0] == "--print-proxy") {
        println!("{}", rune_cal_core::net::proxy_for(&w[1]).unwrap_or_else(|| "direct (no proxy)".into()));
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
        // The Windows interface font (installed fonts; Rune's own is the fallback).
        families: ("Segoe UI Variable Text, Segoe UI, Inter", "Consolas"),
        ..AppSpec::new("rune-cal", (420.0, 720.0), initial_state, view)
    };
    rune::set_app_id("dev.runecal.app");
    // The window (title area, taskbar preview, Alt+Tab) shows the icon built into the program.
    #[cfg(windows)]
    rune::set_app_icon_resource(1);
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
        let h = handle.clone();
        rune_cal::window_state::set_hider(move || h.hide());
        install_tray(handle.clone());
        install_toast_clicks(handle.clone());
    })
    .run();
}

/// Shows the panel above the taskbar button, or minimizes it.
fn toggle(h: &AppHandle<State>) {
    if h.is_minimized() == Some(true) || !h.is_visible() {
        if rune_cal::window_state::just_minimized_by_focus_loss() {
            return; // this click is what took the focus away; it meant to close the panel
        }
        open_panel(h);
    } else {
        h.minimize();
    }
}

/// Shows the panel where it belongs.
fn open_panel(h: &AppHandle<State>) {
    #[cfg(windows)]
    if let Some((x, y, ..)) = rune_cal::placement::win::panel_placement(rune_cal::window_state::panel_size()) {
        h.set_position((x, y));
    }
    h.open();
}

fn install_tray(h: AppHandle<State>) {
    use rune_cal::tray::{QUIT, TOGGLE, icon_rgba, menu};
    let spec = TraySpec::new("dev.runecal.app", "rune-cal", TrayIcon::rgba(32, 32, icon_rgba(32))).tooltip("rune-cal").menu(menu());
    let result = Tray::new(spec, move |ev| match ev {
        TrayEvent::Activate { .. } => toggle(&h),
        TrayEvent::Menu(id) if id == TOGGLE => toggle(&h),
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
        rune_cal::toast::Activation::Show => open_panel(&h),
    });
}
