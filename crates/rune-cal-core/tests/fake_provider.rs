use jiff::civil::{Date, date};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan};
use rune_cal_core::fake::FakeProvider;
use rune_cal_core::model::{Busy, Event, EventTime};
use rune_cal_core::provider::EventProvider;
use std::collections::HashSet;

fn tz() -> TimeZone {
    TimeZone::get("America/Chicago").unwrap()
}
fn today() -> Date {
    date(2026, 12, 21)
}
fn provider() -> FakeProvider {
    FakeProvider::new(today(), tz())
}
fn day(d: Date) -> (Timestamp, Timestamp) {
    let z = tz();
    (
        d.to_zoned(z.clone()).unwrap().timestamp(),
        d.checked_add(1.day()).unwrap().to_zoned(z).unwrap().timestamp(),
    )
}
fn ts(t: &EventTime) -> Timestamp {
    match t {
        EventTime::Timed(t) => *t,
        EventTime::AllDay(d) => d.to_zoned(tz()).unwrap().timestamp(),
    }
}
fn todays_events() -> Vec<Event> {
    let (a, b) = day(today());
    provider().events_in(a, b)
}

#[test]
fn fake_has_three_calendars_with_distinct_colours() {
    let cals = provider().calendars();
    assert_eq!(cals.len(), 3);
    let colours: HashSet<u32> = cals.iter().map(|c| c.color).collect();
    assert_eq!(colours.len(), 3);
}

#[test]
fn fake_day_contains_overlap_allday_midnight_cross_and_zero_length_events() {
    let ev = todays_events();
    assert!(ev.iter().any(|e| matches!(e.start, EventTime::AllDay(_))), "all-day");
    assert!(
        ev.iter().any(|e| ts(&e.start) == ts(&e.end) && matches!(e.start, EventTime::Timed(_))),
        "zero length"
    );
    let (_, midnight) = day(today());
    assert!(
        ev.iter().any(|e| matches!(e.start, EventTime::Timed(_)) && ts(&e.start) < midnight && ts(&e.end) > midnight),
        "crosses midnight"
    );
    assert!(ev.iter().any(|e| e.busy == Busy::Tentative), "tentative");
    assert!(ev.iter().any(|e| e.busy == Busy::OutOfOffice), "out of office");
    // four timed events that all overlap one instant
    let timed: Vec<&Event> = ev.iter().filter(|e| matches!(e.start, EventTime::Timed(_)) && ts(&e.start) < ts(&e.end)).collect();
    let max_overlap = timed
        .iter()
        .map(|a| timed.iter().filter(|b| ts(&b.start) <= ts(&a.start) && ts(&b.end) > ts(&a.start)).count())
        .max()
        .unwrap();
    assert!(max_overlap >= 4, "four overlapping, got {max_overlap}");
}

#[test]
fn events_in_is_sorted_and_only_returns_overlapping_events() {
    let p = provider();
    let (a, b) = day(today());
    let all = p.events_in(a, b);
    assert!(all.windows(2).all(|w| ts(&w[0].start) <= ts(&w[1].start)));
    let from = a + 12.hours();
    let to = from + 30.minutes();
    let some = p.events_in(from, to);
    assert!(!some.is_empty() && some.len() < all.len());
    assert!(some.iter().all(|e| ts(&e.start) < to && (ts(&e.end) > from || ts(&e.start) == ts(&e.end) && ts(&e.start) >= from)));
}

#[test]
fn up_next_returns_only_future_events_in_order() {
    let p = provider();
    let (a, _) = day(today());
    let now = a + 10.hours();
    let next = p.up_next(now, 3);
    assert_eq!(next.len(), 3);
    assert!(next.iter().all(|e| ts(&e.start) >= now));
    assert!(next.windows(2).all(|w| ts(&w[0].start) <= ts(&w[1].start)));
}
