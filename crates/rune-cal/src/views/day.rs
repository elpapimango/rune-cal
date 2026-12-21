//! The Day timeline: hour rows, event blocks, now-line, zoom buttons and all-day pills.

use rune::tok::{radius, space};
use crate::theme::type_;
use rune::{Color, El, ScrollPos, ScrollSpec, Tx, WheelEvent, col, el, row, text};

use crate::theme::Tokens;
use crate::{State, fmt};
use rune_cal_core::layout::{Offscreen, Placed, RowSpec, layout_day};
use rune_cal_core::model::{Busy, Event, EventTime};

pub const ROW_PX: f32 = 28.0;
pub const GUTTER: f32 = 60.0;
/// Space between the window edge and the timeline.
pub const MARGIN: f32 = 8.0;
/// The current-time line is thick enough to find at a glance.
pub const NOW_LINE_PX: f32 = 3.0;

/// An event is past once it has ended (all-day events at the end of their last day).
pub fn is_past(e: &Event, now: jiff::Timestamp, tz: &jiff::tz::TimeZone) -> bool {
    match e.end {
        EventTime::Timed(end) => end <= now,
        EventTime::AllDay(d) => d.to_zoned(tz.clone()).is_ok_and(|z| z.timestamp() <= now),
    }
}

pub fn px_per_min(res: u32) -> f32 {
    ROW_PX / res as f32
}

pub fn day_view(s: &State, t: &Tokens) -> El {
    let rs = s.row_spec();
    let (from, to) = s.day_range(s.selected);
    let events = s.provider.events_in(from, to);
    let all_day: Vec<&Event> = events.iter().filter(|e| matches!(e.start, EventTime::AllDay(_))).collect();
    let timed: Vec<Event> = events.iter().filter(|e| matches!(e.start, EventTime::Timed(_))).cloned().collect();
    let placed = layout_day(&timed, s.selected, &s.tz, rs);
    let before = placed.iter().filter(|p| p.offscreen == Offscreen::Before).count();
    let after = placed.iter().filter(|p| p.offscreen == Offscreen::After).count();

    let ppm = px_per_min(rs.resolution_min);
    let visible_min = rs.end_min - rs.start_min;
    let total_px = visible_min as f32 * ppm;
    let n_rows = visible_min.div_ceil(rs.resolution_min);
    let day_start = from.as_second();

    let grid = col().w_full().children((0..n_rows).map(|i| {
        let min = rs.start_min + i * rs.resolution_min;
        let on_hour = min.is_multiple_of(60);
        let ts = jiff::Timestamp::from_second(day_start + i64::from(min) * 60).unwrap();
        let label = if on_hour { fmt::hour_label(ts, &s.tz) } else { String::new() };
        row()
            .key(format!("row-{min}"))
            .w_full()
            .h(ROW_PX)
            .child(el().w(GUTTER).h_full().pl(space::S1).pr(space::S2).child(text(label).font(type_::label()).color(t.muted)))
            .child(el().grow(1.0).h_full().border_sides([1.0, 0.0, 0.0, 0.0], if on_hour { t.line_hour } else { t.line_minor }))
    }));

    // Time that has gone by is darker: a whole past day, or today up to now.
    let past_min = if s.selected < s.today {
        Some(rs.end_min)
    } else if s.selected == s.today {
        Some(s.minutes_since_day_start(s.now).min(rs.end_min))
    } else {
        None
    }
    .filter(|m| *m > rs.start_min);
    let shade = past_min.map(|m| el().key("past-shade").pin(Some(0.0), Some(0.0), Some(0.0), None).h((m - rs.start_min) as f32 * ppm).fill(Color::BLACK.alpha(0.2)));

    let mut clusters: Vec<Vec<&Placed>> = Vec::new();
    for p in placed.iter().filter(|p| p.offscreen == Offscreen::No) {
        match clusters.last_mut() {
            Some(c) if c[0].cluster == p.cluster => c.push(p),
            _ => clusters.push(vec![p]),
        }
    }
    let layer = el().key("events").pin(Some(GUTTER), Some(0.0), Some(space::S2), Some(0.0)).children(clusters.into_iter().map(|c| cluster(s, t, &timed, c, rs, false)));

    let now_line = (s.selected == s.today).then(|| s.minutes_since_day_start(s.now)).filter(|m| *m >= rs.start_min && *m < rs.end_min).map(|m| {
        let y = (m - rs.start_min) as f32 * ppm;
        el().key("now-line").pin(Some(GUTTER - 4.0), Some(y - NOW_LINE_PX / 2.0), Some(0.0), None).h(NOW_LINE_PX).radius(NOW_LINE_PX / 2.0).fill(t.now_line)
    });

    let canvas = el().key("day-canvas").w_full().h(total_px).child(grid).children(shade).child(layer).children(now_line);

    let mut scroll = timeline_scroll().px(MARGIN);
    if before > 0 {
        scroll = scroll.child(marker("earlier", before, t));
    }
    scroll = scroll.child(canvas);
    if after > 0 {
        scroll = scroll.child(marker("later", after, t));
    }

    let zoom = zoom_control(t, rs);

    let mut body = col().key("day-view").w_full().grow(1.0).child(area(scroll, zoom));
    if !all_day.is_empty() {
        let pills = row().w_full().px(16.0).py(space::S1).gap(space::S1).children(all_day.iter().map(|e| {
            let c = Color::srgb(s.event_color(e));
            el().px(space::S2).h(22.0).center_y().radius(radius::SM).fill(c.alpha(0.3)).border(1.0, c).child(text(e.title.clone()).font(type_::label()).color(t.text))
        }));
        body = col().key("day-view").w_full().grow(1.0).child(pills).child(el().w_full().grow(1.0).child(body));
    }
    body
}

/// The zoom buttons and resolution label that float over a timeline (shared with the Week view).
pub fn zoom_control(t: &Tokens, rs: RowSpec) -> El {
    row()
        .key("zoom")
        .pin(None, None, Some(space::S3), Some(space::S3))
        .center_y()
        .gap(space::S1)
        .padding(space::S1)
        .fill(t.surface)
        .radius(radius::MD)
        .border(1.0, t.border)
        .child(zoom_button("zoom-out", "-", t, |s: &mut State, tx: &mut Tx| s.zoom_out(tx)))
        .child(el().key("zoom-label").px(space::S1).child(text(format!("{} min", rs.resolution_min)).font(type_::label()).color(t.muted)))
        .child(zoom_button("zoom-in", "+", t, |s: &mut State, tx: &mut Tx| s.zoom_in(tx)))
}

/// The scrolling container both timelines use: it reports its offset so zoom can anchor.
pub fn timeline_scroll() -> El {
    col().key("day-scroll").w_full().grow(1.0).scroll(ScrollSpec { stick_bottom: false }).on_scroll_offset_state(|s: &mut State, pos: ScrollPos, tx: &mut Tx| {
        s.scroll_y = pos.offset[1];
        s.viewport_h = pos.viewport[1];
        tx.live_only();
    })
}

fn marker(which: &str, n: usize, t: &Tokens) -> El {
    el().key(format!("marker-{which}"))
        .role("button")
        .label(format!("{n} {which} events"))
        .focusable(true)
        .w_full()
        .h(24.0)
        .center()
        .hover(t.hover)
        .on_press(|s: &mut State| s.settings.all_day_hours = true)
        .child(text(format!("{n} {which} (show all hours)")).font(type_::label()).color(t.muted).a11y_hidden())
}

fn zoom_button(key: &'static str, glyph: &'static str, t: &Tokens, f: fn(&mut State, &mut Tx)) -> El {
    el().key(key)
        .role("button")
        .label(key.to_string())
        .focusable(true)
        .size(26.0, 26.0)
        .center()
        .radius(radius::SM)
        .hover(t.hover)
        .press(t.press)
        .on_press(f)
        .child(text(glyph).font(crate::theme::strong(16.0)).color(t.text).a11y_hidden())
}

/// The title size that fits a block this tall (logical pixels).
pub fn block_font(height: f32) -> f32 {
    (height * 0.68).clamp(9.0, 13.0)
}

/// Overlapping events side by side. `narrow` (the Week view) leaves out the place and organizer, so
/// the titles get the width.
pub fn cluster(s: &State, t: &Tokens, events: &[Event], members: Vec<&Placed>, rs: RowSpec, narrow: bool) -> El {
    let ppm = px_per_min(rs.resolution_min);
    let clip = |p: &Placed| {
        let top = p.top_min.max(rs.start_min);
        let bottom = (p.top_min + p.height_min).min(rs.end_min);
        (top, bottom.max(top + 1))
    };
    let top = members.iter().map(|p| clip(p).0).min().unwrap();
    let bottom = members.iter().map(|p| clip(p).1).max().unwrap();
    let cols = members[0].cols;
    let columns = (0..cols).map(|c| {
        let blocks = members.iter().filter(|p| p.col == c).map(|p| {
            let (ptop, pbottom) = clip(p);
            let h = (pbottom - ptop) as f32 * ppm;
            event_block(s, t, &events[p.event_index], h, narrow).absolute(0.0, (ptop - top) as f32 * ppm)
        });
        el().grow(1.0).min_w(0.0).h_full().pr(2.0).children(blocks)
    });
    row().absolute(0.0, (top - rs.start_min) as f32 * ppm).w_full().h((bottom - top) as f32 * ppm).children(columns)
}

fn event_block(s: &State, t: &Tokens, e: &Event, h: f32, narrow: bool) -> El {
    let base = Color::srgb(s.event_color(e));
    let (fill, border, fg) = match e.busy {
        Busy::Busy => (base, base, Color::WHITE),
        Busy::OutOfOffice => (base.mix(Color::BLACK, 0.35), base, Color::WHITE),
        Busy::Tentative => (base.alpha(0.35), base, t.text),
        Busy::Free => (Color::TRANSPARENT, base, t.text),
    };
    // Events that are over are darker and quieter.
    let (fill, border, fg, base) = if is_past(e, s.now, &s.tz) {
        let dim = |c: Color| c.mix(Color::BLACK, 0.5);
        (dim(fill), dim(border), fg.alpha(0.7), dim(base))
    } else {
        (fill, border, fg, base)
    };
    let size = block_font(h - 1.0);
    let small = size < 13.0;
    let title = text(e.title.clone()).font(crate::theme::strong(size)).color(fg).truncate();
    let sub = e.location.clone().unwrap_or_default();
    let content = if narrow {
        col().w_full().min_w(0.0).child(title)
    } else if h < 44.0 {
        row().w_full().min_w(0.0).center_y().gap(space::S2).child(title).child(text(sub).font(crate::theme::regular(size - 1.0)).color(fg.alpha(0.85)).truncate())
    } else {
        let mut c = col().w_full().min_w(0.0).child(title);
        c = c.child(text(sub).font(type_::label()).color(fg.alpha(0.85)).truncate());
        if let Some(o) = &e.organizer {
            c = c.child(text(o.clone()).font(type_::label()).color(fg.alpha(0.85)).truncate());
        }
        c
    };
    row()
        .key(format!("ev-{}", e.id.0))
        .w_full()
        .h((h - 1.0).max(8.0))
        .radius(4.0)
        .clip_rounded(4.0)
        .fill(fill)
        .border(1.0, border)
        .child(el().w(4.0).h_full().fill(base))
        .child(if small { row().center_y() } else { col() }.grow(1.0).min_w(0.0).h_full().px(if narrow { 3.0 } else { space::S2 }).py(if narrow || small { 0.0 } else { 2.0 }).child(content))
}

/// The scrolling timeline plus the zoom buttons. Ctrl + wheel zooms (a plain wheel falls
/// through to the scroll view).
pub fn area(scroll: El, zoom: El) -> El {
    el().key("day-area").w_full().grow(1.0).child(scroll).child(zoom).on_wheel(|s: &mut State, e: WheelEvent, _| {
        if !e.mods.ctrl {
            return false;
        }
        s.wheel_accum += e.dy;
        if s.wheel_accum.abs() >= 30.0 {
            let dir = if s.wheel_accum > 0.0 { 1 } else { -1 };
            s.wheel_accum = 0.0;
            s.zoom_step(dir, Some(e.y));
        }
        true
    })
}
