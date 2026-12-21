use std::sync::Arc;
use std::time::{Duration, Instant};

use jiff::civil::date;
use jiff::tz::TimeZone;
use rune::{Env, Runtime};
use rune_cal::{State, view};
use rune_cal_core::cache::{Cache, Meta};
use rune_cal_core::model::SourceId;
use rune_cal_core::secrets::{InMemoryStore, SecretStore};
use rune_cal_core::sources::{SourcesFile, StoredSource};

fn tz() -> TimeZone {
    TimeZone::get("America/Chicago").unwrap()
}

fn base() -> State {
    let today = date(2026, 12, 21);
    State::fake(today, today.at(10, 7, 0, 0).to_zoned(tz()).unwrap().timestamp(), tz())
}

fn runtime(s: State) -> Runtime<State> {
    let mut rt = Runtime::new(s, view, (420.0, 720.0), Env { system_dark: true, scale: 1.0 });
    rt.frame(1.0 / 60.0);
    rt
}

fn press(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no element {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
}

const FEED: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:cached-1\r\nSUMMARY:Cached meeting\r\nDTSTART:20261221T170000Z\r\nDTEND:20261221T180000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

#[test]
fn no_sources_shows_empty_state_with_add_button() {
    let mut s = base();
    s.sources_open = true;
    let mut rt = runtime(s);
    assert!(rt.find("sources-empty").is_some());
    assert!(rt.find("add-calendar").is_some());
    press(&mut rt, "add-calendar");
    assert!(rt.find("edit-name").is_some() && rt.find("edit-url").is_some(), "the add form opens");
    assert!(rt.find("sources-empty").is_none());
}

#[test]
fn failed_refresh_with_cache_shows_events_and_status() {
    let dir = tempfile::tempdir().unwrap();
    // A source that was fetched before (its feed is cached) but whose address is gone: every refresh fails.
    Cache::new(dir.path().join("cache")).store("work", FEED.as_bytes(), &Meta::default()).unwrap();
    SourcesFile { source: vec![StoredSource { id: "work".into(), name: "Work".into(), kind: "ical".into(), poll_minutes: Some(5), enabled: true, visible: true, color: None }] }
        .save(&dir.path().join("sources.toml"))
        .unwrap();
    let today = date(2026, 12, 21);
    let now = today.at(10, 7, 0, 0).to_zoned(tz()).unwrap().timestamp();
    let s = State::real(today, now, tz(), dir.path().to_path_buf(), Box::new(InMemoryStore::default()));

    let deadline = Instant::now() + Duration::from_secs(5);
    while s.manager.as_ref().unwrap().status(&SourceId("work".into())).last_error.is_none() {
        assert!(Instant::now() < deadline, "the refresh never reported");
        std::thread::sleep(Duration::from_millis(20));
    }
    let (from, to) = s.day_range(today);
    let events = s.provider.events_in(from, to);
    assert_eq!(events.len(), 1, "the cached event is still there");
    let key = format!("ev-{}", events[0].id.0);

    let rt = runtime(s);
    assert!(rt.find("status-line").is_some(), "the failure is shown");
    assert!(rt.find(&key).is_some(), "the cached event is drawn");
}

#[test]
fn saving_a_new_source_stores_the_address_only_in_the_secret_store() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(InMemoryStore::default());
    let today = date(2026, 12, 21);
    let now = today.at(10, 7, 0, 0).to_zoned(tz()).unwrap().timestamp();
    let mut s = State::real(today, now, tz(), dir.path().to_path_buf(), Box::new(store.clone()));
    s.sources_open = true;
    s.start_edit(None);
    s.edit_name = rune::TextEdit::new("Work");
    s.edit_url = rune::TextEdit::new("webcal://example.invalid/private/feed.ics").secure();
    assert_eq!(s.save_edit(), Ok(()));
    assert!(s.editor.is_none());

    let on_disk = std::fs::read_to_string(dir.path().join("sources.toml")).unwrap();
    assert!(on_disk.contains("Work") && !on_disk.contains("example.invalid"), "{on_disk}");
    let key = s.sources.source[0].to_config().secret_key;
    assert_eq!(store.get(&key).as_deref(), Some("webcal://example.invalid/private/feed.ics"));
    assert!(s.edit_url.text.is_empty(), "the field is cleared");
}

#[test]
fn an_address_that_is_not_https_is_refused_without_echoing_it() {
    let dir = tempfile::tempdir().unwrap();
    let today = date(2026, 12, 21);
    let now = today.at(10, 7, 0, 0).to_zoned(tz()).unwrap().timestamp();
    let mut s = State::real(today, now, tz(), dir.path().to_path_buf(), Box::new(InMemoryStore::default()));
    s.start_edit(None);
    s.edit_url = rune::TextEdit::new("http://secret.example.invalid/x.ics").secure();
    let err = s.save_edit().unwrap_err();
    assert!(err.contains("https") && !err.contains("secret.example"), "{err}");
    assert!(s.sources.source.is_empty());
}

#[test]
fn saving_a_caldav_account_stores_url_user_and_password_only_in_the_secret_store() {
    use rune_cal_core::caldav::CalDavAccount;
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(InMemoryStore::default());
    let today = date(2026, 12, 21);
    let now = today.at(10, 7, 0, 0).to_zoned(tz()).unwrap().timestamp();
    let mut s = State::real(today, now, tz(), dir.path().to_path_buf(), Box::new(store.clone()));
    s.start_edit(None);
    s.editor.as_mut().unwrap().caldav = true;
    s.edit_name = rune::TextEdit::new("iCloud");
    s.edit_url = rune::TextEdit::new("https://caldav.example.invalid").secure();
    s.edit_user = rune::TextEdit::new("me@example.invalid");
    s.edit_password = rune::TextEdit::default().secure();
    s.edit_password.text = "app-specific-pw".into();
    assert_eq!(s.save_edit(), Ok(()));

    let on_disk = std::fs::read_to_string(dir.path().join("sources.toml")).unwrap();
    assert!(on_disk.contains("caldav") && !on_disk.contains("example.invalid") && !on_disk.contains("app-specific-pw"), "{on_disk}");
    let key = s.sources.source[0].to_config().secret_key;
    let acct = CalDavAccount::parse(&store.get(&key).unwrap()).unwrap();
    assert_eq!((acct.url.as_str(), acct.user.as_str(), acct.password.as_str()), ("https://caldav.example.invalid", "me@example.invalid", "app-specific-pw"));
    assert!(s.edit_password.text.is_empty() && s.edit_user.text.is_empty(), "the form is cleared");
}

#[test]
fn a_caldav_form_without_a_password_is_refused_and_never_echoes_the_user() {
    let dir = tempfile::tempdir().unwrap();
    let today = date(2026, 12, 21);
    let now = today.at(10, 7, 0, 0).to_zoned(tz()).unwrap().timestamp();
    let mut s = State::real(today, now, tz(), dir.path().to_path_buf(), Box::new(InMemoryStore::default()));
    s.start_edit(None);
    s.editor.as_mut().unwrap().caldav = true;
    s.edit_url = rune::TextEdit::new("https://caldav.example.invalid").secure();
    s.edit_user = rune::TextEdit::new("me@example.invalid");
    let err = s.save_edit().unwrap_err();
    assert!(err.to_lowercase().contains("password") && !err.contains("example.invalid"), "{err}");
    assert!(s.sources.source.is_empty());
}

#[test]
fn a_news_feed_source_is_saved_with_the_rss_kind() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(InMemoryStore::default());
    let today = date(2026, 12, 21);
    let now = today.at(10, 7, 0, 0).to_zoned(tz()).unwrap().timestamp();
    let mut s = State::real(today, now, tz(), dir.path().to_path_buf(), Box::new(store.clone()));
    s.start_edit(None);
    s.editor.as_mut().unwrap().rss = true;
    s.edit_url = rune::TextEdit::new("https://example.invalid/feed.xml").secure();
    assert_eq!(s.save_edit(), Ok(()));
    assert_eq!(s.sources.source[0].kind, "rss");
    assert_eq!(store.get(&s.sources.source[0].to_config().secret_key).as_deref(), Some("https://example.invalid/feed.xml"));
}

#[test]
fn the_name_and_address_fields_take_a_click_and_text() {
    for (w, h, scale) in [(420.0, 720.0, 1.0), (420.0, 720.0, 1.25), (340.0, 480.0, 1.5), (600.0, 900.0, 2.0)] {
        let mut s = base();
        s.sources_open = true;
        let mut rt = Runtime::new(s, view, (w, h), Env { system_dark: true, scale });
        rt.frame(1.0 / 60.0);
        press(&mut rt, "add-calendar");
        press(&mut rt, "edit-name");
        rt.paste("Work");
        rt.frame(1.0 / 60.0);
        press(&mut rt, "edit-url");
        rt.paste("https://example.com/a.ics");
        rt.frame(1.0 / 60.0);
        assert_eq!((rt.state.edit_name.text.as_str(), rt.state.edit_url.text.as_str()), ("Work", "https://example.com/a.ics"), "at {w}x{h} x{scale}");
    }
}

#[test]
fn the_name_field_has_the_keyboard_as_soon_as_the_form_opens() {
    let mut s = base();
    s.sources_open = true;
    let mut rt = runtime(s);
    press(&mut rt, "add-calendar");
    for _ in 0..10 {
        rt.frame(1.0 / 60.0);
    }
    rt.paste("Work");
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.edit_name.text, "Work");
}

#[test]
fn a_click_anywhere_in_the_address_box_focuses_it() {
    let mut s = base();
    s.sources_open = true;
    let mut rt = runtime(s);
    press(&mut rt, "add-calendar");
    let (_, y) = rt.find("edit-url").unwrap();
    for (x, y) in [(20.0, y), (400.0, y), (200.0, y - 14.0), (200.0, y + 14.0)] {
        press(&mut rt, "edit-name");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        let before = rt.state.edit_url.text.len();
        rt.paste("a");
        rt.frame(1.0 / 60.0);
        assert!(rt.state.edit_url.text.len() > before, "click at {x},{y} did not reach the address");
    }
}

#[test]
fn the_address_is_shown_as_typed_and_the_password_is_not() {
    let mut s = base();
    s.sources_open = true;
    s.start_edit(None);
    assert!(!s.edit_url.is_secure());
    assert!(s.edit_password.is_secure());
}
