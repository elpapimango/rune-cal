use rune_cal_core::cache::{Cache, Meta};

#[test]
fn cache_round_trips_body_and_meta_and_survives_garbage_meta() {
    let dir = tempfile::tempdir().unwrap();
    let c = Cache::new(dir.path().to_path_buf());
    assert!(c.load("src").is_none());
    c.store("src", b"BEGIN:VCALENDAR", &Meta { etag: Some("\"x\"".into()), last_ok: Some(1_700_000_000) }).unwrap();
    let (body, meta) = c.load("src").unwrap();
    assert_eq!(body, b"BEGIN:VCALENDAR");
    assert_eq!(meta.etag.as_deref(), Some("\"x\""));
    assert_eq!(meta.last_ok, Some(1_700_000_000));
    let folder = std::fs::read_dir(dir.path()).unwrap().next().unwrap().unwrap().path();
    std::fs::write(folder.join("meta.toml"), "{{ not toml").unwrap();
    let (body, meta) = c.load("src").unwrap();
    assert_eq!(body, b"BEGIN:VCALENDAR", "the body is still usable");
    assert_eq!(meta.etag, None, "bad meta means no etag, a full refetch");
}

#[test]
fn source_ids_cannot_escape_the_cache_folder() {
    let dir = tempfile::tempdir().unwrap();
    let c = Cache::new(dir.path().to_path_buf());
    c.store("../../evil", b"x", &Meta::default()).unwrap();
    assert!(!dir.path().parent().unwrap().join("evil").exists());
    assert!(c.load("../../evil").is_some(), "stored under a safe name, readable back");
}
