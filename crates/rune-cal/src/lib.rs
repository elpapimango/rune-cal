//! rune-cal: a read-only calendar panel built with Rune.

pub mod chrome;
pub mod fmt;
pub mod placement;
pub mod theme;
pub mod tray;
pub mod views;

use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan};
use rune::{Cx, El, KeyEvent, Tx, WindowBackdrop, col, el};
use rune_cal_core::fake::FakeProvider;
use rune_cal_core::layout::{RowSpec, anchored_scroll, day_minutes, zoom_in, zoom_out};
use rune_cal_core::model::CalendarId;
use rune_cal_core::provider::EventProvider;
use rune_cal_core::weeks::{FirstDay, WeekNumbering, default_numbering};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewKind {
    Day,
    Agenda,
}

impl ViewKind {
    pub const ALL: [ViewKind; 2] = [ViewKind::Day, ViewKind::Agenda];
    pub fn label(self) -> &'static str {
        match self {
            ViewKind::Day => "Day",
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
        Self {
            show_weekends: false,
            first_day: FirstDay::Sunday,
            numbering: default_numbering(FirstDay::Sunday),
            resolution_min: 30,
            day_start_hour: 7,
            day_end_hour: 19,
            all_day_hours: false,
        }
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
    pub provider: Box<dyn EventProvider>,
    /// Scroll the Day timeline to the current time (or the first event) on the next poll.
    pub scroll_pending: bool,
    /// Where the Day timeline is scrolled to, and how tall its viewport is (reported by Rune).
    pub scroll_y: f32,
    pub viewport_h: f32,
    /// Set by a zoom: scroll here on the next poll so the anchored time stays put.
    pub scroll_to_y: Option<f32>,
    pub wheel_accum: f32,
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
            provider: Box::new(FakeProvider::new(today, tz.clone())),
            tz,
            scroll_pending: true,
            scroll_y: 0.0,
            viewport_h: 500.0,
            scroll_to_y: None,
            wheel_accum: 0.0,
        }
    }

    pub fn color_of(&self, cal: &CalendarId) -> u32 {
        self.provider.calendars().iter().find(|c| &c.id == cal).map_or(0x888888, |c| c.color)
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
        Self::fake(now.date(), now.timestamp(), now.time_zone().clone())
    }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let dark = cx.system_dark();
    let backdrop_active = cx.window_backdrop() != WindowBackdrop::None;
    let t = theme::tokens(dark, backdrop_active);
    let cs = chrome::ChromeState { tokens: t, insets: cx.chrome_insets(), pinned: s.pinned };
    let body = match s.view {
        ViewKind::Day => views::day::day_view(s, &t),
        ViewKind::Agenda => views::agenda::agenda_view(s, &t),
    };
    let main = col()
        .w_full()
        .h_full()
        .child(views::header::header(s, &t))
        .child(views::week_strip::week_strip(s, &t))
        .child(body);
    let mut root = el().w_full().h_full().child(main);
    if s.picker_open {
        root = root.child(el().pin(Some(12.0), Some(84.0), Some(12.0), None).child(views::date_picker::date_picker(s, &t)));
    }
    if s.view_menu_open {
        root = root.child(el().pin(None, Some(84.0), Some(16.0), None).child(views::header::view_menu(s, &t)));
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
    if let Some(y) = s.scroll_to_y.take() {
        tx.scroll_to("day-scroll", 0.0, y);
        changed = true;
    }
    if s.scroll_pending && s.view == ViewKind::Day {
        s.scroll_pending = false;
        let rs = s.row_spec();
        let anchor = if s.selected == s.today { s.minutes_since_day_start(s.now) } else { rs.start_min };
        let y = (anchor.saturating_sub(rs.start_min)) as f32 * views::day::px_per_min(rs.resolution_min);
        tx.scroll_to("day-scroll", 0.0, (y - 120.0).max(0.0));
        changed = true;
    }
    changed
}

/// Ctrl + plus / minus zoom the Day timeline.
pub fn on_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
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
