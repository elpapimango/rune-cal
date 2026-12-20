use jiff::civil::date;
use rune_cal_core::model::{Busy, EventTime};
use rune_cal_core::rss::parse_feed;

const RSS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0"><channel><title>Team news &amp; notes</title>
<item><title>Release 2.0 &amp; party</title><link>https://example.invalid/r2</link><guid>g-1</guid>
<pubDate>Mon, 21 Dec 2026 23:30:00 -0600</pubDate><description><![CDATA[Join us <b>now</b>: https://teams.microsoft.com/l/meetup-join/abc]]></description></item>
<item><title>No date here</title><link>https://example.invalid/nodate</link></item>
<item><title>Bad date</title><pubDate>sometime soon</pubDate></item>
<item><title>Tuesday post</title><pubDate>Tue, 22 Dec 2026 08:00:00 GMT</pubDate></item>
</channel></rss>"#;

const ATOM: &str = r#"<?xml version="1.0"?>
<feed xmlns="http://www.w3.org/2005/Atom"><title>Blog</title>
<entry><id>tag:example.invalid,2026:1</id><title>Only updated</title><updated>2026-12-23T01:00:00-06:00</updated><link rel="alternate" href="https://example.invalid/a1"/></entry>
<entry><id>tag:example.invalid,2026:2</id><title>Both</title><published>2026-12-24T09:00:00Z</published><updated>2026-12-30T09:00:00Z</updated></entry>
</feed>"#;

#[test]
fn rss_item_becomes_all_day_event_on_pubdate() {
    let p = parse_feed(RSS.as_bytes());
    assert_eq!(p.name.as_deref(), Some("Team news & notes"));
    let e = &p.events[0];
    assert_eq!(e.title, "Release 2.0 & party");
    assert_eq!((e.start, e.end), (EventTime::AllDay(date(2026, 12, 21)), EventTime::AllDay(date(2026, 12, 22))), "the date as written, not converted to UTC");
    assert_eq!(e.uid, "g-1");
    assert_eq!(e.busy, Busy::Free, "a feed entry does not block time");
    assert_eq!(p.events[1].start, EventTime::AllDay(date(2026, 12, 22)));
}

#[test]
fn atom_entry_uses_updated_when_published_is_missing() {
    let p = parse_feed(ATOM.as_bytes());
    assert_eq!(p.events.len(), 2);
    assert_eq!(p.events[0].start, EventTime::AllDay(date(2026, 12, 23)), "updated, in the zone it was written");
    assert_eq!(p.events[1].start, EventTime::AllDay(date(2026, 12, 24)), "published wins over updated");
    assert_eq!(p.name.as_deref(), Some("Blog"));
}

#[test]
fn items_without_dates_are_skipped_and_counted() {
    let p = parse_feed(RSS.as_bytes());
    assert_eq!(p.events.len(), 2);
    assert_eq!(p.skipped, 2);
}

#[test]
fn item_link_becomes_event_link_only_when_it_is_a_trusted_meeting_link() {
    let p = parse_feed(RSS.as_bytes());
    assert_eq!(p.events[0].meeting_link, None, "an article link is not a meeting: no Join button");
    assert!(p.events[0].description.as_deref().unwrap().contains("https://example.invalid/r2"), "but the link is still there to read");
    let teams = r#"<rss><channel><item><title>Call</title><link>https://teams.microsoft.com/l/meetup-join/abc</link><pubDate>Mon, 21 Dec 2026 10:00:00 GMT</pubDate></item><item><title>Odd</title><link>javascript:alert(1)</link><pubDate>Mon, 21 Dec 2026 10:00:00 GMT</pubDate></item></channel></rss>"#;
    let p = parse_feed(teams.as_bytes());
    assert_eq!(p.events[0].meeting_link.as_deref(), Some("https://teams.microsoft.com/l/meetup-join/abc"));
    assert_eq!(p.events[1].meeting_link, None);
    assert!(!p.events[1].description.clone().unwrap_or_default().contains("javascript"), "a non-web link is dropped entirely");
    let a = parse_feed(ATOM.as_bytes());
    assert_eq!(a.events[0].meeting_link, None, "Atom's alternate link likewise");
}

#[test]
fn a_feed_that_is_not_xml_gives_nothing_and_does_not_panic() {
    for body in [&b""[..], b"<html><body>hi", b"<rss><channel><item><title>x", &[0xff, 0xfe, 0x00]] {
        let p = parse_feed(body);
        assert!(p.events.is_empty());
    }
}
