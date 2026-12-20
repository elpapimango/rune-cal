//! Which reminders are due. Pure logic: the app feeds it upcoming events and the clock, and shows
//! a toast for each result. A fired set remembers what was announced so nothing repeats.

use std::collections::HashMap;
use std::io;
use std::path::Path;

use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};

use crate::model::{CalendarId, Event, EventTime};
use crate::settings::{ReminderMode, ReminderRules as SavedRules};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlarmMode {
    /// Use the alarms in the calendar data; where an event has none, use `offsets`.
    CalendarOwn,
    /// Ignore the calendar's alarms and use `offsets`.
    MyRules,
    Off,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReminderRules {
    pub mode: AlarmMode,
    /// How long before the start; zero is "at the start".
    pub offsets: Vec<SignedDuration>,
    pub notify_all_day: bool,
}

impl ReminderRules {
    /// The saved setting (my minutes before, plus at start, and the mode) as rules.
    pub fn from_saved(saved: &SavedRules, mode: ReminderMode) -> Self {
        let mut offsets: Vec<SignedDuration> = saved.before_min.iter().map(|m| SignedDuration::from_mins(i64::from(*m))).collect();
        if saved.at_start {
            offsets.push(SignedDuration::ZERO);
        }
        let mode = match mode {
            ReminderMode::Calendar => AlarmMode::CalendarOwn,
            ReminderMode::Mine => AlarmMode::MyRules,
            ReminderMode::Off => AlarmMode::Off,
        };
        ReminderRules { mode, offsets, notify_all_day: false }
    }
}

#[derive(Clone, Debug)]
pub struct Reminder {
    pub event: Event,
    pub due: Timestamp,
    pub offset: SignedDuration,
}

#[derive(Clone, Debug, Default)]
pub struct FiredSet {
    /// key -> when it was due (unix seconds), kept for a week so the file does not grow.
    fired: HashMap<String, i64>,
}

#[derive(Serialize, Deserialize, Default)]
struct Saved {
    #[serde(default)]
    fired: Vec<(String, i64)>,
}

impl FiredSet {
    pub fn len(&self) -> usize {
        self.fired.len()
    }
    pub fn is_empty(&self) -> bool {
        self.fired.is_empty()
    }

    pub fn load(path: &Path) -> Self {
        let saved: Saved = std::fs::read_to_string(path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default();
        FiredSet { fired: saved.fired.into_iter().collect() }
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let saved = Saved { fired: self.fired.iter().map(|(k, v)| (k.clone(), *v)).collect() };
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, toml::to_string(&saved).map_err(io::Error::other)?)?;
        std::fs::rename(&tmp, path)
    }

    fn prune(&mut self, now: Timestamp) {
        let cutoff = now.as_second() - 7 * 86400;
        self.fired.retain(|_, due| *due >= cutoff);
    }
}

fn start_of(e: &Event, notify_all_day: bool) -> Option<Timestamp> {
    match e.start {
        EventTime::Timed(t) => Some(t),
        EventTime::AllDay(d) if notify_all_day => d.to_zoned(TimeZone::system()).ok().map(|z| z.timestamp()),
        EventTime::AllDay(_) => None,
    }
}

fn is_over(e: &Event, now: Timestamp) -> bool {
    matches!(e.end, EventTime::Timed(end) if end <= now && matches!(e.start, EventTime::Timed(s) if end > s))
}

/// The reminders that became due in the last `lookback` (so ones missed while the computer slept
/// still show, once, and older ones are dropped). Marks what it returns as fired.
pub fn due_reminders(
    events: &[Event],
    calendar_rules: &dyn Fn(&CalendarId) -> Option<ReminderRules>,
    global: &ReminderRules,
    fired: &mut FiredSet,
    now: Timestamp,
    lookback: SignedDuration,
) -> Vec<Reminder> {
    fired.prune(now);
    let mut out = Vec::new();
    for e in events.iter().filter(|e| !e.cancelled) {
        let rules = calendar_rules(&e.calendar).unwrap_or_else(|| global.clone());
        let Some(start) = start_of(e, rules.notify_all_day) else { continue };
        if rules.mode == AlarmMode::Off || is_over(e, now) {
            continue;
        }
        let offsets: Vec<SignedDuration> = match rules.mode {
            AlarmMode::CalendarOwn if !e.alarms.is_empty() => e.alarms.iter().map(|a| a.before).collect(),
            _ => rules.offsets.clone(),
        };
        for offset in offsets {
            let due = start - offset;
            if due > now || now.duration_since(due) > lookback {
                continue;
            }
            let key = format!("{}|{}|{}", e.id.0, start.as_second(), offset.as_secs());
            if fired.fired.contains_key(&key) {
                continue;
            }
            fired.fired.insert(key, due.as_second());
            out.push(Reminder { event: e.clone(), due, offset });
        }
    }
    out.sort_by_key(|r| r.due);
    out
}
