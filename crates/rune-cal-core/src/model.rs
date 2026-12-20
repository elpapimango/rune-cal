//! The event model shared by every source and every view.

use jiff::{SignedDuration, Timestamp, civil::Date};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SourceId(pub String);
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CalendarId(pub String);
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct EventId(pub String);

/// A point in time. An all-day end date is exclusive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventTime {
    Timed(Timestamp),
    AllDay(Date),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Busy {
    Busy,
    Free,
    Tentative,
    OutOfOffice,
}

/// A reminder from the calendar data (iCal VALARM). `before` of zero means at the start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Alarm {
    pub before: SignedDuration,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub id: EventId,
    pub calendar: CalendarId,
    pub title: String,
    pub location: Option<String>,
    pub organizer: Option<String>,
    pub description: Option<String>,
    pub start: EventTime,
    pub end: EventTime,
    pub busy: Busy,
    pub cancelled: bool,
    pub meeting_link: Option<String>,
    pub recurring: bool,
    pub alarms: Vec<Alarm>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CalendarInfo {
    pub id: CalendarId,
    pub source: SourceId,
    pub name: String,
    /// 0xRRGGBB
    pub color: u32,
    pub visible: bool,
}
