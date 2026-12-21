pub mod agenda;
pub mod date_picker;
pub mod day;
pub mod header;
pub mod month;
pub mod search_results;
pub mod settings;
pub mod sources;
pub mod week;
pub mod week_strip;

/// A scrolling page with a thin bar at its right edge while there is more than fits. `slot` is
/// where this page's scroll position is kept.
pub fn scroll_page(t: &crate::theme::Tokens, key: &'static str, bar_key: &'static str, content: rune::El, pos: [f32; 3], slot: fn(&mut crate::State) -> &mut [f32; 3]) -> rune::El {
    let scroller = rune::col()
        .key(key)
        .w_full()
        .h_full()
        .scroll(rune::ScrollSpec { stick_bottom: false })
        .on_scroll_offset_state(move |s: &mut crate::State, p: rune::ScrollPos, _: &mut rune::Tx| {
            *slot(s) = [p.offset[1], p.max[1], p.viewport[1]];
        })
        .child(content);
    let mut page = rune::el().w_full().grow(1.0).min_h(0.0).child(scroller);
    let [offset, max, viewport] = pos;
    if max > 0.5 && viewport > 0.0 {
        let len = (viewport * viewport / (viewport + max)).max(24.0);
        let top = (viewport - len) * (offset / max).clamp(0.0, 1.0);
        page = page.child(rune::el().pin(None, Some(top), Some(2.0), None).child(rune::el().key(bar_key).size(4.0, len).radius(2.0).fill(t.muted.alpha(0.6))));
    }
    page
}
