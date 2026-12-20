//! Pure layout for the Day timeline: where each event sits and in which column.

use crate::model::{Event, EventTime};
use jiff::ToSpan;
use jiff::civil::Date;
use jiff::tz::TimeZone;

pub const RESOLUTIONS: [u32; 6] = [5, 10, 15, 20, 30, 60];
/// Events shorter than this (including zero length) are drawn this tall.
pub const MIN_EVENT_MIN: u32 = 15;

/// One step more zoomed in: fewer minutes per row. Stops at the smallest.
pub fn zoom_in(res: u32) -> u32 {
    let i = RESOLUTIONS.iter().position(|r| *r == res).unwrap_or(4);
    RESOLUTIONS[i.saturating_sub(1)]
}

/// One step more zoomed out: more minutes per row. Stops at the largest.
pub fn zoom_out(res: u32) -> u32 {
    let i = RESOLUTIONS.iter().position(|r| *r == res).unwrap_or(4);
    RESOLUTIONS[(i + 1).min(RESOLUTIONS.len() - 1)]
}

/// Real length of the local day in minutes (1380 or 1500 on daylight-saving change days).
pub fn day_minutes(day: Date, tz: &TimeZone) -> u32 {
    let a = day.to_zoned(tz.clone()).unwrap().timestamp();
    let b = day.checked_add(1.day()).unwrap().to_zoned(tz.clone()).unwrap().timestamp();
    ((b.as_second() - a.as_second()) / 60) as u32
}

/// `start_min`/`end_min` are the visible range, in minutes elapsed since the day began.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowSpec {
    pub resolution_min: u32,
    pub start_min: u32,
    pub end_min: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Offscreen {
    No,
    Before,
    After,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    pub event_index: usize,
    /// Minutes elapsed since the day began, clipped to the day.
    pub top_min: u32,
    pub height_min: u32,
    pub col: usize,
    pub cols: usize,
    /// Events that overlap each other (directly or through a chain) share a cluster.
    pub cluster: usize,
    pub offscreen: Offscreen,
}

pub fn layout_day(events: &[Event], day: Date, tz: &TimeZone, rows: RowSpec) -> Vec<Placed> {
    let day_start = day.to_zoned(tz.clone()).unwrap().timestamp().as_second();
    let day_end = day.checked_add(1.day()).unwrap().to_zoned(tz.clone()).unwrap().timestamp().as_second();
    let mut items: Vec<Placed> = Vec::new();
    for (i, e) in events.iter().enumerate() {
        let (EventTime::Timed(s), EventTime::Timed(en)) = (e.start, e.end) else { continue };
        let (s, en) = (s.as_second(), en.as_second());
        let zero = s == en;
        let overlaps = if zero { s >= day_start && s < day_end } else { s < day_end && en > day_start };
        if !overlaps {
            continue;
        }
        let cs = s.max(day_start);
        let ce = en.min(day_end);
        let top = ((cs - day_start) / 60) as u32;
        let height = (((ce - cs) / 60) as u32).max(MIN_EVENT_MIN);
        let offscreen = if top + height <= rows.start_min {
            Offscreen::Before
        } else if top >= rows.end_min {
            Offscreen::After
        } else {
            Offscreen::No
        };
        items.push(Placed { event_index: i, top_min: top, height_min: height, col: 0, cols: 1, cluster: 0, offscreen });
    }
    items.sort_by_key(|p| (p.top_min, std::cmp::Reverse(p.height_min)));
    let mut col_ends: Vec<u32> = Vec::new();
    let mut cluster = 0usize;
    let mut cluster_end = 0u32;
    let mut cluster_start_idx = 0usize;
    for i in 0..items.len() {
        let top = items[i].top_min;
        if i > 0 && top >= cluster_end {
            let n = col_ends.len();
            items[cluster_start_idx..i].iter_mut().for_each(|p| p.cols = n);
            col_ends.clear();
            cluster += 1;
            cluster_start_idx = i;
        }
        let col = col_ends.iter().position(|end| *end <= top).unwrap_or_else(|| {
            col_ends.push(0);
            col_ends.len() - 1
        });
        let end = top + items[i].height_min;
        col_ends[col] = end;
        cluster_end = if i == cluster_start_idx { end } else { cluster_end.max(end) };
        items[i].col = col;
        items[i].cluster = cluster;
    }
    let n = col_ends.len();
    items[cluster_start_idx..].iter_mut().for_each(|p| p.cols = n);
    items
}

/// The scroll offset that keeps the minute under `pointer_y` (pixels from the viewport top)
/// in the same place when the scale changes from `old_ppm` to `new_ppm` pixels per minute.
pub fn anchored_scroll(scroll_y: f32, pointer_y: f32, old_ppm: f32, new_ppm: f32) -> f32 {
    ((scroll_y + pointer_y) / old_ppm * new_ppm - pointer_y).max(0.0)
}
