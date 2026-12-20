use rune::{Env, Runtime};
use rune_cal::{State, view};

fn runtime(dark: bool) -> Runtime<State> {
    let env = Env { system_dark: dark, scale: 1.0 };
    let mut rt = Runtime::new(State::default(), view, (420.0, 720.0), env);
    rt.frame(0.0);
    rt
}

#[test]
fn chrome_tree_has_title_row_menu_and_pin() {
    let rt = runtime(true);
    for key in ["titlebar", "btn-pin", "menu"] {
        assert!(rt.find(key).is_some(), "missing element {key}");
    }
}

#[test]
fn pressing_pin_toggles_the_pinned_state() {
    let mut rt = runtime(false);
    assert!(!rt.state.pinned);
    let (x, y) = rt.find("btn-pin").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    assert!(rt.state.pinned);
}
