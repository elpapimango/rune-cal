use rune_cal::window_state::{Action, Event, WindowState, on_event};
use rune_cal_core::settings::{CloseAction, FocusLoss};

fn ws(pinned: bool, focus_loss: FocusLoss, close: CloseAction) -> WindowState {
    WindowState { pinned, focus_loss, close_action: close }
}

#[test]
fn pinned_window_ignores_focus_loss() {
    assert_eq!(on_event(&ws(true, FocusLoss::Minimize, CloseAction::Minimize), Event::FocusLost), Action::None);
}

#[test]
fn focus_loss_minimizes_only_when_configured() {
    assert_eq!(on_event(&ws(false, FocusLoss::Minimize, CloseAction::Minimize), Event::FocusLost), Action::Minimize);
    assert_eq!(on_event(&ws(false, FocusLoss::Stay, CloseAction::Minimize), Event::FocusLost), Action::None);
}

#[test]
fn close_quits_only_when_configured() {
    assert_eq!(on_event(&ws(false, FocusLoss::Stay, CloseAction::Minimize), Event::CloseRequested), Action::Minimize);
    assert_eq!(on_event(&ws(false, FocusLoss::Stay, CloseAction::Quit), Event::CloseRequested), Action::Quit);
    assert_eq!(on_event(&ws(true, FocusLoss::Stay, CloseAction::Quit), Event::CloseRequested), Action::Quit, "pin does not block closing");
}

#[test]
fn escape_minimizes() {
    assert_eq!(on_event(&ws(false, FocusLoss::Stay, CloseAction::Quit), Event::Escape), Action::Minimize);
    assert_eq!(on_event(&ws(true, FocusLoss::Stay, CloseAction::Quit), Event::Escape), Action::Minimize);
}

#[test]
fn saved_geometry_is_kept_only_if_it_is_on_a_screen() {
    use rune_cal::placement::Rect;
    use rune_cal::window_state::{Geometry, usable};
    let work = Rect { left: 0, top: 0, right: 1920, bottom: 1032 };
    assert_eq!(usable(Geometry { x: 100, y: 100, w: 420, h: 720 }, work), Some(Geometry { x: 100, y: 100, w: 420, h: 720 }));
    assert_eq!(usable(Geometry { x: 5000, y: 100, w: 420, h: 720 }, work), None, "off screen: use first-run placement");
    assert_eq!(usable(Geometry { x: -300, y: 100, w: 420, h: 720 }, work).map(|g| g.x), Some(-300), "partly visible is fine");
}

#[test]
fn a_hidden_window_is_placed_once_when_it_comes_back() {
    use rune_cal::window_state::{mark_hidden, take_needs_place};
    assert!(!take_needs_place());
    mark_hidden();
    assert!(take_needs_place());
    assert!(!take_needs_place());
}

#[test]
fn focus_loss_can_close_the_window_to_the_tray() {
    assert_eq!(on_event(&ws(false, FocusLoss::Close, CloseAction::Minimize), Event::FocusLost), Action::Hide);
    assert_eq!(on_event(&ws(true, FocusLoss::Close, CloseAction::Minimize), Event::FocusLost), Action::None, "pin keeps it open");
}
