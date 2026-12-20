//! The Agenda list: upcoming events grouped by day, with an "Up next" tag.

use jiff::ToSpan;
use rune::tok::{radius, space, type_};
use rune::{Color, El, ScrollSpec, TextStyle, col, el, row, text};

use crate::theme::Tokens;
use crate::{State, fmt};
use rune_cal_core::model::{Busy, Event, EventTime};

pub fn agenda_view(s: &State, t: &Tokens) -> El {
    let mut list = col().key("agenda-scroll").w_full().grow(1.0).px(16.0).gap(space::S2).scroll(ScrollSpec { stick_bottom: false });
    let mut tagged = false;
    for offset in 0..7 {
        let d = s.selected.checked_add(offset.days()).unwrap();
        let (from, to) = s.day_range(d);
        let events: Vec<Event> = s.provider.events_in(from, to);
        if events.is_empty() {
            continue;
        }
        list = list.child(text(fmt::agenda_heading(d, s.today)).font(TextStyle::new(18.0, 700.0)).color(t.text));
        for e in &events {
            let upcoming = !tagged && matches!(e.start, EventTime::Timed(a) if a >= s.now);
            if upcoming {
                tagged = true;
                list = list.child(
                    el().key("up-next")
                        .px(space::S3)
                        .h(24.0)
                        .center()
                        .radius(radius::SM)
                        .fill(t.accent.alpha(0.25))
                        .child(text("Up next").font(TextStyle::new(13.0, 700.0)).color(t.text)),
                );
            }
            list = list.child(row_for(s, t, e));
        }
    }
    col().key("agenda-view").w_full().grow(1.0).child(list)
}

fn row_for(s: &State, t: &Tokens, e: &Event) -> El {
    let base = Color::srgb(s.color_of(&e.calendar));
    let bar = match e.busy {
        Busy::Free => el().w(5.0).h(40.0).radius(3.0).border(1.5, base),
        Busy::Tentative => el().w(5.0).h(40.0).radius(3.0).fill(base.alpha(0.4)),
        _ => el().w(5.0).h(40.0).radius(3.0).fill(base),
    };
    let (time, dur) = match (e.start, e.end) {
        (EventTime::Timed(a), EventTime::Timed(b)) => (fmt::clock(a, &s.tz), fmt::duration((b.as_second() - a.as_second()) / 60)),
        _ => ("All day".to_string(), String::new()),
    };
    let join = e.meeting_link.clone().map(|url| {
        let shown = url.clone();
        el().key(format!("join-{}", e.id.0))
            .role("button")
            .label(format!("Join meeting: {shown}"))
            .focusable(true)
            .h(28.0)
            .px(space::S3)
            .center()
            .radius(radius::SM)
            .fill(t.accent)
            .hover(t.accent)
            .on_press(move |s: &mut State| s.open_link(&url))
            .child(text("Join").font(TextStyle::new(13.0, 700.0)).color(Color::WHITE).a11y_hidden())
    });
    row().key(format!("ag-{}", e.id.0))
        .w_full()
        .py(space::S2)
        .gap(space::S3)
        .center_y()
        .child(bar)
        .child(
            col().w(84.0)
                .child(text(time).font(TextStyle::new(13.0, 700.0)).color(t.text))
                .child(text(dur).font(type_::LABEL).color(t.muted)),
        )
        .child(
            col().grow(1.0).min_w(0.0)
                .child(text(e.title.clone()).font(TextStyle::new(15.0, 700.0)).color(t.text).truncate())
                .child(text(e.location.clone().unwrap_or_default()).font(type_::LABEL).color(t.muted).truncate()),
        )
        .children(join)
}
