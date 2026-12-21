use rune_cal::theme::weights;
use rune_cal::views::day::block_font;
use rune_cal_core::settings::{Settings, TextWeight};

#[test]
fn text_is_light_unless_chosen_otherwise() {
    assert_eq!(Settings::default().text_weight, TextWeight::Light);
    assert_eq!(weights(TextWeight::Thin), (300.0, 400.0));
    assert_eq!(weights(TextWeight::Light), (350.0, 450.0));
    assert_eq!(weights(TextWeight::Regular), (400.0, 600.0));
}

#[test]
fn a_short_block_gets_smaller_text_that_fits_it() {
    assert_eq!(block_font(60.0), 13.0);
    assert_eq!(block_font(26.0), 13.0);
    // A quarter of an hour at the 30 minute zoom.
    let small = block_font(15.0);
    assert!((9.0..11.0).contains(&small), "{small}");
    assert_eq!(block_font(8.0), 9.0, "never too small to read");
}

#[test]
fn the_chosen_weight_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    let s = Settings { text_weight: TextWeight::Thin, ..Settings::default() };
    s.save(&path).unwrap();
    assert_eq!(Settings::load(&path).text_weight, TextWeight::Thin);
}
