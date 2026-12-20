use rune_cal::placement::{Rect, place};

fn work() -> Rect {
    // 1920x1080 screen with a 48 px taskbar at the bottom
    Rect { left: 0, top: 0, right: 1920, bottom: 1032 }
}

#[test]
fn opens_above_the_taskbar_centred_on_the_cursor_when_launched_from_it() {
    let (x, y, w, h) = place(work(), Some((900, 1050)), (420, 720), 12);
    assert_eq!((w, h), (420, 720));
    assert_eq!(x, 900 - 210);
    assert_eq!(y, 1032 - 720 - 12);
}

#[test]
fn stays_inside_the_work_area_near_the_screen_edge() {
    let (x, _, w, _) = place(work(), Some((20, 1050)), (420, 720), 12);
    assert_eq!(x, 12);
    let (x, _, _, _) = place(work(), Some((1910, 1050)), (420, 720), 12);
    assert_eq!(x, 1920 - w - 12);
}

#[test]
fn centres_when_the_cursor_is_not_on_the_taskbar() {
    let (x, y, w, h) = place(work(), Some((900, 400)), (420, 720), 12);
    assert_eq!(x, (1920 - w) / 2);
    assert_eq!(y, 1032 - h - 12);
    let (x2, ..) = place(work(), None, (420, 720), 12);
    assert_eq!(x2, x);
}

#[test]
fn a_window_taller_than_the_work_area_is_shortened() {
    let small = Rect { left: 0, top: 0, right: 1280, bottom: 600 };
    let (_, y, _, h) = place(small, None, (420, 720), 12);
    assert_eq!(h, 600 - 24);
    assert_eq!(y, 12);
}

use rune_cal::placement::is_our_taskbar_button;

#[test]
fn recognises_our_taskbar_button_by_name_or_automation_id() {
    assert!(is_our_taskbar_button("rune-cal - 1 running window", ""));
    assert!(is_our_taskbar_button("rune-cal", ""));
    assert!(is_our_taskbar_button("", "Appid: dev.runecal.app"));
    assert!(!is_our_taskbar_button("Microsoft Edge - 3 running windows", "Appid: MSEdge"));
    assert!(!is_our_taskbar_button("File Explorer", ""));
}
