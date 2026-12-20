//! Keeps the sources up to date on a background thread and answers the UI's queries from memory.

use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use jiff::Timestamp;
use jiff::tz::TimeZone;

use crate::cache::{Cache, Meta};
use crate::caldav::{self, CalDavAccount, RemoteCalendar};
use crate::fetch::{self, FetchError, Fetched};
use crate::ical::{RawEvent, parse_ics};
use crate::model::{CalendarId, CalendarInfo, Event, EventTime, SourceId};
use crate::provider::EventProvider;
use crate::recur::expand_in;
use crate::secrets::SecretStore;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceKind {
    Ical,
    CalDav,
    Rss,
}

#[derive(Clone, Debug)]
pub struct SourceConfig {
    pub id: SourceId,
    pub name: String,
    pub kind: SourceKind,
    /// How often to check this source. `None` follows the default; `Some(Duration::ZERO)` means
    /// "only when I ask".
    pub poll: Option<Duration>,
    pub enabled: bool,
    /// The Credential Manager entry holding the address (and, for CalDAV, the password).
    pub secret_key: String,
}

#[derive(Clone, Debug, Default)]
pub struct SourceStatus {
    pub last_ok: Option<Timestamp>,
    pub last_error: Option<String>,
    pub refreshing: bool,
    pub consecutive_failures: u32,
}

/// The interval that applies to a source: its own, else the default; zero or none is manual.
pub fn effective_interval(source: Option<Duration>, default: Option<Duration>) -> Option<Duration> {
    source.or(default).filter(|d| !d.is_zero())
}

const MAX_BACKOFF: Duration = Duration::from_secs(6 * 3600);

/// How long to wait before the next automatic check after `failures` failures in a row.
/// `None` for a manual source. Doubles per failure, never beyond six hours (or the interval
/// itself if that is longer).
pub fn next_delay(interval: Option<Duration>, failures: u32) -> Option<Duration> {
    let base = interval?;
    let cap = MAX_BACKOFF.max(base);
    Some(base.saturating_mul(1u32 << failures.min(16)).min(cap))
}

const PALETTE: [u32; 8] = [0x2F7AE5, 0xD6428A, 0xDD9A00, 0x2E9E6B, 0x8B5CF6, 0xE5603C, 0x16A3B8, 0x7C8A99];

/// One calendar of a CalDAV account.
struct Sub {
    cal: RemoteCalendar,
    raw: Vec<RawEvent>,
}

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct Index {
    #[serde(default)]
    cals: Vec<IndexCal>,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct IndexCal {
    href: String,
    name: String,
    color: Option<u32>,
    tag: Option<String>,
}

fn sub_cache_id(source: &str, href: &str) -> String {
    format!("{source}~{href}")
}

struct SourceState {
    cfg: SourceConfig,
    /// CalDAV only: the account's calendars.
    subs: Vec<Sub>,
    raw: Vec<RawEvent>,
    feed_name: Option<String>,
    status: SourceStatus,
    meta: Meta,
    visible: bool,
    color: Option<u32>,
    next_due: Option<Instant>,
    forced: bool,
}

struct Inner {
    sources: Vec<SourceState>,
    default_poll: Option<Duration>,
    shutdown: bool,
}

struct Shared {
    secrets: Arc<dyn SecretStore>,
    cache: Arc<Cache>,
    inner: Mutex<Inner>,
    wake: Condvar,
}

pub struct SourceManager {
    shared: Arc<Shared>,
}

/// The colour a new source gets: the palette entry for its position.
pub fn palette_color(n: usize) -> u32 {
    PALETTE[n % PALETTE.len()]
}

impl Drop for SourceManager {
    fn drop(&mut self) {
        if let Ok(mut i) = self.shared.inner.lock() {
            i.shutdown = true;
        }
        self.shared.wake.notify_all();
    }
}

impl SourceManager {
    /// Loads whatever is cached (so events show at once) and starts the background thread.
    pub fn new(cfg: Vec<SourceConfig>, secrets: Box<dyn SecretStore>, dir: std::path::PathBuf, default_poll: Option<Duration>) -> Self {
        let cache = Arc::new(Cache::new(dir));
        let secrets: Arc<dyn SecretStore> = Arc::from(secrets);
        let now = Instant::now();
        let sources = cfg
            .into_iter()
            .map(|cfg| {
                let mut st = SourceState {
                    next_due: effective_interval(cfg.poll, default_poll).map(|_| now),
                    cfg,
                    subs: Vec::new(),
                    raw: Vec::new(),
                    feed_name: None,
                    status: SourceStatus::default(),
                    meta: Meta::default(),
                    visible: true,
                    color: None,
                    forced: false,
                };
                if st.cfg.kind == SourceKind::CalDav {
                    if let Some((body, meta)) = cache.load(&st.cfg.id.0) {
                        let index: Index = toml::from_str(&String::from_utf8_lossy(&body)).unwrap_or_default();
                        for c in index.cals {
                            let raw = cache.load(&sub_cache_id(&st.cfg.id.0, &c.href)).map(|(b, _)| parse_ics(&b).events).unwrap_or_default();
                            st.subs.push(Sub { cal: RemoteCalendar { href: c.href, name: c.name, color: c.color, tag: c.tag }, raw });
                        }
                        st.status.last_ok = meta.last_ok.and_then(|s| Timestamp::from_second(s).ok());
                    }
                } else if let Some((body, meta)) = cache.load(&st.cfg.id.0) {
                    let parsed = parse_body(st.cfg.kind, &body);
                    st.raw = parsed.events;
                    st.feed_name = parsed.name;
                    st.status.last_ok = meta.last_ok.and_then(|s| Timestamp::from_second(s).ok());
                    st.meta = meta;
                }
                st
            })
            .collect();
        let shared = Arc::new(Shared { secrets, cache: cache.clone(), inner: Mutex::new(Inner { sources, default_poll, shutdown: false }), wake: Condvar::new() });
        let worker = shared.clone();
        std::thread::Builder::new().name("rune-cal-sync".into()).spawn(move || run(worker)).ok();
        SourceManager { shared }
    }

    /// Asks every source to fetch now. Returns at once; the work happens on the background thread.
    pub fn refresh_now(&self) {
        if let Ok(mut i) = self.shared.inner.lock() {
            for s in i.sources.iter_mut().filter(|s| s.cfg.enabled) {
                s.forced = true;
            }
        }
        self.shared.wake.notify_all();
    }

    pub fn set_default_poll(&self, poll: Option<Duration>) {
        if let Ok(mut i) = self.shared.inner.lock() {
            i.default_poll = poll;
            let now = Instant::now();
            for s in i.sources.iter_mut() {
                s.next_due = effective_interval(s.cfg.poll, poll).map(|d| now + d.min(Duration::from_secs(1)).min(d));
            }
        }
        self.shared.wake.notify_all();
    }

    /// Adds a source and fetches it at once. `address` goes to the secret store, never to a file.
    pub fn add_source(&self, cfg: SourceConfig, address: &str) {
        let _ = self.shared.secrets.set(&cfg.secret_key, address);
        if let Ok(mut i) = self.shared.inner.lock() {
            let due = effective_interval(cfg.poll, i.default_poll).map(|_| Instant::now());
            i.sources.retain(|s| s.cfg.id != cfg.id);
            i.sources.push(SourceState {
                cfg,
                subs: Vec::new(),
                raw: Vec::new(),
                feed_name: None,
                status: SourceStatus::default(),
                meta: Meta::default(),
                visible: true,
                color: None,
                next_due: due,
                forced: true,
            });
        }
        self.shared.wake.notify_all();
    }

    /// Changes a source's settings; a new `address` replaces the saved one, `None` keeps it.
    pub fn update_source(&self, cfg: SourceConfig, address: Option<&str>) {
        if let Some(a) = address {
            let _ = self.shared.secrets.set(&cfg.secret_key, a);
        }
        if let Ok(mut i) = self.shared.inner.lock() {
            let default_poll = i.default_poll;
            if let Some(s) = i.sources.iter_mut().find(|s| s.cfg.id == cfg.id) {
                s.next_due = effective_interval(cfg.poll, default_poll).map(|_| Instant::now());
                s.forced = address.is_some();
                if address.is_some() {
                    s.meta.etag = None;
                }
                s.cfg = cfg;
            }
        }
        self.shared.wake.notify_all();
    }

    /// Forgets a source: its address, its cached feed and its events.
    pub fn remove_source(&self, id: &SourceId) {
        let removed = self.shared.inner.lock().ok().and_then(|mut i| {
            let pos = i.sources.iter().position(|s| &s.cfg.id == id)?;
            Some(i.sources.remove(pos))
        });
        if let Some(s) = removed {
            let _ = self.shared.secrets.delete(&s.cfg.secret_key);
        }
        self.shared.cache.remove(&id.0);
    }

    pub fn set_color(&self, id: &SourceId, color: u32) {
        if let Ok(mut i) = self.shared.inner.lock()
            && let Some(s) = i.sources.iter_mut().find(|s| &s.cfg.id == id)
        {
            s.color = Some(color);
        }
    }

    pub fn set_name(&self, id: &SourceId, name: &str) {
        if let Ok(mut i) = self.shared.inner.lock()
            && let Some(s) = i.sources.iter_mut().find(|s| &s.cfg.id == id)
        {
            s.cfg.name = name.to_string();
        }
    }

    /// Shows or hides a calendar. A hidden one stays listed (so it can be switched back on) but
    /// contributes no events.
    pub fn set_visible(&self, id: &SourceId, visible: bool) {
        if let Ok(mut i) = self.shared.inner.lock()
            && let Some(s) = i.sources.iter_mut().find(|s| &s.cfg.id == id)
        {
            s.visible = visible;
        }
    }

    pub fn status(&self, id: &SourceId) -> SourceStatus {
        let i = self.shared.inner.lock().unwrap_or_else(|e| e.into_inner());
        i.sources.iter().find(|s| &s.cfg.id == id).map(|s| s.status.clone()).unwrap_or_default()
    }

    pub fn provider(&self) -> impl EventProvider + use<> {
        ManagerProvider { shared: self.shared.clone(), tz: TimeZone::system() }
    }
}

struct ManagerProvider {
    shared: Arc<Shared>,
    tz: TimeZone,
}

impl EventProvider for ManagerProvider {
    fn calendars(&self) -> Vec<CalendarInfo> {
        let i = self.shared.inner.lock().unwrap_or_else(|e| e.into_inner());
        let mut out = Vec::new();
        for (n, s) in i.sources.iter().enumerate().filter(|(_, s)| s.cfg.enabled) {
            if s.cfg.kind == SourceKind::CalDav {
                let remote: Vec<RemoteCalendar> = s.subs.iter().map(|x| x.cal.clone()).collect();
                out.extend(caldav::to_calendar_infos(&s.cfg.id, &remote).into_iter().map(|mut c| {
                    c.visible = s.visible;
                    c
                }));
            } else {
                out.push(CalendarInfo {
                    id: CalendarId(s.cfg.id.0.clone()),
                    source: s.cfg.id.clone(),
                    name: if s.cfg.name.is_empty() { s.feed_name.clone().unwrap_or_else(|| "Calendar".into()) } else { s.cfg.name.clone() },
                    color: s.color.unwrap_or_else(|| palette_color(n)),
                    visible: s.visible,
                });
            }
        }
        out
    }

    fn events_in(&self, from: Timestamp, to: Timestamp) -> Vec<Event> {
        let i = self.shared.inner.lock().unwrap_or_else(|e| e.into_inner());
        let mut out: Vec<Event> = Vec::new();
        for s in i.sources.iter().filter(|s| s.cfg.enabled && s.visible) {
            if s.cfg.kind == SourceKind::CalDav {
                let remote: Vec<RemoteCalendar> = s.subs.iter().map(|x| x.cal.clone()).collect();
                let infos = caldav::to_calendar_infos(&s.cfg.id, &remote);
                for (sub, info) in s.subs.iter().zip(infos) {
                    out.extend(expand_in(&sub.raw, from, to, &info.id, &self.tz));
                }
            } else {
                out.extend(expand_in(&s.raw, from, to, &CalendarId(s.cfg.id.0.clone()), &self.tz));
            }
        }
        let key = |e: &Event| match e.start {
            EventTime::Timed(t) => (t.as_second(), 1),
            EventTime::AllDay(d) => (d.to_zoned(self.tz.clone()).map_or(0, |z| z.timestamp().as_second()), 0),
        };
        out.sort_by_key(key);
        out
    }
}

fn run(shared: Arc<Shared>) {
    loop {
        // Pick what is due, or sleep until something is.
        let due: Vec<SourceId> = {
            let mut i = shared.inner.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if i.shutdown {
                    return;
                }
                let now = Instant::now();
                let due: Vec<SourceId> = i.sources.iter().filter(|s| s.cfg.enabled && (s.forced || s.next_due.is_some_and(|d| d <= now))).map(|s| s.cfg.id.clone()).collect();
                if !due.is_empty() {
                    for s in i.sources.iter_mut().filter(|s| due.contains(&s.cfg.id)) {
                        s.forced = false;
                        s.status.refreshing = true;
                    }
                    break due;
                }
                let next = i.sources.iter().filter(|s| s.cfg.enabled).filter_map(|s| s.next_due).min();
                i = match next {
                    Some(t) => shared.wake.wait_timeout(i, t.saturating_duration_since(now)).unwrap_or_else(|e| e.into_inner()).0,
                    None => shared.wake.wait(i).unwrap_or_else(|e| e.into_inner()),
                };
            }
        };
        for id in due {
            // Sources can be added or removed while a fetch is under way, so they are found by id.
            let (cfg, etag, tags) = {
                let i = shared.inner.lock().unwrap_or_else(|e| e.into_inner());
                match i.sources.iter().find(|s| s.cfg.id == id) {
                    Some(s) => (s.cfg.clone(), s.meta.etag.clone(), s.subs.iter().filter_map(|x| x.cal.tag.clone().map(|t| (x.cal.href.clone(), t))).collect::<std::collections::HashMap<_, _>>()),
                    None => continue,
                }
            };
            let result = fetch_one(&cfg, etag.as_deref(), &tags, shared.secrets.as_ref());
            let mut i = shared.inner.lock().unwrap_or_else(|e| e.into_inner());
            let default_poll = i.default_poll;
            let Some(s) = i.sources.iter_mut().find(|s| s.cfg.id == id) else { continue };
            s.status.refreshing = false;
            match result {
                Ok(Outcome::Unchanged) => {
                    s.status.consecutive_failures = 0;
                    s.status.last_error = None;
                    s.status.last_ok = Some(Timestamp::now());
                    s.meta.last_ok = Some(Timestamp::now().as_second());
                }
                Ok(Outcome::New { body, etag }) => {
                    let parsed = parse_body(s.cfg.kind, &body);
                    s.raw = parsed.events;
                    s.feed_name = parsed.name;
                    s.meta = Meta { etag, last_ok: Some(Timestamp::now().as_second()) };
                    s.status.last_ok = Some(Timestamp::now());
                    s.status.last_error = None;
                    s.status.consecutive_failures = 0;
                    let _ = shared.cache.store(&s.cfg.id.0, &body, &s.meta);
                }
                Ok(Outcome::CalDav(results)) => {
                    let mut subs = Vec::new();
                    let mut index = Index::default();
                    for (cal, body) in results {
                        let cache_id = sub_cache_id(&s.cfg.id.0, &cal.href);
                        let raw = match body {
                            Some(b) => {
                                let _ = shared.cache.store(&cache_id, &b, &Meta::default());
                                parse_ics(&b).events
                            }
                            None => s.subs.iter().position(|x| x.cal.href == cal.href).map(|p| std::mem::take(&mut s.subs[p].raw)).unwrap_or_default(),
                        };
                        index.cals.push(IndexCal { href: cal.href.clone(), name: cal.name.clone(), color: cal.color, tag: cal.tag.clone() });
                        subs.push(Sub { cal, raw });
                    }
                    s.subs = subs;
                    s.meta = Meta { etag: None, last_ok: Some(Timestamp::now().as_second()) };
                    s.status.last_ok = Some(Timestamp::now());
                    s.status.last_error = None;
                    s.status.consecutive_failures = 0;
                    if let Ok(text) = toml::to_string(&index) {
                        let _ = shared.cache.store(&s.cfg.id.0, text.as_bytes(), &s.meta);
                    }
                }
                Err(e) => {
                    s.status.last_error = Some(e.to_string());
                    s.status.consecutive_failures = s.status.consecutive_failures.saturating_add(1);
                }
            }
            let interval = effective_interval(s.cfg.poll, default_poll);
            s.next_due = next_delay(interval, s.status.consecutive_failures).map(|d| Instant::now() + d);
        }
    }
}

fn parse_body(kind: SourceKind, body: &[u8]) -> crate::ical::ParsedCalendar {
    if kind == SourceKind::Rss { crate::rss::parse_feed(body) } else { parse_ics(body) }
}

enum Outcome {
    Unchanged,
    /// Every calendar the account has now, with its events when they changed.
    CalDav(Vec<(RemoteCalendar, Option<Vec<u8>>)>),
    New {
        body: Vec<u8>,
        etag: Option<String>,
    },
}

fn fetch_one(cfg: &SourceConfig, etag: Option<&str>, tags: &std::collections::HashMap<String, String>, secrets: &dyn SecretStore) -> Result<Outcome, FetchError> {
    if cfg.kind == SourceKind::CalDav {
        let secret = secrets.get(&cfg.secret_key).ok_or_else(|| FetchError::new("No account is saved for this calendar"))?;
        let acct = CalDavAccount::parse(&secret).ok_or_else(|| FetchError::new("The saved account is damaged; enter it again"))?;
        let mut out = Vec::new();
        for cal in caldav::discover(&acct)? {
            let body = caldav::fetch_events(&acct, &cal, tags.get(&cal.href).map(String::as_str))?;
            out.push((cal, body));
        }
        return Ok(Outcome::CalDav(out));
    }

    let url = secrets.get(&cfg.secret_key).ok_or_else(|| FetchError::new("No address is saved for this calendar"))?;
    match fetch::fetch(&url, etag)? {
        Fetched::NotModified => Ok(Outcome::Unchanged),
        Fetched::Body { bytes, etag } => {
            let looks_right = if cfg.kind == SourceKind::Rss {
                [&b"<rss"[..], b"<feed", b"<rdf:rdf"].iter().any(|m| bytes.windows(m.len()).any(|w| w.eq_ignore_ascii_case(m)))
            } else {
                bytes.windows(15).any(|w| w.eq_ignore_ascii_case(b"BEGIN:VCALENDAR"))
            };
            if !looks_right {
                return Err(FetchError::new(if cfg.kind == SourceKind::Rss { "The address did not return an RSS or Atom feed" } else { "The address did not return a calendar" }));
            }
            Ok(Outcome::New { body: bytes, etag })
        }
    }
}
