//! The calendar sources as the app sees them: the saved list, the add/edit form, and a status
//! line. The address typed in the form goes to the secret store and nowhere else.

use std::path::{Path, PathBuf};

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use rune::TextEdit;
use rune_cal_core::fetch::normalize_url;
use rune_cal_core::model::SourceId;
use rune_cal_core::secrets::SecretStore;
use rune_cal_core::sources::{SourcesFile, StoredSource};
use rune_cal_core::sync::{SourceManager, palette_color};

use crate::State;

/// How often one source is checked, as the form offers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PollChoice {
    /// Follow the setting for all calendars.
    Default,
    Manual,
    Minutes(u32),
}

impl PollChoice {
    pub const ALL: [PollChoice; 6] = [PollChoice::Default, PollChoice::Manual, PollChoice::Minutes(5), PollChoice::Minutes(15), PollChoice::Minutes(30), PollChoice::Minutes(60)];

    pub fn label(self) -> String {
        match self {
            PollChoice::Default => "Default".into(),
            PollChoice::Manual => "Never".into(),
            PollChoice::Minutes(60) => "1 hour".into(),
            PollChoice::Minutes(m) => format!("{m} min"),
        }
    }

    fn minutes(self) -> Option<u32> {
        match self {
            PollChoice::Default => None,
            PollChoice::Manual => Some(0),
            PollChoice::Minutes(m) => Some(m),
        }
    }

    fn from_minutes(m: Option<u32>) -> Self {
        match m {
            None => PollChoice::Default,
            Some(0) => PollChoice::Manual,
            Some(m) => PollChoice::Minutes(m),
        }
    }
}

/// The add/edit form's choices; the name and address are the text fields on `State`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Editor {
    /// `None` while adding a new calendar.
    pub id: Option<String>,
    pub poll: PollChoice,
    pub color: u32,
    pub error: Option<String>,
    /// A CalDAV account (address, user, password) instead of a calendar link.
    pub caldav: bool,
    /// A news feed (RSS or Atom), shown as all-day entries.
    pub rss: bool,
}

/// What the status line says.
pub struct Status {
    pub text: String,
    pub failed: bool,
    pub refreshing: bool,
}

impl State {
    /// The reminders due at `now` (at most `LOOKBACK` late). They are marked as fired and saved.
    pub fn check_reminders(&mut self, now: Timestamp) -> Vec<rune_cal_core::reminders::Reminder> {
        use jiff::SignedDuration;
        use rune_cal_core::reminders::{ReminderRules, due_reminders};
        let rules = ReminderRules::from_saved(&self.app.reminder_rules, self.app.reminder_mode);
        let lookback = SignedDuration::from_mins(15);
        let from = now - lookback;
        let to = now + SignedDuration::from_hours(24);
        let events = self.provider.events_in(from, to);
        let due = due_reminders(&events, &|_| None, &rules, &mut self.fired, now, lookback);
        if !due.is_empty()
            && let Some(p) = &self.fired_path
        {
            let _ = self.fired.save(p);
        }
        due
    }

    /// Opens a link from calendar data through Windows, if the allowlist accepts it.
    pub fn open_link(&self, url: &str) {
        open_link(url, self.app.open_teams_zoom_in_app);
    }

    /// A state over the real sources kept in `dir` (`sources.toml`, `cache/`); addresses are in `secrets`.
    pub fn real(today: Date, now: Timestamp, tz: TimeZone, dir: PathBuf, secrets: Box<dyn SecretStore>) -> Self {
        let mut s = Self::fake(today, now, tz);
        let path = dir.join("sources.toml");
        let sources = SourcesFile::load(&path);
        let poll = s.app.poll_default;
        let manager = SourceManager::new(sources.source.iter().map(StoredSource::to_config).collect(), secrets, dir.join("cache"), poll);
        sources.apply(&manager);
        s.provider = Box::new(manager.provider());
        s.manager = Some(manager);
        s.sources = sources;
        s.sources_path = Some(path);
        let fired_path = dir.join("fired.toml");
        s.fired = rune_cal_core::reminders::FiredSet::load(&fired_path);
        s.fired_path = Some(fired_path);
        s.reminders_on = true;
        s
    }

    /// Where the sources live, beside the settings.
    pub fn default_data_dir() -> Option<PathBuf> {
        Self::default_settings_path().and_then(|p| p.parent().map(Path::to_path_buf))
    }

    pub fn save_sources(&self) {
        if let Some(path) = &self.sources_path
            && let Err(e) = self.sources.save(path)
        {
            eprintln!("rune-cal: could not save the calendar list: {e}");
        }
    }

    pub fn start_edit(&mut self, id: Option<&str>) {
        self.edit_name = TextEdit::new("");
        self.edit_url = TextEdit::default().secure();
        self.edit_user = TextEdit::new("");
        self.edit_password = TextEdit::default().secure();
        self.editor = Some(match id.and_then(|id| self.sources.source.iter().find(|s| s.id == id)) {
            Some(src) => {
                self.edit_name = TextEdit::new(src.name.clone());
                Editor {
                    id: Some(src.id.clone()),
                    poll: PollChoice::from_minutes(src.poll_minutes),
                    color: src.color.unwrap_or_else(|| palette_color(0)),
                    error: None,
                    caldav: src.kind == "caldav",
                    rss: src.kind == "rss",
                }
            }
            None => Editor { id: None, poll: PollChoice::Default, color: palette_color(self.sources.source.len()), error: None, caldav: false, rss: false },
        });
    }

    pub fn cancel_edit(&mut self) {
        self.editor = None;
        self.edit_name = TextEdit::new("");
        self.edit_url = TextEdit::default().secure();
        self.edit_user = TextEdit::new("");
        self.edit_password = TextEdit::default().secure();
    }

    /// Saves the form. On a mistake the form stays open with the message (which never repeats the address).
    pub fn save_edit(&mut self) -> Result<(), String> {
        let Some(ed) = self.editor.clone() else { return Ok(()) };
        let name = self.edit_name.text.trim().to_string();
        let url = self.edit_url.text.trim().to_string();
        let fail = |s: &mut State, msg: &str| {
            if let Some(e) = &mut s.editor {
                e.error = Some(msg.to_string());
            }
            Err(msg.to_string())
        };
        let user = self.edit_user.text.trim().to_string();
        let password = self.edit_password.text.clone();
        let mut secret = url.clone();
        if ed.caldav {
            let any = !url.is_empty() || !user.is_empty() || !password.is_empty();
            if ed.id.is_none() || any {
                if url.is_empty() {
                    return fail(self, "Enter the server address");
                }
                if user.is_empty() {
                    return fail(self, "Enter the user name");
                }
                if password.is_empty() {
                    return fail(self, "Enter the password (for iCloud, an app-specific password)");
                }
                if let Err(e) = normalize_url(&url) {
                    let msg = e.to_string();
                    return fail(self, &msg);
                }
                secret = rune_cal_core::caldav::CalDavAccount { url: url.clone(), user, password }.to_secret();
            } else {
                secret.clear();
            }
        } else {
            if ed.id.is_none() && url.is_empty() {
                return fail(self, "Paste the calendar's address (an https:// or webcal:// link)");
            }
            if !url.is_empty()
                && let Err(e) = normalize_url(&url)
            {
                let msg = e.to_string();
                return fail(self, &msg);
            }
        }
        let id = ed.id.clone().unwrap_or_else(|| format!("s{}", Timestamp::now().as_millisecond()));
        let visible = self.sources.source.iter().find(|s| s.id == id).is_none_or(|s| s.visible);
        let stored = StoredSource {
            id: id.clone(),
            name,
            kind: if ed.caldav {
                "caldav"
            } else if ed.rss {
                "rss"
            } else {
                "ical"
            }
            .into(),
            poll_minutes: ed.poll.minutes(),
            enabled: true,
            visible,
            color: Some(ed.color),
        };
        let address = (!secret.is_empty()).then_some(secret.as_str());
        if let Some(m) = &self.manager {
            if ed.id.is_some() {
                m.update_source(stored.to_config(), address);
            } else {
                m.add_source(stored.to_config(), address.unwrap_or_default());
            }
            let sid = SourceId(id.clone());
            m.set_color(&sid, ed.color);
            m.set_name(&sid, &stored.name);
            m.set_visible(&sid, visible);
        }
        match self.sources.source.iter_mut().find(|s| s.id == id) {
            Some(slot) => *slot = stored,
            None => self.sources.source.push(stored),
        }
        self.save_sources();
        self.cancel_edit();
        Ok(())
    }

    pub fn remove_source(&mut self, id: &str) {
        if let Some(m) = &self.manager {
            m.remove_source(&SourceId(id.to_string()));
        }
        self.sources.source.retain(|s| s.id != id);
        self.save_sources();
        self.cancel_edit();
    }

    pub fn set_source_visible(&mut self, id: &str, visible: bool) {
        if let Some(src) = self.sources.source.iter_mut().find(|s| s.id == id) {
            src.visible = visible;
        }
        if let Some(m) = &self.manager {
            m.set_visible(&SourceId(id.to_string()), visible);
        }
        self.save_sources();
    }

    pub fn refresh_now(&self) {
        if let Some(m) = &self.manager {
            m.refresh_now();
        }
    }

    /// One line about how the sources are doing, or `None` with no sources.
    pub fn status(&self) -> Option<Status> {
        let m = self.manager.as_ref()?;
        if self.sources.source.is_empty() {
            return None;
        }
        let mut refreshing = false;
        let mut failure: Option<String> = None;
        let mut oldest: Option<Timestamp> = None;
        let mut never = false;
        for src in self.sources.source.iter().filter(|s| s.enabled) {
            let st = m.status(&SourceId(src.id.clone()));
            refreshing |= st.refreshing;
            if let (None, Some(err)) = (&failure, &st.last_error) {
                let name = if src.name.is_empty() { "a calendar" } else { src.name.as_str() };
                failure = Some(format!("Couldn't update {name}: {err}"));
            }
            match st.last_ok {
                Some(t) => oldest = Some(oldest.map_or(t, |o| o.min(t))),
                None => never = true,
            }
        }
        if refreshing {
            return Some(Status { text: "Updating...".into(), failed: false, refreshing: true });
        }
        if let Some(f) = failure {
            return Some(Status { text: f, failed: true, refreshing: false });
        }
        match (oldest, never) {
            (Some(t), false) => Some(Status { text: format!("Updated {}", crate::fmt::clock(t, &self.tz)), failed: false, refreshing: false }),
            _ => None,
        }
    }

    /// Changes whenever something the status line shows changes.
    pub fn status_fingerprint(&self) -> u64 {
        let Some(m) = &self.manager else { return 0 };
        let mut h: u64 = 1469598103934665603;
        for src in &self.sources.source {
            let st = m.status(&SourceId(src.id.clone()));
            for v in [st.refreshing as u64, st.last_ok.map_or(0, |t| t.as_second() as u64), st.last_error.is_some() as u64, u64::from(st.consecutive_failures)] {
                h = (h ^ v).wrapping_mul(1099511628211);
            }
        }
        h
    }
}

#[cfg(windows)]
pub fn open_in_windows(url: &str) {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (verb, target) = (wide("open"), wide(url));
    unsafe {
        ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), target.as_ptr(), std::ptr::null(), std::ptr::null(), 1);
    }
}

#[cfg(not(windows))]
pub fn open_in_windows(_url: &str) {}

/// Opens a link through Windows if the allowlist accepts it.
pub fn open_link(url: &str, teams_zoom_in_app: bool) {
    use rune_cal_core::links::{LinkAction, classify_link};
    match classify_link(url, teams_zoom_in_app) {
        LinkAction::Open(u) => open_in_windows(&u),
        LinkAction::Refuse => eprintln!("rune-cal: refused to open a link with an unsupported address"),
    }
}
