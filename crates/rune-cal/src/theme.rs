//! Colours for both themes, derived from Rune's tokens plus the calendar-specific ones.

use std::cell::Cell;

use rune::tok;
use rune::{Color, TextStyle};
use rune_cal_core::settings::TextWeight;

#[derive(Clone, Copy)]
pub struct Tokens {
    /// Window fill. Transparent when the OS backdrop (Mica) is showing through.
    pub bg: Color,
    pub surface: Color,
    pub border: Color,
    pub text: Color,
    pub muted: Color,
    pub accent: Color,
    pub hover: Color,
    pub press: Color,
    pub now_line: Color,
    /// Timeline lines: on the hour, and the fainter ones between.
    pub line_hour: Color,
    pub line_minor: Color,
}

/// `backdrop_active`: the OS material is drawn behind the window, so the window fill is clear.
pub fn tokens(dark: bool, backdrop_active: bool) -> Tokens {
    let t = tok::theme(dark);
    Tokens {
        bg: if backdrop_active { Color::TRANSPARENT } else { t.bg },
        surface: t.card,
        border: t.card_border,
        text: t.text,
        muted: t.text_secondary,
        accent: tok::accent(0, dark),
        hover: t.hover,
        press: t.press,
        now_line: Color::srgb(0xEB3833),
        line_hour: t.text.alpha(0.16),
        line_minor: t.text.alpha(0.06),
    }
}

/// The (text, heading) weights for a choice.
pub fn weights(w: TextWeight) -> (f32, f32) {
    match w {
        TextWeight::Thin => (300.0, 400.0),
        TextWeight::Light => (350.0, 450.0),
        TextWeight::Regular => (400.0, 600.0),
    }
}

thread_local! {
    static WEIGHT: Cell<TextWeight> = const { Cell::new(TextWeight::Light) };
}

/// Sets the weight the text styles below use; the root view calls it before building anything.
pub fn set_text_weight(w: TextWeight) {
    WEIGHT.set(w);
}

/// Ordinary text of this size.
pub fn regular(size: f32) -> TextStyle {
    TextStyle::new(size, weights(WEIGHT.get()).0)
}

/// Headings and event titles.
pub fn strong(size: f32) -> TextStyle {
    TextStyle::new(size, weights(WEIGHT.get()).1)
}

pub mod type_ {
    use rune::TextStyle;

    pub fn body() -> TextStyle {
        super::regular(13.0)
    }

    pub fn label() -> TextStyle {
        super::regular(12.0)
    }

    pub fn title() -> TextStyle {
        super::strong(13.0)
    }
}
