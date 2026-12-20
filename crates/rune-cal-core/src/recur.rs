//! Turns parsed events into the occurrences that fall in a time window: recurrence rules are
//! expanded in the series' own zone (so 9:00 stays 9:00 across a daylight change), EXDATEs and
//! overrides are applied.

use std::collections::HashMap;

use jiff::civil::{Date, DateTime, Time, Weekday};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Span, Timestamp, ToSpan};

use crate::ical::RawEvent;
use crate::model::{CalendarId, Event, EventId, EventTime};

/// Rules that run for longer than this many periods are cut (a daily series since 1990 is ~13k).
const MAX_PERIODS: usize = 200_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Freq {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

#[derive(Debug)]
struct Rule {
    freq: Freq,
    interval: i64,
    count: Option<usize>,
    until: Option<Until>,
    byday: Vec<(Option<i32>, Weekday)>,
    bymonthday: Vec<i32>,
    bymonth: Vec<i8>,
    bysetpos: Vec<i32>,
    wkst: Weekday,
}

#[derive(Debug, Clone, Copy)]
enum Until {
    Date(Date),
    Moment(Timestamp),
}

fn weekday(s: &str) -> Option<Weekday> {
    Some(match s {
        "MO" => Weekday::Monday,
        "TU" => Weekday::Tuesday,
        "WE" => Weekday::Wednesday,
        "TH" => Weekday::Thursday,
        "FR" => Weekday::Friday,
        "SA" => Weekday::Saturday,
        "SU" => Weekday::Sunday,
        _ => return None,
    })
}

/// `None` when the rule uses something not supported (the series then shows only its first
/// occurrence rather than a wrong pattern).
fn parse_rule(s: &str) -> Option<Rule> {
    let mut r = Rule {
        freq: Freq::Daily,
        interval: 1,
        count: None,
        until: None,
        byday: vec![],
        bymonthday: vec![],
        bymonth: vec![],
        bysetpos: vec![],
        wkst: Weekday::Monday,
    };
    let mut freq = None;
    for part in s.split(';') {
        let (k, v) = part.split_once('=')?;
        let v = v.trim();
        match k.trim().to_ascii_uppercase().as_str() {
            "FREQ" => {
                freq = Some(match v.to_ascii_uppercase().as_str() {
                    "DAILY" => Freq::Daily,
                    "WEEKLY" => Freq::Weekly,
                    "MONTHLY" => Freq::Monthly,
                    "YEARLY" => Freq::Yearly,
                    _ => return None,
                })
            }
            "INTERVAL" => r.interval = v.parse::<i64>().ok().filter(|i| (1..=1000).contains(i))?,
            "COUNT" => r.count = Some(v.parse().ok()?),
            "UNTIL" => {
                r.until = Some(if v.len() == 8 {
                    Until::Date(Date::strptime("%Y%m%d", v).ok()?)
                } else {
                    let t = v.trim_end_matches(['Z', 'z']);
                    let dt = DateTime::strptime("%Y%m%dT%H%M%S", t).ok()?;
                    Until::Moment(dt.to_zoned(TimeZone::UTC).ok()?.timestamp())
                })
            }
            "BYDAY" => {
                for d in v.split(',') {
                    let d = d.trim().to_ascii_uppercase();
                    if !d.is_ascii() || d.len() < 2 {
                        return None;
                    }
                    let (num, name) = d.split_at(d.len() - 2);
                    let ord = if num.is_empty() { None } else { Some(num.parse::<i32>().ok().filter(|n| *n != 0)?) };
                    r.byday.push((ord, weekday(name)?));
                }
            }
            "BYMONTHDAY" => r.bymonthday = v.split(',').map(|x| x.trim().parse().ok().filter(|n: &i32| *n != 0 && n.abs() <= 31)).collect::<Option<_>>()?,
            "BYMONTH" => r.bymonth = v.split(',').map(|x| x.trim().parse().ok().filter(|n: &i8| (1..=12).contains(n))).collect::<Option<_>>()?,
            "BYSETPOS" => r.bysetpos = v.split(',').map(|x| x.trim().parse().ok().filter(|n: &i32| *n != 0)).collect::<Option<_>>()?,
            "WKST" => r.wkst = weekday(&v.to_ascii_uppercase())?,
            _ => return None, // BYWEEKNO, BYYEARDAY, BYHOUR...: not supported
        }
    }
    r.freq = freq?;
    // A list longer than any real rule needs is a hostile or broken one.
    if r.byday.len() > 70 || r.bymonthday.len() > 31 || r.bymonth.len() > 12 || r.bysetpos.len() > 31 {
        return None;
    }
    if r.freq == Freq::Yearly && !r.byday.is_empty() && r.bymonth.is_empty() {
        return None;
    }
    Some(r)
}

fn days_in_month(y: i16, m: i8) -> i8 {
    Date::new(y, m, 1).map_or(30, |d| d.days_in_month())
}

fn month_days(y: i16, m: i8, r: &Rule, fallback_day: i8) -> Vec<Date> {
    let dim = days_in_month(y, m) as i32;
    let make = |d: i32| Date::new(y, m, d as i8).ok();
    let by_weekday = |wd: Weekday, ord: Option<i32>| -> Vec<Date> {
        let all: Vec<Date> = (1..=dim).filter_map(make).filter(|d| d.weekday() == wd).collect();
        match ord {
            None => all,
            Some(n) if n > 0 => all.get(n as usize - 1).copied().into_iter().collect(),
            Some(n) => all.len().checked_sub(n.unsigned_abs() as usize).and_then(|i| all.get(i)).copied().into_iter().collect(),
        }
    };
    if !r.bymonthday.is_empty() {
        let mut v: Vec<Date> = r.bymonthday.iter().filter_map(|&n| make(if n > 0 { n } else { dim + 1 + n })).collect();
        if !r.byday.is_empty() {
            v.retain(|d| r.byday.iter().any(|(_, wd)| *wd == d.weekday()));
        }
        v
    } else if !r.byday.is_empty() {
        r.byday.iter().flat_map(|&(ord, wd)| by_weekday(wd, ord)).collect()
    } else {
        make(fallback_day as i32).into_iter().collect()
    }
}

fn week_start(d: Date, wkst: Weekday) -> Date {
    let back = (d.weekday().to_monday_zero_offset() - wkst.to_monday_zero_offset()).rem_euclid(7);
    d.checked_sub((back as i64).days()).unwrap_or(d)
}

/// Dates of one period of the rule, sorted, before BYSETPOS.
fn period_dates(r: &Rule, d0: Date, k: i64) -> Option<Vec<Date>> {
    let step = k.checked_mul(r.interval)?;
    let mut v: Vec<Date> = match r.freq {
        Freq::Daily => vec![d0.checked_add(Span::new().try_days(step).ok()?).ok()?],
        Freq::Weekly => {
            let ws = week_start(d0, r.wkst).checked_add(Span::new().try_days(step.checked_mul(7)?).ok()?).ok()?;
            let wds: Vec<Weekday> = if r.byday.is_empty() { vec![d0.weekday()] } else { r.byday.iter().map(|b| b.1).collect() };
            wds.into_iter()
                .filter_map(|wd| ws.checked_add(((wd.to_monday_zero_offset() - r.wkst.to_monday_zero_offset()).rem_euclid(7) as i64).days()).ok())
                .collect()
        }
        Freq::Monthly => {
            let first = d0.first_of_month().checked_add(Span::new().try_months(step).ok()?).ok()?;
            month_days(first.year(), first.month(), r, d0.day())
        }
        Freq::Yearly => {
            let year = i16::try_from(d0.year() as i64 + step).ok()?;
            let months: Vec<i8> = if r.bymonth.is_empty() { vec![d0.month()] } else { r.bymonth.clone() };
            months.into_iter().flat_map(|m| month_days(year, m, r, d0.day())).collect()
        }
    };
    // BYMONTH limits every frequency but yearly (where it chose the months); BYDAY limits daily.
    if r.freq != Freq::Yearly && !r.bymonth.is_empty() {
        v.retain(|d| r.bymonth.contains(&d.month()));
    }
    if r.freq == Freq::Daily {
        if !r.byday.is_empty() {
            v.retain(|d| r.byday.iter().any(|(_, wd)| *wd == d.weekday()));
        }
        if !r.bymonthday.is_empty() {
            v.retain(|d| r.bymonthday.iter().any(|&n| if n > 0 { n == d.day() as i32 } else { d.days_in_month() as i32 + 1 + n == d.day() as i32 }));
        }
    }
    v.sort();
    v.dedup();
    if !r.bysetpos.is_empty() {
        let n = v.len() as i32;
        let picked: Vec<Date> = r.bysetpos.iter().filter_map(|&p| usize::try_from(if p > 0 { p - 1 } else { n + p }).ok().and_then(|i| v.get(i)).copied()).collect();
        v = picked;
        v.sort();
        v.dedup();
    }
    Some(v)
}

/// The first period worth generating when only occurrences from `from_date` on matter.
fn first_period(r: &Rule, d0: Date, from_date: Date, span: SignedDuration) -> i64 {
    let elapsed = match r.freq {
        Freq::Daily => i64::from(from_date.since(d0).map_or(0, |s| s.get_days())),
        Freq::Weekly => i64::from(week_start(from_date, r.wkst).since(week_start(d0, r.wkst)).map_or(0, |s| s.get_days())) / 7,
        Freq::Monthly => (i64::from(from_date.year()) - i64::from(d0.year())) * 12 + i64::from(from_date.month()) - i64::from(d0.month()),
        Freq::Yearly => i64::from(from_date.year()) - i64::from(d0.year()),
    };
    let margin = 2 + span.as_secs().max(0) / 86400;
    ((elapsed / r.interval) - margin).max(0)
}

struct Occurrence {
    start: EventTime,
    end: EventTime,
}

/// Occurrences of one series that start before `to_limit`, in order.
fn occurrences(raw: &RawEvent, from: Timestamp, to_limit: Timestamp, tz_for_dates: &TimeZone) -> Vec<Occurrence> {
    let rule = raw.rrule.as_deref().and_then(parse_rule);
    let first = Occurrence { start: raw.start, end: raw.end };
    let Some(rule) = rule else { return vec![first] };

    let zone = raw.tz.clone().unwrap_or(TimeZone::UTC);
    let (d0, time0, span): (Date, Time, SignedDuration) = match (raw.start, raw.end) {
        (EventTime::Timed(s), EventTime::Timed(e)) => {
            let z = s.to_zoned(zone.clone());
            (z.date(), z.time(), SignedDuration::from_secs((e.as_second() - s.as_second()).max(0)))
        }
        (EventTime::AllDay(s), EventTime::AllDay(e)) => {
            let days = i64::from(e.since(s).map(|sp| sp.get_days()).unwrap_or(1)).clamp(1, 3660);
            (s, Time::midnight(), SignedDuration::from_secs(days * 86400))
        }
        _ => return vec![first],
    };
    let all_day = matches!(raw.start, EventTime::AllDay(_));
    let _ = tz_for_dates;
    let mut out = Vec::new();
    let mut n = 0usize;
    // Without COUNT nothing depends on the occurrences before the window, so start a few
    // periods before it instead of at DTSTART (a series from years ago would otherwise run out
    // of periods before reaching today).
    let k0 = if rule.count.is_some() { 0 } else { first_period(&rule, d0, from.to_zoned(zone.clone()).date(), span) };
    let mut empty_run = 0usize;
    for k in k0..k0 + MAX_PERIODS as i64 {
        let Some(dates) = period_dates(&rule, d0, k) else { break };
        if dates.is_empty() {
            empty_run += 1;
            if empty_run > 1200 {
                break; // a rule that never matches
            }
        } else {
            empty_run = 0;
        }
        for d in dates {
            if d < d0 {
                continue;
            }
            let (start, end, key_ts) = if all_day {
                let e = d.checked_add((span.as_secs() / 86400).days()).unwrap_or(d);
                (EventTime::AllDay(d), EventTime::AllDay(e), d.to_zoned(TimeZone::UTC).map(|z| z.timestamp()).unwrap_or(Timestamp::MIN))
            } else {
                let Ok(z) = d.to_datetime(time0).to_zoned(zone.clone()) else { continue };
                let ts = z.timestamp();
                let Ok(end) = ts.checked_add(span) else { continue };
                (EventTime::Timed(ts), EventTime::Timed(end), ts)
            };
            n += 1;
            if rule.count.is_some_and(|c| n > c) {
                return out;
            }
            match rule.until {
                Some(Until::Moment(u)) if key_ts > u => return out,
                Some(Until::Date(u)) if d > u => return out,
                _ => {}
            }
            if key_ts >= to_limit {
                return out;
            }
            out.push(Occurrence { start, end });
        }
    }
    out
}

fn overlaps(start: EventTime, end: EventTime, from: Timestamp, to: Timestamp, tz: &TimeZone) -> bool {
    match (start, end) {
        (EventTime::Timed(s), EventTime::Timed(e)) => s < to && (e > from || (e == s && s >= from)),
        (EventTime::AllDay(s), EventTime::AllDay(e)) => {
            let from_d = from.to_zoned(tz.clone()).date();
            let tz_to = to.to_zoned(tz.clone());
            let to_d = if tz_to.time() == Time::midnight() { tz_to.date() } else { tz_to.date().checked_add(1.day()).unwrap_or(tz_to.date()) };
            s < to_d && e.max(s.checked_add(1.day()).unwrap_or(s)) > from_d
        }
        _ => false,
    }
}

fn build(raw: &RawEvent, start: EventTime, end: EventTime, cal: &CalendarId, recurring: bool) -> Event {
    let stamp = match start {
        EventTime::Timed(t) => t.as_second().to_string(),
        EventTime::AllDay(d) => d.to_string(),
    };
    Event {
        id: EventId(if recurring { format!("{}@{stamp}", raw.uid) } else { raw.uid.clone() }),
        calendar: cal.clone(),
        title: raw.title.clone(),
        location: raw.location.clone(),
        organizer: raw.organizer.clone(),
        description: raw.description.clone(),
        start,
        end,
        busy: raw.busy,
        cancelled: raw.cancelled,
        meeting_link: raw.meeting_link.clone(),
        recurring,
        alarms: raw.alarms.clone(),
    }
}

/// Occurrences in `[from, to)`, with all-day events placed by UTC dates. Views that show local
/// days use [`expand_in`].
pub fn expand(raw: &[RawEvent], from: Timestamp, to: Timestamp, cal: &CalendarId) -> Vec<Event> {
    expand_in(raw, from, to, cal, &TimeZone::UTC)
}

/// Like [`expand`], with `tz` deciding which local days an all-day event covers.
pub fn expand_in(raw: &[RawEvent], from: Timestamp, to: Timestamp, cal: &CalendarId, tz: &TimeZone) -> Vec<Event> {
    let mut overrides: HashMap<&str, Vec<&RawEvent>> = HashMap::new();
    for r in raw.iter().filter(|r| r.recurrence_id.is_some()) {
        overrides.entry(r.uid.as_str()).or_default().push(r);
    }
    let mut out = Vec::new();
    for r in raw.iter().filter(|r| r.recurrence_id.is_none()) {
        if r.rrule.is_none() {
            if overlaps(r.start, r.end, from, to, tz) {
                out.push(build(r, r.start, r.end, cal, false));
            }
            continue;
        }
        let mine = overrides.get(r.uid.as_str());
        for occ in occurrences(r, from, to, tz) {
            if r.exdates.contains(&occ.start) || mine.is_some_and(|o| o.iter().any(|x| x.recurrence_id == Some(occ.start))) {
                continue;
            }
            if overlaps(occ.start, occ.end, from, to, tz) {
                out.push(build(r, occ.start, occ.end, cal, true));
            }
        }
    }
    for o in raw.iter().filter(|r| r.recurrence_id.is_some() && !r.cancelled) {
        if overlaps(o.start, o.end, from, to, tz) {
            out.push(build(o, o.start, o.end, cal, true));
        }
    }
    out
}
