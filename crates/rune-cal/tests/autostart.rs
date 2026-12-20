use std::collections::HashMap;
use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex};

use jiff::civil::date;
use jiff::tz::TimeZone;
use rune_cal::autostart::{RunKey, VALUE_NAME, command_line, is_enabled};
use rune_cal::State;

#[derive(Default, Clone)]
struct Shim(Arc<Mutex<HashMap<String, String>>>);

impl RunKey for Shim {
    fn get(&self, name: &str) -> Option<String> {
        self.0.lock().unwrap().get(name).cloned()
    }
    fn set(&self, name: &str, value: &str) -> io::Result<()> {
        self.0.lock().unwrap().insert(name.into(), value.into());
        Ok(())
    }
    fn remove(&self, name: &str) -> io::Result<()> {
        self.0.lock().unwrap().remove(name);
        Ok(())
    }
}

#[test]
fn the_command_line_is_quoted_and_starts_minimized() {
    assert_eq!(command_line(Path::new(r"C:\Program Files\rune-cal\rune-cal.exe")), r#""C:\Program Files\rune-cal\rune-cal.exe" --minimized"#);
}

#[test]
fn start_with_windows_writes_and_removes_the_run_key_entry() {
    let shim = Shim::default();
    let today = date(2026, 12, 21);
    let tz = TimeZone::get("America/Chicago").unwrap();
    let mut s = State::fake(today, today.at(10, 0, 0, 0).to_zoned(tz.clone()).unwrap().timestamp(), tz);
    s.autostart = Some((Box::new(shim.clone()), Path::new(r"C:\apps\rune-cal.exe").to_path_buf()));

    s.update_app(|a| a.start_with_windows = true);
    assert_eq!(shim.get(VALUE_NAME).as_deref(), Some(r#""C:\apps\rune-cal.exe" --minimized"#));
    assert!(is_enabled(&shim));

    s.update_app(|a| a.resolution_min = 15); // unrelated changes leave the entry alone
    assert!(is_enabled(&shim));

    s.update_app(|a| a.start_with_windows = false);
    assert_eq!(shim.get(VALUE_NAME), None);
}

#[test]
fn without_a_registry_nothing_is_touched() {
    let today = date(2026, 12, 21);
    let tz = TimeZone::get("America/Chicago").unwrap();
    let mut s = State::fake(today, today.at(10, 0, 0, 0).to_zoned(tz.clone()).unwrap().timestamp(), tz);
    assert!(s.autostart.is_none(), "tests never write the real Run key");
    s.update_app(|a| a.start_with_windows = true);
}
