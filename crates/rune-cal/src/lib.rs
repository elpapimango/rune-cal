//! rune-cal: a read-only calendar panel built with Rune.

pub mod autostart;
pub mod chrome;
pub mod fmt;
pub mod placement;
pub mod sources_state;
pub mod theme;
pub mod toast;
pub mod tray;
pub mod views;
pub mod window_state;

use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan};
use rune::{Cx, El, Key, KeyEvent, TextEdit, Tx, WindowBackdrop, col, el};
use rune_cal_core::fake::FakeProvider;
use rune_cal_core::layout::{RowSpec, anchored_scroll, day_minutes, zoom_in, zoom_out};
use rune_cal_core::model::{Busy, CalendarId, Event};
use rune_cal_core::provider::EventProvider;
use rune_cal_core::settings::{ColorBy, FocusLoss, ProxyMode, Settings, ThemeChoice};
use rune_cal_core::sources::SourcesFile;
use rune_cal_core::sync::SourceManager;
use rune_cal_core::weeks::{FirstDay, WeekNumbering, default_numbering};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewKind {
    Day,
    Week,
    Month,
    Agenda,
}

impl ViewKind {
    pub const ALL: [ViewKind; 4] = [ViewKind::Day, ViewKind::Week, ViewKind::Month, ViewKind::Agenda];
    pub fn label(self) -> &'static str {
        match self {
            ViewKind::Day => "Day",
            ViewKind::Week => "Week",
            ViewKind::Month => "Month",
            ViewKind::Agenda => "Agenda",
        }
    }
}

/// The view-related settings. Task 5 maps these from the real `Settings`.
#[derive(Clone, Debug)]
pub struct ViewSettings {
    /// Show Saturday and Sunday. Off by default: the panel shows the work week, Monday to Friday.
    pub show_weekends: bool,
    pub first_day: FirstDay,
    pub numbering: WeekNumbering,
    pub resolution_min: u32,
    pub day_start_hour: u32,
    pub day_end_hour: u32,
    pub all_day_hours: bool,
}

impl Default for ViewSettings {
    fn default() -> Self {
        Self { show_weekends: false, first_day: FirstDay::Sunday, numbering: default_numbering(FirstDay::Sunday), resolution_min: 30, day_start_hour: 7, day_end_hour: 19, all_day_hours: false }
    }
}

/// The colour of each status, readable on both themes with white text on top.
pub fn status_color(b: Busy) -> u32 {
    match b {
        Busy::Busy => 0x2F7AE5,
        Busy::Tentative => 0xC27C0E,
        Busy::Free => 0x2E8F57,
        Busy::OutOfOffice => 0x8E5BD0,
    }
}

pub struct State {
    pub pinned: bool,
    pub today: Date,
    pub now: Timestamp,
    pub tz: TimeZone,
    pub selected: Date,
    pub view: ViewKind,
    pub view_menu_open: bool,
    pub picker_open: bool,
    pub picker_month: Date,
    pub settings: ViewSettings,
    /// The saved settings; `settings` above is derived from them (`apply_settings`).
    pub app: Settings,
    pub settings_path: Option<std::path::PathBuf>,
    pub settings_open: bool,
    pub menu_open: bool,
    pub provider: Box<dyn EventProvider>,
    /// The background fetcher; `None` over the fake provider.
    pub manager: Option<SourceManager>,
    pub sources: SourcesFile,
    pub sources_path: Option<std::path::PathBuf>,
    /// Scroll position of the settings and calendar screens: offset, range, visible height.
    pub settings_scroll: [f32; 3],
    pub sources_scroll: [f32; 3],
    /// The calendars screen (opened from the settings), and its add/edit form.
    pub sources_open: bool,
    pub editor: Option<sources_state::Editor>,
    pub edit_name: TextEdit,
    /// The address is a secret: shown only while typed, and kept only in the credential store.
    pub edit_url: TextEdit,
    /// CalDAV form: the account's user name and password (an app-specific password for iCloud).
    pub edit_user: TextEdit,
    pub edit_password: TextEdit,
    /// What the status line showed last, so a change redraws.
    pub status_fp: u64,
    /// The search box; a non-blank search replaces the day with its results.
    pub search: TextEdit,
    /// Whether reminders are announced (real calendars only; the sample data never notifies).
    pub reminders_on: bool,
    /// The Run key and the program it should start; `None` leaves the registry alone (tests, sample data).
    pub autostart: Option<(Box<dyn autostart::RunKey>, std::path::PathBuf)>,
    pub fired: rune_cal_core::reminders::FiredSet,
    pub fired_path: Option<std::path::PathBuf>,
    pub reminder_checked_at: i64,
    /// Scroll the Day timeline to the current time (or the first event) on the next poll.
    pub scroll_pending: bool,
    /// Where the Day timeline is scrolled to, and how tall its viewport is (reported by Rune).
    pub scroll_y: f32,
    pub viewport_h: f32,
    /// Set by a zoom: scroll here on the next poll so the anchored time stays put.
    pub scroll_to_y: Option<f32>,
    pub wheel_accum: f32,
    /// Outer position and size in physical pixels, updated as the window moves; saved once it settles.
    pub geometry: Option<window_state::Geometry>,
    pub geometry_changed_at: Option<Timestamp>,
    /// The colour scheme last handed to Rune, so a settings change is applied once.
    pub scheme_applied: Option<ThemeChoice>,
}

impl State {
    /// A state over the fake provider, with a fixed clock (used by the spike and by tests).
    pub fn fake(today: Date, now: Timestamp, tz: TimeZone) -> Self {
        Self {
            pinned: false,
            today,
            now,
            selected: today,
            view: ViewKind::Day,
            view_menu_open: false,
            picker_open: false,
            picker_month: today.first_of_month(),
            settings: ViewSettings::default(),
            app: Settings::default(),
            settings_path: None,
            settings_open: false,
            menu_open: false,
            provider: Box::new(FakeProvider::new(today, tz.clone())),
            manager: None,
            sources: SourcesFile::default(),
            sources_path: None,
            sources_open: false,
            settings_scroll: [0.0; 3],
            sources_scroll: [0.0; 3],
            editor: None,
            edit_name: TextEdit::new(""),
            edit_url: TextEdit::new(""),
            edit_user: TextEdit::new(""),
            edit_password: TextEdit::default().secure(),
            status_fp: 0,
            search: TextEdit::new(""),
            reminders_on: false,
            autostart: None,
            fired: Default::default(),
            fired_path: None,
            reminder_checked_at: 0,
            tz,
            scroll_pending: true,
            scroll_y: 0.0,
            viewport_h: 500.0,
            scroll_to_y: None,
            wheel_accum: 0.0,
            geometry: None,
            geometry_changed_at: None,
            scheme_applied: None,
        }
    }

    /// Where the settings live: `%APPDATA%\\rune-cal\\settings.toml`.
    pub fn default_settings_path() -> Option<std::path::PathBuf> {
        std::env::var_os("APPDATA").map(|d| std::path::PathBuf::from(d).join("rune-cal").join("settings.toml"))
    }

    /// Rebuilds the view settings from the saved ones.
    pub fn apply_settings(&mut self) {
        let a = &self.app;
        self.settings = ViewSettings {
            show_weekends: a.show_weekends,
            first_day: a.first_day,
            numbering: a.week_numbering,
            resolution_min: a.resolution_min as u32,
            day_start_hour: a.day_start_hour as u32,
            day_end_hour: a.day_end_hour as u32,
            all_day_hours: a.all_day_hours,
        };
        self.scroll_pending = true;
    }

    /// Changes a setting, applies it to the views and writes the file.
    pub fn update_app(&mut self, f: impl FnOnce(&mut Settings)) {
        let before = self.app.start_with_windows;
        let top_before = self.app.always_on_top;
        let proxy_before = self.app.proxy;
        f(&mut self.app);
        #[cfg(windows)]
        if self.app.always_on_top != top_before {
            placement::win::set_foreground_topmost(self.pinned || self.app.always_on_top);
        }
        let _ = top_before;
        if self.app.start_with_windows != before
            && let Some((key, exe)) = &self.autostart
            && let Err(e) = autostart::apply(key.as_ref(), self.app.start_with_windows, exe)
        {
            eprintln!("rune-cal: could not change start with Windows: {e}");
        }
        if let Some(m) = &self.manager {
            m.set_default_poll(self.app.poll_default);
        }
        if self.app.proxy != proxy_before {
            rune_cal_core::net::set_use_system_proxy(self.app.proxy == ProxyMode::System);
            if let Some(m) = &self.manager {
                m.refresh_now();
            }
        }
        self.apply_settings();
        self.save_settings();
    }

    pub fn save_settings(&self) {
        if let Some(path) = &self.settings_path
            && let Err(e) = self.app.save(path)
        {
            eprintln!("rune-cal: could not save settings: {e}");
        }
    }

    /// Escape: closes whatever is open and returns false; with nothing open, returns true when
    /// the window should minimize.
    pub fn close_popups(&mut self) {
        self.menu_open = false;
        self.picker_open = false;
        self.view_menu_open = false;
    }

    pub fn escape(&mut self) -> bool {
        if self.editor.is_some() {
            self.cancel_edit();
            return false;
        }
        if !self.search.text.is_empty() {
            self.search = TextEdit::new("");
            return false;
        }
        if self.sources_open {
            self.sources_open = false;
            return false;
        }
        if self.menu_open || self.settings_open || self.picker_open || self.view_menu_open {
            self.menu_open = false;
            self.settings_open = false;
            self.picker_open = false;
            self.view_menu_open = false;
            return false;
        }
        window_state::on_event(&self.window_state(), window_state::Event::Escape) == window_state::Action::Minimize
    }

    pub fn window_state(&self) -> window_state::WindowState {
        window_state::WindowState { pinned: self.pinned, focus_loss: self.app.focus_loss, close_action: self.app.close_action }
    }

    pub fn color_of(&self, cal: &CalendarId) -> u32 {
        self.provider.calendars().iter().find(|c| &c.id == cal).map_or(0x888888, |c| c.color)
    }

    /// An item's colour: by its status or its calendar, as set.
    pub fn event_color(&self, e: &Event) -> u32 {
        match self.app.color_by {
            ColorBy::Calendar => self.color_of(&e.calendar),
            ColorBy::Status => status_color(e.busy),
        }
    }

    /// `[midnight, next midnight)` of a local day.
    pub fn day_range(&self, d: Date) -> (Timestamp, Timestamp) {
        let z = |d: Date| d.to_zoned(self.tz.clone()).unwrap().timestamp();
        (z(d), z(d.checked_add(1.day()).unwrap()))
    }

    pub fn minutes_since_day_start(&self, ts: Timestamp) -> u32 {
        let (start, _) = self.day_range(self.selected);
        ((ts.as_second() - start.as_second()).max(0) / 60) as u32
    }

    pub fn row_spec(&self) -> RowSpec {
        let s = &self.settings;
        let total = day_minutes(self.selected, &self.tz);
        let (start, end) = if s.all_day_hours { (0, total) } else { (s.day_start_hour * 60, (s.day_end_hour * 60).min(total)) };
        RowSpec { resolution_min: s.resolution_min, start_min: start, end_min: end.max(start + 60) }
    }

    /// One zoom step (`dir` > 0 zooms in), keeping the time `pointer_y` pixels below the top of
    /// the timeline where it is (the middle of the viewport when `None`).
    pub fn zoom_step(&mut self, dir: i32, pointer_y: Option<f32>) {
        let old = self.settings.resolution_min;
        let new = if dir > 0 { zoom_in(old) } else { zoom_out(old) };
        if new == old {
            return;
        }
        let py = pointer_y.unwrap_or(self.viewport_h / 2.0);
        let y = anchored_scroll(self.scroll_y, py, views::day::px_per_min(old), views::day::px_per_min(new));
        self.settings.resolution_min = new;
        self.app.resolution_min = new as u8;
        self.save_settings();
        self.scroll_to_y = Some(y);
        self.scroll_y = y;
    }

    pub fn zoom_in(&mut self, _tx: &mut Tx) {
        self.zoom_step(1, None);
    }

    pub fn zoom_out(&mut self, _tx: &mut Tx) {
        self.zoom_step(-1, None);
    }
}

impl Default for State {
    fn default() -> Self {
        let now = jiff::Zoned::now();
        let mut s = Self::fake(now.date(), now.timestamp(), now.time_zone().clone());
        s.settings_path = Self::default_settings_path();
        if let Some(p) = &s.settings_path {
            s.app = Settings::load(p);
            s.apply_settings();
        }
        s
    }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let dark = match s.app.theme {
        ThemeChoice::Light => false,
        ThemeChoice::Dark => true,
        ThemeChoice::System => cx.system_dark(),
    };
    let backdrop_active = cx.window_backdrop() != WindowBackdrop::None;
    let t = theme::tokens(dark, backdrop_active);
    theme::set_text_weight(s.app.text_weight);
    let cs = chrome::ChromeState { tokens: t, insets: cx.chrome_insets(), pinned: s.pinned };
    if s.sources_open {
        return chrome::frame(views::sources::sources_view(s, &t), &cs);
    }
    if s.settings_open {
        return chrome::frame(views::settings::settings_view(s, &t), &cs);
    }
    let body = match s.view {
        _ if views::search_results::active(s) => views::search_results::search_results(s, &t),
        ViewKind::Day => views::day::day_view(s, &t),
        ViewKind::Week => views::week::week_view(s, &t),
        ViewKind::Month => views::month::month_view(s, &t),
        ViewKind::Agenda => views::agenda::agenda_view(s, &t),
    };
    let searching = views::search_results::active(s);
    let mut main = col().w_full().h_full().child(views::header::header(s, &t));
    // Week and Month show their own days; the strip is for the Day and Agenda views.
    if !searching && matches!(s.view, ViewKind::Day | ViewKind::Agenda) {
        main = main.child(views::week_strip::week_strip(s, &t));
    }
    let main = main.child(body);
    let mut root = el().w_full().h_full().child(main);
    if s.picker_open || s.view_menu_open || s.menu_open {
        // A click anywhere outside the open popup closes it.
        root = root.child(el().key("scrim").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).on_press(|s: &mut State| s.close_popups()));
    }
    if s.picker_open {
        root = root.child(el().pin(Some(12.0), Some(84.0), Some(12.0), None).child(views::date_picker::date_picker(s, &t)));
    }
    if s.view_menu_open {
        root = root.child(el().pin(None, Some(84.0), Some(16.0), None).child(views::header::view_menu(s, &t)));
    }
    if s.menu_open {
        root = root.child(el().pin(None, Some(4.0), Some(12.0), None).child(chrome::more_menu(&t)));
    }
    chrome::frame(root, &cs)
}

/// Keeps the clock and the Day timeline's scroll position up to date.
pub fn poll(s: &mut State, _t: f64, tx: &mut Tx) -> bool {
    let mut changed = false;
    let now = Timestamp::now();
    if now.as_second() - s.now.as_second() >= 30 && s.today == jiff::Zoned::now().date() {
        s.now = now;
        changed = true;
    }
    let fp = s.status_fingerprint();
    let refreshed = fp != s.status_fp;
    if refreshed {
        s.status_fp = fp;
        changed = true;
    }
    // Reminders: every 30 seconds, and straight after a refresh brought new events.
    if s.reminders_on && (refreshed || now.as_second() - s.reminder_checked_at >= 30) {
        s.reminder_checked_at = now.as_second();
        for r in s.check_reminders(now) {
            toast::show(&r, &s.tz);
        }
    }
    if s.scheme_applied != Some(s.app.theme) {
        s.scheme_applied = Some(s.app.theme);
        tx.set_color_scheme(match s.app.theme {
            ThemeChoice::Light => rune::ColorScheme::Light,
            ThemeChoice::Dark => rune::ColorScheme::Dark,
            ThemeChoice::System => rune::ColorScheme::System,
        });
        changed = true;
    }
    if let (Some(at), Some(g), Some(path)) = (s.geometry_changed_at, s.geometry, &s.settings_path)
        && now.as_second() - at.as_second() >= 1
    {
        window_state::save_geometry(path, g);
        s.geometry_changed_at = None;
    }
    if let Some(y) = s.scroll_to_y.take() {
        tx.scroll_to("day-scroll", 0.0, y);
        changed = true;
    }
    if s.scroll_pending && matches!(s.view, ViewKind::Day | ViewKind::Week) {
        s.scroll_pending = false;
        let rs = s.row_spec();
        let anchor = if s.selected == s.today { s.minutes_since_day_start(s.now) } else { rs.start_min };
        let y = (anchor.saturating_sub(rs.start_min)) as f32 * views::day::px_per_min(rs.resolution_min);
        tx.scroll_to("day-scroll", 0.0, (y - 120.0).max(0.0));
        changed = true;
    }
    changed
}

/// Ctrl + plus / minus zoom the Day timeline; Escape closes the open menu or settings, else
/// minimizes the window.
pub fn on_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if ev.key == Key::Escape {
        if s.escape() {
            tx.minimize();
        }
        return true;
    }
    if ev.is_command('=') || ev.is_command('+') {
        s.zoom_in(tx);
        true
    } else if ev.is_command('-') {
        s.zoom_out(tx);
        true
    } else {
        false
    }
}

/// The window was asked to close (Alt+F4, taskbar menu): minimize or quit, as configured.
pub fn on_close_request(s: &mut State, tx: &mut Tx) -> rune::CloseResponse {
    match window_state::on_event(&s.window_state(), window_state::Event::CloseRequested) {
        window_state::Action::Quit => rune::CloseResponse::Close,
        _ => {
            tx.minimize();
            rune::CloseResponse::Defer
        }
    }
}

/// Focus loss (minimize if configured) and window geometry tracking.
pub fn on_window_event(s: &mut State, ev: &rune::WindowEvent, tx: &mut Tx) -> bool {
    use rune::WindowEvent as W;
    match ev {
        W::Focused(true) => {
            #[cfg(windows)]
            placement::win::set_foreground_topmost(s.pinned || s.app.always_on_top);
            // Win+1 or a taskbar click on a panel that just minimized itself for losing focus:
            // that press meant "close", so stay closed.
            if window_state::just_minimized_by_focus_loss() {
                if s.app.focus_loss == FocusLoss::Close {
                    window_state::hide();
                } else {
                    tx.minimize();
                }
            } else if window_state::take_needs_place() {
                #[cfg(windows)]
                placement::win::move_foreground_above_taskbar();
            }
        }
        W::Focused(false) => {
            s.close_popups();
            match window_state::on_event(&s.window_state(), window_state::Event::FocusLost) {
                window_state::Action::Minimize => {
                    window_state::note_focus_minimize();
                    tx.minimize();
                }
                window_state::Action::Hide => {
                    window_state::note_focus_minimize();
                    window_state::hide();
                }
                _ => {}
            }
        }
        W::Moved { x, y } if *x > -30000 => {
            let g = s.geometry.get_or_insert(window_state::Geometry { x: *x, y: *y, w: 0, h: 0 });
            (g.x, g.y) = (*x, *y);
            s.geometry_changed_at = Some(Timestamp::now());
        }
        W::Resized { width: 0, .. } | W::Resized { height: 0, .. } => window_state::mark_hidden(),
        W::Resized { width, height } if *width >= 200 && *height >= 200 => {
            let g = s.geometry.get_or_insert(window_state::Geometry { x: 0, y: 0, w: 0, h: 0 });
            (g.w, g.h) = (*width as i32, *height as i32);
            s.geometry_changed_at = Some(Timestamp::now());
        }
        _ => {}
    }
    false
}
