//! rune-cal-core: calendar data, sources, recurrence, reminders. No UI dependency.

pub mod model;
pub mod provider;
pub mod recur;
pub mod settings;
pub mod tz;

#[cfg(feature = "fake")]
pub mod fake;
pub mod ical;
pub mod layout;
pub mod weeks;
