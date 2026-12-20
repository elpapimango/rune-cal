use jiff::civil::date;
use jiff::tz::TimeZone;
use rune::{Env, Runtime, TextEdit};
use rune_cal::{State, ViewKind, view};

fn tz() -> TimeZone {
    TimeZone::get("America/Chicago").unwrap()
}

fn state() -> State {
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

#[test]
fn typing_in_search_shows_matching_events_and_escape_clears_it() {
    let mut s = state();
    s.search = TextEdit::new("design review");
    let rt = runtime(s);
    assert!(rt.find("search-box").is_some());
    assert!(rt.find("search-results").is_some(), "results replace the day while there is a search");
    assert!(rt.find("search-result-0").is_some());
    assert!(rt.find("day-scroll").is_none());

    // Escape clears the search first.
    let mut s = state();
    s.search = TextEdit::new("design review");
    assert!(!s.escape(), "escape was used up clearing the search");
    assert!(s.search.text.is_empty());
    assert!(s.escape(), "a second escape minimizes");
}

#[test]
fn a_search_with_no_match_says_so() {
    let mut s = state();
    s.search = TextEdit::new("zzzz-nothing");
    let rt = runtime(s);
    assert!(rt.find("search-none").is_some());
    assert!(rt.find("search-result-0").is_none());
}

#[test]
fn choosing_a_result_opens_its_day_and_clears_the_search() {
    let mut s = state();
    s.selected = date(2026, 12, 29);
    s.view = ViewKind::Agenda;
    s.search = TextEdit::new("design review");
    let mut rt = runtime(s);
    press(&mut rt, "search-result-0");
    assert!(rt.find("search-results").is_none(), "search is cleared");
    assert!(rt.find("day-scroll").is_some(), "the Day view is showing");
}

#[test]
fn a_blank_search_shows_the_normal_view() {
    let mut s = state();
    s.search = TextEdit::new("   ");
    let rt = runtime(s);
    assert!(rt.find("search-results").is_none());
    assert!(rt.find("day-scroll").is_some());
}
