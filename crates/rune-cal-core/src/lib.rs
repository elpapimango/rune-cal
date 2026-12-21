//! rune-cal-core: calendar data, sources, recurrence, reminders. No UI dependency.

pub mod cache;
pub mod caldav;
pub mod fetch;
pub mod model;
pub mod net;
pub mod provider;
pub mod query;
pub mod recur;
pub mod reminders;
pub mod rss;
pub mod secrets;
pub mod settings;
pub mod sources;
pub mod sync;
pub mod tz;

#[cfg(feature = "fake")]
pub mod fake;
pub mod ical;
pub mod layout;
pub mod links;
pub mod weeks;
