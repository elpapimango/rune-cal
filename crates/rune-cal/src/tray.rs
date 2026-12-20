//! The tray icon: click to show or hide the panel, a menu with Quit. It keeps the app loaded
//! and always reachable, even with the taskbar button unpinned.

use rune::TrayItem;

pub const TOGGLE: &str = "toggle";
pub const QUIT: &str = "quit";

pub fn menu() -> Vec<TrayItem> {
    vec![
        TrayItem::Action { id: TOGGLE.into(), label: "Show or hide rune-cal".into(), enabled: true },
        TrayItem::Action { id: QUIT.into(), label: "Quit".into(), enabled: true },
    ]
}

/// A calendar glyph as straight RGBA pixels, `size` x `size`: an accent rounded square, a white
/// header band and two rows of white day squares.
pub fn icon_rgba(size: u32) -> Vec<u8> {
    let n = size as f32;
    let radius = n * 0.22;
    let accent = [0x4D, 0x9B, 0xFF];
    let mut px = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            // distance outside the rounded square (negative inside)
            let dx = (fx - n / 2.0).abs() - (n / 2.0 - radius);
            let dy = (fy - n / 2.0).abs() - (n / 2.0 - radius);
            let outside = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius;
            if outside > 0.0 {
                continue;
            }
            let (u, v) = (fx / n, fy / n);
            let band = (0.18..0.36).contains(&v) && (0.18..0.82).contains(&u);
            let cell = |c: f32| ((u - c).abs() < 0.07) as bool;
            let day = ((v - 0.52).abs() < 0.07 || (v - 0.74).abs() < 0.07) && (cell(0.3) || cell(0.5) || cell(0.7));
            let white = band || day;
            let i = ((y * size + x) * 4) as usize;
            let c = if white { [255, 255, 255] } else { accent };
            px[i..i + 3].copy_from_slice(&c);
            px[i + 3] = 255;
        }
    }
    px
}
