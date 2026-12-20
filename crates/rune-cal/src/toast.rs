//! Reminder toasts through Windows notifications (`rune-notify`). The toast has a Join button when
//! the event has a meeting link; clicking it opens the link, clicking the toast shows the panel.

use rune_cal_core::reminders::Reminder;
use rune_notify::{Click, Identity, Notification};

use crate::fmt;

pub const APP_ID: &str = "dev.runecal.app";

/// Gives the process its notification identity. Call once at start-up, before the window opens.
pub fn register() {
    if let Err(e) = rune_notify::register(&Identity::new(APP_ID, "rune-cal")) {
        eprintln!("rune-cal: toasts are unavailable: {e}");
    }
}

/// The text of a reminder: title, then when it starts and where.
pub fn text_of(r: &Reminder, tz: &jiff::tz::TimeZone) -> (String, String) {
    let when = match r.event.start {
        rune_cal_core::model::EventTime::Timed(t) => {
            let mins = r.offset.as_secs() / 60;
            if mins > 0 { format!("{} (in {} min)", fmt::clock(t, tz), mins) } else { format!("{} (now)", fmt::clock(t, tz)) }
        }
        rune_cal_core::model::EventTime::AllDay(_) => "All day".to_string(),
    };
    let body = match &r.event.location {
        Some(l) if !l.is_empty() => format!("{when}\n{l}"),
        _ => when,
    };
    (r.event.title.clone(), body)
}

pub fn show(r: &Reminder, tz: &jiff::tz::TimeZone) {
    let (title, body) = text_of(r, tz);
    let id = format!("{}-{}", r.event.id.0, r.due.as_second());
    let mut n = Notification::new(id, title).body(body).group("events").sound(true);
    if let Some(link) = &r.event.meeting_link {
        n = n.info("link", link.clone()).action("join", "Join");
    }
    if !rune_notify::post(&n) {
        eprintln!("rune-cal: a reminder could not be shown");
    }
}

/// What a click on a toast should do.
pub enum Activation {
    Join(String),
    Show,
}

pub fn activation(c: &Click) -> Activation {
    match (c.action(), c.get("link")) {
        (Some("join"), Some(link)) => Activation::Join(link.to_string()),
        _ => Activation::Show,
    }
}
