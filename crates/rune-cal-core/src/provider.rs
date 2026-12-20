//! What the UI asks for. The fake provider and the real source manager both implement it.

use crate::model::{CalendarInfo, Event, EventTime};
use jiff::{Timestamp, ToSpan};

pub trait EventProvider {
    fn calendars(&self) -> Vec<CalendarInfo>;

    /// Events overlapping `[from, to)`, sorted by start. A zero-length event counts when it
    /// starts inside the range.
    fn events_in(&self, from: Timestamp, to: Timestamp) -> Vec<Event>;

    /// The next `limit` events starting at or after `now`, skipping cancelled ones.
    fn up_next(&self, now: Timestamp, limit: usize) -> Vec<Event> {
        let horizon = now + (24 * 30).hours();
        self.events_in(now, horizon)
            .into_iter()
            .filter(|e| !e.cancelled && starts_at_or_after(e, now))
            .take(limit)
            .collect()
    }
}

fn starts_at_or_after(e: &Event, now: Timestamp) -> bool {
    match e.start {
        EventTime::Timed(t) => t >= now,
        // An all-day event has no start instant; it is never "up next".
        EventTime::AllDay(_) => false,
    }
}
