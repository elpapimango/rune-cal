//! rune-cal-core: calendar data, sources, recurrence, reminders. No UI dependency.

pub mod model;
pub mod provider;
pub mod settings;

#[cfg(feature = "fake")]
pub mod fake;
pub mod layout;
pub mod weeks;
