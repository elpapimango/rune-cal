use jiff::Timestamp;
use rune_cal_core::ical::parse_ics;
use rune_cal_core::model::{CalendarId, Event, EventTime};
use rune_cal_core::recur::expand;

fn cal() -> CalendarId {
    CalendarId("c".into())
}

fn ts(s: &str) -> Timestamp {
    s.parse().unwrap()
}

fn ics(events: &str) -> Vec<rune_cal_core::ical::RawEvent> {
    parse_ics(format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n{events}END:VCALENDAR\r\n").replace('\n', "\r\n").replace("\r\r", "\r").as_bytes()).events
}

fn run(raw: &[rune_cal_core::ical::RawEvent], from: &str, to: &str) -> Vec<Event> {
    let mut v = expand(raw, ts(from), ts(to), &cal());
    v.sort_by_key(|e| match e.start {
        EventTime::Timed(t) => t.as_second(),
        EventTime::AllDay(d) => d.to_zoned(jiff::tz::TimeZone::UTC).unwrap().timestamp().as_second(),
    });
    v
}

fn starts(v: &[Event]) -> Vec<String> {
    v.iter()
        .map(|e| match e.start {
            EventTime::Timed(t) => t.to_string(),
            EventTime::AllDay(d) => d.to_string(),
        })
        .collect()
}

const WEEKLY: &str = "BEGIN:VEVENT\nUID:w\nSUMMARY:Standup\nDTSTART;TZID=America/Chicago:20261207T090000\nDTEND;TZID=America/Chicago:20261207T093000\nRRULE:FREQ=WEEKLY\n";

#[test]
fn weekly_with_exdate_skips_the_excluded_week() {
    let raw = ics(&format!("{WEEKLY}EXDATE;TZID=America/Chicago:20261214T090000\nEND:VEVENT\n"));
    let v = run(&raw, "2026-12-06T00:00:00Z", "2026-12-29T00:00:00Z");
    assert_eq!(starts(&v), ["2026-12-07T15:00:00Z", "2026-12-21T15:00:00Z", "2026-12-28T15:00:00Z"]);
    assert!(v.iter().all(|e| e.recurring));
    assert_eq!(v[0].end, EventTime::Timed(ts("2026-12-07T15:30:00Z")));
}

#[test]
fn override_moves_one_occurrence() {
    let raw = ics(&format!(
        "{WEEKLY}END:VEVENT\nBEGIN:VEVENT\nUID:w\nSUMMARY:Standup (moved)\nRECURRENCE-ID;TZID=America/Chicago:20261214T090000\nDTSTART;TZID=America/Chicago:20261214T130000\nDTEND;TZID=America/Chicago:20261214T133000\nEND:VEVENT\n"
    ));
    let v = run(&raw, "2026-12-06T00:00:00Z", "2026-12-22T00:00:00Z");
    assert_eq!(starts(&v), ["2026-12-07T15:00:00Z", "2026-12-14T19:00:00Z", "2026-12-21T15:00:00Z"]);
    assert_eq!(v[1].title, "Standup (moved)");
}

#[test]
fn cancelled_override_removes_the_occurrence() {
    let raw = ics(&format!(
        "{WEEKLY}END:VEVENT\nBEGIN:VEVENT\nUID:w\nSUMMARY:Standup\nSTATUS:CANCELLED\nRECURRENCE-ID;TZID=America/Chicago:20261214T090000\nDTSTART;TZID=America/Chicago:20261214T090000\nDTEND;TZID=America/Chicago:20261214T093000\nEND:VEVENT\n"
    ));
    let v = run(&raw, "2026-12-06T00:00:00Z", "2026-12-22T00:00:00Z");
    assert_eq!(starts(&v), ["2026-12-07T15:00:00Z", "2026-12-21T15:00:00Z"]);
}

#[test]
fn daily_9am_chicago_stays_9am_across_dst_2026_03_08() {
    let raw = ics("BEGIN:VEVENT\nUID:d\nSUMMARY:Daily\nDTSTART;TZID=America/Chicago:20260306T090000\nDTEND;TZID=America/Chicago:20260306T100000\nRRULE:FREQ=DAILY\nEND:VEVENT\n");
    let v = run(&raw, "2026-03-06T00:00:00Z", "2026-03-11T00:00:00Z");
    assert_eq!(starts(&v), ["2026-03-06T15:00:00Z", "2026-03-07T15:00:00Z", "2026-03-08T14:00:00Z", "2026-03-09T14:00:00Z", "2026-03-10T14:00:00Z"]);
}

#[test]
fn count_and_until_stop_the_series() {
    let day = |rule: &str| ics(&format!("BEGIN:VEVENT\nUID:x\nSUMMARY:X\nDTSTART:20261207T100000Z\nDTEND:20261207T110000Z\nRRULE:{rule}\nEND:VEVENT\n"));
    let v = run(&day("FREQ=DAILY;COUNT=3"), "2026-12-01T00:00:00Z", "2027-01-01T00:00:00Z");
    assert_eq!(v.len(), 3);
    let v = run(&day("FREQ=DAILY;UNTIL=20261209T235959Z"), "2026-12-01T00:00:00Z", "2027-01-01T00:00:00Z");
    assert_eq!(v.len(), 3);
    // COUNT counts the excluded occurrences too
    let raw = ics("BEGIN:VEVENT\nUID:x\nSUMMARY:X\nDTSTART:20261207T100000Z\nDTEND:20261207T110000Z\nRRULE:FREQ=DAILY;COUNT=3\nEXDATE:20261208T100000Z\nEND:VEVENT\n");
    assert_eq!(run(&raw, "2026-12-01T00:00:00Z", "2027-01-01T00:00:00Z").len(), 2);
}

#[test]
fn all_day_recurring_stays_on_the_same_dates() {
    let raw = ics("BEGIN:VEVENT\nUID:a\nSUMMARY:Payday\nDTSTART;VALUE=DATE:20261201\nDTEND;VALUE=DATE:20261202\nRRULE:FREQ=MONTHLY;BYMONTHDAY=1,15\nEND:VEVENT\n");
    let v = run(&raw, "2026-12-01T00:00:00Z", "2027-02-01T00:00:00Z");
    assert_eq!(starts(&v), ["2026-12-01", "2026-12-15", "2027-01-01", "2027-01-15"]);
    assert_eq!(v[0].end, EventTime::AllDay(jiff::civil::date(2026, 12, 2)));
}

#[test]
fn range_outside_series_returns_nothing() {
    let raw = ics("BEGIN:VEVENT\nUID:x\nSUMMARY:X\nDTSTART:20261207T100000Z\nDTEND:20261207T110000Z\nRRULE:FREQ=DAILY;COUNT=3\nEND:VEVENT\n");
    assert!(run(&raw, "2027-03-01T00:00:00Z", "2027-04-01T00:00:00Z").is_empty());
    assert!(run(&raw, "2026-11-01T00:00:00Z", "2026-12-01T00:00:00Z").is_empty());
}

#[test]
fn override_without_master_is_shown_alone() {
    let raw = ics("BEGIN:VEVENT\nUID:orphan\nSUMMARY:Lonely\nRECURRENCE-ID:20261214T150000Z\nDTSTART:20261214T160000Z\nDTEND:20261214T170000Z\nEND:VEVENT\n");
    let v = run(&raw, "2026-12-01T00:00:00Z", "2027-01-01T00:00:00Z");
    assert_eq!(starts(&v), ["2026-12-14T16:00:00Z"]);
}

#[test]
fn plain_events_in_range_pass_through_and_ones_that_overlap_the_edge_count() {
    let raw = ics("BEGIN:VEVENT\nUID:p\nSUMMARY:Night\nDTSTART:20261206T230000Z\nDTEND:20261207T010000Z\nEND:VEVENT\n");
    assert_eq!(run(&raw, "2026-12-07T00:00:00Z", "2026-12-08T00:00:00Z").len(), 1, "started the night before");
    assert!(run(&raw, "2026-12-07T01:00:00Z", "2026-12-08T00:00:00Z").is_empty(), "ends exactly at the window start");
}

#[test]
fn monthly_ordinal_weekday_and_last_weekday_rules() {
    let second_tue = ics("BEGIN:VEVENT\nUID:m\nSUMMARY:M\nDTSTART:20261208T150000Z\nDTEND:20261208T160000Z\nRRULE:FREQ=MONTHLY;BYDAY=2TU\nEND:VEVENT\n");
    assert_eq!(starts(&run(&second_tue, "2026-12-01T00:00:00Z", "2027-03-01T00:00:00Z")), ["2026-12-08T15:00:00Z", "2027-01-12T15:00:00Z", "2027-02-09T15:00:00Z"]);
    let last_weekday = ics("BEGIN:VEVENT\nUID:l\nSUMMARY:L\nDTSTART:20261231T150000Z\nDTEND:20261231T160000Z\nRRULE:FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1\nEND:VEVENT\n");
    assert_eq!(starts(&run(&last_weekday, "2026-12-01T00:00:00Z", "2027-03-01T00:00:00Z")), ["2026-12-31T15:00:00Z", "2027-01-29T15:00:00Z", "2027-02-26T15:00:00Z"]);
}

#[test]
fn every_other_week_on_two_days_with_interval() {
    let raw = ics("BEGIN:VEVENT\nUID:i\nSUMMARY:I\nDTSTART:20261207T150000Z\nDTEND:20261207T160000Z\nRRULE:FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,WE\nEND:VEVENT\n");
    assert_eq!(
        starts(&run(&raw, "2026-12-01T00:00:00Z", "2027-01-05T00:00:00Z")),
        ["2026-12-07T15:00:00Z", "2026-12-09T15:00:00Z", "2026-12-21T15:00:00Z", "2026-12-23T15:00:00Z", "2027-01-04T15:00:00Z"]
    );
}

#[test]
fn an_unsupported_or_malformed_rule_still_shows_the_first_occurrence() {
    let raw = ics("BEGIN:VEVENT\nUID:u\nSUMMARY:U\nDTSTART:20261207T150000Z\nDTEND:20261207T160000Z\nRRULE:FREQ=SECONDLY;BYWEEKNO=7\nEND:VEVENT\n");
    assert_eq!(run(&raw, "2026-12-01T00:00:00Z", "2027-01-01T00:00:00Z").len(), 1);
}

#[test]
#[cfg_attr(debug_assertions, ignore = "timing test: run with --release")]
fn expand_two_thousand_events_in_a_month_under_200ms() {
    let mut text = String::new();
    for i in 0..2000 {
        let day = 1 + (i % 28);
        if i % 20 == 0 {
            text += &format!(
                "BEGIN:VEVENT\nUID:r{i}\nSUMMARY:R{i}\nDTSTART;TZID=America/Chicago:2024{:02}{day:02}T090000\nDTEND;TZID=America/Chicago:2024{:02}{day:02}T100000\nRRULE:FREQ=WEEKLY;BYDAY=MO,WE,FR\nEND:VEVENT\n",
                1 + i % 12,
                1 + i % 12
            );
        } else {
            text += &format!("BEGIN:VEVENT\nUID:p{i}\nSUMMARY:P{i}\nDTSTART:2026{:02}{day:02}T100000Z\nDTEND:2026{:02}{day:02}T110000Z\nEND:VEVENT\n", 1 + i % 12, 1 + i % 12);
        }
    }
    let raw = ics(&text);
    assert_eq!(raw.len(), 2000);
    let t = std::time::Instant::now();
    let v = expand(&raw, ts("2026-12-01T00:00:00Z"), ts("2027-01-01T00:00:00Z"), &cal());
    let took = t.elapsed();
    assert!(!v.is_empty());
    assert!(took.as_millis() < 200, "took {took:?}");
}

#[test]
fn hostile_rules_do_not_panic_or_hang() {
    let rule = |r: &str| ics(&format!("BEGIN:VEVENT\nUID:h\nSUMMARY:H\nDTSTART:20261207T150000Z\nDTEND:20261207T160000Z\nRRULE:{r}\nEND:VEVENT\n"));
    let long_list = vec!["MO"; 100_000].join(",");
    for r in [
        "FREQ=WEEKLY;BYDAY=a\u{e9}".to_string(),
        "FREQ=WEEKLY;BYDAY=\u{e9}".to_string(),
        "FREQ=WEEKLY;BYDAY=\u{1f600}\u{1f600}".to_string(),
        format!("FREQ=WEEKLY;BYDAY={long_list}"),
        format!("FREQ=MONTHLY;BYMONTHDAY={}", vec!["1"; 100_000].join(",")),
        "FREQ=DAILY;COUNT=99999999999".to_string(),
        "FREQ=DAILY;INTERVAL=1;UNTIL=99991231T000000Z".to_string(),
    ] {
        let t = std::time::Instant::now();
        let v = run(&rule(&r), "2026-12-01T00:00:00Z", "2027-01-01T00:00:00Z");
        assert!(!v.is_empty(), "{r:.40}");
        assert!(t.elapsed().as_secs() < 5, "{r:.40} took {:?}", t.elapsed());
    }
}

#[test]
fn a_series_that_began_centuries_ago_is_still_found_in_the_window() {
    let raw = ics("BEGIN:VEVENT\nUID:old\nSUMMARY:Old\nDTSTART:05000101T100000Z\nDTEND:05000101T110000Z\nRRULE:FREQ=DAILY\nEND:VEVENT\n");
    let v = run(&raw, "2026-12-01T00:00:00Z", "2026-12-04T00:00:00Z");
    assert_eq!(starts(&v), ["2026-12-01T10:00:00Z", "2026-12-02T10:00:00Z", "2026-12-03T10:00:00Z"]);
    let raw = ics("BEGIN:VEVENT\nUID:old\nSUMMARY:Old\nDTSTART:19900108T100000Z\nDTEND:19900108T110000Z\nRRULE:FREQ=WEEKLY;INTERVAL=2;BYDAY=MO\nEND:VEVENT\n");
    let v = run(&raw, "2026-12-01T00:00:00Z", "2027-01-01T00:00:00Z");
    assert!(!v.is_empty() && v.len() <= 3);
}

#[test]
fn an_end_before_the_start_neither_panics_nor_hides_occurrences() {
    let raw = ics("BEGIN:VEVENT\nUID:neg\nSUMMARY:Backwards\nDTSTART:20261207T150000Z\nDTEND:20261107T140000Z\nRRULE:FREQ=DAILY\nEND:VEVENT\n");
    let v = run(&raw, "2026-12-08T00:00:00Z", "2026-12-11T00:00:00Z");
    assert_eq!(starts(&v), ["2026-12-08T15:00:00Z", "2026-12-09T15:00:00Z", "2026-12-10T15:00:00Z"]);
}

#[test]
fn huge_intervals_from_ancient_starts_do_not_panic() {
    for rule in ["FREQ=DAILY;INTERVAL=1000", "FREQ=WEEKLY;INTERVAL=1000", "FREQ=MONTHLY;INTERVAL=1000", "FREQ=YEARLY;INTERVAL=1000"] {
        let raw = ics(&format!("BEGIN:VEVENT\nUID:far\nSUMMARY:Far\nDTSTART:00010102T100000Z\nDTEND:00010102T110000Z\nRRULE:{rule}\nEND:VEVENT\n"));
        let _ = run(&raw, "2026-12-01T00:00:00Z", "2027-01-01T00:00:00Z");
    }
}

#[test]
fn a_sparse_rule_far_from_its_start_is_still_found() {
    // Feb 29 exists only in leap years; the window is 1600 years after the start.
    let raw = ics("BEGIN:VEVENT\nUID:leap\nSUMMARY:Leap\nDTSTART:04000229T100000Z\nDTEND:04000229T110000Z\nRRULE:FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=29\nEND:VEVENT\n");
    let v = run(&raw, "2028-01-01T00:00:00Z", "2029-01-01T00:00:00Z");
    assert_eq!(starts(&v), ["2028-02-29T10:00:00Z"]);
}
