use rune::TrayItem;
use rune_cal::tray::{QUIT, TOGGLE, icon_rgba, menu};

#[test]
fn icon_is_a_rounded_square_with_transparent_corners() {
    let n = 32u32;
    let px = icon_rgba(n);
    assert_eq!(px.len(), (n * n * 4) as usize);
    let alpha = |x: u32, y: u32| px[((y * n + x) * 4 + 3) as usize];
    assert_eq!(alpha(0, 0), 0, "corner is transparent");
    assert_eq!(alpha(n - 1, n - 1), 0);
    assert_eq!(alpha(n / 2, n / 2), 255, "centre is opaque");
}

#[test]
fn menu_offers_show_hide_and_quit() {
    let ids: Vec<String> = menu()
        .into_iter()
        .filter_map(|i| match i {
            TrayItem::Action { id, enabled, .. } if enabled => Some(id),
            _ => None,
        })
        .collect();
    assert_eq!(ids, [TOGGLE, QUIT]);
}
