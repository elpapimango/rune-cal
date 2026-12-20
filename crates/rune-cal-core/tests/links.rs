use rune_cal_core::links::{LinkAction, classify_link, find_meeting_link};

fn open(u: &str) -> LinkAction {
    LinkAction::Open(u.to_string())
}

#[test]
fn https_url_opens_unchanged_when_setting_off() {
    assert_eq!(classify_link("https://example.com/a?b=c", false), open("https://example.com/a?b=c"));
    assert_eq!(classify_link("https://teams.microsoft.com/l/meetup-join/X", false), open("https://teams.microsoft.com/l/meetup-join/X"));
    assert_eq!(classify_link("http://example.com/", false), open("http://example.com/"));
}

#[test]
fn teams_meetup_join_becomes_msteams_when_setting_on() {
    assert_eq!(classify_link("https://teams.microsoft.com/l/meetup-join/X", true), open("msteams://teams.microsoft.com/l/meetup-join/X"));
    // another host that merely contains the name is not rewritten
    assert_eq!(classify_link("https://teams.microsoft.com.evil.example/l/meetup-join/X", true), open("https://teams.microsoft.com.evil.example/l/meetup-join/X"));
}

#[test]
fn zoom_https_becomes_zoommtg_with_confno_and_pwd() {
    assert_eq!(classify_link("https://us02web.zoom.us/j/123456789?pwd=abc", true), open("zoommtg://zoom.us/join?confno=123456789&pwd=abc"));
    assert_eq!(classify_link("https://zoom.us/j/123456789", true), open("zoommtg://zoom.us/join?confno=123456789"));
    // a password with odd characters is not smuggled into the new URL
    assert_eq!(classify_link("https://zoom.us/j/1?pwd=a%26b", true), open("https://zoom.us/j/1?pwd=a%26b"));
    assert_eq!(classify_link("https://zoom.us/j/123456789?pwd=abc", false), open("https://zoom.us/j/123456789?pwd=abc"));
}

#[test]
fn file_javascript_and_unknown_schemes_are_refused() {
    for u in ["file:///C:/Windows/System32/calc.exe", "javascript:alert(1)", "ms-msdt:/id", "ftp://x/y", "\\\\server\\share", "C:\\x.exe", "", "https", "data:text/html,hi", "search-ms:query=x"] {
        assert_eq!(classify_link(u, false), LinkAction::Refuse, "{u}");
    }
    assert_eq!(classify_link("https://example.com/a b", false), LinkAction::Refuse, "whitespace");
    assert_eq!(classify_link("https://example.com/a\r\nb", false), LinkAction::Refuse, "control characters");
    assert_eq!(classify_link(&format!("https://example.com/{}", "a".repeat(3000)), false), LinkAction::Refuse, "absurd length");
    assert_eq!(classify_link("HTTPS://example.com/", false), open("https://example.com/"), "scheme is case-insensitive and normalized");
}

#[test]
fn mailto_and_tel_are_allowed() {
    assert_eq!(classify_link("mailto:a@example.com", false), open("mailto:a@example.com"));
    assert_eq!(classify_link("tel:+15125550123", false), open("tel:+15125550123"));
}

#[test]
fn find_meeting_link_prefers_teams_zoom_meet_in_location_then_description() {
    let teams = "https://teams.microsoft.com/l/meetup-join/19%3ameeting";
    let zoom = "https://us02web.zoom.us/j/123456789?pwd=abc";
    let meet = "https://meet.google.com/abc-defg-hij";
    assert_eq!(find_meeting_link(&format!("Join: {meet} or {zoom} or {teams}.")).as_deref(), Some(teams));
    assert_eq!(find_meeting_link(&format!("{meet} {zoom}")).as_deref(), Some(zoom));
    assert_eq!(find_meeting_link(meet).as_deref(), Some(meet));
    let two = format!("{zoom}\n{}", "https://zoom.us/j/999");
    assert_eq!(find_meeting_link(&two).as_deref(), Some(zoom), "first of equal rank wins (location comes first)");
    assert_eq!(find_meeting_link("see https://evil.example/zoom.us/j/1 and <b>nothing</b>"), None);
    assert_eq!(find_meeting_link("<a href=\"https://zoom.us/j/55\">x</a>").as_deref(), Some("https://zoom.us/j/55"));
}
