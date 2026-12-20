//! Window behaviour: what to do on focus loss, close and Escape; remembered size and position.

use rune_cal_core::settings::{CloseAction, FocusLoss};

use crate::placement::Rect;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WindowState {
    pub pinned: bool,
    pub focus_loss: FocusLoss,
    pub close_action: CloseAction,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    FocusLost,
    CloseRequested,
    Escape,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Minimize,
    Quit,
}

pub fn on_event(s: &WindowState, e: Event) -> Action {
    match e {
        Event::FocusLost if !s.pinned && s.focus_loss == FocusLoss::Minimize => Action::Minimize,
        Event::FocusLost => Action::None,
        Event::CloseRequested if s.close_action == CloseAction::Quit => Action::Quit,
        Event::CloseRequested => Action::Minimize,
        Event::Escape => Action::Minimize,
    }
}

/// Outer position and size in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Geometry {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// The saved geometry if enough of it (a 100 px square of the title area) is on the screen.
pub fn usable(g: Geometry, work: Rect) -> Option<Geometry> {
    let visible_x = g.x < work.right - 100 && g.x + g.w > work.left + 100;
    let visible_y = g.y < work.bottom - 100 && g.y + 100 > work.top;
    (g.w >= 200 && g.h >= 200 && visible_x && visible_y).then_some(g)
}

impl Geometry {
    pub fn to_line(self) -> String {
        format!("{} {} {} {}", self.x, self.y, self.w, self.h)
    }

    pub fn from_line(s: &str) -> Option<Geometry> {
        let v: Vec<i32> = s.split_whitespace().map(|p| p.parse().ok()).collect::<Option<_>>()?;
        match v[..] {
            [x, y, w, h] => Some(Geometry { x, y, w, h }),
            _ => None,
        }
    }
}

use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static FOCUS_MINIMIZED_AT: AtomicI64 = AtomicI64::new(0);

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// Call when the window was minimized because it lost focus.
pub fn note_focus_minimize() {
    FOCUS_MINIMIZED_AT.store(now_ms(), Ordering::Relaxed);
}

/// True just after a focus-loss minimize: a tray or taskbar click that caused that focus loss
/// must not immediately reopen the window it meant to close.
pub fn just_minimized_by_focus_loss() -> bool {
    now_ms() - FOCUS_MINIMIZED_AT.load(Ordering::Relaxed) < 400
}

pub fn geometry_path(settings_path: &std::path::Path) -> Option<PathBuf> {
    settings_path.parent().map(|d| d.join("window.txt"))
}

pub fn load_geometry(settings_path: &std::path::Path) -> Option<Geometry> {
    Geometry::from_line(&std::fs::read_to_string(geometry_path(settings_path)?).ok()?)
}

pub fn save_geometry(settings_path: &std::path::Path, g: Geometry) {
    if let Some(p) = geometry_path(settings_path) {
        let _ = std::fs::write(p, g.to_line());
    }
}
