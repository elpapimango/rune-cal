use jiff::{SignedDuration, Timestamp};
use rune_cal_core::model::{Alarm, Busy, CalendarId, Event, EventId, EventTime};
use rune_cal_core::reminders::{AlarmMode, FiredSet, ReminderRules, due_reminders};

fn ts(s: &str) -> Timestamp {
    s.parse().unwrap()
}
fn min(m: i64) -> SignedDuration {
    SignedDuration::from_mins(m)
}
fn event(id: &str, start: &str) -> Event {
    let s = ts(start);
    Event {
        id: EventId(id.into()),
        calendar: CalendarId("work".into()),
        title: id.into(),
        location: None,
        organizer: None,
        description: None,
        start: EventTime::Timed(s),
        end: EventTime::Timed(s + min(30)),
        busy: Busy::Busy,
        cancelled: false,
        meeting_link: None,
        recurring: false,
        alarms: vec![],
    }
}
fn mine() -> ReminderRules {
    ReminderRules { mode: AlarmMode::MyRules, offsets: vec![min(5), min(0)], notify_all_day: false }
}
fn none(_: &CalendarId) -> Option<ReminderRules> {
    None
}
const LOOKBACK: SignedDuration = SignedDuration::from_mins(15);

#[test]
fn five_minutes_before_and_at_start_both_fire_once() {
    let ev = [event("a", "2026-12-21T15:00:00Z")];
    let mut fired = FiredSet::default();
    assert!(due_reminders(&ev, &none, &mine(), &mut fired, ts("2026-12-21T14:54:00Z"), LOOKBACK).is_empty());
    let r = due_reminders(&ev, &none, &mine(), &mut fired, ts("2026-12-21T14:55:10Z"), LOOKBACK);
    assert_eq!((r.len(), r[0].offset), (1, min(5)));
    assert_eq!(r[0].due, ts("2026-12-21T14:55:00Z"));
    let r = due_reminders(&ev, &none, &mine(), &mut fired, ts("2026-12-21T15:00:05Z"), LOOKBACK);
    assert_eq!((r.len(), r[0].offset), (1, min(0)));
}

#[test]
fn second_call_does_not_repeat() {
    let ev = [event("a", "2026-12-21T15:00:00Z")];
    let mut fired = FiredSet::default();
    let now = ts("2026-12-21T14:56:00Z");
    assert_eq!(due_reminders(&ev, &none, &mine(), &mut fired, now, LOOKBACK).len(), 1);
    assert!(due_reminders(&ev, &none, &mine(), &mut fired, now, LOOKBACK).is_empty());
}

#[test]
fn fired_set_survives_save_and_load() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("fired.toml");
    let ev = [event("a", "2026-12-21T15:00:00Z")];
    let mut fired = FiredSet::default();
    let now = ts("2026-12-21T14:56:00Z");
    due_reminders(&ev, &none, &mine(), &mut fired, now, LOOKBACK);
    fired.save(&path).unwrap();
    let mut again = FiredSet::load(&path);
    assert!(due_reminders(&ev, &none, &mine(), &mut again, now, LOOKBACK).is_empty(), "no repeat after a restart");
    std::fs::write(&path, "garbage {{").unwrap();
    assert_eq!(FiredSet::load(&path).len(), 0, "a damaged file is an empty set");
}

#[test]
fn moved_event_gets_a_new_reminder_and_old_one_is_not_repeated() {
    let mut fired = FiredSet::default();
    let old = [event("a", "2026-12-21T15:00:00Z")];
    assert_eq!(due_reminders(&old, &none, &mine(), &mut fired, ts("2026-12-21T14:56:00Z"), LOOKBACK).len(), 1);
    // The organizer moves it an hour later: same id, new start.
    let moved = [event("a", "2026-12-21T16:00:00Z")];
    assert!(due_reminders(&moved, &none, &mine(), &mut fired, ts("2026-12-21T14:57:00Z"), LOOKBACK).is_empty(), "not due yet");
    assert_eq!(due_reminders(&moved, &none, &mine(), &mut fired, ts("2026-12-21T15:56:00Z"), LOOKBACK).len(), 1, "new time, new reminder");
    // and moved back to a time whose reminder already fired: not repeated
    assert!(due_reminders(&old, &none, &mine(), &mut fired, ts("2026-12-21T14:58:00Z"), LOOKBACK).is_empty());
}

#[test]
fn cancelled_event_never_fires() {
    let mut e = event("a", "2026-12-21T15:00:00Z");
    e.cancelled = true;
    let mut fired = FiredSet::default();
    assert!(due_reminders(&[e], &none, &mine(), &mut fired, ts("2026-12-21T14:56:00Z"), LOOKBACK).is_empty());
}

#[test]
fn all_day_events_do_not_fire_by_default() {
    let mut e = event("a", "2026-12-21T15:00:00Z");
    let d = jiff::civil::date(2026, 12, 21);
    e.start = EventTime::AllDay(d);
    e.end = EventTime::AllDay(jiff::civil::date(2026, 12, 22));
    let mut fired = FiredSet::default();
    assert!(due_reminders(&[e.clone()], &none, &mine(), &mut fired, ts("2026-12-21T06:00:30Z"), LOOKBACK).is_empty());
    let on = ReminderRules { notify_all_day: true, offsets: vec![min(0)], ..mine() };
    let t = d.to_zoned(jiff::tz::TimeZone::system()).unwrap().timestamp() + SignedDuration::from_secs(30);
    assert_eq!(due_reminders(&[e], &none, &on, &mut fired, t, LOOKBACK).len(), 1);
}

#[test]
fn calendar_alarms_used_when_present_else_my_offsets() {
    let own = ReminderRules { mode: AlarmMode::CalendarOwn, offsets: vec![min(5)], notify_all_day: false };
    let mut with = event("with", "2026-12-21T15:00:00Z");
    with.alarms = vec![Alarm { before: min(10) }];
    let without = event("without", "2026-12-21T15:00:00Z");
    let mut fired = FiredSet::default();
    let r = due_reminders(&[with, without.clone()], &none, &own, &mut fired, ts("2026-12-21T14:50:30Z"), LOOKBACK);
    assert_eq!(r.len(), 1);
    assert_eq!((r[0].event.title.as_str(), r[0].offset), ("with", min(10)), "the calendar's own 10 minutes");
    let r = due_reminders(&[without], &none, &own, &mut fired, ts("2026-12-21T14:55:30Z"), LOOKBACK);
    assert_eq!((r.len(), r[0].offset), (1, min(5)), "no alarm in the data: my offsets");
    // my rules ignore the calendar's alarms
    let mut with = event("x", "2026-12-21T17:00:00Z");
    with.alarms = vec![Alarm { before: min(10) }];
    let r = due_reminders(&[with], &none, &mine(), &mut fired, ts("2026-12-21T16:50:30Z"), LOOKBACK);
    assert!(r.is_empty(), "10 minutes is not one of my offsets");
}

#[test]
fn calendar_override_beats_global() {
    let off = ReminderRules { mode: AlarmMode::Off, offsets: vec![], notify_all_day: false };
    let only = |c: &CalendarId| (c.0 == "quiet").then(|| off.clone());
    let mut quiet = event("q", "2026-12-21T15:00:00Z");
    quiet.calendar = CalendarId("quiet".into());
    let loud = event("l", "2026-12-21T15:00:00Z");
    let mut fired = FiredSet::default();
    let r = due_reminders(&[quiet, loud], &only, &mine(), &mut fired, ts("2026-12-21T14:56:00Z"), LOOKBACK);
    assert_eq!(r.iter().map(|r| r.event.title.as_str()).collect::<Vec<_>>(), ["l"]);
}

#[test]
fn reminders_missed_while_asleep_within_lookback_fire_once_late_and_older_are_dropped() {
    let mut fired = FiredSet::default();
    let ev = [event("a", "2026-12-21T15:00:00Z")];
    // woke at 15:03: the 5-minute reminder (due 14:55) and the at-start one (15:00) are both within 15 minutes
    let r = due_reminders(&ev, &none, &mine(), &mut fired, ts("2026-12-21T15:03:00Z"), LOOKBACK);
    assert_eq!(r.len(), 2);
    assert!(due_reminders(&ev, &none, &mine(), &mut fired, ts("2026-12-21T15:04:00Z"), LOOKBACK).is_empty(), "once");
    // woke long after: nothing, and nothing later either
    let mut fired = FiredSet::default();
    assert!(due_reminders(&ev, &none, &mine(), &mut fired, ts("2026-12-21T15:25:00Z"), LOOKBACK).is_empty());
    // an event that is over is never announced
    let mut fired = FiredSet::default();
    assert!(due_reminders(&ev, &none, &mine(), &mut fired, ts("2026-12-21T15:31:00Z"), SignedDuration::from_hours(2)).is_empty());
}
