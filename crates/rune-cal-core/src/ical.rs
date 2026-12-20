//! A tolerant iCalendar reader. It never panics and never fails as a whole: a bad event is
//! skipped and counted, a truncated file yields the events before the cut.

use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp, ToSpan};

use crate::model::{Alarm, Busy, EventTime};
use crate::tz::resolve_zone;

/// One VEVENT: a plain event, a recurring master (`rrule`) or one override (`recurrence_id`).
#[derive(Clone, Debug, PartialEq)]
pub struct RawEvent {
    pub uid: String,
    pub recurrence_id: Option<EventTime>,
    pub start: EventTime,
    pub end: EventTime,
    /// The zone the start was written in; recurrence is expanded in it (so a 9:00 meeting stays
    /// at 9:00 across a daylight change). `None` for UTC and all-day.
    pub tz: Option<TimeZone>,
    pub rrule: Option<String>,
    pub exdates: Vec<EventTime>,
    pub title: String,
    pub location: Option<String>,
    pub organizer: Option<String>,
    pub description: Option<String>,
    pub busy: Busy,
    pub cancelled: bool,
    pub meeting_link: Option<String>,
    pub alarms: Vec<Alarm>,
}

#[derive(Clone, Debug, Default)]
pub struct ParsedCalendar {
    pub name: Option<String>,
    pub events: Vec<RawEvent>,
    /// Events that could not be used (unknown time zone, no start, cut off).
    pub skipped: usize,
}

struct Line {
    name: String,
    params: Vec<(String, String)>,
    value: String,
}

impl Line {
    fn param(&self, key: &str) -> Option<&str> {
        self.params.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }
}

fn unfold(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in text.split('\n') {
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        match raw.strip_prefix([' ', '\t']) {
            Some(rest) if !out.is_empty() => out.last_mut().unwrap().push_str(rest),
            _ => out.push(raw.to_string()),
        }
    }
    out
}

fn split_unquoted(s: &str, sep: char) -> Vec<&str> {
    let (mut parts, mut start, mut quoted) = (Vec::new(), 0, false);
    for (i, c) in s.char_indices() {
        if c == '"' {
            quoted = !quoted;
        } else if c == sep && !quoted {
            parts.push(&s[start..i]);
            start = i + 1;
        }
    }
    parts.push(&s[start..]);
    parts
}

fn parse_line(l: &str) -> Option<Line> {
    // The name and parameters end at the first colon outside quotes.
    let mut quoted = false;
    let colon = l.char_indices().find(|&(_, c)| {
        if c == '"' {
            quoted = !quoted;
        }
        c == ':' && !quoted
    })?;
    let (head, value) = (&l[..colon.0], &l[colon.0 + 1..]);
    let mut it = split_unquoted(head, ';').into_iter();
    let name = it.next()?.trim().to_ascii_uppercase();
    if name.is_empty() {
        return None;
    }
    let params = it
        .filter_map(|p| {
            let (k, v) = p.split_once('=')?;
            Some((k.trim().to_ascii_uppercase(), v.trim().trim_matches('"').to_string()))
        })
        .collect();
    Some(Line { name, params, value: value.to_string() })
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n' | 'N') => out.push('\n'),
            Some(o) => out.push(o),
            None => {}
        }
    }
    out
}

fn parse_date(s: &str) -> Option<Date> {
    if s.len() < 8 || !s.is_char_boundary(8) {
        return None;
    }
    Date::new(s[0..4].parse().ok()?, s[4..6].parse().ok()?, s[6..8].parse().ok()?).ok()
}

fn parse_datetime(s: &str) -> Option<(DateTime, bool)> {
    let utc = s.ends_with('Z') || s.ends_with('z');
    let s = s.trim_end_matches(['Z', 'z']);
    if s.len() != 15 || !s.is_ascii() || &s[8..9] != "T" {
        return None;
    }
    let d = parse_date(s)?;
    let dt = d.at(s[9..11].parse().ok()?, s[11..13].parse().ok()?, s[13..15].parse().ok()?, 0);
    Some((dt, utc))
}

/// A date or date-time value with its time zone. `Err` means the zone is unknown.
fn parse_time(line: &Line, vtimezones: &[(String, String)]) -> Result<(EventTime, Option<TimeZone>), ()> {
    let v = line.value.trim();
    if line.param("VALUE") == Some("DATE") || (v.len() == 8 && !v.contains('T')) {
        return parse_date(v).map(|d| (EventTime::AllDay(d), None)).ok_or(());
    }
    let (dt, utc) = parse_datetime(v).ok_or(())?;
    if utc {
        return dt.to_zoned(TimeZone::UTC).map(|z| (EventTime::Timed(z.timestamp()), None)).map_err(|_| ());
    }
    let tz = match line.param("TZID") {
        Some(id) => {
            let vtz = vtimezones.iter().find(|(n, _)| n == id).map(|(_, t)| t.as_str());
            resolve_zone(id, vtz).ok_or(())?
        }
        None => TimeZone::system(),
    };
    let ts = dt.to_zoned(tz.clone()).map_err(|_| ())?.timestamp();
    Ok((EventTime::Timed(ts), Some(tz)))
}

/// Longer than this is nonsense for an event or an alarm (ten years).
const MAX_DURATION_SECS: i64 = 10 * 366 * 86400;

/// ISO 8601 duration as iCalendar writes it: `-PT15M`, `P1D`, `PT1H30M`, `P1W`.
fn parse_duration(s: &str) -> Option<SignedDuration> {
    let s = s.trim();
    let (neg, s) = match s.strip_prefix('-') {
        Some(r) => (true, r),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    let s = s.strip_prefix('P')?;
    let (mut secs, mut num, mut in_time) = (0i64, String::new(), false);
    for c in s.chars() {
        match c {
            'T' => in_time = true,
            '0'..='9' => num.push(c),
            'W' | 'D' | 'H' | 'M' | 'S' => {
                let n: i64 = num.parse().ok()?;
                num.clear();
                let unit: i64 = match (c, in_time) {
                    ('W', _) => 7 * 86400,
                    ('D', _) => 86400,
                    ('H', true) => 3600,
                    ('M', true) => 60,
                    ('S', true) => 1,
                    _ => return None,
                };
                secs = secs.checked_add(n.checked_mul(unit)?)?;
                if secs > MAX_DURATION_SECS {
                    return None;
                }
            }
            _ => return None,
        }
    }
    num.is_empty().then(|| SignedDuration::from_secs(if neg { -secs } else { secs }))
}

/// A link is a meeting link only if it is https, on a known provider's own host (not merely
/// mentioning it), without credentials or a port, and on that provider's meeting path. The result
/// is opened with the system handler, so nothing else gets through.
pub fn is_trusted_meeting_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (host, path) = (&rest[..end], &rest[end..]);
    if host.is_empty() || !host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-') {
        return false;
    }
    let host = host.to_ascii_lowercase();
    match host.as_str() {
        "teams.microsoft.com" => path.starts_with("/l/meetup-join/"),
        "teams.live.com" => path.starts_with("/meet/"),
        "meet.google.com" => path.len() > 1,
        h if h == "zoom.us" || h.ends_with(".zoom.us") => path.starts_with("/j/"),
        _ => false,
    }
}

fn find_meeting_link(texts: &[Option<&str>]) -> Option<String> {
    for t in texts.iter().flatten() {
        for (i, _) in t.match_indices("https://") {
            let rest = &t[i..];
            let end = rest.find(|c: char| c.is_whitespace() || matches!(c, '>' | '"' | '<' | ')')).unwrap_or(rest.len());
            if is_trusted_meeting_url(&rest[..end]) {
                return Some(rest[..end].to_string());
            }
        }
    }
    None
}

#[derive(Default)]
struct Draft {
    uid: String,
    recurrence_id: Option<EventTime>,
    start: Option<Result<(EventTime, Option<TimeZone>), ()>>,
    end: Option<Result<(EventTime, Option<TimeZone>), ()>>,
    duration: Option<SignedDuration>,
    rrule: Option<String>,
    exdates: Vec<EventTime>,
    title: String,
    location: Option<String>,
    organizer: Option<String>,
    description: Option<String>,
    url: Option<String>,
    skype_url: Option<String>,
    transparent: bool,
    status: String,
    busystatus: String,
    triggers: Vec<(Option<SignedDuration>, Option<Timestamp>)>,
}

fn finish(d: Draft) -> Option<RawEvent> {
    let (start, tz) = d.start?.ok()?;
    let end = match d.end {
        Some(Ok((e, _))) => e,
        Some(Err(())) => return None,
        None => match (start, d.duration) {
            (EventTime::Timed(s), Some(dur)) => EventTime::Timed(s.checked_add(dur).ok()?),
            (EventTime::AllDay(s), Some(dur)) => EventTime::AllDay(s.checked_add(dur.as_secs().max(86400).div_euclid(86400).days()).ok()?),
            (EventTime::Timed(s), None) => EventTime::Timed(s),
            (EventTime::AllDay(s), None) => EventTime::AllDay(s.checked_add(1.day()).ok()?),
        },
    };
    let busy = match d.busystatus.as_str() {
        "FREE" => Busy::Free,
        "TENTATIVE" => Busy::Tentative,
        "OOF" => Busy::OutOfOffice,
        "BUSY" => Busy::Busy,
        _ if d.transparent => Busy::Free,
        _ if d.status == "TENTATIVE" => Busy::Tentative,
        _ => Busy::Busy,
    };
    let start_ts = match start {
        EventTime::Timed(t) => Some(t),
        EventTime::AllDay(_) => None,
    };
    let alarms = d
        .triggers
        .into_iter()
        .filter_map(|(rel, abs)| match (rel, abs, start_ts) {
            (Some(r), ..) => Some(Alarm { before: -r }),
            (None, Some(a), Some(s)) => Some(Alarm { before: SignedDuration::from_secs(s.as_second() - a.as_second()) }),
            _ => None,
        })
        .collect();
    let meeting_link = d
        .skype_url
        .filter(|u| is_trusted_meeting_url(u))
        .or_else(|| find_meeting_link(&[d.url.as_deref(), d.description.as_deref(), d.location.as_deref()]));
    Some(RawEvent {
        uid: d.uid,
        recurrence_id: d.recurrence_id,
        start,
        end,
        tz,
        rrule: d.rrule,
        exdates: d.exdates,
        title: d.title,
        location: d.location.filter(|s| !s.is_empty()),
        organizer: d.organizer,
        description: d.description.filter(|s| !s.is_empty()),
        busy,
        cancelled: d.status == "CANCELLED",
        meeting_link,
        alarms,
    })
}

pub fn parse_ics(bytes: &[u8]) -> ParsedCalendar {
    let text = String::from_utf8_lossy(bytes);
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let mut cal = ParsedCalendar::default();
    let mut vtimezones: Vec<(String, String)> = Vec::new();
    let mut vtz: Option<(String, String)> = None; // (tzid, raw text)
    let mut draft: Option<Draft> = None;
    let mut in_alarm = false;
    let mut alarm_trigger: Option<(Option<SignedDuration>, Option<Timestamp>)> = None;
    let mut depth_in_calendar = false;

    // VTIMEZONEs come before the events in practice, but resolve lazily in case they do not:
    // collect them in a first pass.
    let lines = unfold(text);
    {
        let mut cur: Option<(String, String)> = None;
        for l in &lines {
            if l.eq_ignore_ascii_case("BEGIN:VTIMEZONE") {
                cur = Some((String::new(), String::new()));
            } else if l.eq_ignore_ascii_case("END:VTIMEZONE") {
                if let Some(c) = cur.take() {
                    vtimezones.push(c);
                }
            } else if let Some(c) = cur.as_mut() {
                if let Some(id) = l.strip_prefix("TZID:") {
                    c.0 = id.trim().trim_matches('"').to_string();
                }
                c.1.push_str(l);
                c.1.push('\n');
            }
        }
    }

    for l in &lines {
        let Some(line) = parse_line(l) else { continue };
        match (line.name.as_str(), line.value.to_ascii_uppercase().as_str()) {
            ("BEGIN", "VCALENDAR") => depth_in_calendar = true,
            ("BEGIN", "VTIMEZONE") => vtz = Some((String::new(), String::new())),
            ("END", "VTIMEZONE") => vtz = None,
            ("BEGIN", "VEVENT") => {
                if draft.is_some() {
                    cal.skipped += 1; // the previous event never ended
                }
                draft = Some(Draft::default());
            }
            ("BEGIN", "VALARM") if draft.is_some() => {
                in_alarm = true;
                alarm_trigger = None;
            }
            ("END", "VALARM") => {
                in_alarm = false;
                if let (Some(d), Some(t)) = (draft.as_mut(), alarm_trigger.take()) {
                    d.triggers.push(t);
                }
            }
            ("END", "VEVENT") => {
                if let Some(d) = draft.take() {
                    match finish(d) {
                        Some(e) => cal.events.push(e),
                        None => cal.skipped += 1,
                    }
                }
            }
            _ if vtz.is_some() => {}
            ("X-WR-CALNAME", _) if draft.is_none() && depth_in_calendar => cal.name = Some(unescape(&line.value)),
            (_, _) if in_alarm => {
                if line.name == "TRIGGER" && alarm_trigger.is_none() {
                    alarm_trigger = if line.param("VALUE") == Some("DATE-TIME") {
                        parse_datetime(line.value.trim()).and_then(|(dt, _)| dt.to_zoned(TimeZone::UTC).ok()).map(|z| (None, Some(z.timestamp())))
                    } else if line.param("RELATED") == Some("END") {
                        None // relative to the end: not representable as "before start"
                    } else {
                        parse_duration(&line.value).map(|d| (Some(d), None))
                    };
                }
            }
            _ => {
                let Some(d) = draft.as_mut() else { continue };
                match line.name.as_str() {
                    "UID" => d.uid = line.value.trim().to_string(),
                    "SUMMARY" => d.title = unescape(&line.value),
                    "LOCATION" => d.location = Some(unescape(&line.value)),
                    "DESCRIPTION" => d.description = Some(unescape(&line.value)),
                    "URL" => d.url = Some(line.value.trim().to_string()),
                    "X-MICROSOFT-SKYPETEAMSMEETINGURL" => d.skype_url = Some(line.value.trim().to_string()),
                    "ORGANIZER" => {
                        d.organizer = line
                            .param("CN")
                            .map(str::to_string)
                            .or_else(|| Some(line.value.trim().trim_start_matches("mailto:").trim_start_matches("MAILTO:").to_string()))
                    }
                    "DTSTART" => d.start = Some(parse_time(&line, &vtimezones)),
                    "DTEND" => d.end = Some(parse_time(&line, &vtimezones)),
                    "DURATION" => d.duration = parse_duration(&line.value),
                    "RRULE" => d.rrule = Some(line.value.trim().to_string()),
                    "EXDATE" => {
                        for part in line.value.split(',') {
                            let one = Line { name: line.name.clone(), params: line.params.clone(), value: part.to_string() };
                            match parse_time(&one, &vtimezones) {
                                Ok((t, _)) => d.exdates.push(t),
                                Err(()) => {}
                            }
                        }
                    }
                    "RECURRENCE-ID" => d.recurrence_id = parse_time(&line, &vtimezones).ok().map(|(t, _)| t),
                    "TRANSP" => d.transparent = line.value.trim().eq_ignore_ascii_case("TRANSPARENT"),
                    "STATUS" => d.status = line.value.trim().to_ascii_uppercase(),
                    "X-MICROSOFT-CDO-BUSYSTATUS" => d.busystatus = line.value.trim().to_ascii_uppercase(),
                    _ => {}
                }
            }
        }
    }
    if draft.is_some() {
        cal.skipped += 1; // cut off in the middle of an event
    }
    cal
}
