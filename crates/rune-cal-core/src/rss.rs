//! RSS and Atom feeds as calendar entries: each item is an all-day event on the day it was
//! published (the date as the feed wrote it, in the feed's own zone). Items without a usable date
//! are skipped and counted. The item's link is the event's link; opening it still goes through
//! the link allowlist.

use jiff::civil::Date;
use quick_xml::Reader;
use quick_xml::events::Event as Xml;

use crate::ical::{ParsedCalendar, RawEvent, is_trusted_meeting_url};
use crate::model::{Busy, EventTime};

const MAX_ITEMS: usize = 5000;

#[derive(Default)]
struct Item {
    title: String,
    link: Option<String>,
    id: String,
    published: Option<String>,
    updated: Option<String>,
    summary: String,
}

fn local(name: &[u8]) -> String {
    String::from_utf8_lossy(name).to_ascii_lowercase()
}

/// The date as written: RFC 2822 (RSS) or an ISO 8601 / RFC 3339 prefix (Atom, Dublin Core).
fn written_date(s: &str) -> Option<Date> {
    let s = s.trim();
    if let Ok(z) = jiff::fmt::rfc2822::parse(s) {
        return Some(z.date());
    }
    let head = s.get(..10)?;
    if s.len() > 10 && !matches!(s.as_bytes()[10], b'T' | b't' | b' ') {
        return None;
    }
    head.parse().ok()
}

pub fn parse_feed(body: &[u8]) -> ParsedCalendar {
    let text = String::from_utf8_lossy(body);
    let mut reader = Reader::from_str(&text);
    let mut stack: Vec<String> = Vec::new();
    let mut out = ParsedCalendar::default();
    let mut item: Option<Item> = None;
    let mut seen = 0usize;
    while let Ok(ev) = reader.read_event() {
        let empty = matches!(ev, Xml::Empty(_));
        match ev {
            Xml::Start(e) | Xml::Empty(e) => {
                let name = local(e.local_name().as_ref());
                if name == "item" || name == "entry" {
                    item = Some(Item::default());
                }
                if name == "link"
                    && let Some(it) = item.as_mut()
                {
                    let attr = |k: &[u8]| e.attributes().flatten().find(|a| a.key.local_name().as_ref() == k).map(|a| String::from_utf8_lossy(&a.value).into_owned());
                    if let Some(href) = attr(b"href")
                        && matches!(attr(b"rel").as_deref(), None | Some("alternate"))
                        && it.link.is_none()
                    {
                        it.link = Some(href);
                    }
                }
                if !empty {
                    stack.push(name);
                }
            }
            Xml::End(_) => {
                if let Some(name) = stack.pop()
                    && (name == "item" || name == "entry")
                    && item.is_some()
                {
                    seen += 1;
                    if let Some(it) = item.take() {
                        push_item(&mut out, it);
                    }
                    if seen >= MAX_ITEMS {
                        break;
                    }
                }
            }
            Xml::Text(t) => {
                if let Ok(s) = t.unescape() {
                    add_text(&stack, &mut item, &mut out, &s);
                }
            }
            Xml::CData(t) => add_text(&stack, &mut item, &mut out, &String::from_utf8_lossy(&t)),
            Xml::Eof => break,
            _ => {}
        }
    }
    out
}

fn add_text(stack: &[String], item: &mut Option<Item>, out: &mut ParsedCalendar, s: &str) {
    let Some(leaf) = stack.last() else { return };
    match item {
        Some(it) => {
            // Only direct children of the item.
            if stack.len() < 2 || !matches!(stack[stack.len() - 2].as_str(), "item" | "entry") {
                return;
            }
            let t = s.trim();
            match leaf.as_str() {
                "title" => it.title.push_str(s),
                "link" if it.link.is_none() && !t.is_empty() => it.link = Some(t.to_string()),
                "guid" | "id" => it.id.push_str(t),
                "pubdate" | "published" | "date" => it.published.get_or_insert_with(String::new).push_str(t),
                "updated" => it.updated.get_or_insert_with(String::new).push_str(t),
                "description" | "summary" => it.summary.push_str(s),
                _ => {}
            }
        }
        None => {
            // The feed's own title: a title directly inside channel or feed.
            if leaf == "title" && out.name.is_none() && stack.len() >= 2 && matches!(stack[stack.len() - 2].as_str(), "channel" | "feed") && !s.trim().is_empty() {
                out.name = Some(s.trim().to_string());
            }
        }
    }
}

fn push_item(out: &mut ParsedCalendar, it: Item) {
    let day = it.published.as_deref().and_then(written_date).or_else(|| it.updated.as_deref().and_then(written_date));
    let Some(day) = day else {
        out.skipped += 1;
        return;
    };
    let Ok(next) = day.checked_add(jiff::Span::new().days(1)) else {
        out.skipped += 1;
        return;
    };
    let title = it.title.trim().to_string();
    let uid = if !it.id.is_empty() { it.id.clone() } else { it.link.clone().unwrap_or_else(|| format!("{title}@{day}")) };
    // Only a real meeting link earns a Join button; an article link is shown as text instead.
    // A link that is not a web address is dropped.
    let web = it.link.as_deref().filter(|l| l.starts_with("https://") || l.starts_with("http://"));
    let meeting_link = web.filter(|l| is_trusted_meeting_url(l)).map(str::to_string);
    let mut summary = it.summary.trim().to_string();
    if let (Some(l), None) = (web, &meeting_link) {
        summary = if summary.is_empty() { l.to_string() } else { format!("{summary}\n{l}") };
    }
    let summary = summary.as_str();
    out.events.push(RawEvent {
        uid,
        recurrence_id: None,
        start: EventTime::AllDay(day),
        end: EventTime::AllDay(next),
        tz: None,
        rrule: None,
        exdates: Vec::new(),
        title: if title.is_empty() { "(untitled)".into() } else { title },
        location: None,
        organizer: None,
        description: (!summary.is_empty()).then(|| summary.to_string()),
        busy: Busy::Free,
        cancelled: false,
        meeting_link,
        alarms: Vec::new(),
    });
}
