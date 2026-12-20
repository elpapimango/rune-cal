//! Searching across the visible calendars.

use jiff::Timestamp;

use crate::model::Event;
use crate::provider::EventProvider;

/// Events in `[from, to)` whose title, location, organizer or description contains `text`
/// (ignoring case), in start order, at most `limit`. A blank search finds nothing.
pub fn search(p: &dyn EventProvider, text: &str, from: Timestamp, to: Timestamp, limit: usize) -> Vec<Event> {
    let needle = text.trim().to_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }
    let has = |s: &Option<String>| s.as_deref().is_some_and(|s| s.to_lowercase().contains(&needle));
    p.events_in(from, to)
        .into_iter()
        .filter(|e| e.title.to_lowercase().contains(&needle) || has(&e.location) || has(&e.organizer) || has(&e.description))
        .take(limit)
        .collect()
}
