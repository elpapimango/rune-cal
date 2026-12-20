//! Keeps the sources up to date on a background thread and answers the UI's queries from memory.

use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use jiff::Timestamp;
use jiff::tz::TimeZone;

use crate::cache::{Cache, Meta};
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

struct SourceState {
    cfg: SourceConfig,
    raw: Vec<RawEvent>,
    feed_name: Option<String>,
    status: SourceStatus,
    meta: Meta,
    visible: bool,
    next_due: Option<Instant>,
    forced: bool,
}

struct Inner {
    sources: Vec<SourceState>,
    default_poll: Option<Duration>,
    shutdown: bool,
}

struct Shared {
    inner: Mutex<Inner>,
    wake: Condvar,
}

pub struct SourceManager {
    shared: Arc<Shared>,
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
        let cache = Cache::new(dir);
        let now = Instant::now();
        let sources = cfg
            .into_iter()
            .map(|cfg| {
                let mut st = SourceState {
                    next_due: effective_interval(cfg.poll, default_poll).map(|_| now),
                    cfg,
                    raw: Vec::new(),
                    feed_name: None,
                    status: SourceStatus::default(),
                    meta: Meta::default(),
                    visible: true,
                    forced: false,
                };
                if let Some((body, meta)) = cache.load(&st.cfg.id.0) {
                    let parsed = parse_ics(&body);
                    st.raw = parsed.events;
                    st.feed_name = parsed.name;
                    st.status.last_ok = meta.last_ok.and_then(|s| Timestamp::from_second(s).ok());
                    st.meta = meta;
                }
                st
            })
            .collect();
        let shared = Arc::new(Shared { inner: Mutex::new(Inner { sources, default_poll, shutdown: false }), wake: Condvar::new() });
        let worker = shared.clone();
        std::thread::Builder::new().name("rune-cal-sync".into()).spawn(move || run(worker, secrets, cache)).ok();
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

    /// Shows or hides a calendar. A hidden one stays listed (so it can be switched back on) but
    /// contributes no events.
    pub fn set_visible(&self, id: &SourceId, visible: bool) {
        if let Ok(mut i) = self.shared.inner.lock() {
            if let Some(s) = i.sources.iter_mut().find(|s| &s.cfg.id == id) {
                s.visible = visible;
            }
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
        i.sources
            .iter()
            .enumerate()
            .filter(|(_, s)| s.cfg.enabled)
            .map(|(n, s)| CalendarInfo {
                id: CalendarId(s.cfg.id.0.clone()),
                source: s.cfg.id.clone(),
                name: if s.cfg.name.is_empty() { s.feed_name.clone().unwrap_or_else(|| "Calendar".into()) } else { s.cfg.name.clone() },
                color: PALETTE[n % PALETTE.len()],
                visible: s.visible,
            })
            .collect()
    }

    fn events_in(&self, from: Timestamp, to: Timestamp) -> Vec<Event> {
        let i = self.shared.inner.lock().unwrap_or_else(|e| e.into_inner());
        let mut out: Vec<Event> = i
            .sources
            .iter()
            .filter(|s| s.cfg.enabled && s.visible)
            .flat_map(|s| expand_in(&s.raw, from, to, &CalendarId(s.cfg.id.0.clone()), &self.tz))
            .collect();
        let key = |e: &Event| match e.start {
            EventTime::Timed(t) => (t.as_second(), 1),
            EventTime::AllDay(d) => (d.to_zoned(self.tz.clone()).map_or(0, |z| z.timestamp().as_second()), 0),
        };
        out.sort_by_key(key);
        out
    }
}

fn run(shared: Arc<Shared>, secrets: Box<dyn SecretStore>, cache: Cache) {
    loop {
        // Pick what is due, or sleep until something is.
        let due: Vec<usize> = {
            let mut i = shared.inner.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if i.shutdown {
                    return;
                }
                let now = Instant::now();
                let due: Vec<usize> = i
                    .sources
                    .iter()
                    .enumerate()
                    .filter(|(_, s)| s.cfg.enabled && (s.forced || s.next_due.is_some_and(|d| d <= now)))
                    .map(|(n, _)| n)
                    .collect();
                if !due.is_empty() {
                    for &n in &due {
                        i.sources[n].forced = false;
                        i.sources[n].status.refreshing = true;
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
        for n in due {
            let (cfg, etag) = {
                let i = shared.inner.lock().unwrap_or_else(|e| e.into_inner());
                (i.sources[n].cfg.clone(), i.sources[n].meta.etag.clone())
            };
            let result = fetch_one(&cfg, etag.as_deref(), secrets.as_ref());
            let mut i = shared.inner.lock().unwrap_or_else(|e| e.into_inner());
            let default_poll = i.default_poll;
            let s = &mut i.sources[n];
            s.status.refreshing = false;
            match result {
                Ok(Outcome::Unchanged) => {
                    s.status.consecutive_failures = 0;
                    s.status.last_error = None;
                    s.status.last_ok = Some(Timestamp::now());
                    s.meta.last_ok = Some(Timestamp::now().as_second());
                }
                Ok(Outcome::New { body, etag }) => {
                    let parsed = parse_ics(&body);
                    s.raw = parsed.events;
                    s.feed_name = parsed.name;
                    s.meta = Meta { etag, last_ok: Some(Timestamp::now().as_second()) };
                    s.status.last_ok = Some(Timestamp::now());
                    s.status.last_error = None;
                    s.status.consecutive_failures = 0;
                    let _ = cache.store(&s.cfg.id.0, &body, &s.meta);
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

enum Outcome {
    Unchanged,
    New { body: Vec<u8>, etag: Option<String> },
}

fn fetch_one(cfg: &SourceConfig, etag: Option<&str>, secrets: &dyn SecretStore) -> Result<Outcome, FetchError> {
    if cfg.kind != SourceKind::Ical {
        return Err(FetchError::new("This kind of calendar is not supported yet"));
    }
    let url = secrets.get(&cfg.secret_key).ok_or_else(|| FetchError::new("No address is saved for this calendar"))?;
    match fetch::fetch(&url, etag)? {
        Fetched::NotModified => Ok(Outcome::Unchanged),
        Fetched::Body { bytes, etag } => {
            if !bytes.windows(15).any(|w| w.eq_ignore_ascii_case(b"BEGIN:VCALENDAR")) {
                return Err(FetchError::new("The address did not return a calendar"));
            }
            Ok(Outcome::New { body: bytes, etag })
        }
    }
}
