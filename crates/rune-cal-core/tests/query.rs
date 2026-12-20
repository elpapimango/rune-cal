use std::time::Duration;

use jiff::Timestamp;
use rune_cal_core::cache::{Cache, Meta};
use rune_cal_core::model::SourceId;
use rune_cal_core::provider::EventProvider;
use rune_cal_core::query::search;
use rune_cal_core::secrets::InMemoryStore;
use rune_cal_core::sync::{SourceConfig, SourceKind, SourceManager};

fn ts(s: &str) -> Timestamp {
    s.parse().unwrap()
}

fn feed(events: &str) -> String {
    format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n{events}END:VCALENDAR\r\n").replace('\n', "\r\n").replace("\r\r", "\r")
}

/// A manager over cached feeds only (manual sources never fetch), one source per feed.
fn manager(dir: &std::path::Path, feeds: &[(&str, &str)]) -> SourceManager {
    let cache = Cache::new(dir.to_path_buf());
    let cfgs = feeds
        .iter()
        .map(|(id, body)| {
            cache.store(id, feed(body).as_bytes(), &Meta::default()).unwrap();
            SourceConfig {
                id: SourceId((*id).into()),
                name: (*id).into(),
                kind: SourceKind::Ical,
                poll: Some(Duration::ZERO),
                enabled: true,
                secret_key: format!("{id}-url"),
            }
        })
        .collect();
    SourceManager::new(cfgs, Box::new(InMemoryStore::default()), dir.to_path_buf(), None)
}

const WORK: &str = "BEGIN:VEVENT\nUID:w1\nSUMMARY:Budget review\nLOCATION:Room 12\nORGANIZER;CN=Sam Example:mailto:e@example.com\nDESCRIPTION:Quarterly numbers\nDTSTART:20261221T150000Z\nDTEND:20261221T160000Z\nEND:VEVENT\nBEGIN:VEVENT\nUID:w2\nSUMMARY:Standup\nDTSTART:20261221T130000Z\nDTEND:20261221T133000Z\nEND:VEVENT\n";
const HOME: &str = "BEGIN:VEVENT\nUID:h1\nSUMMARY:Dentist\nDTSTART:20261221T140000Z\nDTEND:20261221T150000Z\nEND:VEVENT\n";
const DAY: (&str, &str) = ("2026-12-21T00:00:00Z", "2026-12-22T00:00:00Z");

fn titles(v: &[rune_cal_core::model::Event]) -> Vec<&str> {
    v.iter().map(|e| e.title.as_str()).collect()
}

#[test]
fn merged_calendars_sort_together() {
    let dir = tempfile::tempdir().unwrap();
    let m = manager(dir.path(), &[("work", WORK), ("home", HOME)]);
    let v = m.provider().events_in(ts(DAY.0), ts(DAY.1));
    assert_eq!(titles(&v), ["Standup", "Dentist", "Budget review"]);
    assert_eq!(m.provider().calendars().len(), 2);
}

#[test]
fn hidden_calendar_events_are_excluded() {
    let dir = tempfile::tempdir().unwrap();
    let m = manager(dir.path(), &[("work", WORK), ("home", HOME)]);
    m.set_visible(&SourceId("home".into()), false);
    let p = m.provider();
    assert_eq!(titles(&p.events_in(ts(DAY.0), ts(DAY.1))), ["Standup", "Budget review"]);
    assert!(p.calendars().iter().any(|c| c.name == "home" && !c.visible), "still listed, marked hidden");
    assert!(search(&p, "dentist", ts(DAY.0), ts(DAY.1), 10).is_empty(), "search skips hidden calendars too");
    m.set_visible(&SourceId("home".into()), true);
    assert_eq!(titles(&m.provider().events_in(ts(DAY.0), ts(DAY.1))).len(), 3);
}

#[test]
fn search_is_case_insensitive_and_ranked_by_start() {
    let dir = tempfile::tempdir().unwrap();
    let m = manager(dir.path(), &[("work", WORK), ("home", HOME)]);
    let p = m.provider();
    assert_eq!(titles(&search(&p, "BUDGET", ts(DAY.0), ts(DAY.1), 10)), ["Budget review"]);
    assert_eq!(titles(&search(&p, "room 12", ts(DAY.0), ts(DAY.1), 10)), ["Budget review"], "location");
    assert_eq!(titles(&search(&p, "sam", ts(DAY.0), ts(DAY.1), 10)), ["Budget review"], "organizer");
    assert_eq!(titles(&search(&p, "quarterly", ts(DAY.0), ts(DAY.1), 10)), ["Budget review"], "description");
    // "t" is in several: ranked by start, and the limit cuts from the end
    assert_eq!(titles(&search(&p, "t", ts(DAY.0), ts(DAY.1), 10)), ["Standup", "Dentist", "Budget review"]);
    assert_eq!(titles(&search(&p, "t", ts(DAY.0), ts(DAY.1), 2)), ["Standup", "Dentist"]);
    assert!(search(&p, "", ts(DAY.0), ts(DAY.1), 10).is_empty(), "an empty search finds nothing");
    assert!(search(&p, "   ", ts(DAY.0), ts(DAY.1), 10).is_empty());
}

#[test]
fn up_next_skips_cancelled_and_ended_events() {
    let body = "BEGIN:VEVENT\nUID:a\nSUMMARY:Ended\nDTSTART:20261221T090000Z\nDTEND:20261221T100000Z\nEND:VEVENT\nBEGIN:VEVENT\nUID:b\nSUMMARY:Called off\nSTATUS:CANCELLED\nDTSTART:20261221T150000Z\nDTEND:20261221T160000Z\nEND:VEVENT\nBEGIN:VEVENT\nUID:c\nSUMMARY:Coming\nDTSTART:20261221T170000Z\nDTEND:20261221T180000Z\nEND:VEVENT\nBEGIN:VEVENT\nUID:d\nSUMMARY:Holiday\nDTSTART;VALUE=DATE:20261221\nDTEND;VALUE=DATE:20261222\nEND:VEVENT\n";
    let dir = tempfile::tempdir().unwrap();
    let m = manager(dir.path(), &[("work", body)]);
    let v = m.provider().up_next(ts("2026-12-21T12:00:00Z"), 5);
    assert_eq!(titles(&v), ["Coming"]);
}

#[test]
fn all_day_events_sort_before_timed_events_on_the_same_day() {
    let body = "BEGIN:VEVENT\nUID:t\nSUMMARY:Timed\nDTSTART:20261221T060000Z\nDTEND:20261221T070000Z\nEND:VEVENT\nBEGIN:VEVENT\nUID:a\nSUMMARY:All day\nDTSTART;VALUE=DATE:20261221\nDTEND;VALUE=DATE:20261222\nEND:VEVENT\n";
    let dir = tempfile::tempdir().unwrap();
    let m = manager(dir.path(), &[("work", body)]);
    let v = m.provider().events_in(ts("2026-12-21T00:00:00Z"), ts("2026-12-22T12:00:00Z"));
    assert_eq!(titles(&v), ["All day", "Timed"]);
}
