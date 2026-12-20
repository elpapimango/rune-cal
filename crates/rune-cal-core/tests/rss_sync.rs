use std::sync::Arc;
use std::time::{Duration, Instant};

use rune_cal_core::model::SourceId;
use rune_cal_core::provider::EventProvider;
use rune_cal_core::secrets::{InMemoryStore, SecretStore};
use rune_cal_core::sync::{SourceConfig, SourceKind, SourceManager};

#[test]
fn an_rss_source_shows_its_items_and_a_non_feed_reports_an_error() {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let port = server.server_addr().to_ip().unwrap().port();
    std::thread::spawn(move || {
        for req in server.incoming_requests() {
            let body = if req.url() == "/feed.xml" {
                "<rss><channel><title>N</title><item><title>Post</title><pubDate>Mon, 21 Dec 2026 10:00:00 GMT</pubDate></item></channel></rss>"
            } else {
                "<html>not a feed</html>"
            };
            let _ = req.respond(tiny_http::Response::from_string(body));
        }
    });
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(InMemoryStore::default());
    store.set("good", &format!("http://127.0.0.1:{port}/feed.xml")).unwrap();
    store.set("bad", &format!("http://127.0.0.1:{port}/page")).unwrap();
    let cfg = |id: &str| SourceConfig { id: SourceId(id.into()), name: id.into(), kind: SourceKind::Rss, poll: Some(Duration::ZERO), enabled: true, secret_key: id.into() };
    let m = SourceManager::new(vec![cfg("good"), cfg("bad")], Box::new(store), dir.path().to_path_buf(), None);
    m.refresh_now();
    let deadline = Instant::now() + Duration::from_secs(5);
    while m.status(&SourceId("good".into())).last_ok.is_none() || m.status(&SourceId("bad".into())).last_error.is_none() {
        assert!(Instant::now() < deadline, "no result");
        std::thread::sleep(Duration::from_millis(20));
    }
    let events = m.provider().events_in("2026-12-21T00:00:00Z".parse().unwrap(), "2026-12-23T00:00:00Z".parse().unwrap());
    assert_eq!(events.iter().map(|e| e.title.as_str()).collect::<Vec<_>>(), ["Post"]);
    assert!(matches!(events[0].start, rune_cal_core::model::EventTime::AllDay(_)));
    assert!(m.status(&SourceId("bad".into())).last_error.unwrap().contains("feed"));
}
