//! Colours for both themes, derived from Rune's tokens plus the calendar-specific ones.

use rune::Color;
use rune::tok;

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
    }
}
