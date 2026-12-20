use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use jiff::Timestamp;
use rune_cal_core::caldav::CalDavAccount;
use rune_cal_core::model::SourceId;
use rune_cal_core::provider::EventProvider;
use rune_cal_core::secrets::{InMemoryStore, SecretStore};
use rune_cal_core::sync::{SourceConfig, SourceKind, SourceManager};

const HOME: &str = r#"<?xml version="1.0"?><multistatus xmlns="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav" xmlns:CS="http://calendarserver.org/ns/" xmlns:A="http://apple.com/ns/ical/">
<response><href>/cal/</href><propstat><prop><C:calendar-home-set><href>/cal/</href></C:calendar-home-set><resourcetype><collection/></resourcetype></prop><status>HTTP/1.1 200 OK</status></propstat></response>
<response><href>/cal/home/</href><propstat><prop><displayname>Home</displayname><resourcetype><collection/><C:calendar/></resourcetype><A:calendar-color>#FF2D55FF</A:calendar-color><CS:getctag>t1</CS:getctag></prop><status>HTTP/1.1 200 OK</status></propstat></response>
<response><href>/cal/work/</href><propstat><prop><displayname>Work</displayname><resourcetype><collection/><C:calendar/></resourcetype><A:calendar-color>#1BADF8</A:calendar-color><CS:getctag>t2</CS:getctag></prop><status>HTTP/1.1 200 OK</status></propstat></response>
</multistatus>"#;

fn report(uid: &str, title: &str) -> String {
    format!(
        "<?xml version=\"1.0\"?><multistatus xmlns=\"DAV:\" xmlns:C=\"urn:ietf:params:xml:ns:caldav\"><response><href>/x/{uid}.ics</href><propstat><prop><C:calendar-data>BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nSUMMARY:{title}\r\nDTSTART:20261221T150000Z\r\nDTEND:20261221T160000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n</C:calendar-data></prop><status>HTTP/1.1 200 OK</status></propstat></response></multistatus>"
    )
}

fn ts(s: &str) -> Timestamp {
    s.parse().unwrap()
}

#[test]
fn a_caldav_source_shows_each_calendar_and_skips_unchanged_ones_on_the_next_refresh() {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let port = server.server_addr().to_ip().unwrap().port();
    let reports = Arc::new(AtomicUsize::new(0));
    let r2 = reports.clone();
    std::thread::spawn(move || {
        for req in server.incoming_requests() {
            let (method, path) = (req.method().as_str().to_string(), req.url().to_string());
            let (status, body) = match (method.as_str(), path.as_str()) {
                ("PROPFIND", _) => (207, HOME.to_string()),
                ("REPORT", "/cal/home/") => {
                    r2.fetch_add(1, Ordering::SeqCst);
                    (207, report("h1", "Dentist"))
                }
                ("REPORT", _) => {
                    r2.fetch_add(1, Ordering::SeqCst);
                    (207, report("w1", "Standup"))
                }
                _ => (404, String::new()),
            };
            let _ = req.respond(tiny_http::Response::from_string(body).with_status_code(status));
        }
    });
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(InMemoryStore::default());
    let acct = CalDavAccount { url: format!("http://127.0.0.1:{port}/cal/"), user: "u".into(), password: "pw".into() };
    store.set("icloud-secret", &acct.to_secret()).unwrap();
    let cfg = || SourceConfig { id: SourceId("icloud".into()), name: "iCloud".into(), kind: SourceKind::CalDav, poll: Some(Duration::ZERO), enabled: true, secret_key: "icloud-secret".into() };

    let m = SourceManager::new(vec![cfg()], Box::new(store.clone()), dir.path().to_path_buf(), None);
    m.refresh_now();
    let deadline = Instant::now() + Duration::from_secs(5);
    while m.status(&SourceId("icloud".into())).last_ok.is_none() {
        assert!(Instant::now() < deadline, "no refresh: {:?}", m.status(&SourceId("icloud".into())).last_error);
        std::thread::sleep(Duration::from_millis(20));
    }
    let p = m.provider();
    let cals = p.calendars();
    assert_eq!(cals.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Home", "Work"]);
    assert_eq!((cals[0].color, cals[1].color), (0xFF2D55, 0x1BADF8), "each calendar has its own colour");
    let events = p.events_in(ts("2026-12-21T00:00:00Z"), ts("2026-12-22T00:00:00Z"));
    assert_eq!(events.iter().map(|e| e.title.as_str()).collect::<Vec<_>>().len(), 2);
    let home_id = &cals[0].id;
    assert!(events.iter().any(|e| e.title == "Dentist" && &e.calendar == home_id), "events carry their own calendar's id");
    assert_eq!(reports.load(Ordering::SeqCst), 2);

    // Nothing changed on the server: a second refresh downloads no calendar.
    m.refresh_now();
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(reports.load(Ordering::SeqCst), 2, "unchanged tags are skipped");
    drop(m);

    // A new manager (the next start) shows the cached events before any network call.
    let m2 = SourceManager::new(vec![cfg()], Box::new(store), dir.path().to_path_buf(), None);
    let events = m2.provider().events_in(ts("2026-12-21T00:00:00Z"), ts("2026-12-22T00:00:00Z"));
    assert_eq!(events.len(), 2, "from the cache, at once");
}
