//! The Week view: the Day timeline repeated for each day of the week, sharing its zoom, hour
//! range and scrolling.

use jiff::ToSpan;
use jiff::civil::Date;
use rune::tok::{radius, space, type_};
use rune::{Color, El, TextStyle, col, el, row, text};
use rune_cal_core::layout::{Offscreen, Placed, layout_day};
use rune_cal_core::model::{Event, EventTime};
use rune_cal_core::weeks::{week_number, week_start, work_week_start};

use super::day::{GUTTER, NOW_LINE_PX, ROW_PX, area, cluster, px_per_min, timeline_scroll, zoom_control};
use crate::theme::Tokens;
use crate::{State, ViewKind, fmt};

/// The days shown: five (Monday to Friday) or, with weekends, seven from the first day of the week.
pub fn week_days(s: &State) -> Vec<Date> {
    let (start, n) = if s.settings.show_weekends { (week_start(s.selected, s.settings.first_day), 7) } else { (work_week_start(s.selected), 5) };
    (0..n).map(|i| start.checked_add(i.days()).unwrap()).collect()
}

pub fn week_label(s: &State) -> String {
    let first = week_days(s)[0];
    format!("Week {}", week_number(first, s.settings.numbering, s.settings.first_day))
}

fn overlaps_day(s: &State, e: &Event, day: Date) -> bool {
    let (from, to) = s.day_range(day);
    match (e.start, e.end) {
        (EventTime::Timed(a), EventTime::Timed(b)) => (a < to && b > from) || (a == b && a >= from && a < to),
        (EventTime::AllDay(a), EventTime::AllDay(b)) => a <= day && day < b.max(a.checked_add(1.day()).unwrap()),
        _ => false,
    }
}

pub fn week_view(s: &State, t: &Tokens) -> El {
    let days = week_days(s);
    let rs = s.row_spec();
    let ppm = px_per_min(rs.resolution_min);
    let total_px = (rs.end_min - rs.start_min) as f32 * ppm;
    let n_rows = (rs.end_min - rs.start_min).div_ceil(rs.resolution_min);
    let (from, _) = s.day_range(days[0]);
    let (_, to) = s.day_range(*days.last().unwrap());
    let events = s.provider.events_in(from, to);

    let nav = |key: &'static str, glyph: &'static str, d: i64| {
        el().key(key)
            .role("button")
            .label(key.to_string())
            .focusable(true)
            .size(28.0, 28.0)
            .center()
            .radius(radius::SM)
            .hover(t.hover)
            .on_press(move |s: &mut State| {
                s.selected = s.selected.checked_add(d.days()).unwrap();
                s.scroll_pending = true;
            })
            .child(text(glyph).font(type_::BODY).color(t.muted).a11y_hidden())
    };
    let title = row()
        .w_full()
        .px(space::S3)
        .h(32.0)
        .center_y()
        .gap(space::S2)
        .child(nav("wv-prev", "<", -7))
        .child(el().key("week-label").grow(1.0).center().child(text(week_label(s)).font(TextStyle::new(14.0, 700.0)).color(t.text)))
        .child(nav("wv-next", ">", 7));

    let heads = row().w_full().pr(space::S2).child(el().w(GUTTER)).children(days.iter().map(|&d| {
        let selected = d == s.selected;
        el().key(format!("wv-head-{d}"))
            .role("button")
            .label(d.to_string())
            .focusable(true)
            .grow(1.0)
            .min_w(0.0)
            .h(44.0)
            .center()
            .radius(radius::SM)
            .hover(t.hover)
            .on_press(move |s: &mut State| {
                s.selected = d;
                s.view = ViewKind::Day;
                s.scroll_pending = true;
            })
            .child(
                col()
                    .items_center()
                    .child(text(fmt::weekday_initial(d)).font(type_::LABEL).color(t.muted).a11y_hidden())
                    .child(
                        el().size(26.0, 26.0)
                            .radius(13.0)
                            .center()
                            .fill(if selected { t.accent } else { Color::TRANSPARENT })
                            .border(if d == s.today && !selected { 1.5 } else { 0.0 }, t.accent)
                            .child(text(d.day().to_string()).font(TextStyle::new(13.0, 600.0)).color(if selected { Color::BLACK } else { t.text }).a11y_hidden()),
                    ),
            )
    }));

    let any_all_day = events.iter().any(|e| matches!(e.start, EventTime::AllDay(_)));
    let all_day = any_all_day.then(|| {
        row().key("wv-all-day").w_full().pr(space::S2).child(el().w(GUTTER)).children(days.iter().map(|&d| {
            let mine = events.iter().filter(|e| matches!(e.start, EventTime::AllDay(_)) && overlaps_day(s, e, d));
            col().grow(1.0).min_w(0.0).gap(2.0).pr(2.0).children(mine.map(|e| {
                let c = Color::srgb(s.color_of(&e.calendar));
                el().w_full().h(18.0).px(4.0).center_y().radius(4.0).fill(c.alpha(0.3)).border(1.0, c).child(text(e.title.clone()).font(type_::LABEL).color(t.text).truncate())
            }))
        }))
    });

    // Hour labels, one per row, in a gutter beside the columns.
    let gutter = col().w(GUTTER).children((0..n_rows).map(|i| {
        let min = rs.start_min + i * rs.resolution_min;
        let label = if min % 60 == 0 {
            let ts = jiff::Timestamp::from_second(from.as_second() + i64::from(min) * 60).unwrap();
            fmt::hour_label(ts, &s.tz)
        } else {
            String::new()
        };
        el().key(format!("row-{min}")).w_full().h(ROW_PX).pr(space::S2).child(text(label).font(type_::LABEL).color(t.muted))
    }));

    let columns = days.iter().map(|&d| {
        let day_events: Vec<Event> = events.iter().filter(|e| matches!(e.start, EventTime::Timed(_)) && overlaps_day(s, e, d)).cloned().collect();
        let placed = layout_day(&day_events, d, &s.tz, rs);
        let mut clusters: Vec<Vec<&Placed>> = Vec::new();
        for p in placed.iter().filter(|p| p.offscreen == Offscreen::No) {
            match clusters.last_mut() {
                Some(c) if c[0].cluster == p.cluster => c.push(p),
                _ => clusters.push(vec![p]),
            }
        }
        let lines = col().w_full().children((0..n_rows).map(|i| {
            let on_hour = (rs.start_min + i * rs.resolution_min) % 60 == 0;
            el().w_full().h(ROW_PX).border_sides([1.0, 0.0, 0.0, 0.0], if on_hour { t.border } else { t.border.alpha(0.35) })
        }));
        let (day_start, _) = s.day_range(d);
        let minutes_now = ((s.now.as_second() - day_start.as_second()).max(0) / 60) as u32;
        let past_min = if d < s.today { Some(rs.end_min) } else if d == s.today { Some(minutes_now.min(rs.end_min)) } else { None }.filter(|m| *m > rs.start_min);
        let shade = past_min.map(|m| el().pin(Some(0.0), Some(0.0), Some(0.0), None).h((m - rs.start_min) as f32 * ppm).fill(Color::BLACK.alpha(0.2)));
        let now_line = (d == s.today && minutes_now >= rs.start_min && minutes_now < rs.end_min).then(|| {
            let y = (minutes_now - rs.start_min) as f32 * ppm;
            el().key("now-line").pin(Some(0.0), Some(y - NOW_LINE_PX / 2.0), Some(0.0), None).h(NOW_LINE_PX).radius(NOW_LINE_PX / 2.0).fill(t.now_line)
        });
        let layer = el().pin(Some(0.0), Some(0.0), Some(1.0), Some(0.0)).children(clusters.into_iter().map(|c| cluster(s, t, &day_events, c, rs)));
        el().key(format!("wv-col-{d}"))
            .grow(1.0)
            .min_w(0.0)
            .h(total_px)
            .border_sides([0.0, 0.0, 0.0, 1.0], t.border.alpha(0.5))
            .child(lines)
            .children(shade)
            .child(layer)
            .children(now_line)
    });

    let canvas = row().key("day-canvas").w_full().h(total_px).pr(space::S2).child(gutter).children(columns);
    let scroll = timeline_scroll().child(canvas);
    let mut c = col().key("week-view").w_full().grow(1.0).child(title).child(heads);
    if let Some(a) = all_day {
        c = c.child(a);
    }
    c.child(area(scroll, zoom_control(t, rs)))
}
