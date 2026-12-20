use rune_cal_core::tz::{resolve_zone, windows_to_iana};

#[test]
fn central_standard_time_maps_to_america_chicago() {
    assert_eq!(windows_to_iana("Central Standard Time"), Some("America/Chicago"));
}

#[test]
fn central_standard_time_mexico_maps_to_mexico_city() {
    assert_eq!(windows_to_iana("Central Standard Time (Mexico)"), Some("America/Mexico_City"));
}

#[test]
fn central_europe_standard_time_maps_to_europe_budapest() {
    assert_eq!(windows_to_iana("Central Europe Standard Time"), Some("Europe/Budapest"));
}

#[test]
fn every_mapped_name_is_a_real_zone() {
    for name in rune_cal_core::tz::all_windows_names() {
        let iana = windows_to_iana(name).unwrap();
        assert!(jiff::tz::TimeZone::get(iana).is_ok(), "{name} -> {iana}");
    }
}

#[test]
fn iana_name_passes_through() {
    let z = resolve_zone("Europe/Stockholm", None).unwrap();
    assert_eq!(z.iana_name(), Some("Europe/Stockholm"));
}

#[test]
fn windows_name_resolves_to_its_iana_zone() {
    let z = resolve_zone("Central Standard Time", None).unwrap();
    assert_eq!(z.iana_name(), Some("America/Chicago"));
}

#[test]
fn unknown_name_without_vtimezone_is_none() {
    assert!(resolve_zone("Mars Standard Time", None).is_none());
}

#[test]
fn unknown_name_with_vtimezone_uses_its_rules() {
    let vtz = "BEGIN:VTIMEZONE\r\nTZID:Custom\r\nBEGIN:STANDARD\r\nDTSTART:16010101T000000\r\nTZOFFSETFROM:+0530\r\nTZOFFSETTO:+0530\r\nEND:STANDARD\r\nEND:VTIMEZONE\r\n";
    let z = resolve_zone("Custom", Some(vtz)).unwrap();
    let off = z.to_offset(jiff::Timestamp::from_second(0).unwrap());
    assert_eq!(off.seconds(), 5 * 3600 + 30 * 60);
}

#[test]
fn a_vtimezone_with_daylight_rules_is_not_guessed() {
    let vtz = "BEGIN:VTIMEZONE\r\nTZID:Custom\r\nBEGIN:STANDARD\r\nTZOFFSETTO:+0100\r\nEND:STANDARD\r\nBEGIN:DAYLIGHT\r\nTZOFFSETTO:+0200\r\nEND:DAYLIGHT\r\nEND:VTIMEZONE\r\n";
    assert!(resolve_zone("Custom", Some(vtz)).is_none());
}
