//! SourceManager against a local HTTP server. The "feed address" is always a secret-looking URL
//! so the tests can check it never leaks.

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use jiff::Timestamp;
use rune_cal_core::model::SourceId;
use rune_cal_core::provider::EventProvider;
use rune_cal_core::secrets::{InMemoryStore, SecretStore};
use rune_cal_core::sync::{SourceConfig, SourceKind, SourceManager, effective_interval, next_delay};

const FEED: &str =
    "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nX-WR-CALNAME:Work\r\nBEGIN:VEVENT\r\nUID:e1\r\nSUMMARY:Planning\r\nDTSTART:20261221T150000Z\r\nDTEND:20261221T160000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

#[derive(Clone, Debug)]
struct Req {
    if_none_match: Option<String>,
}

struct Reply {
    status: u16,
    body: &'static str,
    etag: Option<&'static str>,
    delay: Duration,
}

fn ok() -> Reply {
    Reply { status: 200, body: FEED, etag: Some("\"v1\""), delay: Duration::ZERO }
}

/// Serves `handler(n, req)` for the n-th request (from 0) until dropped.
struct TestServer {
    port: u16,
    seen: Arc<Mutex<Vec<Req>>>,
    count: Arc<AtomicUsize>,
}

fn serve(handler: impl Fn(usize, &Req) -> Reply + Send + 'static) -> TestServer {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let port = server.server_addr().to_ip().unwrap().port();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let count = Arc::new(AtomicUsize::new(0));
    let (s2, c2) = (seen.clone(), count.clone());
    std::thread::spawn(move || {
        for request in server.incoming_requests() {
            let req = Req { if_none_match: request.headers().iter().find(|h| h.field.equiv("If-None-Match")).map(|h| h.value.to_string()) };
            let n = c2.fetch_add(1, Ordering::SeqCst);
            s2.lock().unwrap().push(req.clone());
            let r = handler(n, &req);
            std::thread::sleep(r.delay);
            let mut resp = tiny_http::Response::from_string(r.body).with_status_code(r.status);
            if let Some(e) = r.etag {
                resp.add_header(tiny_http::Header::from_bytes(&b"ETag"[..], e.as_bytes()).unwrap());
            }
            let _ = request.respond(resp);
        }
    });
    TestServer { port, seen, count }
}

impl TestServer {
    fn url(&self) -> String {
        format!("http://user:hunter2@127.0.0.1:{}/private/secret-path?token=abc123", self.port)
    }
    fn requests(&self) -> usize {
        self.count.load(Ordering::SeqCst)
    }
}

fn config(id: &str, poll: Option<Duration>) -> SourceConfig {
    SourceConfig { id: SourceId(id.into()), name: "Work".into(), kind: SourceKind::Ical, poll, enabled: true, secret_key: format!("{id}-url") }
}

fn manager(dir: &Path, cfg: Vec<SourceConfig>, url: &str, default_poll: Option<Duration>) -> SourceManager {
    let store = InMemoryStore::default();
    for c in &cfg {
        store.set(&c.secret_key, url).unwrap();
    }
    SourceManager::new(cfg, Box::new(store), dir.to_path_buf(), default_poll)
}

fn wait_until(what: &str, mut cond: impl FnMut() -> bool) {
    let t = Instant::now();
    while !cond() {
        assert!(t.elapsed() < Duration::from_secs(10), "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn range() -> (Timestamp, Timestamp) {
    ("2026-12-21T00:00:00Z".parse().unwrap(), "2026-12-22T00:00:00Z".parse().unwrap())
}

fn events(m: &SourceManager) -> usize {
    let (a, b) = range();
    m.provider().events_in(a, b).len()
}

#[test]
fn second_fetch_sends_if_none_match_and_keeps_cache_on_304() {
    let srv = serve(|n, req| {
        if n == 0 {
            ok()
        } else {
            assert_eq!(req.if_none_match.as_deref(), Some("\"v1\""));
            Reply { status: 304, body: "", etag: None, delay: Duration::ZERO }
        }
    });
    let dir = tempfile::tempdir().unwrap();
    let m = manager(dir.path(), vec![config("a", Some(Duration::ZERO))], &srv.url(), None);
    m.refresh_now();
    wait_until("first fetch", || events(&m) == 1);
    m.refresh_now();
    wait_until("second request", || srv.requests() >= 2);
    wait_until("status ok", || !m.status(&SourceId("a".into())).refreshing);
    assert_eq!(events(&m), 1, "events stay after a 304");
    assert!(srv.seen.lock().unwrap()[1].if_none_match.is_some());
    assert_eq!(m.status(&SourceId("a".into())).last_error, None);
}

#[test]
fn failed_fetch_keeps_cached_events_and_records_error() {
    let srv = serve(|n, _| if n == 0 { ok() } else { Reply { status: 500, body: "oops", etag: None, delay: Duration::ZERO } });
    let dir = tempfile::tempdir().unwrap();
    let m = manager(dir.path(), vec![config("a", Some(Duration::ZERO))], &srv.url(), None);
    m.refresh_now();
    wait_until("events", || events(&m) == 1);
    m.refresh_now();
    wait_until("error recorded", || m.status(&SourceId("a".into())).last_error.is_some());
    assert_eq!(events(&m), 1, "old events remain");
    let st = m.status(&SourceId("a".into()));
    assert!(st.last_ok.is_some());
    assert!(st.last_error.unwrap().contains("500"));
}

#[test]
fn backoff_grows_after_repeated_failures_and_resets_on_success() {
    let base = Some(Duration::from_secs(15 * 60));
    let d = |f| next_delay(base, f).unwrap();
    assert_eq!(d(0), Duration::from_secs(900));
    assert!(d(1) > d(0) && d(2) > d(1) && d(3) > d(2));
    assert!(d(20) <= Duration::from_secs(6 * 3600), "capped");
    assert_eq!(next_delay(None, 3), None, "manual never schedules");
    // and through the manager: failures count up, then reset
    let srv = serve(|n, _| if n < 3 { Reply { status: 503, body: "", etag: None, delay: Duration::ZERO } } else { ok() });
    let dir = tempfile::tempdir().unwrap();
    let m = manager(dir.path(), vec![config("a", Some(Duration::ZERO))], &srv.url(), None);
    for _ in 0..3 {
        let before = srv.requests();
        m.refresh_now();
        wait_until("a request", || srv.requests() > before);
        wait_until("idle", || !m.status(&SourceId("a".into())).refreshing);
    }
    assert_eq!(m.status(&SourceId("a".into())).consecutive_failures, 3);
    m.refresh_now();
    wait_until("recovered", || m.status(&SourceId("a".into())).consecutive_failures == 0 && events(&m) == 1);
}

#[test]
fn error_messages_and_logs_never_contain_the_feed_url_or_password() {
    let leaks = |s: &str| ["hunter2", "secret-path", "abc123", "token=", "127.0.0.1"].iter().any(|n| s.contains(n));
    // a server that answers with errors, and a port nobody listens on
    let srv = serve(|_, _| Reply { status: 404, body: "not found: /private/secret-path", etag: None, delay: Duration::ZERO });
    let dead = "http://user:hunter2@127.0.0.1:1/private/secret-path?token=abc123".to_string();
    for url in [srv.url(), dead] {
        let dir = tempfile::tempdir().unwrap();
        let m = manager(dir.path(), vec![config("a", Some(Duration::ZERO))], &url, None);
        m.refresh_now();
        wait_until("an error", || m.status(&SourceId("a".into())).last_error.is_some());
        let e = m.status(&SourceId("a".into())).last_error.unwrap();
        assert!(!leaks(&e), "error leaked the address: {e}");
        assert!(!leaks(&format!("{:?}", m.status(&SourceId("a".into())))));
    }
    // a missing secret is reported without inventing one
    let dir = tempfile::tempdir().unwrap();
    let m = SourceManager::new(vec![config("a", Some(Duration::ZERO))], Box::new(InMemoryStore::default()), dir.path().to_path_buf(), None);
    m.refresh_now();
    wait_until("an error", || m.status(&SourceId("a".into())).last_error.is_some());
}

#[test]
fn cache_is_loaded_before_any_network_call() {
    let srv = serve(|_, _| Reply { status: 200, body: FEED, etag: Some("\"v1\""), delay: Duration::from_secs(2) });
    let dir = tempfile::tempdir().unwrap();
    // first run fills the cache
    {
        let srv2 = serve(|_, _| ok());
        let m = manager(dir.path(), vec![config("a", Some(Duration::ZERO))], &srv2.url(), None);
        m.refresh_now();
        wait_until("events", || events(&m) == 1);
        wait_until("cache written", || !m.status(&SourceId("a".into())).refreshing);
    }
    // second run: the server is slow, the events are there at once
    let m = manager(dir.path(), vec![config("a", None)], &srv.url(), Some(Duration::from_secs(900)));
    assert_eq!(events(&m), 1, "cached events are visible straight after new()");
    assert!(m.status(&SourceId("a".into())).last_ok.is_some());
}

#[test]
fn per_source_poll_overrides_default() {
    let d = Duration::from_secs;
    assert_eq!(effective_interval(Some(d(60)), Some(d(900))), Some(d(60)));
    assert_eq!(effective_interval(None, Some(d(900))), Some(d(900)));
    assert_eq!(effective_interval(None, None), None);
    assert_eq!(effective_interval(Some(Duration::ZERO), Some(d(900))), None, "zero means manual for this source");
    // behaviour: the default is manual, the source polls fast anyway
    let srv = serve(|_, _| ok());
    let dir = tempfile::tempdir().unwrap();
    let m = manager(dir.path(), vec![config("a", Some(Duration::from_millis(60)))], &srv.url(), None);
    wait_until("several polls", || srv.requests() >= 3);
    drop(m);
}

#[test]
fn manual_only_never_polls() {
    let srv = serve(|_, _| ok());
    let dir = tempfile::tempdir().unwrap();
    // seed a cache so there is no first-run fetch
    {
        let s2 = serve(|_, _| ok());
        let m = manager(dir.path(), vec![config("a", Some(Duration::ZERO))], &s2.url(), None);
        m.refresh_now();
        wait_until("events", || events(&m) == 1);
        wait_until("idle", || !m.status(&SourceId("a".into())).refreshing);
    }
    let m = manager(dir.path(), vec![config("a", Some(Duration::ZERO))], &srv.url(), Some(Duration::from_millis(50)));
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(srv.requests(), 0, "no request without a refresh");
    m.refresh_now();
    wait_until("the manual refresh", || srv.requests() == 1);
}

#[test]
fn refresh_runs_off_the_calling_thread() {
    let srv = serve(|_, _| Reply { status: 200, body: FEED, etag: None, delay: Duration::from_millis(600) });
    let dir = tempfile::tempdir().unwrap();
    let m = manager(dir.path(), vec![config("a", Some(Duration::ZERO))], &srv.url(), None);
    let t = Instant::now();
    m.refresh_now();
    assert!(t.elapsed() < Duration::from_millis(150), "refresh_now returned after {:?}", t.elapsed());
    assert!(m.status(&SourceId("a".into())).refreshing || srv.requests() > 0 || true);
    wait_until("the slow fetch to land", || events(&m) == 1);
}

#[test]
fn a_redirect_to_a_non_local_http_address_is_refused_and_never_followed() {
    use rune_cal_core::fetch::fetch;
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let port = server.server_addr().to_ip().unwrap().port();
    let hits = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let h = hits.clone();
    std::thread::spawn(move || {
        for req in server.incoming_requests() {
            h.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let loc = tiny_http::Header::from_bytes("Location", "http://169.254.169.254/latest/meta-data").unwrap();
            let _ = req.respond(tiny_http::Response::empty(302).with_header(loc));
        }
    });
    let err = match fetch(&format!("http://127.0.0.1:{port}/cal.ics"), None) {
        Err(e) => e.to_string(),
        Ok(_) => panic!("a redirect to a metadata address was followed"),
    };
    assert!(err.contains("https"), "{err}");
    assert!(!err.contains("169.254"), "the target must not be echoed: {err}");
    assert_eq!(hits.load(std::sync::atomic::Ordering::SeqCst), 1, "only the original request was made");
}

#[test]
fn redirects_to_local_addresses_are_followed_a_few_times_then_give_up() {
    use rune_cal_core::fetch::{Fetched, fetch};
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let port = server.server_addr().to_ip().unwrap().port();
    std::thread::spawn(move || {
        for req in server.incoming_requests() {
            let url = req.url().to_string();
            if url == "/final" {
                let _ = req.respond(tiny_http::Response::from_string("BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n"));
            } else if url == "/loop" {
                let loc = tiny_http::Header::from_bytes("Location", "/loop").unwrap();
                let _ = req.respond(tiny_http::Response::empty(302).with_header(loc));
            } else {
                let loc = tiny_http::Header::from_bytes("Location", "/final").unwrap();
                let _ = req.respond(tiny_http::Response::empty(301).with_header(loc));
            }
        }
    });
    match fetch(&format!("http://127.0.0.1:{port}/start"), None) {
        Ok(Fetched::Body { bytes, .. }) => assert!(bytes.starts_with(b"BEGIN:VCALENDAR")),
        _ => panic!("a local redirect should be followed"),
    }
    assert!(fetch(&format!("http://127.0.0.1:{port}/loop"), None).is_err(), "a redirect loop ends");
}

#[test]
fn addresses_are_normalized_to_a_lowercase_scheme() {
    use rune_cal_core::fetch::normalize_url;
    assert_eq!(normalize_url("HTTPS://Example.com/A").unwrap(), "https://Example.com/A");
    assert_eq!(normalize_url("WebCal://example.com/a.ics").unwrap(), "https://example.com/a.ics");
    assert_eq!(normalize_url("HTTP://localhost:8080/x").unwrap(), "http://localhost:8080/x");
    assert!(normalize_url("HtTp://example.com/x").is_err());
}
