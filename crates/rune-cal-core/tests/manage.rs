use std::sync::Arc;
use std::time::Duration;

use rune_cal_core::cache::{Cache, Meta};
use rune_cal_core::model::SourceId;
use rune_cal_core::provider::EventProvider;
use rune_cal_core::secrets::{InMemoryStore, SecretStore};
use rune_cal_core::sources::{SourcesFile, StoredSource};
use rune_cal_core::sync::{SourceConfig, SourceKind, SourceManager};

fn cfg(id: &str) -> SourceConfig {
    SourceConfig { id: SourceId(id.into()), name: id.into(), kind: SourceKind::Ical, poll: Some(Duration::ZERO), enabled: true, secret_key: format!("{id}-url") }
}

fn stored(id: &str) -> StoredSource {
    StoredSource { id: id.into(), name: id.into(), kind: "ical".into(), poll_minutes: Some(15), enabled: true, visible: true, color: Some(0xD6428A) }
}

#[test]
fn sources_can_be_added_recoloured_and_removed_at_runtime() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(InMemoryStore::default());
    let m = SourceManager::new(vec![], Box::new(store.clone()), dir.path().to_path_buf(), None);
    assert!(m.provider().calendars().is_empty());

    m.add_source(cfg("work"), "https://example.invalid/secret.ics");
    assert_eq!(store.get("work-url").as_deref(), Some("https://example.invalid/secret.ics"), "the address goes to the secret store");
    let cals = m.provider().calendars();
    assert_eq!(cals.len(), 1);
    assert_eq!(cals[0].name, "work");

    m.set_color(&SourceId("work".into()), 0x123456);
    m.set_name(&SourceId("work".into()), "Work calendar");
    let cals = m.provider().calendars();
    assert_eq!((cals[0].color, cals[0].name.as_str()), (0x123456, "Work calendar"));

    m.remove_source(&SourceId("work".into()));
    assert!(m.provider().calendars().is_empty());
    assert_eq!(store.get("work-url"), None, "removing a source forgets its address");
}

#[test]
fn removing_a_source_deletes_its_cached_feed() {
    let dir = tempfile::tempdir().unwrap();
    Cache::new(dir.path().to_path_buf()).store("work", b"BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n", &Meta::default()).unwrap();
    let m = SourceManager::new(vec![cfg("work")], Box::new(InMemoryStore::default()), dir.path().to_path_buf(), None);
    m.remove_source(&SourceId("work".into()));
    assert!(Cache::new(dir.path().to_path_buf()).load("work").is_none());
}

#[test]
fn replacing_the_address_keeps_the_old_one_until_a_new_one_is_given() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(InMemoryStore::default());
    store.set("work-url", "https://old.invalid/a.ics").unwrap();
    let m = SourceManager::new(vec![cfg("work")], Box::new(store.clone()), dir.path().to_path_buf(), None);
    m.update_source(cfg("work"), None);
    assert_eq!(store.get("work-url").as_deref(), Some("https://old.invalid/a.ics"));
    m.update_source(cfg("work"), Some("https://new.invalid/b.ics"));
    assert_eq!(store.get("work-url").as_deref(), Some("https://new.invalid/b.ics"));
}

#[test]
fn the_sources_file_round_trips_and_holds_no_addresses() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sources.toml");
    let file = SourcesFile { source: vec![stored("work"), StoredSource { poll_minutes: None, color: None, visible: false, ..stored("home") }] };
    file.save(&path).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(!text.contains("http"), "{text}");
    assert_eq!(SourcesFile::load(&path), file);
    let c = file.source[0].to_config();
    assert_eq!((c.poll, c.secret_key.as_str(), c.kind), (Some(Duration::from_secs(900)), "source-work", SourceKind::Ical));
    assert_eq!(file.source[1].to_config().poll, None, "no setting follows the default");
    assert_eq!(StoredSource { poll_minutes: Some(0), ..stored("x") }.to_config().poll, Some(Duration::ZERO), "0 means only when asked");
}

#[test]
fn a_damaged_sources_file_is_set_aside_and_replaced_by_an_empty_list() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sources.toml");
    std::fs::write(&path, "[[source]\nthis is not toml").unwrap();
    assert_eq!(SourcesFile::load(&path), SourcesFile::default());
    assert!(dir.path().join("sources.toml.bad").exists());
    assert_eq!(SourcesFile::load(&dir.path().join("missing.toml")), SourcesFile::default());
}

#[test]
fn applying_stored_colour_and_visibility_to_a_manager() {
    let dir = tempfile::tempdir().unwrap();
    let file = SourcesFile { source: vec![stored("work"), StoredSource { visible: false, color: None, ..stored("home") }] };
    let m = SourceManager::new(file.source.iter().map(StoredSource::to_config).collect(), Box::new(InMemoryStore::default()), dir.path().to_path_buf(), None);
    file.apply(&m);
    let cals = m.provider().calendars();
    assert_eq!((cals[0].color, cals[0].visible), (0xD6428A, true));
    assert!(!cals[1].visible);
}
