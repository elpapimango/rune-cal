//! User settings, stored as TOML under `%APPDATA%\rune-cal\settings.toml`.

use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::layout::RESOLUTIONS;
use crate::weeks::{FirstDay, WeekNumbering, default_numbering};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeChoice {
    Light,
    Dark,
    System,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FocusLoss {
    Stay,
    Minimize,
    /// Hide the window altogether (no taskbar button); the app stays in the tray.
    Close,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProxyMode {
    /// What Windows is set to use (setup script, automatic detection or a manual proxy).
    System,
    /// Always connect directly.
    None,
}

/// How heavy text is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextWeight {
    Thin,
    Light,
    Regular,
}

/// What gives an item its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ColorBy {
    /// Busy, tentative, free or out of office.
    Status,
    Calendar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CloseAction {
    Minimize,
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReminderMode {
    /// The alarms in the calendar's own data, with my times where an event has none.
    Calendar,
    /// Only my times.
    Mine,
    Off,
}

/// My reminder times: minutes before the start, and whether to also notify at the start.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReminderRules {
    pub before_min: Vec<u32>,
    pub at_start: bool,
}

impl Default for ReminderRules {
    fn default() -> Self {
        Self { before_min: vec![5], at_start: true }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub theme: ThemeChoice,
    pub first_day: FirstDay,
    pub week_numbering: WeekNumbering,
    /// `None` = refresh only by hand.
    pub poll_default: Option<Duration>,
    pub focus_loss: FocusLoss,
    pub close_action: CloseAction,
    pub resolution_min: u8,
    pub day_start_hour: u8,
    pub day_end_hour: u8,
    pub all_day_hours: bool,
    pub show_weekends: bool,
    pub open_teams_zoom_in_app: bool,
    pub start_with_windows: bool,
    /// Keeps the window above all others.
    pub always_on_top: bool,
    pub reminder_rules: ReminderRules,
    pub reminder_mode: ReminderMode,
    pub proxy: ProxyMode,
    pub color_by: ColorBy,
    pub text_weight: TextWeight,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemeChoice::System,
            first_day: FirstDay::Sunday,
            week_numbering: default_numbering(FirstDay::Sunday),
            poll_default: Some(Duration::from_secs(15 * 60)),
            focus_loss: FocusLoss::Stay,
            close_action: CloseAction::Minimize,
            resolution_min: 30,
            day_start_hour: 7,
            day_end_hour: 19,
            all_day_hours: false,
            show_weekends: false,
            open_teams_zoom_in_app: true,
            start_with_windows: false,
            always_on_top: true,
            reminder_rules: ReminderRules::default(),
            reminder_mode: ReminderMode::Calendar,
            proxy: ProxyMode::System,
            color_by: ColorBy::Status,
            text_weight: TextWeight::Light,
        }
    }
}

pub const MIN_POLL_MIN: u32 = 5;

/// The file's shape: every field optional, so an older or hand-edited file still loads.
#[derive(Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Raw {
    theme: ThemeChoice,
    first_day: FirstDay,
    week_numbering: Option<WeekNumbering>,
    poll_minutes: u32,
    focus_loss: FocusLoss,
    close_action: CloseAction,
    resolution_min: u32,
    day_start_hour: u32,
    day_end_hour: u32,
    all_day_hours: bool,
    show_weekends: bool,
    open_teams_zoom_in_app: bool,
    start_with_windows: bool,
    always_on_top: bool,
    reminder_rules: ReminderRules,
    reminder_mode: ReminderMode,
    proxy: ProxyMode,
    color_by: ColorBy,
    text_weight: TextWeight,
}

impl Default for Raw {
    fn default() -> Self {
        Raw::from(&Settings::default())
    }
}

impl From<&Settings> for Raw {
    fn from(s: &Settings) -> Self {
        Raw {
            theme: s.theme,
            first_day: s.first_day,
            week_numbering: Some(s.week_numbering),
            poll_minutes: s.poll_default.map_or(0, |d| (d.as_secs() / 60) as u32),
            focus_loss: s.focus_loss,
            close_action: s.close_action,
            resolution_min: s.resolution_min as u32,
            day_start_hour: s.day_start_hour as u32,
            day_end_hour: s.day_end_hour as u32,
            all_day_hours: s.all_day_hours,
            show_weekends: s.show_weekends,
            open_teams_zoom_in_app: s.open_teams_zoom_in_app,
            start_with_windows: s.start_with_windows,
            always_on_top: s.always_on_top,
            reminder_rules: s.reminder_rules.clone(),
            reminder_mode: s.reminder_mode,
            proxy: s.proxy,
            color_by: s.color_by,
            text_weight: s.text_weight,
        }
    }
}

impl From<Raw> for Settings {
    fn from(r: Raw) -> Self {
        let resolution = if RESOLUTIONS.contains(&r.resolution_min) { r.resolution_min as u8 } else { 30 };
        let start = r.day_start_hour.min(23);
        let end = r.day_end_hour.clamp(start + 1, 24);
        Settings {
            theme: r.theme,
            first_day: r.first_day,
            week_numbering: r.week_numbering.unwrap_or_else(|| default_numbering(r.first_day)),
            poll_default: (r.poll_minutes != 0).then(|| Duration::from_secs(r.poll_minutes.max(MIN_POLL_MIN) as u64 * 60)),
            focus_loss: r.focus_loss,
            close_action: r.close_action,
            resolution_min: resolution,
            day_start_hour: start as u8,
            day_end_hour: end as u8,
            all_day_hours: r.all_day_hours,
            show_weekends: r.show_weekends,
            open_teams_zoom_in_app: r.open_teams_zoom_in_app,
            start_with_windows: r.start_with_windows,
            always_on_top: r.always_on_top,
            reminder_rules: r.reminder_rules,
            reminder_mode: r.reminder_mode,
            proxy: r.proxy,
            color_by: r.color_by,
            text_weight: r.text_weight,
        }
    }
}

impl Settings {
    pub fn default_for_first_day(f: FirstDay) -> WeekNumbering {
        default_numbering(f)
    }

    /// Reads the file. A missing file gives the defaults; a file that does not parse gives the
    /// defaults too, and is kept next to the original as `<name>.bad` so nothing is lost.
    pub fn load(path: &Path) -> Settings {
        let Ok(text) = std::fs::read_to_string(path) else { return Settings::default() };
        match toml::from_str::<Raw>(&text) {
            Ok(raw) => raw.into(),
            Err(_) => {
                let mut bad = path.as_os_str().to_owned();
                bad.push(".bad");
                let _ = std::fs::write(PathBuf::from(bad), &text);
                Settings::default()
            }
        }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = toml::to_string_pretty(&Raw::from(self)).map_err(io::Error::other)?;
        let mut tmp = path.as_os_str().to_owned();
        tmp.push(".tmp");
        let tmp = PathBuf::from(tmp);
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, path)
    }
}
