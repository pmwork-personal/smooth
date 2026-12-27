//! The weather in the pill's main panel, under the time.
use super::bar::{degrees, sky_glyph};
use super::ROUND;
use crate::state::*;
use crate::ui::*;
use smooth_compose::Align;
use smooth_core::i18n::{capital, tr, weekday};
use smooth_core::{rect, Rect};

/// In short, and whole but without the forecast.
pub const LINE: f32 = 52.0;
const CARD: f32 = 116.0;
/// The forecast without its days, and one of them.
const FORECAST: f32 = 202.0;
const DAY: f32 = 22.0;

/// How tall it is, opened, where there is so much room.
pub fn opened(st: &State, room: f32) -> f32 {
    let days = st.weather.as_ref().map_or(0, |w| w.days.len().min(7)) as f32;
    match room {
        _ if room >= FORECAST + DAY => (FORECAST + days * DAY).min(room),
        _ => CARD,
    }
}

/// The weather now. In short it is one line, opened it has the forecast under it, as far as there is room.
pub fn draw(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(w) = &st.weather else { return };
    let town = st.cfg.weather.town.as_ref().map_or("", |t| t.name.as_str());
    let open = st.sky();
    ui.slab(r, ROUND, Slab::Rest);
    // All of it, with the forecast: it is one box, and the drop goes around that.
    let s = ui.spot(r, tr("Weather"), ROUND, Act::Sky);
    s.role = Role::Toggle(open);
    s.detail = format!("{}, {}", degrees(st, w.temp), sky_name(w.sky));
    let left = |size| Ui::style(size, 400, c.text, Align::Left);
    let mut a = r.inset(14.0, 0.0);
    let more = if open { g::UP } else { g::DOWN };
    if r.h < CARD {
        ui.p.text(sky_glyph(w.sky, w.day), a.cut_left(32.0), left(21.0));
        let temp = degrees(st, w.temp);
        let width = ui.p.measure(&temp, 16.0, 600) + 10.0;
        ui.text(&temp, a.cut_left(width), 16.0, 600, c.text);
        ui.p.icon(more, a.cut_right(16.0), 10.0, c.dim);
        a.cut_right(6.0);
        let width = ui.p.measure(town, 12.5, 400).min(a.w * 0.5) + 2.0;
        ui.right(town, a.cut_right(width), 12.5, 400, c.dim);
        return ui.text(sky_name(w.sky), a, 12.5, 400, c.dim);
    }
    a = r.inset(14.0, 12.0);
    let mut h = a.cut_top(56.0);
    ui.p.icon(more, h.cut_right(16.0), 10.0, c.dim);
    h.cut_right(6.0);
    ui.p.text(sky_glyph(w.sky, w.day), h.cut_left(52.0), left(36.0));
    ui.text(&degrees(st, w.temp), h.cut_left(78.0), 32.0, 600, c.text);
    ui.right(town, rect(h.x, h.y + 7.0, h.w, 22.0), 14.5, 600, c.text);
    ui.right(sky_name(w.sky), rect(h.x, h.y + 28.0, h.w, 18.0), 12.5, 400, c.dim);
    a.cut_top(6.0);
    let row = a.cut_top(24.0).columns(3, 4.0);
    for (r, (l, v)) in
        row.into_iter().zip([(tr("Feels like"), degrees(st, w.feels)), (tr("Wind"), format!("{:.0} {}", w.wind, tr("km/h"))), (tr("Humidity"), smooth_core::i18n::percent(w.humidity.round()))])
    {
        let lw = ui.p.measure(l, 12.0, 400) + 5.0;
        ui.text(l, r, 12.0, 400, c.faint);
        ui.text(&v, rect(r.x + lw, r.y, r.w - lw, r.h), 12.0, 600, c.dim);
    }
    if r.h < FORECAST {
        return;
    }
    a.cut_top(6.0);
    let hours = a.cut_top(82.0);
    ui.card(hours);
    for (r, (h, t, s, rain)) in hours.inset(6.0, 5.0).columns(7, 0.0).into_iter().zip(w.hours.iter().step_by(2)) {
        // "10:00 AM" would touch its neighbours.
        let time = st.clock(*h as i64 * 60);
        ui.center(&if st.h24() { time } else { time.replace(":00", "") }, rect(r.x, r.y, r.w, 16.0), 10.8, 400, c.faint);
        ui.p.text(sky_glyph(*s, (6..21).contains(h)), rect(r.x, r.y + 17.0, r.w, 24.0), Ui::style(17.0, 400, c.text, Align::Center));
        ui.center(&degrees(st, *t), rect(r.x, r.y + 41.0, r.w, 18.0), 13.0, 600, c.text);
        ui.center(&if *rain >= 10.0 { smooth_core::i18n::percent(rain.round()) } else { String::new() }, rect(r.x, r.y + 58.0, r.w, 14.0), 10.5, 400, c.accent);
    }
    a.cut_top(4.0);
    let n = ((a.h / DAY + 0.01) as usize).clamp(1, 7).min(w.days.len());
    let tall = a.h / n.max(1) as f32;
    let (lo, hi) = w.days.iter().take(n).fold((f32::MAX, f32::MIN), |m, d| (m.0.min(d.1), m.1.max(d.2)));
    for (n, (d, l, h, s)) in w.days.iter().take(n).enumerate() {
        let mut r = a.cut_top(tall);
        let name = if n == 0 { tr("Today").to_string() } else { capital(weekday(d.weekday())) };
        ui.text(&name, r.cut_left(96.0), 13.0, 400, c.text);
        ui.p.text(sky_glyph(*s, true), r.cut_left(34.0), Ui::style(15.0, 400, c.text, Align::Center));
        ui.right(&degrees(st, *l), r.cut_left(38.0), 12.5, 400, c.dim);
        ui.right(&degrees(st, *h), r.cut_right(36.0), 12.5, 600, c.text);
        let b = rect(r.x + 10.0, r.cy() - 2.5, r.w - 14.0, 5.0);
        let k = (hi - lo).max(1.0);
        ui.p.fill(b, 2.5, c.track);
        ui.p.fill_gradient(rect(b.x + b.w * (l - lo) / k, b.y, (b.w * (h - l) / k).max(5.0), 5.0), 2.5, &[(0.0, c.accent), (1.0, c.warn)], true);
    }
}
fn sky_name(s: smooth_core::feeds::Sky) -> &'static str {
    use smooth_core::feeds::Sky::*;
    match s {
        Clear => tr("Clear"),
        Partly => tr("Partly cloudy"),
        Cloudy => tr("Cloudy"),
        Fog => tr("Fog"),
        Rain => tr("Rain"),
        Snow => tr("Snow"),
        Storm => tr("Storm"),
    }
}
