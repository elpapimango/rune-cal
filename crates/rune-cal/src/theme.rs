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

/// Text styles. Labels are regular and headings semibold, as Windows' own calendar draws them.
pub mod type_ {
    use rune::TextStyle;
    pub const BODY: TextStyle = TextStyle::new(13.0, 400.0);
    pub const LABEL: TextStyle = TextStyle::new(12.0, 400.0);
    pub const TITLE: TextStyle = TextStyle::new(13.0, 600.0);
}
