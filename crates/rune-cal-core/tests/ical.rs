use jiff::{SignedDuration, Timestamp, civil::date};
use rune_cal_core::ical::parse_ics;
use rune_cal_core::model::{Busy, EventTime};

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn ts(s: &str) -> EventTime {
    EventTime::Timed(s.parse::<Timestamp>().unwrap())
}

#[test]
fn exchange_like_parses_all_events_and_overrides() {
    let cal = parse_ics(&fixture("exchange_like.ics"));
    assert_eq!(cal.name.as_deref(), Some("Calendar"));
    assert_eq!(cal.skipped, 0);
    assert_eq!(cal.events.len(), 11);
    let master = cal.events.iter().find(|e| e.uid == "standup-1" && e.recurrence_id.is_none()).unwrap();
    assert_eq!(master.rrule.as_deref(), Some("FREQ=WEEKLY;BYDAY=MO,WE;COUNT=20"));
    assert_eq!(master.exdates, vec![ts("2026-12-23T15:00:00Z")]);
    assert_eq!(master.title, "Team standup");
    assert_eq!(master.location.as_deref(), Some("Room 4"));
    assert_eq!(master.organizer.as_deref(), Some("Sam Example"));
    let overrides: Vec<_> = cal.events.iter().filter(|e| e.recurrence_id.is_some()).collect();
    assert_eq!(overrides.len(), 3);
    let moved = overrides.iter().find(|e| e.title == "Team standup (moved)").unwrap();
    assert_eq!(moved.recurrence_id, Some(ts("2026-12-21T15:00:00Z")));
    assert_eq!(moved.start, ts("2026-12-21T16:00:00Z"));
}

#[test]
fn windows_tzids_resolve_to_correct_utc_times() {
    let cal = parse_ics(&fixture("exchange_like.ics"));
    let by = |uid: &str| cal.events.iter().find(|e| e.uid == uid && e.recurrence_id.is_none()).unwrap();
    // December: Chicago is UTC-6, Budapest UTC+1.
    assert_eq!(by("teams-1").start, ts("2026-12-22T16:00:00Z"));
    assert_eq!(by("teams-1").end, ts("2026-12-22T17:00:00Z"));
    assert_eq!(by("budapest-1").start, ts("2026-12-22T13:00:00Z"));
    assert_eq!(by("oof-1").start, ts("2026-12-24T14:00:00Z"));
}

#[test]
fn all_day_event_has_exclusive_end_date() {
    let cal = parse_ics(&fixture("exchange_like.ics"));
    let h = cal.events.iter().find(|e| e.uid == "holiday-1").unwrap();
    assert_eq!(h.start, EventTime::AllDay(date(2026, 12, 25)));
    assert_eq!(h.end, EventTime::AllDay(date(2026, 12, 26)));
    assert_eq!(h.busy, Busy::Free, "TRANSP:TRANSPARENT");
}

#[test]
fn teams_link_found_in_body_becomes_meeting_link() {
    let cal = parse_ics(&fixture("exchange_like.ics"));
    let e = cal.events.iter().find(|e| e.uid == "teams-1").unwrap();
    assert_eq!(
        e.meeting_link.as_deref(),
        Some("https://teams.microsoft.com/l/meetup-join/19%3ameeting_ABC%40thread.v2/0?context=%7b%7d")
    );
    assert!(e.description.as_deref().unwrap().contains("Meeting ID: 1"), "\\n becomes a newline");
    let none = cal.events.iter().find(|e| e.uid == "budapest-1").unwrap();
    assert_eq!(none.meeting_link, None);
}

#[test]
fn transp_and_status_map_to_busy_free_tentative_cancelled() {
    let cal = parse_ics(&fixture("exchange_like.ics"));
    let get = |uid: &str| cal.events.iter().find(|e| e.uid == uid && e.recurrence_id.is_none()).unwrap();
    assert_eq!(get("teams-1").busy, Busy::Busy);
    assert_eq!(get("budapest-1").busy, Busy::Tentative);
    assert_eq!(get("oof-1").busy, Busy::OutOfOffice);
    assert_eq!(get("free-1").busy, Busy::Free);
    assert_eq!(get("tentative-status-1").busy, Busy::Tentative);
    assert!(get("cancelled-1").cancelled);
    assert!(!get("teams-1").cancelled);
    let cancelled_override = cal.events.iter().find(|e| e.recurrence_id == Some(ts("2026-12-30T15:00:00Z"))).unwrap();
    assert!(cancelled_override.cancelled);
}

#[test]
fn valarm_becomes_alarm_offset() {
    let cal = parse_ics(&fixture("exchange_like.ics"));
    let m = cal.events.iter().find(|e| e.uid == "standup-1" && e.recurrence_id.is_none()).unwrap();
    assert_eq!(m.alarms.len(), 1);
    assert_eq!(m.alarms[0].before, SignedDuration::from_mins(15));
    let none = cal.events.iter().find(|e| e.uid == "teams-1").unwrap();
    assert!(none.alarms.is_empty());
}

#[test]
fn bom_and_folded_lines_parse() {
    let cal = parse_ics(&fixture("broken.ics"));
    let e = cal.events.iter().find(|e| e.uid == "folded-1").unwrap();
    assert_eq!(
        e.title,
        "A very long title that the producer folded across several physical lines the way RFC 5545 asks for at seventy-five octets"
    );
}

#[test]
fn unknown_tzid_skips_event_and_counts_it() {
    let cal = parse_ics(&fixture("broken.ics"));
    assert!(cal.events.iter().all(|e| e.uid != "badtz-1"));
    // badtz-1, nostart-1 and the truncated cut-1
    assert_eq!(cal.skipped, 3);
}

#[test]
fn missing_dtend_uses_duration_or_start() {
    let cal = parse_ics(&fixture("broken.ics"));
    let get = |uid: &str| cal.events.iter().find(|e| e.uid == uid).unwrap();
    assert_eq!(get("dur-1").end, ts("2026-12-22T11:30:00Z"));
    assert_eq!(get("noend-1").end, ts("2026-12-23T10:00:00Z"), "no end: zero length");
    assert_eq!(get("allday-noend").end, EventTime::AllDay(date(2026, 12, 25)), "all day lasts one day");
}

#[test]
fn truncated_file_returns_events_before_the_cut() {
    let cal = parse_ics(&fixture("broken.ics"));
    assert!(cal.events.iter().any(|e| e.uid == "folded-1"));
    assert!(cal.events.iter().all(|e| e.uid != "cut-1"));
}

#[test]
fn garbage_input_returns_empty_without_panic() {
    for bytes in [&b""[..], b"\x00\xff\xfe\x01 not a calendar", b"BEGIN:VEVENT\r\nDTSTART:zzz\r\n", b"END:VEVENT\r\nEND:VCALENDAR", &[0xff; 4096]] {
        let cal = parse_ics(bytes);
        assert!(cal.events.is_empty());
    }
}

fn one_event(extra: &str) -> rune_cal_core::ical::RawEvent {
    let text = format!("BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:x\r\nSUMMARY:X\r\nDTSTART:20261221T100000Z\r\nDTEND:20261221T110000Z\r\n{extra}END:VEVENT\r\nEND:VCALENDAR\r\n");
    parse_ics(text.as_bytes()).events.into_iter().next().expect("event parsed")
}

#[test]
fn meeting_links_must_be_https_on_the_provider_host() {
    let link = |desc: &str| one_event(&format!("DESCRIPTION:{desc}\r\n")).meeting_link;
    assert_eq!(link("Join https://acme.zoom.us/j/123456?pwd=abc now").as_deref(), Some("https://acme.zoom.us/j/123456?pwd=abc"));
    assert_eq!(link("https://zoom.us/j/99").as_deref(), Some("https://zoom.us/j/99"));
    assert_eq!(link("https://meet.google.com/abc-defg-hij").as_deref(), Some("https://meet.google.com/abc-defg-hij"));
    // the provider's name inside someone else's URL is not the provider
    assert_eq!(link("https://evil.example/redirect?to=.zoom.us/j/1"), None);
    assert_eq!(link("https://evil.example/?u=https://zoom.us/j/1").as_deref(), Some("https://zoom.us/j/1"), "a real link later in the text is still found");
    assert_eq!(link("https://zoom.us.attacker.com/j/1"), None);
    assert_eq!(link("https://zoom.us@attacker.com/j/1"), None);
    assert_eq!(link("http://zoom.us/j/1"), None, "plain http is refused");
    assert_eq!(link("https://teams.microsoft.com.evil.example/l/meetup-join/x"), None);
    assert_eq!(link("https://teams.microsoft.com/other/path"), None, "only the join path");
}

#[test]
fn a_teams_url_property_is_checked_like_any_other_link() {
    let e = one_event("X-MICROSOFT-SKYPETEAMSMEETINGURL:https://evil.example/phish\r\n");
    assert_eq!(e.meeting_link, None);
    let e = one_event("X-MICROSOFT-SKYPETEAMSMEETINGURL:https://teams.microsoft.com/l/meetup-join/19%3ax/0\r\n");
    assert_eq!(e.meeting_link.as_deref(), Some("https://teams.microsoft.com/l/meetup-join/19%3ax/0"));
    let e = one_event("X-MICROSOFT-SKYPETEAMSMEETINGURL:file:///c:/windows/system32/calc.exe\r\n");
    assert_eq!(e.meeting_link, None);
}

#[test]
fn absurd_durations_do_not_panic_or_overflow() {
    for d in ["-P999999999999999D", "P9223372036854775807W", "-PT9223372036854775807H", "P99999999999999999999999D"] {
        let e = one_event(&format!("BEGIN:VALARM\r\nTRIGGER:{d}\r\nEND:VALARM\r\n"));
        assert!(e.alarms.is_empty(), "{d}");
    }
    let text = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:x\r\nSUMMARY:X\r\nDTSTART:20261221T100000Z\r\nDURATION:P9223372036854775807W\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    let cal = parse_ics(text.as_bytes());
    assert_eq!(cal.events.len(), 1, "the event survives a nonsense duration");
}
