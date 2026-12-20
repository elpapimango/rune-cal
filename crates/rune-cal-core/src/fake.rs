//! A fixed set of events for building and screenshotting the UI. Mirrors the shapes in the
//! owner's reference screenshots, plus the awkward cases (overlaps, midnight, zero length).

use crate::model::*;
use crate::provider::EventProvider;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan};

pub struct FakeProvider {
    today: Date,
    tz: TimeZone,
}

impl FakeProvider {
    pub fn new(today: Date, tz: TimeZone) -> Self {
        Self { today, tz }
    }

    fn at(&self, d: Date, h: i8, m: i8) -> Timestamp {
        d.at(h, m, 0, 0).to_zoned(self.tz.clone()).unwrap().timestamp()
    }

    fn all_events(&self) -> Vec<Event> {
        let mut out = Vec::new();
        for offset in -7i64..=14 {
            let d = self.today.checked_add(offset.days()).unwrap();
            out.extend(self.day_events(d, offset == 0));
        }
        out
    }

    fn day_events(&self, d: Date, full: bool) -> Vec<Event> {
        let key = format!("{d}");
        let mk = |slug: &str, cal: &str, title: &str, start: EventTime, end: EventTime, busy: Busy| Event {
            id: EventId(format!("{key}-{slug}")),
            calendar: CalendarId(cal.into()),
            title: title.into(),
            location: Some("Microsoft Teams Meeting".into()),
            organizer: Some("Alex Rivera".into()),
            description: None,
            start,
            end,
            busy,
            cancelled: false,
            meeting_link: None,
            recurring: false,
            alarms: Vec::new(),
        };
        let timed = |s: (i8, i8), e: (i8, i8)| {
            (EventTime::Timed(self.at(d, s.0, s.1)), EventTime::Timed(self.at(d, e.0, e.1)))
        };
        let mut v = Vec::new();
        let (s, e) = timed((10, 0), (10, 25));
        let mut sync = mk("sync", "work", "Daily team sync", s, e, Busy::Busy);
        sync.recurring = true;
        sync.meeting_link = Some("https://teams.microsoft.com/l/meetup-join/fake".into());
        v.push(sync);
        let (s, e) = timed((12, 0), (13, 0));
        v.push(mk("lunch", "personal", "Lunch", s, e, Busy::OutOfOffice));
        if !full {
            return v;
        }
        let next = d.checked_add(1.day()).unwrap();
        v.push(mk("holiday", "personal", "Company holiday", EventTime::AllDay(d), EventTime::AllDay(next), Busy::Free));
        let (s, e) = timed((11, 0), (11, 30));
        v.push(mk("cert", "work", "Quarterly planning review & follow up", s, e, Busy::Busy));
        let (s, e) = timed((12, 0), (12, 12));
        v.push(mk("email", "work", "Inbox triage", s, e, Busy::Free));
        let (s, e) = timed((12, 0), (12, 45));
        v.push(mk("design", "work", "Design review", s, e, Busy::Tentative));
        let (s, e) = timed((12, 0), (12, 30));
        v.push(mk("chat", "family", "Team lunch chat", s, e, Busy::Busy));
        let (s, e) = timed((12, 15), (13, 15));
        v.push(mk("dentist", "family", "Dentist", s, e, Busy::Busy));
        let (s, e) = timed((13, 0), (14, 0));
        v.push(mk("weekly", "work", "Project weekly", s, e, Busy::Busy));
        let (s, e) = timed((15, 0), (15, 30));
        v.push(mk("sam", "work", "1:1 Sam", s, e, Busy::Busy));
        let (s, e) = timed((15, 30), (15, 30));
        v.push(mk("report", "personal", "Submit report", s, e, Busy::Free));
        v.push(mk(
            "release",
            "work",
            "Release window",
            EventTime::Timed(self.at(d, 23, 30)),
            EventTime::Timed(self.at(next, 0, 30)),
            Busy::Busy,
        ));
        v
    }

    fn start_ts(&self, t: &EventTime) -> Timestamp {
        match t {
            EventTime::Timed(t) => *t,
            EventTime::AllDay(d) => d.to_zoned(self.tz.clone()).unwrap().timestamp(),
        }
    }
}

impl EventProvider for FakeProvider {
    fn calendars(&self) -> Vec<CalendarInfo> {
        let mk = |id: &str, name: &str, color: u32| CalendarInfo {
            id: CalendarId(id.into()),
            source: SourceId("fake".into()),
            name: name.into(),
            color,
            visible: true,
        };
        vec![
            mk("work", "Work", 0x1B6FC8),
            mk("personal", "Personal", 0xC8479A),
            mk("family", "Family", 0xD39B00),
        ]
    }

    fn events_in(&self, from: Timestamp, to: Timestamp) -> Vec<Event> {
        let mut v: Vec<Event> = self
            .all_events()
            .into_iter()
            .filter(|e| {
                let (s, en) = (self.start_ts(&e.start), self.start_ts(&e.end));
                if s == en { s >= from && s < to } else { s < to && en > from }
            })
            .collect();
        v.sort_by_key(|e| self.start_ts(&e.start));
        v
    }
}
