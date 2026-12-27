//! Quick settings: what the status island grows into.
use super::bar::{battery_glyph, degrees, music_color, net_glyph, percent, sky_glyph, volume_glyph};
use crate::state::*;
use crate::ui::*;
use smooth_compose::Align;
use smooth_core::config::{Edge, Zone};
use smooth_core::date::countdown;
use smooth_core::i18n::{capital, tr, weekday};
use smooth_core::{rect, Rect};
use smooth_platform::power::Mode;
use std::rc::Rc;

const W: f32 = 400.0;
const PAD: f32 = 16.0;
/// The weather and the player, whole and in short.
const CARD: f32 = 116.0;
const LINE: f32 = 52.0;
/// The forecast without its days, and one of them.
const FORECAST: f32 = 202.0;
const DAY: f32 = 22.0;
/// Two rows of tiles, or the mixer.
const TILES: f32 = 152.0;
const SLIDER: f32 = 48.0;
pub const ROUND: f32 = 18.0;

fn tray(st: &State) -> Vec<usize> {
    st.tray.iter().enumerate().filter(|(_, i)| i.available()).map(|(i, _)| i).collect()
}

fn tray_label(st: &State, i: usize) -> String {
    let tip = &st.tray[i].tip;
    if tip.is_empty() {
        tr("App in the background").to_string()
    } else {
        tip.replace(['\r', '\n'], " ")
    }
}

pub(super) fn toggle_pin(key: String) -> Act {
    Act::Set(Rc::new(move |cfg| cfg.bar.toggle_tray_pin(&key)))
}

pub(super) fn tray_icon(ui: &mut Ui, i: usize, q: Rect) {
    let tip = tray_label(ui.st, i);
    // It keeps its identity, so it can glide from the bar to the panel and back.
    let pin = ui.st.tray[i].pin_key.clone();
    let key = format!("tray:{pin}");
    let s = ui.spot(q, &tip, 11.0, Act::Tray(i));
    s.alt = Act::TrayMenu(i);
    s.tip = Some(tip);
    s.pic = Some(key.clone());
    s.drag = Some(pin);
    let draw = match ui.st.icon(&format!("tray:{i}")) {
        Some(b) => Drawn::Icon(b, 1.0),
        None => Drawn::Letter(tray_label(ui.st, i)),
    };
    ui.out.sprites.push(Sprite { key, r: q.center(16.0, 16.0), draw, magnify: false, holds: vec![] });
}
fn brightness(st: &State, ctx: Ctx) -> Option<&smooth_platform::power::Screen> {
    st.screens.iter().find(|s| s.monitor == ctx.monitor)
}

#[test]
fn brightness_never_controls_a_different_screen() {
    let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
    let mut st = State::new(Default::default(), look);
    let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
    st.screens.push(smooth_platform::power::Screen { monitor: 2, level: 0.5 });
    assert!(brightness(&st, ctx).is_none());
    st.screens.push(smooth_platform::power::Screen { monitor: 1, level: 0.3 });
    assert_eq!(brightness(&st, ctx).unwrap().level, 0.3);
}

#[test]
fn as_tall_whatever_it_was_opened_for() {
    let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
    let mut st = State::new(Default::default(), look);
    let on = |h| Ctx { apps: 10, monitor: 1, w: 1920.0, h };
    st.track = Some(smooth_platform::media::Track {
        app: "p".into(),
        title: "Song".into(),
        artist: String::new(),
        cover: None,
        playing: true,
        position: 0.0,
        duration: 0.0,
        at: std::time::Instant::now(),
        can_next: false,
        can_prev: false,
        can_seek: false,
        sources: 1,
    });
    // Without the weather, nothing else wants the room.
    assert!(st.leads() == Lead::Media && shares(&st, on(1400.0)).media == CARD);
    st.weather = Some(smooth_core::feeds::Weather { temp: 17.0, feels: 15.0, wind: 14.0, humidity: 62.0, sky: smooth_core::feeds::Sky::Partly, day: true, hours: vec![], days: vec![] });
    let rest = shares(&st, on(1400.0));
    assert!(st.leads() == Lead::Rest && rest.weather == CARD && rest.media == LINE);
    st.lead = Lead::Media;
    let media = shares(&st, on(1400.0));
    assert!(media.weather == LINE && media.media == CARD && media.total == rest.total);
    st.lead = Lead::Weather;
    let sky = shares(&st, on(1400.0));
    assert!(sky.media == LINE && !sky.rest && sky.total == rest.total);
    assert!(sky.weather >= FORECAST + 3.0 * DAY);
    st.screens.push(smooth_platform::power::Screen { monitor: 1, level: 0.5 });
    assert!(shares(&st, on(1400.0)).weather >= FORECAST + 5.0 * DAY);
    st.lead = Lead::Rest;
    let bright = shares(&st, on(1400.0)).total;
    st.lead = Lead::Weather;
    assert_eq!(shares(&st, on(1400.0)).total, bright);
    assert!(shares(&st, on(744.0)).total <= 720.0);
    // It cannot show what is not there.
    st.weather = None;
    assert_eq!(st.leads(), Lead::Media);
    st.track = None;
    assert_eq!(st.leads(), Lead::Rest);
}

/// How much of the first page goes to what.
struct Shares {
    weather: f32,
    media: f32,
    /// The brightness and the tiles.
    rest: bool,
    total: f32,
}
/// The panel is as tall whatever it was opened for: what is shown whole takes the room from the others.
fn shares(st: &State, ctx: Ctx) -> Shares {
    let has = |b: bool| b as u8 as f32;
    let (sky, player) = (st.weather.is_some(), st.player());
    let cards = has(sky) * (CARD + 8.0) + has(player) * (if sky { LINE } else { CARD } + 8.0);
    let over = has(brightness(st, ctx).is_some()) * SLIDER + TILES;
    let fixed = PAD * 2.0 + 2.0 * 62.0 + 8.0 + 12.0 + SLIDER + 36.0;
    let total = fixed + cards + over;
    match st.leads() {
        Lead::Weather => {
            // It lies over the brightness and the tiles.
            let others = fixed + cards - CARD;
            let weather = (CARD + over).max(FORECAST + 3.0 * DAY).min(ctx.h - 24.0 - others);
            Shares { weather, media: LINE, rest: false, total: others + weather }
        }
        Lead::Media => Shares { weather: LINE, media: CARD, rest: true, total },
        Lead::Rest => Shares { weather: CARD, media: LINE, rest: true, total },
    }
}
pub fn size(st: &State, ctx: Ctx, q: Quick) -> (f32, f32) {
    let h = match q {
        Quick::Main => shares(st, ctx).total,
        // As wide as the bar there, see `icons_size`.
        Quick::Icons => 0.0,
        Quick::Wifi | Quick::Bluetooth => 440.0,
        Quick::Tray => (PAD * 2.0 + 48.0 + tray(st).len().max(1) as f32 * 46.0).min(500.0),
        Quick::Sound => (PAD * 2.0 + 48.0 + 28.0 + st.sound.devices.len() as f32 * 44.0 + 44.0 + session_height(st)).min(620.0),
        Quick::Power => PAD * 2.0 + 48.0 + if st.battery.is_some() { 76.0 } else { 0.0 } + if st.mode.is_some() { 28.0 + 40.0 + 12.0 } else { 0.0 } + 28.0 + st.plans.len() as f32 * 42.0 + 44.0,
    };
    (W, h.min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui, q: Quick) {
    let a = ui.p.area().inset(PAD, PAD);
    match q {
        Quick::Main => main(ui, a),
        Quick::Icons => icons(ui),
        Quick::Tray => {
            let mut a = a;
            head(ui, &mut a, tr("Show on the bar"), None);
            let n = tray(ui.st).len();
            if n == 0 {
                ui.center(tr("No tray icons"), a, 13.0, 400, ui.c.dim);
            } else {
                ui.out.body = Some((a, n as f32 * 46.0));
            }
        }
        Quick::Wifi => wifi(ui, a),
        Quick::Bluetooth => bluetooth(ui, a),
        Quick::Sound => {
            let mut a = a;
            head(ui, &mut a, tr("Sound"), None);
            let st = ui.st;
            ui.out.body = Some((a, 28.0 + st.sound.devices.len() as f32 * 44.0 + 44.0 + session_height(st)));
        }
        Quick::Power => power(ui, a),
    }
}

fn head(ui: &mut Ui, a: &mut Rect, title: &str, switch: Option<(bool, Act)>) {
    let mut h = a.cut_top(36.0);
    a.cut_top(12.0);
    ui.icon_button(h.cut_left(34.0).center(32.0, 32.0), g::BACK, tr("Back"), Act::Open(What::Quick(Quick::Main)));
    h.cut_left(8.0);
    if let Some((on, act)) = switch {
        ui.toggle(h.cut_right(46.0), 0.0, 12.0, on, title, act);
    }
    ui.text(title, h, 15.0, 600, ui.c.text);
}

/// A wide tile: the left part switches, the arrow leads further.
#[allow(clippy::too_many_arguments)]
fn wide(ui: &mut Ui, r: Rect, glyph: char, title: &str, sub: &str, on: bool, act: Act, more: Option<Act>) {
    let c = ui.c;
    ui.p.fill(r, 17.0, if on { c.accent.alpha(0.24) } else { c.card });
    let s = ui.spot(r, &format!("{title}: {sub}"), 17.0, act);
    s.role = Role::Toggle(on);
    let mut a = r.inset(11.0, 0.0);
    let i = a.cut_left(36.0).center(36.0, 36.0);
    ui.p.circle(i.cx(), i.cy(), 18.0, if on { c.accent } else { c.track });
    ui.p.icon(glyph, i, 16.0, if on { c.on_accent } else { c.text });
    a.cut_left(10.0);
    if let Some(m) = more {
        let b = a.cut_right(22.0);
        ui.p.icon(g::RIGHT, b, 11.0, c.dim);
        ui.spot(rect(b.x - 6.0, r.y, r.right() - b.x + 6.0, r.h), &format!("{title}: {}", tr("more")), 17.0, m);
    }
    ui.text(title, rect(a.x, a.cy() - 18.0, a.w, 18.0), 13.0, 600, c.text);
    ui.text(sub, rect(a.x, a.cy() + 1.0, a.w, 16.0), 11.5, 400, c.dim);
}

fn small(ui: &mut Ui, r: Rect, glyph: char, label: &str, on: Option<bool>, act: Act) {
    let c = ui.c;
    let lit = on == Some(true);
    ui.p.fill(r, 15.0, if lit { c.accent } else { c.card });
    ui.p.icon(glyph, rect(r.x, r.y + 9.0, r.w, 24.0), 17.0, if lit { c.on_accent } else { c.text });
    ui.center(label, rect(r.x + 3.0, r.bottom() - 25.0, r.w - 6.0, 16.0), 10.8, 400, if lit { c.on_accent } else { c.dim });
    let s = ui.spot(r, label, 15.0, act);
    if let Some(v) = on {
        s.role = Role::Toggle(v);
    }
}

pub fn mode_name(m: Mode) -> &'static str {
    match m {
        Mode::Efficiency => tr("Efficiency"),
        Mode::Balanced => tr("Balanced"),
        Mode::Performance => tr("Performance"),
    }
}

fn main(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let share = shares(st, ui.ctx);
    let block = |ui: &mut Ui, id, r, look| ui.out.blocks.push(Block { id, r, look });
    if st.weather.is_some() {
        let r = a.cut_top(share.weather);
        block(ui, 0, r, (share.weather > LINE) as u8);
        weather(ui, r);
        a.cut_top(8.0);
    }
    if st.player() {
        let r = a.cut_top(share.media);
        let whole = share.media > LINE;
        block(ui, 1, r, whole as u8);
        if whole {
            media(ui, r)
        } else {
            media_line(ui, r)
        }
        a.cut_top(8.0);
    }
    let middle = a;
    let n = &st.net;
    let row = a.cut_top(62.0).columns(2, 8.0);
    let name = if n.name.is_empty() { tr("Not connected") } else { &n.name };
    match n.wifi {
        Some(on) if n.wireless || n.name.is_empty() => {
            wide(ui, row[0], if on { net_glyph(st) } else { g::WIFI[0] }, "Wi-Fi", if on { name } else { tr("Off") }, on, Act::Wifi(!on), Some(Act::Open(What::Quick(Quick::Wifi))))
        }
        w => wide(
            ui,
            row[0],
            net_glyph(st),
            tr("Network"),
            name,
            n.online,
            if w.is_some() { Act::Open(What::Quick(Quick::Wifi)) } else { Act::Url("ms-settings:network".into()) },
            w.map(|_| Act::Open(What::Quick(Quick::Wifi))),
        ),
    }
    let bt = n.bluetooth.unwrap_or(false);
    let sub = match n.devices.iter().find(|d| d.connected) {
        _ if n.bluetooth.is_none() => tr("Not available"),
        _ if !bt => tr("Off"),
        Some(d) => &d.name,
        None => tr("On"),
    };
    wide(ui, row[1], g::BLUETOOTH, "Bluetooth", sub, bt, Act::Bluetooth(!bt), n.bluetooth.map(|_| Act::Open(What::Quick(Quick::Bluetooth))));
    a.cut_top(8.0);
    let row = a.cut_top(62.0).columns(2, 8.0);
    let out = st.sound.devices.iter().find(|d| d.id == st.sound.device);
    wide(
        ui,
        row[0],
        if out.is_some_and(|d| d.headphones) { g::HEADPHONES } else { g::SPEAKER },
        tr("Sound"),
        out.map_or(tr("No output"), |d| &d.name),
        !st.sound.muted && out.is_some(),
        Act::Mute,
        Some(Act::Open(What::Quick(Quick::Sound))),
    );
    let plan = st.mode.map(mode_name).or(st.plans.iter().find(|p| p.active).map(|p| p.name.as_str())).unwrap_or("");
    let saver = st.battery.is_some_and(|b| b.saver) || st.mode == Some(Mode::Efficiency);
    wide(ui, row[1], if saver { g::LEAF } else { g::SPEED }, tr("Power"), plan, saver, Act::Open(What::Quick(Quick::Power)), Some(Act::Open(What::Quick(Quick::Power))));
    block(ui, 2, rect(middle.x, middle.y, middle.w, a.y - middle.y), 0);
    a.cut_top(12.0);
    if let Some(s) = brightness(st, ui.ctx).filter(|_| share.rest) {
        let r = a.cut_top(38.0);
        block(ui, 5, r, 0);
        ui.slider(r, s.level, Some(g::SUN), tr("Brightness"), Slide::Brightness(s.monitor));
        a.cut_top(10.0);
    }
    let mut volume = a.cut_top(38.0);
    block(ui, 6, volume, 0);
    let button = volume.cut_right(38.0);
    volume.cut_right(6.0);
    ui.slider(volume, if st.sound.muted { 0.0 } else { st.sound.volume }, Some(volume_glyph(st)), tr("Volume"), Slide::Volume);
    a.cut_top(10.0);
    let under = a;

    let label = tr("Volume mixer");
    let mixer = st.mixer && share.rest;
    let toggle = ui.icon_button(button, if mixer { g::UP } else { g::DOWN }, label, Act::Mixer);
    toggle.role = Role::Toggle(mixer);
    toggle.tip = Some(label.into());

    // Use the tile area so the volume control and the tray stay under the pointer.
    let mut tiles = a.cut_top(if share.rest { TILES } else { 0.0 });
    if mixer {
        ui.text(label, tiles.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
        tiles.cut_bottom(12.0);
        ui.out.body = Some((tiles, session_height(st)));
    } else if share.rest {
        shortcuts(ui, tiles);
    }
    if share.rest {
        block(ui, 3, rect(under.x, under.y, under.w, a.y - under.y), 0);
    }
    let mut foot = a.cut_top(36.0);
    block(ui, 4, foot, 0);
    ui.icon_button(foot.cut_right(36.0), g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power)));
    ui.icon_button(foot.cut_right(36.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General)));
    ui.icon_button(foot.cut_right(36.0), g::LOCK, tr("Lock"), Act::Session(Session::Lock));
    if let Some(b) = &st.battery {
        ui.p.icon(battery_glyph(b), foot.cut_left(24.0), 18.0, c.text);
        foot.cut_left(6.0);
        let left = b.minutes.map(|m| format!(" · {}", smooth_core::i18n::span(m as i64 * 60))).unwrap_or_default();
        ui.text(&(smooth_core::i18n::percent(b.percent) + &left), foot, 12.5, 400, c.dim);
    } else if let Some(m) = st.in_use.microphone.first() {
        ui.p.icon(g::MIC, foot.cut_left(20.0), 14.0, c.warn);
        foot.cut_left(6.0);
        ui.text(&tr("{} is listening").replace("{}", &st.app_name(m)), foot, 12.5, 400, c.dim);
    }
}

/// The row of the bar in the panel with the notification icons, and the line between.
const ROW: f32 = super::bar::H;
const ICON: f32 = 36.0;
/// The icons stand in columns with those on the bar.
const COLUMN: f32 = 32.0;
const SIDE: f32 = 6.0;
/// How many fit next to each other in a panel of that width.
pub fn icon_columns(w: f32) -> usize {
    (((w - SIDE * 2.0) / COLUMN) as usize).max(1)
}
/// The icons that wait there: how many next to each other, and how many rows.
pub fn icon_grid(st: &State, w: f32) -> (usize, usize) {
    if let Some(d) = &st.tray_drag {
        return (d.columns, d.rows);
    }
    let n = icon_columns(w);
    (n, super::bar::tray_rows(st).0.len().div_ceil(n).max(1))
}
pub fn icons_size(st: &State, sh: &smooth_compose::painter::Shared, ctx: Ctx) -> (f32, f32) {
    let w = super::bar::row_width(st, sh, ctx).max(280.0);
    (w, 8.0 + icon_grid(st, w).1 as f32 * ICON + 8.0 + ROW)
}
/// Does a point at this height of that panel mean the bar?
pub fn on_the_bar(st: &State, y: f32, h: f32) -> bool {
    if st.cfg.bar.edge == Edge::Bottom {
        y > h - ROW - 4.0
    } else {
        y < ROW + 4.0
    }
}
/// The notification icons that are not on the bar, over the bar as it was. They are dragged from one to the other.
fn icons(ui: &mut Ui) {
    let (st, c, mut a) = (ui.st, ui.c, ui.p.area());
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let mut row = if bottom { a.cut_bottom(ROW) } else { a.cut_top(ROW) };
    let line = rect(a.x, if bottom { a.bottom() - 0.5 } else { a.y - 0.5 }, a.w, 1.0);
    ui.p.fill(line.inset(PAD, 0.0), 0.0, c.line);
    let (columns, _) = icon_grid(st, a.w);
    let mut a = a.inset(PAD, 0.0);
    a.cut_top(8.0);
    let loose = super::bar::tray_rows(st).0;
    if loose.is_empty() {
        ui.center(if tray(st).is_empty() { tr("No tray icons") } else { tr("Everything is on the bar") }, rect(a.x, a.y, a.w, ICON), 13.0, 400, c.dim);
    }
    let icons = a;
    // It stays where it was on the screen, also if the panel is wider.
    let free = row.w - super::bar::row_width(st, ui.p.shared(), ui.ctx);
    row.cut_left(match crate::layout::zone_of(st, smooth_core::config::Island::Status) {
        Zone::Left => 0.0,
        Zone::Middle => free / 2.0,
        Zone::Right => free,
    });
    for (n, i) in loose.into_iter().enumerate() {
        let r = rect(ui.p.area().x + SIDE + (n % columns) as f32 * COLUMN, icons.y + (n / columns) as f32 * ICON, COLUMN, ICON);
        tray_icon(ui, i, r.center(32.0, 32.0));
    }
    super::bar::row(ui, row);
}
/// The weather now. In short it is one line, and what the panel was opened for has the forecast under it.
fn weather(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(w) = &st.weather else { return };
    let town = st.cfg.weather.town.as_ref().map_or("", |t| t.name.as_str());
    let open = st.leads() == Lead::Weather;
    ui.p.fill(r, ROUND, c.card);
    let s = ui.spot(rect(r.x, r.y, r.w, r.h.min(CARD)), tr("Weather"), ROUND, Act::Show(if open { Lead::Rest } else { Lead::Weather }));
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
    if !open {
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

/// The player in short: what plays, and the keys.
fn media_line(ui: &mut Ui, r: Rect) {
    use smooth_platform::media::Cmd;
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.track else { return };
    let tint = music_color(st);
    ui.p.fill_gradient(r, ROUND, &[(0.0, tint.alpha(0.26)), (1.0, tint.alpha(0.07))], true);
    let s = ui.spot(r, tr("Music"), ROUND, Act::Show(Lead::Media));
    s.detail = if t.artist.is_empty() { t.title.clone() } else { format!("{} – {}", t.title, t.artist) };
    let mut a = r.inset(9.0, 0.0);
    let cover = a.cut_left(34.0).center(34.0, 34.0);
    match &st.cover {
        Some(k) => ui.p.image(&k.1, cover, 9.0, 1.0),
        None => ui.picture(&IconRef::App(t.app.clone()), cover.center(28.0, 28.0)),
    }
    a.cut_left(11.0);
    let (glyph, label) = if t.playing { (g::PAUSE, tr("Pause")) } else { (g::PLAY, tr("Play")) };
    for (on, glyph, label, cmd) in [(t.can_next, g::NEXT, tr("Next"), Cmd::Next), (true, glyph, label, Cmd::Toggle), (t.can_prev, g::PREV, tr("Previous"), Cmd::Prev)] {
        if on {
            ui.icon_button(a.cut_right(32.0).center(30.0, 30.0), glyph, label, Act::Media(cmd));
        }
    }
    a.cut_right(8.0);
    if t.artist.is_empty() {
        return ui.text(&t.title, a, 13.0, 600, c.text);
    }
    ui.text(&t.title, rect(a.x, a.cy() - 18.0, a.w, 19.0), 13.0, 600, c.text);
    ui.text(&t.artist, rect(a.x, a.cy() + 1.0, a.w, 16.0), 11.5, 400, c.dim);
}

/// The window of the program that plays, or the program itself.
fn player_target(st: &State, source: &str) -> Option<Act> {
    if source.is_empty() {
        return None;
    }
    let windows = st.wins.iter().filter_map(|w| Some((st.owner.get(&w.hwnd)?.as_str(), w.aumid.as_str(), w.exe.as_str())));
    if let Some(id) = smooth_core::tasks::media_owner(source, windows) {
        return Some(Act::App(id.to_owned()));
    }
    let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
    let idx = smooth_core::tasks::match_app(source, source, &apps)?;
    Some(Act::Launch(st.apps[idx].id.clone()))
}
/// The player. Its title leads to the program; so does the cover, unless it leads back to the weather.
fn media(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.track else { return };
    let tint = music_color(st);
    let open = player_target(st, &t.app);
    ui.p.fill_gradient(r, ROUND, &[(0.0, tint.alpha(0.26)), (1.0, tint.alpha(0.07))], true);
    let mut a = r.inset(12.0, 12.0);
    let cover = a.cut_left(92.0);
    if st.weather.is_some() {
        ui.spot(cover, tr("Music"), 13.0, Act::Show(Lead::Rest)).role = Role::Toggle(true);
    } else if let Some(act) = &open {
        ui.spot(cover, tr("Open"), 13.0, act.clone()).detail = t.title.clone();
    }
    match &st.cover {
        Some(k) => ui.p.image(&k.1, cover, 13.0, 1.0),
        None => {
            ui.p.fill(cover, 13.0, c.track);
            ui.picture(&IconRef::App(t.app.clone()), cover.center(44.0, 44.0));
        }
    }
    a.cut_left(14.0);
    let mut top = a.cut_top(40.0);
    if t.sources > 1 {
        let b = top.cut_right(30.0);
        ui.icon_button(rect(b.x, b.y, 28.0, 28.0), g::CAST, tr("Another player"), Act::Media(smooth_platform::media::Cmd::Other));
    }
    ui.text(&t.title, rect(top.x, top.y, top.w, 21.0), 14.5, 600, c.text);
    let artist = if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist };
    ui.text(artist, rect(top.x, top.y + 20.0, top.w, 18.0), 12.5, 400, c.dim);
    if let Some(act) = open {
        let tw = ui.p.measure(&t.title, 14.5, 600).max(ui.p.measure(artist, 12.5, 400));
        ui.spot(rect(top.x - 4.0, top.y, (tw + 8.0).min(top.w + 4.0), top.h), tr("Open"), 8.0, act).detail = t.title.clone();
    }
    let mut keys = a.cut_bottom(32.0);
    let now = t.now();
    if t.duration > 0.0 {
        let line = rect(a.x, a.y + 3.0, a.w, 14.0);
        let bar = rect(line.x, line.cy() - 2.0, line.w, 4.0);
        let v = (now / t.duration) as f32;
        ui.p.fill(bar, 2.0, c.track);
        ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(4.0), 4.0), 2.0, tint);
        if t.can_seek {
            ui.p.circle(bar.x + bar.w * v, bar.cy(), 5.0, tint.mix(c.text, 0.3));
            let s = ui.spot(line, tr("Position"), 0.0, Act::Slide(Slide::Seek));
            s.role = Role::Slider;
            s.glow = None;
            s.value = v;
        }
        let w = 56.0;
        ui.text(&countdown(now as i64), keys.cut_left(w), 11.5, 400, c.dim);
        ui.right(&countdown(t.duration as i64), keys.cut_right(w), 11.5, 400, c.dim);
    }
    use smooth_platform::media::Cmd;
    transport_keys(ui, keys, t.playing, t.can_prev.then_some(Cmd::Prev), Some(Cmd::Toggle), t.can_next.then_some(Cmd::Next));
}

pub(super) fn transport_keys(
    ui: &mut Ui,
    keys: Rect,
    playing: bool,
    prev: Option<smooth_platform::media::Cmd>,
    toggle: Option<smooth_platform::media::Cmd>,
    next: Option<smooth_platform::media::Cmd>,
) {
    let c = ui.c;
    let m = keys.center(128.0, 32.0);
    let [p, k, n] = [0.0, 48.0, 96.0].map(|x| rect(m.x + x, m.y, 32.0, 32.0));
    if let Some(cmd) = prev {
        ui.icon_button(p, g::PREV, tr("Previous"), Act::Media(cmd));
    }
    if let Some(cmd) = toggle {
        ui.p.circle(k.cx(), k.cy(), 16.0, c.text);
        let ink = if c.dark { smooth_core::color::rgb(0x111114) } else { smooth_core::color::Color::WHITE };
        ui.p.icon(if playing { g::PAUSE } else { g::PLAY }, k, 14.0, ink);
        ui.spot(k, if playing { tr("Pause") } else { tr("Play") }, 16.0, Act::Media(cmd));
    }
    if let Some(cmd) = next {
        ui.icon_button(n, g::NEXT, tr("Next"), Act::Media(cmd));
    }
}

fn shortcuts(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let focus = st.timer.as_ref().is_some_and(|t| t.focus);
    let tiles: [(char, &str, Option<bool>, Act); 8] = [
        (if st.do_not_disturb() { g::BELL_OFF } else { g::BELL }, tr("Quiet"), Some(st.do_not_disturb()), Act::Quiet(!st.do_not_disturb())),
        (g::FOCUS, tr("Focus"), Some(focus), if focus { Act::TimerStop } else { Act::Focus }),
        (g::BRUSH, if c.dark { tr("Dark") } else { tr("Light") }, Some(c.dark), {
            let dark = c.dark;
            Act::Set(Rc::new(move |c| c.look.theme = if dark { smooth_core::config::Theme::Light } else { smooth_core::config::Theme::Dark }))
        }),
        (g::PICTURE, tr("Screenshot"), None, Act::Url("ms-screenclip:".into())),
        (g::PICKER, tr("Colour picker"), None, Act::ColorPicker),
        (g::NIGHT, tr("Night light"), None, Act::Url("ms-settings:nightlight".into())),
        (g::CAST, tr("Cast"), None, Act::Url("ms-settings-connectabledevices:devicediscovery".into())),
        (g::ACCESS, tr("Accessibility"), None, Act::Url("ms-settings:easeofaccess".into())),
    ];
    let mut it = tiles.into_iter();
    for _ in 0..2 {
        for r in a.cut_top(66.0).columns(4, 8.0) {
            if let Some((gl, l, on, act)) = it.next() {
                small(ui, r, gl, l, on, act);
            }
        }
        a.cut_top(8.0);
    }
}

fn wifi(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let on = st.net.wifi.unwrap_or(false);
    head(ui, &mut a, "Wi-Fi", st.net.wifi.map(|on| (on, Act::Wifi(!on))));
    let mut foot = a.cut_bottom(36.0);
    if on {
        let refresh = foot.cut_left(132.0);
        foot.cut_left(8.0);
        if st.net.scanning {
            ui.button(refresh, None, tr("Refreshing…"), Kind::Quiet, Act::None).glow = None;
        } else {
            ui.button(refresh, Some(g::REFRESH), tr("Refresh"), Kind::Normal, Act::RefreshWifi);
        }
    }
    ui.button(foot, None, tr("Network settings"), Kind::Normal, Act::Url("ms-settings:network-wifi".into()));
    a.cut_bottom(10.0);
    if !on {
        ui.empty(a, g::WIFI[0], tr("Wi-Fi is off"), "");
    } else if st.net.blocked {
        ui.empty(rect(a.x, a.y, a.w, a.h - 40.0), g::PLACE, tr("Windows hides the network list"), tr("Allow location access for desktop apps"));
        ui.button(rect(a.cx() - 90.0, a.bottom() - 110.0, 180.0, 34.0), None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-location".into()));
    } else if st.net.networks.is_empty() {
        ui.empty(a, g::WIFI[4], tr("Looking for networks…"), "");
    } else {
        let ask = st.wifi_ask.is_some() as u8 as f32 * 46.0;
        ui.out.body = Some((a, st.net.networks.len() as f32 * 48.0 + ask));
    }
}

fn bluetooth(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let on = st.net.bluetooth.unwrap_or(false);
    head(ui, &mut a, "Bluetooth", st.net.bluetooth.map(|on| (on, Act::Bluetooth(!on))));
    let foot = a.cut_bottom(36.0);
    ui.button(foot, Some(g::ADD), tr("Devices"), Kind::Normal, Act::Url("ms-settings:bluetooth".into()));
    a.cut_bottom(10.0);
    if !on {
        ui.empty(a, g::BLUETOOTH, tr("Bluetooth is off"), "");
    } else if st.net.devices.is_empty() {
        ui.empty(a, g::BLUETOOTH, tr("No paired devices"), "");
    } else {
        ui.out.body = Some((a, st.net.devices.len() as f32 * 48.0));
    }
}

fn power(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    head(ui, &mut a, tr("Power"), None);
    if let Some(b) = &st.battery {
        let mut r = a.cut_top(64.0);
        a.cut_top(12.0);
        ui.card(r);
        r = r.inset(16.0, 0.0);
        let ring = r.cut_left(44.0);
        let col = if b.percent <= 15 && !b.plugged { c.bad } else { c.good };
        ui.p.ring(ring.cx(), ring.cy(), 18.0, 4.5, b.percent as f32 / 100.0, col, c.track);
        r.cut_left(12.0);
        ui.text(&smooth_core::i18n::percent(b.percent), rect(r.x, r.cy() - 21.0, r.w, 22.0), 17.0, 600, c.text);
        let sub = if b.charging {
            tr("Charging").to_string()
        } else if b.plugged {
            tr("Plugged in").to_string()
        } else {
            b.minutes.map_or(tr("On battery").to_string(), |m| tr("{} left").replace("{}", &smooth_core::i18n::span(m as i64 * 60)))
        };
        ui.text(&sub, rect(r.x, r.cy() + 2.0, r.w, 18.0), 12.5, 400, c.dim);
    }
    if let Some(m) = st.mode {
        ui.text(tr("Mode"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
        let items: Vec<_> = [Mode::Efficiency, Mode::Balanced, Mode::Performance].into_iter().map(|x| (mode_name(x).to_string(), x == m, Act::Mode(x))).collect();
        ui.segments(a.cut_top(40.0), &items);
        a.cut_top(12.0);
    }
    ui.text(tr("Plan"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
    for p in &st.plans {
        let r = a.cut_top(42.0).inset(0.0, 2.0);
        choice(ui, r, &p.name, p.active, Act::Plan(p.id));
    }
    a.cut_top(8.0);
    ui.button(a.cut_top(36.0), None, tr("Power settings"), Kind::Normal, Act::Url("ms-settings:powersleep".into()));
}

fn choice(ui: &mut Ui, r: Rect, label: &str, on: bool, act: Act) {
    let c = ui.c;
    ui.p.fill(r, 12.0, if on { c.accent.alpha(0.22) } else { c.card });
    let mut a = r.inset(14.0, 0.0);
    if on {
        ui.p.icon(g::CHECK, a.cut_right(20.0), 13.0, c.accent);
    }
    ui.text(label, a, 13.0, if on { 600 } else { 400 }, c.text);
    ui.spot(r, label, 12.0, act).role = Role::Radio(on);
}

pub fn body(ui: &mut Ui, q: Quick) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    match q {
        Quick::Tray => {
            for i in tray(st) {
                let r = a.cut_top(46.0).inset(0.0, 2.0);
                let key = st.tray[i].pin_key.clone();
                let label = tray_label(st, i);
                let on = st.cfg.bar.tray_pins.contains(&key);
                ui.p.fill(r, 13.0, c.card);
                ui.toggle(r, 12.0, 13.0, on, &label, toggle_pin(key));
                let mut row = r.inset(12.0, 0.0);
                ui.picture(&IconRef::File(format!("tray:{i}")), row.cut_left(22.0).center(16.0, 16.0));
                row.cut_left(10.0);
                row.cut_right(54.0);
                ui.text(&label, row, 13.0, 500, c.text);
            }
        }
        Quick::Wifi => {
            for w in &st.net.networks {
                let r = a.cut_top(48.0).inset(0.0, 2.0);
                let ask = w.secure && !w.known;
                ui.spot(r, &w.ssid, 12.0, if w.connected { Act::Disconnect } else { Act::Connect(w.ssid.clone(), ask) }).role = Role::Radio(w.connected);
                let mut r = r.inset(12.0, 0.0);
                ui.p.icon(g::WIFI[(w.signal as usize / 25).clamp(1, 4)], r.cut_left(20.0), 16.0, if w.connected { c.accent } else { c.text });
                r.cut_left(12.0);
                if w.secure {
                    ui.p.icon(g::LOCK, r.cut_right(18.0), 11.0, c.faint);
                }
                if w.connected {
                    ui.text(&w.ssid, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 600, c.text);
                    ui.text(tr("Connected"), rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.dim);
                } else if st.net.failed.as_deref() == Some(&w.ssid) {
                    ui.text(&w.ssid, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 400, c.text);
                    ui.text(tr("Could not connect"), rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.warn);
                } else {
                    ui.text(&w.ssid, r, 13.0, 400, c.text);
                }
                if st.wifi_ask.as_deref() == Some(&w.ssid) {
                    let mut f = a.cut_top(46.0).inset(0.0, 4.0);
                    ui.button(f.cut_right(90.0), None, tr("Connect"), Kind::Primary, Act::Submit(Field::WifiPassword));
                    f.cut_right(8.0);
                    ui.field(f, Field::WifiPassword, tr("Password"), Some(g::KEY), 13.0);
                }
            }
        }
        Quick::Bluetooth => {
            for d in &st.net.devices {
                let mut r = a.cut_top(48.0).inset(12.0, 2.0);
                ui.p.icon(g::BLUETOOTH, r.cut_left(20.0), 15.0, if d.connected { c.accent } else { c.dim });
                r.cut_left(12.0);
                if let Some(b) = d.battery {
                    ui.right(&smooth_core::i18n::percent(b), r.cut_right(44.0), 12.5, 600, c.dim);
                }
                ui.text(&d.name, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 600, c.text);
                ui.text(if d.connected { tr("Connected") } else { tr("Paired") }, rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.dim);
            }
        }
        Quick::Sound => {
            ui.text(tr("Play through"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
            for d in &st.sound.devices {
                let r = a.cut_top(44.0).inset(0.0, 2.0);
                choice(ui, r, &d.name, d.id == st.sound.device, Act::Output(d.id.clone()));
            }
            a.cut_top(12.0);
            ui.text(tr("Apps"), a.cut_top(28.0).inset(4.0, 0.0), 12.5, 600, c.dim);
            a.cut_top(4.0);
            sessions(ui, a);
        }
        Quick::Main if st.mixer => sessions(ui, a),
        _ => {}
    }
}

fn session_height(st: &State) -> f32 {
    st.sound.sessions.len().max(1) as f32 * 56.0
}

fn sessions(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    if st.sound.sessions.is_empty() {
        ui.text(tr("Nothing is playing"), a.cut_top(40.0).inset(4.0, 0.0), 13.0, 400, c.faint);
    }
    for s in &st.sound.sessions {
        let mut r = a.cut_top(56.0).inset(4.0, 2.0);
        let name = if s.exe.is_empty() { tr("System sounds").to_string() } else { st.app_name(&s.exe) };
        let i = r.cut_left(32.0).center(30.0, 30.0);
        if s.exe.is_empty() {
            ui.p.icon(g::SPEAKER, i, 18.0, c.dim);
        } else {
            ui.picture(&IconRef::App(s.exe.clone()), i);
        }
        ui.spot(i, &format!("{} {name}", if s.muted { tr("Unmute") } else { tr("Mute") }), 9.0, Act::MuteApp(s.exe.clone(), !s.muted)).role = Role::Toggle(s.muted);
        r.cut_left(12.0);
        let mut top = r.cut_top(24.0);
        ui.right(&if s.muted { tr("Muted").to_string() } else { percent(s.volume) }, top.cut_right(64.0), 11.5, 400, c.dim);
        ui.text(&name, top, 12.5, 600, c.text);
        let line = r.cut_top(18.0);
        let v = if s.muted { 0.0 } else { s.volume };
        let b = rect(line.x, line.cy() - 3.0, line.w, 6.0);
        ui.p.fill(b, 3.0, c.track);
        ui.p.fill(rect(b.x, b.y, (b.w * v).max(6.0), 6.0), 3.0, c.accent);
        ui.p.circle(b.x + 6.0 + (b.w - 12.0) * v, b.cy(), 7.0, c.accent.mix(c.text, 0.35));
        let s = ui.spot(line, &name, 0.0, Act::Slide(Slide::App(s.exe.clone())));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixer_keeps_volume_and_tray_in_place() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let closed = size(&st, ctx, Quick::Main);
        st.mixer = true;
        assert_eq!(size(&st, ctx, Quick::Main), closed);
        assert_eq!(session_height(&st), 56.0);
        st.sound.sessions = vec![smooth_platform::audio::Session { exe: String::new(), volume: 0.5, muted: false, playing: true }; 10];
        assert_eq!(size(&st, ctx, Quick::Main), closed);
        assert_eq!(session_height(&st), 560.0);
    }
}
