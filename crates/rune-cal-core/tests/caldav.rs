use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use rune_cal_core::caldav::{CalDavAccount, RemoteCalendar, discover, fetch_events, to_calendar_infos};
use rune_cal_core::model::SourceId;

type Handler = Box<dyn Fn(&str, &str, &str) -> (u16, String) + Send>;

struct Server {
    port: u16,
    log: Arc<Mutex<Vec<String>>>,
    reports: Arc<AtomicUsize>,
}

/// A CalDAV server that answers `handler(method, path, body)`.
fn serve(handler: Handler) -> Server {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let port = server.server_addr().to_ip().unwrap().port();
    let log = Arc::new(Mutex::new(Vec::new()));
    let reports = Arc::new(AtomicUsize::new(0));
    let (l2, r2) = (log.clone(), reports.clone());
    std::thread::spawn(move || {
        for mut req in server.incoming_requests() {
            let mut body = String::new();
            let _ = std::io::Read::read_to_string(req.as_reader(), &mut body);
            let method = req.method().as_str().to_string();
            let path = req.url().to_string();
            if method == "REPORT" {
                r2.fetch_add(1, Ordering::SeqCst);
            }
            l2.lock().unwrap().push(format!("{method} {path}"));
            let (status, xml) = handler(&method, &path, &body);
            let ct = tiny_http::Header::from_bytes("Content-Type", "application/xml; charset=utf-8").unwrap();
            let _ = req.respond(tiny_http::Response::from_string(xml).with_status_code(status).with_header(ct));
        }
    });
    Server { port, log, reports }
}

fn account(port: u16, path: &str) -> CalDavAccount {
    CalDavAccount { url: format!("http://127.0.0.1:{port}{path}"), user: "me@example.invalid".into(), password: "hunter2-secret".into() }
}

const ICLOUD_ROOT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<multistatus xmlns="DAV:"><response><href>/</href><propstat><prop>
<current-user-principal><href>/1234567/principal/</href></current-user-principal>
</prop><status>HTTP/1.1 200 OK</status></propstat></response></multistatus>"#;

const ICLOUD_PRINCIPAL: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<multistatus xmlns="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav"><response><href>/1234567/principal/</href><propstat><prop>
<C:calendar-home-set><href>/1234567/calendars/</href></C:calendar-home-set>
</prop><status>HTTP/1.1 200 OK</status></propstat></response></multistatus>"#;

const ICLOUD_HOME: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<multistatus xmlns="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav" xmlns:CS="http://calendarserver.org/ns/" xmlns:A="http://apple.com/ns/ical/">
<response><href>/1234567/calendars/</href><propstat><prop><resourcetype><collection/></resourcetype></prop><status>HTTP/1.1 200 OK</status></propstat></response>
<response><href>/1234567/calendars/home/</href><propstat><prop>
<displayname>Home</displayname><resourcetype><collection/><C:calendar/></resourcetype>
<A:calendar-color>#FF2D55FF</A:calendar-color><CS:getctag>ctag-home-1</CS:getctag>
<C:supported-calendar-component-set><C:comp name="VEVENT"/></C:supported-calendar-component-set>
</prop><status>HTTP/1.1 200 OK</status></propstat></response>
<response><href>/1234567/calendars/work/</href><propstat><prop>
<displayname>Work &amp; Travel</displayname><resourcetype><collection/><C:calendar/></resourcetype>
<A:calendar-color>#1BADF8</A:calendar-color><CS:getctag>ctag-work-7</CS:getctag>
<C:supported-calendar-component-set><C:comp name="VEVENT"/><C:comp name="VTODO"/></C:supported-calendar-component-set>
</prop><status>HTTP/1.1 200 OK</status></propstat></response>
<response><href>/1234567/calendars/reminders/</href><propstat><prop>
<displayname>Reminders</displayname><resourcetype><collection/><C:calendar/></resourcetype>
<C:supported-calendar-component-set><C:comp name="VTODO"/></C:supported-calendar-component-set>
</prop><status>HTTP/1.1 200 OK</status></propstat></response>
<response><href>/1234567/calendars/inbox/</href><propstat><prop>
<displayname>Inbox</displayname><resourcetype><collection/><C:schedule-inbox/></resourcetype>
</prop><status>HTTP/1.1 200 OK</status></propstat></response>
</multistatus>"#;

fn icloud(method: &str, path: &str, _body: &str) -> (u16, String) {
    match (method, path) {
        ("PROPFIND", "/") => (207, ICLOUD_ROOT.into()),
        ("PROPFIND", "/1234567/principal/") => (207, ICLOUD_PRINCIPAL.into()),
        ("PROPFIND", "/1234567/calendars/") => (207, ICLOUD_HOME.into()),
        ("REPORT", p) if p.ends_with("/work/") => (207, report(&["a1", "a2"])),
        _ => (404, String::new()),
    }
}

fn report(uids: &[&str]) -> String {
    let items: String = uids
        .iter()
        .map(|u| {
            format!(
                "<response><href>/x/{u}.ics</href><propstat><prop><getetag>\"e\"</getetag><C:calendar-data>BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{u}\r\nSUMMARY:Event {u} &amp; more\r\nDTSTART:20261221T150000Z\r\nDTEND:20261221T160000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n</C:calendar-data></prop><status>HTTP/1.1 200 OK</status></propstat></response>"
            )
        })
        .collect();
    format!("<?xml version=\"1.0\"?><multistatus xmlns=\"DAV:\" xmlns:C=\"urn:ietf:params:xml:ns:caldav\">{items}</multistatus>")
}

#[test]
fn discovers_principal_home_set_and_calendars() {
    let s = serve(Box::new(icloud));
    let cals = discover(&account(s.port, "/")).unwrap();
    let names: Vec<&str> = cals.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Home", "Work & Travel"], "only event calendars: no todo list, no inbox, no home folder itself");
    assert_eq!(cals[0].href, "/1234567/calendars/home/");
    assert_eq!(cals[1].tag.as_deref(), Some("ctag-work-7"));
    let log = s.log.lock().unwrap().join(" | ");
    assert!(log.contains("PROPFIND /1234567/principal/") && log.contains("PROPFIND /1234567/calendars/"), "{log}");
}

#[test]
fn discovers_nextcloud_style_with_prefixed_namespaces_and_a_home_set_given_directly() {
    let home = r#"<?xml version="1.0"?><d:multistatus xmlns:d="DAV:" xmlns:cal="urn:ietf:params:xml:ns:caldav" xmlns:cs="http://calendarserver.org/ns/" xmlns:ic="http://apple.com/ns/ical/">
<d:response><d:href>/remote.php/dav/calendars/me/personal/</d:href><d:propstat><d:prop>
<d:displayname>Personal</d:displayname><d:resourcetype><d:collection/><cal:calendar/></d:resourcetype>
<ic:calendar-color>#0082c9FF</ic:calendar-color><d:sync-token>http://sabre.io/ns/sync/42</d:sync-token>
<cal:supported-calendar-component-set><cal:comp name="VEVENT"/></cal:supported-calendar-component-set>
</d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response></d:multistatus>"#;
    let direct = r#"<?xml version="1.0"?><d:multistatus xmlns:d="DAV:" xmlns:cal="urn:ietf:params:xml:ns:caldav"><d:response><d:href>/remote.php/dav/</d:href><d:propstat><d:prop><cal:calendar-home-set><d:href>/remote.php/dav/calendars/me/</d:href></cal:calendar-home-set></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response></d:multistatus>"#;
    let s = serve(Box::new(move |m, p, _| match (m, p) {
        ("PROPFIND", "/remote.php/dav/") => (207, direct.into()),
        ("PROPFIND", "/remote.php/dav/calendars/me/") => (207, home.into()),
        _ => (404, String::new()),
    }));
    let cals = discover(&account(s.port, "/remote.php/dav/")).unwrap();
    assert_eq!(cals.len(), 1);
    assert_eq!((cals[0].name.as_str(), cals[0].color), ("Personal", Some(0x0082C9)));
    assert_eq!(cals[0].tag.as_deref(), Some("http://sabre.io/ns/sync/42"), "sync-token when there is no ctag");
}

#[test]
fn uses_ctag_or_sync_token_to_skip_unchanged_calendars() {
    let s = serve(Box::new(icloud));
    let acct = account(s.port, "/");
    let cals = discover(&acct).unwrap();
    let work = &cals[1];
    assert!(fetch_events(&acct, work, Some("ctag-work-7")).unwrap().is_none(), "same tag: nothing to download");
    assert_eq!(s.reports.load(Ordering::SeqCst), 0, "and no REPORT was sent");
    let body = fetch_events(&acct, work, Some("old-tag")).unwrap().expect("changed tag: download");
    assert_eq!(s.reports.load(Ordering::SeqCst), 1);
    let parsed = rune_cal_core::ical::parse_ics(&body);
    assert_eq!(parsed.events.len(), 2, "both events survive being joined");
    assert!(parsed.events.iter().any(|e| e.title == "Event a1 & more"), "entities are decoded");
    assert!(fetch_events(&acct, work, None).unwrap().is_some(), "no previous tag: download");
}

#[test]
fn wrong_password_reports_auth_error_without_echoing_it() {
    let s = serve(Box::new(|_, _, _| (401, "<html>Unauthorized: bad password hunter2-secret for me@example.invalid</html>".into())));
    let acct = account(s.port, "/");
    let err = discover(&acct).unwrap_err().to_string();
    assert!(err.to_lowercase().contains("password"), "{err}");
    assert!(!err.contains("hunter2-secret") && !err.contains("me@example.invalid") && !err.contains("127.0.0.1"), "{err}");
}

#[test]
fn each_calendar_becomes_a_calendar_info_with_its_own_colour_and_name() {
    let cals = vec![
        RemoteCalendar { href: "/a/".into(), name: "Home".into(), color: Some(0xFF2D55), tag: None },
        RemoteCalendar { href: "/b/".into(), name: "".into(), color: None, tag: None },
    ];
    let infos = to_calendar_infos(&SourceId("icloud".into()), &cals);
    assert_eq!(infos.len(), 2);
    assert_eq!((infos[0].name.as_str(), infos[0].color), ("Home", 0xFF2D55));
    assert_eq!(infos[1].name, "Calendar", "an unnamed calendar gets a name");
    assert_ne!(infos[0].id, infos[1].id, "own ids");
    assert!(infos.iter().all(|i| i.source.0 == "icloud" && i.visible));
    assert_ne!(infos[1].color, 0xFF2D55);
}

#[test]
fn a_cross_origin_href_is_refused_so_the_password_never_leaves_the_server() {
    let evil = r#"<?xml version="1.0"?><multistatus xmlns="DAV:"><response><href>/</href><propstat><prop><current-user-principal><href>http://evil.example.invalid/p/</href></current-user-principal></prop><status>HTTP/1.1 200 OK</status></propstat></response></multistatus>"#;
    let s = serve(Box::new(move |_, _, _| (207, evil.into())));
    let err = discover(&account(s.port, "/")).unwrap_err().to_string();
    assert!(!err.contains("evil.example"), "{err}");
    assert_eq!(s.log.lock().unwrap().len(), 1, "no second request was made to the foreign address");
}

#[test]
fn the_account_survives_the_secret_store_round_trip_and_rejects_garbage() {
    let a = CalDavAccount { url: "https://caldav.icloud.com".into(), user: "u@x".into(), password: "p\nw d".into() };
    assert_eq!(CalDavAccount::parse(&a.to_secret()), Some(a));
    assert_eq!(CalDavAccount::parse("not an account"), None);
}
