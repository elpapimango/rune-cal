//! Talks to the real Windows Credential Manager, so it is ignored by default:
//! `cargo test -p rune-cal-core --test secrets_windows -- --ignored`

#[cfg(windows)]
#[test]
#[ignore = "uses the real Windows Credential Manager"]
fn credential_manager_round_trip() {
    use rune_cal_core::secrets::{SecretStore, WindowsCredentialStore};
    let store = WindowsCredentialStore;
    let key = format!("test-roundtrip-{}", std::process::id());
    assert_eq!(store.get(&key), None);
    store.set(&key, "https://example.invalid/secret?token=1").unwrap();
    assert_eq!(store.get(&key).as_deref(), Some("https://example.invalid/secret?token=1"));
    store.set(&key, "second value").unwrap();
    assert_eq!(store.get(&key).as_deref(), Some("second value"), "set replaces");
    store.delete(&key).unwrap();
    assert_eq!(store.get(&key), None);
    store.delete(&key).unwrap(); // deleting what is not there is fine
}
