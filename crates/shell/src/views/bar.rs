//! The bar: the islands and the pill at rest.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::Align;
use smooth_core::agents::Phase;
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Ai, Count, Detail, DiskShows, Edge, Island};
use smooth_core::date::{countdown, minutes, Date};
use smooth_core::feeds::Sky;
use smooth_core::groups::Cell;
use smooth_core::i18n::{plural, span, tr, weekday_short};
use smooth_core::tasks::Task;
use smooth_core::{rect, Rect};

pub const H: f32 = 40.0;
pub const PILL_H: f32 = 46.0;
/// The room for one app on the bar, and for the icon of Start.
pub const SLOT: f32 = 45.0;
/// Before the first app and after the last, so that the middle of those is the middle of the round ends.
pub const ENDS: f32 = (PILL_H - SLOT) / 2.0;
const START_SLOT: f32 = 42.0;
/// The room of a line between apps.
pub const LINE: f32 = 9.0;
/// The sprite of the mark, among those of the apps.
const START: &str = "start:";
/// The picture of a screenshot in the pill.
const SHOT_H: f32 = 34.0;
const SHOT_GAP: f32 = 6.0;
pub const SHOT_ROUND: f32 = 10.0;
pub const CODE_SIZE: (f32, f32) = (400.0, 196.0);

/// Lays things out from left to right. Without a painter it only measures.
struct Flow<'u, 'a, 'p> {
    ui: Option<&'u mut Ui<'a, 'p>>,
    sh: &'u Shared,
    c: Palette,
    x: f32,
    h: f32,
}
impl<'a, 'p> Flow<'_, 'a, 'p> {
    fn add(&mut self, w: f32, f: impl FnOnce(&mut Ui<'a, 'p>, Rect)) {
        let r = rect(self.x, 0.0, w, self.h);
        if let Some(ui) = &mut self.ui {
            f(ui, r);
        }
        self.x += w;
    }
    fn gap(&mut self, w: f32) {
        self.x += w;
    }
    fn text(&mut self, s: &str, size: f32, weight: u16, col: Color) {
        self.sized(s, s, size, weight, col);
    }
    /// Text in the space `like` would take, so that the island does not twitch with every digit.
    fn sized(&mut self, s: &str, like: &str, size: f32, weight: u16, col: Color) {
        let w = self.sh.measure(s, size, weight, None).0.max(self.sh.measure(like, size, weight, None).0).ceil() + 1.0;
        self.add(w, |ui, r| ui.text(s, r, size, weight, col));
    }
    fn icon(&mut self, glyph: char, size: f32, col: Color) {
        self.add(size + 2.0, |ui, r| ui.p.icon(glyph, r, size, col));
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, i: Island) -> (f32, f32) {
    let h = if i == Island::Pill { pill_height(st) } else { height(i) };
    let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, h };
    island(&mut f, st, ctx, i);
    (f.x.ceil(), h)
}
/// How tall an island is at rest. The apps are next to the pill, and as tall.
pub fn height(i: Island) -> f32 {
    match i {
        Island::Pill | Island::Apps => PILL_H,
        _ => H,
    }
}
pub fn pill_height(st: &State) -> f32 {
    match st.pill() {
        Pill::Toast => 62.0,
        _ => PILL_H,
    }
}
pub fn draw(ui: &mut Ui, i: Island) {
    let (st, ctx, c, h) = (ui.st, ui.ctx, ui.c, ui.p.area().h);
    let sh = ui.p.shared();
    if let Some(whole) = whole(st, i) {
        let mut a = ui.p.area();
        if i == Island::Pill {
            a.cut_left(lead_width(st, sh));
        }
        let s = ui.spot(a, &whole.0, a.h / 2.0, whole.1);
        s.alt = Act::Open(What::Menu(Menu::Bar));
        s.detail = detail(st, i);
        s.take = st.shot.map(|s| s.id).filter(|_| i == Island::Pill && st.pill() == Pill::Shot);
        // Without words on it, it says them when pointed at.
        s.tip = match i {
            Island::Ai if st.cfg.ai.detail == Detail::Rings => Some(s.detail.clone()),
            Island::ShowDesktop => Some(s.label.clone()),
            _ => None,
        };
    }
    island(&mut Flow { ui: Some(ui), sh, c, x: 0.0, h }, st, ctx, i);
}

/// What an island says, in words.
fn detail(st: &State, i: Island) -> String {
    let s = &st.stats;
    match i {
        Island::Memory if s.mem_total > 0 => format!("{}, {}", percent(s.mem_used as f32 / s.mem_total as f32), bytes(s.mem_used)),
        Island::Gpu => s.gpu.as_ref().map_or(String::new(), |g| format!("{}, {} / {}", percent(g.load), bytes(g.used), bytes(g.total))),
        Island::Disk => s.disks.first().map_or(String::new(), |d| match st.cfg.bar.disk {
            DiskShows::Free => format!("{}: {}", d.letter, tr("{} free").replace("{}", &bytes(d.free))),
            DiskShows::Activity => format!("{}: {}", d.letter, tr("{} active").replace("{}", &percent(d.busy))),
        }),
        Island::Network => format!("{} {}, {} {}", tr("Download"), speed(s.down), tr("Upload"), speed(s.up)),
        Island::Ai => {
            let all: Vec<_> = on_bar(st).map(|(p, w)| format!("{} {}", p.name, percent(st.cfg.ai.shown(w.used / 100.0)))).collect();
            let what = if st.cfg.ai.count == Count::Left && !all.is_empty() { format!("{} ", tr("Left:")) } else { String::new() };
            what + &all.join(", ")
        }
        Island::ScreenTime => span(st.screen.total(Date::of(st.now))),
        _ => String::new(),
    }
}

/// Islands that are one big button: what they are called and what they open.
fn whole(st: &State, i: Island) -> Option<(String, Act)> {
    let w = |s: &'static str| Some((tr(s).to_string(), Act::Toggle(What::Widget(i))));
    match i {
        Island::Pill => Some(match st.pill() {
            // Start and the time have places of their own.
            Pill::Idle => return None,
            Pill::Toast => {
                let t = st.toast.as_ref()?;
                (
                    format!("{}: {}. {}", t.note.app, t.note.title, t.note.body),
                    match &t.to {
                        To::Sender => Act::NoteOpen(t.note.id),
                        To::Thread(id) => Act::Agent(id.clone()),
                        To::Update => Act::Open(What::Update),
                    },
                )
            }
            Pill::Agents => match st.busy_agents()[..] {
                [a] => (format!("{}: {}", a.title, doing(a.phase)), Act::Agent(a.id.clone())),
                _ => ("T3 Code".into(), st.t3().map_or(Act::Home(Front::Notes), |a| Act::App(a.id.clone()))),
            },
            Pill::Shot => (tr("Screenshot").into(), Act::Open(What::Shot)),
            Pill::Code => (format!("{}: {}", tr("Copy"), st.code.as_ref()?.digits), Act::CopyCode),
            _ => (tr("Home").to_string(), Act::Home(Front::Day)),
        }),
        Island::Gpu => w("Graphics card"),
        Island::Disk => w("Disks"),
        Island::Network => w("Network"),
        Island::Ai => w("AI limits"),
        Island::Github => w("GitHub"),
        Island::ScreenTime => w("Screen time"),
        Island::Wallpaper => w("Wallpaper"),
        Island::ShowDesktop => Some((super::settings::island_name(i).into(), Act::ShowDesktop)),
        // Their parts have places of their own.
        Island::Status | Island::Apps | Island::Tray | Island::Cpu | Island::Memory => None,
    }
}

/// The AI accounts on the bar, each with the limit that stands for it.
fn on_bar(st: &State) -> impl Iterator<Item = (&smooth_core::usage::Plan, smooth_core::usage::Window)> {
    let seats = smooth_core::usage::seats(&st.cfg.ai, &st.accounts);
    st.accounts.iter().zip(seats).filter(|x| x.1 == smooth_core::config::Seat::Bar).filter_map(|(p, _)| Some((p, p.main(st.cfg.ai.number, utc(st))?)))
}

pub fn percent(v: f32) -> String {
    smooth_core::i18n::percent((v.clamp(0.0, 1.0) * 100.0).round() as u32)
}
pub fn load_color(c: &Palette, v: f32) -> Color {
    if v > 0.92 {
        c.bad
    } else if v > 0.8 {
        c.warn
    } else {
        c.accent
    }
}
/// The empty part next to it. That is all there is to see of a limit with nothing left, so it has to say so.
pub fn load_track(c: &Palette, v: f32) -> Color {
    if v > 0.8 {
        load_color(c, v).alpha(0.3)
    } else {
        c.track
    }
}
/// How far a limit is used, in words.
pub fn limit(ai: &Ai, used: f32) -> String {
    let p = percent(ai.shown(used / 100.0));
    match ai.count {
        Count::Left => tr("{} left").replace("{}", &p),
        Count::Used => p,
    }
}
pub fn speed(v: f64) -> String {
    format!("{}{}", bytes(v as u64), tr("/s"))
}

/// A load: its name, how much, and how it has been lately.
fn busy(f: &mut Flow, name: &str, v: f32, lately: &std::collections::VecDeque<f32>) {
    let c = f.c;
    f.text(name, 11.5, 600, c.dim);
    f.gap(7.0);
    f.sized(&percent(v), "88%", 13.0, 600, c.text);
    f.gap(6.0);
    f.add(44.0, |ui, r| {
        let mut h: Vec<f32> = lately.iter().copied().collect();
        while h.len() < 30 {
            h.insert(0, 0.0);
        }
        ui.p.chart(rect(r.x, 11.0, r.w, r.h - 22.0), &h[h.len() - 30..], 1.6, load_color(&c, v), true);
    });
}
/// How full a memory is.
fn filled(f: &mut Flow, v: f32, used: u64, total: u64) {
    let c = f.c;
    gauge(f, v, g::MEMORY);
    f.gap(8.0);
    f.sized(&percent(v), "88%", 13.0, 600, c.text);
    f.gap(6.0);
    f.sized(&bytes(used), &bytes(total), 12.5, 400, c.dim);
}
fn divide(f: &mut Flow) {
    f.gap(10.0);
    f.add(1.0, |ui, r| ui.p.fill(r.center(1.0, 18.0), 0.0, ui.c.line));
    f.gap(10.0);
}
/// A part of an island with a panel of its own.
fn part(f: &mut Flow, label: &str, detail: String, opens: Island, draw: impl FnOnce(&mut Flow)) {
    let from = f.x;
    draw(f);
    let r = rect(from - 6.0, 4.0, f.x - from + 12.0, f.h - 8.0);
    if let Some(ui) = &mut f.ui {
        let s = ui.spot(r, label, 16.0, Act::Toggle(What::Widget(opens)));
        s.alt = Act::Open(What::Menu(Menu::Bar));
        s.detail = detail;
    }
}

fn gauge(f: &mut Flow, v: f32, glyph: char) {
    let c = f.c;
    f.add(24.0, |ui, r| {
        ui.p.ring(r.cx(), r.cy(), 11.0, 2.4, v, load_color(&c, v), c.track);
        ui.p.icon(glyph, r, 10.0, c.dim);
    });
}

pub fn sky_glyph(s: Sky, day: bool) -> &'static str {
    match s {
        Sky::Clear if day => "☀️",
        Sky::Clear => "🌙",
        Sky::Partly if day => "⛅",
        Sky::Partly | Sky::Cloudy => "☁️",
        Sky::Fog => "🌫️",
        Sky::Rain => "🌧️",
        Sky::Snow => "🌨️",
        Sky::Storm => "⛈️",
    }
}
pub fn degrees(st: &State, t: f32) -> String {
    let t = if st.cfg.weather.units == smooth_core::config::Units::Fahrenheit { t * 1.8 + 32.0 } else { t };
    format!("{}°", t.round() as i32)
}
pub fn net_glyph(st: &State) -> char {
    let n = &st.net;
    if n.name.is_empty() {
        g::OFFLINE
    } else if n.wireless {
        g::WIFI[n.bars.min(4) as usize]
    } else {
        g::ETHERNET
    }
}
pub fn volume_glyph(st: &State) -> char {
    let s = &st.sound;
    match (s.volume * 100.0) as u32 {
        _ if s.muted => g::MUTE,
        0 => g::VOLUME[0],
        1..=33 => g::VOLUME[1],
        34..=66 => g::VOLUME[2],
        _ => g::VOLUME[3],
    }
}
pub fn battery_glyph(b: &smooth_platform::power::Battery) -> char {
    let i = (b.percent as usize + 5) / 10;
    if b.plugged {
        g::CHARGING[i.min(10)]
    } else {
        g::BATTERY[i.min(10)]
    }
}

/// The notification icons in the panel above the bar, and those on it. One that is being carried is where it would go.
pub fn tray_rows(st: &State, monitor: isize) -> (Vec<usize>, Vec<usize>) {
    use smooth_core::tray;
    let there: Vec<usize> = (0..st.tray.len()).filter(|i| st.tray[*i].available()).collect();
    let keys: Vec<String> = there.iter().map(|i| st.tray[*i].pin_key.clone()).collect();
    let own = st.tray_on(monitor);
    let mut rows = tray::split(&keys, &own.pins, &own.order, own.all);
    if let Some((d, i)) = st.tray_drag_on(monitor).and_then(|d| Some((d, keys.iter().position(|k| *k == d.key)?))) {
        rows = tray::carry(rows, i, d.to_bar, d.at);
    }
    let real = |v: Vec<usize>| v.into_iter().map(|i| there[i]).collect();
    (real(rows.0), real(rows.1))
}
/// The notification icons on the bar, and how many wait in the panel.
pub fn tray_on_bar(st: &State, monitor: isize) -> (Vec<usize>, usize) {
    let (loose, pinned) = tray_rows(st, monitor);
    (pinned, loose.len())
}

/// The notification icons, at the beginning of the status, and a line behind them.
fn tray(f: &mut Flow, st: &State, ctx: Ctx) {
    let (pins, away) = tray_on_bar(st, ctx.monitor);
    let drag = st.tray_drag_on(ctx.monitor);
    // While the panel is open, the arrow is what closes it.
    let open = st.tray_open == Some(ctx.monitor);
    if pins.is_empty() && away == 0 && !open {
        return;
    }
    let slots = ((ctx.w * 0.25 / 32.0) as usize).max(2);
    let visible = if pins.len() > slots { slots - 1 } else { pins.len() };
    let mut shown = pins[..visible].to_vec();
    if let Some(i) = pins[visible..].iter().find(|i| drag.is_some_and(|d| d.key == st.tray[**i].pin_key)) {
        // Whatever there is no room for, the one in the hand can be seen.
        shown.pop();
        shown.push(*i);
    }
    // As far from the next one as the icons are from each other.
    // One that is being dragged needs it to be put away.
    let arrow = away > 0 || open || drag.is_some();
    f.gap(if arrow { 6.0 } else { 5.0 });
    if arrow {
        f.add(32.0, |ui, r| {
            let label = if open { tr("Close") } else { tr("More icons") };
            let q = r.center(28.0, 30.0);
            if drag.is_some_and(|d| d.away) {
                ui.p.fill(q, 11.0, ui.c.accent.alpha(0.45));
            }
            // It points where the panel opens.
            ui.p.icon(if (st.cfg.bar.edge == Edge::Bottom) != open { g::UP } else { g::DOWN }, q, 11.0, ui.c.dim);
            let s = ui.spot(q, label, 11.0, Act::Toggle(What::Quick(Quick::Icons)));
            s.alt = Act::Open(What::Menu(Menu::Bar));
            s.tip = Some(if open { label.into() } else { format!("{label}: {away}") });
        });
    }
    for i in shown {
        f.add(32.0, |ui, r| super::quick::tray_icon(ui, i, r.center(32.0, 32.0)));
    }
    if visible < pins.len() {
        f.add(36.0, |ui, r| {
            let q = r.center(36.0, 32.0);
            ui.center(&format!("+{}", pins.len() - visible), q, 12.0, 600, ui.c.dim);
            ui.spot(q, tr("In the background"), 11.0, Act::Toggle(What::Quick(Quick::Icons)));
        });
    }
    f.gap(5.0);
    f.add(1.0, |ui, r| ui.p.fill(r.center(1.0, 18.0), 0.0, ui.c.line));
}

/// Does the wheel change the volume there, `x` along that island? On the one with the music, but not over the notification icons.
pub fn turns_volume(st: &State, sh: &Shared, ctx: Ctx, i: Island, x: f32) -> bool {
    let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, h: H };
    tray(&mut f, st, ctx);
    i == Island::Status && x >= f.x
}

/// What is playing, between the notification icons and the network, and a line behind it. The player is in the same panel
/// as they are.
fn music(f: &mut Flow, st: &State, ctx: Ctx) {
    let (c, Some(t)) = (f.c, st.music()) else { return };
    let from = f.x + 5.0;
    f.gap(11.0);
    f.add(28.0, |ui, r| {
        let r = r.center(28.0, 28.0);
        match &st.cover {
            Some(k) => ui.p.image(&k.1, r, 8.0, 1.0),
            None => ui.picture(&IconRef::App(t.app.clone()), r),
        }
    });
    f.gap(9.0);
    let w = f.sh.measure(&t.title, 12.5, 600, None).0.max(f.sh.measure(&t.artist, 11.0, 400, None).0).ceil() + 2.0;
    // On a narrow screen the apps need the room more.
    let most = (ctx.w * 0.075).clamp(84.0, 150.0).round();
    f.add(w.clamp(60.0, most), |ui, r| {
        let full = ui.p.measure(&t.title, 12.5, 600);
        let (title, artist) = if t.artist.is_empty() { (r, None) } else { (rect(r.x, 4.0, r.w, 17.0), Some(rect(r.x, 20.0, r.w, 15.0))) };
        let style = Ui::style(12.5, 600, c.text, Align::Left);
        if full > r.w && st.cfg.look.marquee && st.look.animations {
            ui.out.marquee = Some((title, t.title.clone(), style));
        } else {
            ui.p.text(&t.title, title, style);
        }
        if let Some(a) = artist {
            ui.text(&t.artist, a, 11.0, 400, c.dim);
        }
    });
    f.gap(11.0);
    f.add(26.0, |ui, r| ui.out.wave = Some((r.center(26.0, 18.0), music_color(st))));
    f.gap(8.0);
    let r = rect(from, 4.0, f.x - from, f.h - 8.0);
    if let Some(ui) = &mut f.ui {
        let s = ui.spot(r, tr("Music"), 14.0, Act::Toggle(What::Quick(Quick::Main)));
        s.alt = Act::Open(What::Menu(Menu::Bar));
        s.detail = if t.artist.is_empty() { t.title.clone() } else { format!("{} – {}", t.title, t.artist) };
    }
    f.gap(5.0);
    f.add(1.0, |ui, r| ui.p.fill(r.center(1.0, 18.0), 0.0, ui.c.line));
}

/// How loud it is, next to the music, for a moment after that was changed. Without music it is in the same place.
fn volume(f: &mut Flow, st: &State, ctx: Ctx) {
    let (c, from) = (f.c, f.x);
    let v = if st.sound.muted { 0.0 } else { st.sound.volume };
    f.gap(12.0);
    f.icon(volume_glyph(st), 16.0, c.text);
    f.gap(10.0);
    f.add((ctx.w * 0.06).clamp(70.0, 120.0).round(), |ui, r| {
        let b = rect(r.x, r.cy() - 3.0, r.w, 6.0);
        ui.p.fill(b, 3.0, c.track);
        ui.p.fill(rect(b.x, b.y, (b.w * v).max(if v > 0.0 { 6.0 } else { 0.0 }), b.h), 3.0, c.accent);
    });
    f.gap(10.0);
    f.sized(&percent(v), "100%", 13.0, 600, c.text);
    f.gap(11.0);
    let r = rect(from + 2.0, 4.0, f.x - from - 4.0, f.h - 8.0);
    if let Some(ui) = &mut f.ui {
        let s = ui.spot(r, tr("Volume"), 14.0, Act::Toggle(What::Quick(Quick::Main)));
        s.alt = Act::Open(What::Menu(Menu::Bar));
        s.detail = percent(v);
    }
    f.add(1.0, |ui, r| ui.p.fill(r.center(1.0, 18.0), 0.0, ui.c.line));
}

fn island(f: &mut Flow, st: &State, ctx: Ctx, i: Island) {
    let c = f.c;
    let day = Date::of(st.now);
    match i {
        Island::Pill => return pill(f, st),
        Island::Apps => return apps(f, st, ctx),
        Island::ShowDesktop => return f.add(H, |ui, r| ui.p.icon(g::SCREEN, r, 18.0, c.text)),
        Island::Status => {
            tray(f, st, ctx);
            music(f, st, ctx);
            if st.loud() {
                volume(f, st, ctx);
            }
            f.gap(6.0);
            let from = f.x;
            f.gap(9.0);
            if !st.in_use.microphone.is_empty() {
                f.icon(g::MIC, 13.0, c.warn);
                f.gap(7.0);
            }
            if !st.in_use.camera.is_empty() {
                f.icon(g::CAMERA, 13.0, c.good);
                f.gap(7.0);
            }
            f.icon(net_glyph(st), 15.0, if st.net.online { c.text } else { c.dim });
            f.gap(8.0);
            f.icon(volume_glyph(st), 15.0, if st.sound.muted { c.dim } else { c.text });
            if let Some(b) = &st.battery {
                f.gap(8.0);
                f.icon(battery_glyph(b), 17.0, if b.percent <= 10 && !b.plugged { c.bad } else { c.text });
                f.gap(3.0);
                f.sized(&smooth_core::i18n::percent(b.percent), "88%", 12.5, 400, c.dim);
            }
            f.gap(9.0);
            let r = rect(from, 4.0, f.x - from, f.h - 8.0);
            if let Some(ui) = &mut f.ui {
                let s = ui.spot(r, tr("Quick settings"), 16.0, Act::Toggle(What::Quick(Quick::Main)));
                s.alt = Act::Open(What::Menu(Menu::Bar));
                s.detail = format!("{}, {}", if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name }, percent(st.sound.volume));
            }
            f.gap(6.0);
            return;
        }
        _ => {}
    }
    f.gap(10.0);
    match i {
        Island::Cpu => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            part(f, tr("Processor"), percent(s.cpu), Island::Cpu, |f| busy(f, "CPU", s.cpu, &st.cpu));
            divide(f);
            part(f, tr("Memory"), detail(st, Island::Memory), Island::Memory, |f| filled(f, v, s.mem_used, s.mem_total));
        }
        Island::Gpu => {
            let Some(g) = &st.stats.gpu else { return };
            busy(f, "GPU", g.load, &st.gpu);
            divide(f);
            filled(f, g.used as f32 / g.total.max(1) as f32, g.used, g.total);
        }
        Island::Disk => {
            let d = st.stats.disks.first().cloned().unwrap_or_default();
            match st.cfg.bar.disk {
                DiskShows::Free => {
                    let v = if d.total > 0 { 1.0 - d.free as f32 / d.total as f32 } else { 0.0 };
                    gauge(f, v, g::DISK);
                    f.gap(8.0);
                    f.text(&bytes(d.free), 13.0, 600, c.text);
                    f.gap(5.0);
                    f.text(tr("free"), 12.5, 400, c.dim);
                }
                DiskShows::Activity => {
                    gauge(f, d.busy, g::DISK);
                    f.gap(8.0);
                    f.sized(&percent(d.busy), "88%", 13.0, 600, c.text);
                }
            }
        }
        Island::Network => {
            for (glyph, v) in [('↓', st.stats.down), ('↑', st.stats.up)] {
                f.text(&glyph.to_string(), 13.0, 600, c.accent);
                f.gap(4.0);
                f.sized(&speed(v), "88.8 MB/s", 12.5, 400, c.text);
                f.gap(if glyph == '↓' { 8.0 } else { 0.0 });
            }
        }
        Island::Ai => {
            let mut any = false;
            let cfg = &st.cfg.ai;
            if cfg.detail == Detail::Rings && on_bar(st).next().is_some() {
                // One small thing, quiet until a limit is nearly used up. The rest is a click away.
                f.x = (f.h - 24.0) / 2.0;
                f.add(24.0, |ui, r| {
                    for (i, (_, w)) in on_bar(st).take(3).enumerate() {
                        let v = w.used / 100.0;
                        ui.p.ring(r.cx(), r.cy(), 10.6 - 3.7 * i as f32, 2.3, cfg.shown(v), if v > 0.8 { load_color(&c, v) } else { c.dim }, load_track(&c, v));
                    }
                });
                f.x += (f.h - 24.0) / 2.0;
                return;
            }
            for (p, w) in on_bar(st) {
                let v = w.used / 100.0;
                let shown = cfg.shown(v);
                f.gap(if any { 12.0 } else { 0.0 });
                any = true;
                f.add(20.0, |ui, r| ui.p.ring(r.cx(), r.cy(), 8.5, 3.0, shown, load_color(&c, v), load_track(&c, v)));
                f.gap(7.0);
                if cfg.detail == Detail::Names {
                    f.text(&p.name, 12.5, 400, c.dim);
                    f.gap(5.0);
                }
                f.sized(&percent(shown), "88%", 13.0, 600, c.text);
            }
            if !any {
                f.icon(g::BOLT, 14.0, c.dim);
                f.gap(7.0);
                f.text(tr("AI limits"), 12.5, 400, c.dim);
            }
        }
        Island::Github => {
            let today = st.github.iter().find(|d| d.0 == day).map_or(0, |d| d.2);
            f.icon(g::CODE, 14.0, c.dim);
            f.gap(8.0);
            f.text(&today.to_string(), 13.0, 600, c.text);
            f.gap(5.0);
            f.text(tr("today"), 12.5, 400, c.dim);
            f.gap(9.0);
            for i in (0..7).rev() {
                let level = st.github.iter().find(|d| d.0 == day.add(-i)).map_or(0, |d| d.1);
                f.add(10.0, |ui, r| ui.p.fill(r.center(10.0, 10.0), 3.0, level_color(&c, level)));
                f.gap(if i > 0 { 3.0 } else { 0.0 });
            }
        }
        Island::ScreenTime => {
            for (id, _) in st.screen.top(day, 3) {
                f.add(20.0, |ui, r| ui.picture(&IconRef::App(id), r.center(20.0, 20.0)));
                f.gap(3.0);
            }
            f.gap(5.0);
            f.text(&span(st.screen.total(day)), 13.0, 600, c.text);
        }
        Island::Wallpaper => {
            f.x = 5.0;
            f.add(74.0, |ui, r| {
                let r = r.inset(0.0, 5.0);
                match &st.wallpaper {
                    Some(b) => ui.p.image(b, r, r.h / 2.0, 1.0),
                    None => ui.p.fill(r, r.h / 2.0, c.track),
                }
            });
            f.gap(5.0);
            return;
        }
        _ => {}
    }
    f.gap(14.0);
}

/// Seconds since 1970 in UTC; the state keeps local time.
pub fn utc(_: &State) -> i64 {
    smooth_platform::util::now()
}
pub fn level_color(c: &Palette, level: u8) -> Color {
    match level {
        0 => c.track,
        n => c.accent.alpha([0.35, 0.55, 0.78, 1.0][(n as usize - 1).min(3)]),
    }
}

/// The button of an app, with its picture and a dot for its windows.
fn app(f: &mut Flow, st: &State, t: &Task) {
    let icon = st.cfg.bar.icon_size;
    f.add(SLOT, |ui, r| {
        let name = st.app_name(&t.id);
        lies_here(ui, r, &t.id);
        let open = if t.windows.is_empty() { String::new() } else { format!(", {}", plural(t.windows.len() as u64, "window", "windows")) };
        let s = ui.spot(r.center(38.0, 38.0), &format!("{name}{open}"), 11.0, Act::App(t.id.clone()));
        s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
        s.tip = Some(name);
        s.drag = Some(t.id.clone());
        s.pic = s.drag.clone();
        let icon = rect(r.cx() - icon / 2.0, r.cy() - icon / 2.0 - 1.0, icon, icon);
        ui.out.sprites.push(Sprite { key: t.id.clone(), r: icon, draw: picture_of(ui, &t.id), magnify: true, holds: vec![] });
        dot(ui, r, &t.id, std::slice::from_ref(t));
    });
}
fn picture_of(ui: &Ui, id: &str) -> Drawn {
    let key = ui.st.cfg.bar.icons.get(id).map_or(id, |k| k.as_str());
    match ui.st.icon(key) {
        Some(b) => Drawn::Icon(b, 1.0),
        None => Drawn::Letter(ui.st.app_name(id)),
    }
}
/// Letting go of the dragged app here puts it into this folder, or makes one.
fn lies_here(ui: &mut Ui, r: Rect, id: &str) {
    if ui.st.onto.as_deref() == Some(id) {
        ui.p.fill(r.center(42.0, 42.0), 13.0, ui.c.accent.alpha(0.3));
        ui.p.stroke(r.center(42.0, 42.0), 13.0, 1.5, ui.c.accent);
    }
}
fn dot(ui: &mut Ui, r: Rect, id: &str, tasks: &[Task]) {
    let (st, c) = (ui.st, ui.c);
    let n: usize = tasks.iter().map(|t| t.windows.len()).sum();
    if n == 0 {
        return;
    }
    let on = tasks.iter().any(|t| t.windows.contains(&st.active));
    if on {
        ui.out.in_use = Some(r);
    }
    let w = if on {
        16.0
    } else if n > 1 {
        9.0
    } else {
        4.0
    };
    let col = if tasks.iter().any(|t| st.alert(t)) {
        c.warn
    } else if on {
        c.accent
    } else {
        c.faint
    };
    ui.out.sprites.push(Sprite { key: format!("dot:{id}"), r: rect(r.cx() - w / 2.0, r.bottom() - 7.0, w, 3.4), draw: Drawn::Dot(col), magnify: false, holds: vec![] });
}
pub fn folder_name(st: &State, id: &str, monitor: isize) -> String {
    st.in_folder(id, monitor).iter().map(|t| st.app_name(&t.id)).collect::<Vec<_>>().join(", ")
}
fn apps(f: &mut Flow, st: &State, ctx: Ctx) {
    let c = f.c;
    f.gap(ENDS);
    let row = st.row_on(ctx.monitor);
    let n = row.len().min(ctx.apps);
    let lines = smooth_core::groups::lines(&row, &st.cfg.bar.app_folders);
    for (cell, line) in row[..n].iter().zip(lines) {
        if line {
            f.add(LINE, |ui, r| ui.p.fill(r.center(1.0, 20.0), 0.0, ui.c.line.alpha((ui.c.line.a * 1.8).min(1.0))));
        }
        let (id, tasks) = match cell {
            Cell::App(t) => {
                app(f, st, t);
                continue;
            }
            Cell::Folder(id, tasks) => (id, tasks),
        };
        f.add(SLOT, |ui, r| {
            let name = folder_name(st, id, ctx.monitor);
            lies_here(ui, r, id);
            let s = ui.spot(r.center(38.0, 38.0), &format!("{}: {name}", tr("Folder")), 11.0, Act::AppFolder(id.clone()));
            s.alt = Act::Open(What::Menu(Menu::AppFolder(id.clone())));
            s.tip = Some(name);
            s.drag = Some(id.clone());
            s.pic = s.drag.clone();
            let size = st.cfg.bar.icon_size + 4.0;
            let draw = Drawn::Folder(tasks.iter().take(4).map(|t| picture_of(ui, &t.id)).collect());
            let holds = tasks.iter().map(|t| t.id.clone()).collect();
            ui.out.sprites.push(Sprite { key: id.clone(), r: rect(r.cx() - size / 2.0, r.cy() - size / 2.0 - 1.0, size, size), draw, magnify: true, holds });
            dot(ui, r, id, tasks);
        });
    }
    if n < row.len() {
        f.add(SLOT, |ui, r| {
            let alert = row[n..].iter().flat_map(|c| c.tasks()).any(|t| st.alert(t));
            ui.p.icon(g::MORE, r, 16.0, if alert { c.warn } else { c.dim });
            ui.spot(r.center(36.0, 32.0), tr("More apps"), 11.0, Act::Toggle(What::Widget(Island::Apps)));
        });
    }
    f.gap(ENDS);
}
/// The bar while a folder is open: nothing but what is in it.
fn inside(f: &mut Flow, st: &State, ctx: Ctx, id: &str) {
    f.gap(ENDS);
    for t in st.in_folder(id, ctx.monitor) {
        app(f, st, &t);
    }
    f.gap(ENDS);
}
pub fn folder_size(st: &State, sh: &Shared, ctx: Ctx, id: &str) -> (f32, f32) {
    let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, h: PILL_H };
    inside(&mut f, st, ctx, id);
    (f.x.ceil(), PILL_H)
}
pub fn folder(ui: &mut Ui, id: &str) {
    let (st, ctx, c, h, sh) = (ui.st, ui.ctx, ui.c, ui.p.area().h, ui.p.shared());
    inside(&mut Flow { ui: Some(ui), sh, c, x: 0.0, h }, st, ctx, id);
}

/// What an agent is up to.
pub fn doing(p: Phase) -> &'static str {
    match p {
        Phase::Question => tr("Waiting for your answer"),
        Phase::Approval => tr("Waiting for your permission"),
        Phase::Failed => tr("Stopped by an error"),
        Phase::Done => tr("Finished"),
        Phase::Working | Phase::Idle => tr("At work"),
    }
}
pub fn greeting(st: &State) -> String {
    let hello = match minutes(st.now) / 60 {
        5..=11 => tr("Good morning"),
        12..=17 => tr("Good afternoon"),
        18..=22 => tr("Good evening"),
        _ => tr("Good night"),
    };
    let name = if st.cfg.general.name.is_empty() { st.user.split(' ').next().unwrap_or("") } else { &st.cfg.general.name };
    if name.is_empty() {
        hello.into()
    } else {
        format!("{hello}, {name}")
    }
}
/// The colour of the album cover, if that is wanted and there is one.
pub fn music_color(st: &State) -> Color {
    st.cover.as_ref().and_then(|c| c.2).filter(|_| st.cfg.look.album_colour).unwrap_or(st.pal.accent)
}

/// Where the picture of a screenshot sits in the pill.
pub fn shot_place(st: &State) -> Option<Rect> {
    let p = st.stash.get(st.shot?.id)?.picture?;
    let w = (SHOT_H * p.w as f32 / p.h.max(1) as f32).clamp(SHOT_H, 64.0).round();
    Some(rect(SHOT_GAP, (PILL_H - SHOT_H) / 2.0, w, SHOT_H))
}

/// The button for Start, at the beginning of the pill.
fn start(f: &mut Flow, st: &State) {
    let icon = st.cfg.bar.icon_size;
    f.gap(5.0);
    f.add(START_SLOT, |ui, r| {
        let a = r.center(36.0, 32.0);
        // The glass that magnifies lies over the apps only.
        ui.out.sprites.push(Sprite { key: START.into(), r: a.center(icon, icon), draw: Drawn::Mark, magnify: false, holds: vec![] });
        let s = ui.spot(a, tr("Start"), 11.0, Act::Toggle(What::Start));
        s.alt = Act::Open(What::Menu(Menu::Power));
        s.pic = Some(START.into());
    });
}
/// What the pill always shows: the button for Start, the time, the weather, and how many notifications there are.
fn lead(f: &mut Flow, st: &State) {
    let (c, day) = (f.c, Date::of(st.now));
    start(f, st);
    let from = f.x;
    f.gap(8.0);
    f.text(&format!("{} {}", weekday_short(day.weekday()), day.d), 13.0, 400, c.dim);
    f.gap(7.0);
    f.sized(&st.clock(minutes(st.now)), &st.clock(20 * 60), 13.5, 600, c.text);
    f.gap(10.0);
    let r = rect(from, 5.0, f.x - from, f.h - 10.0);
    if let Some(ui) = &mut f.ui {
        let s = ui.spot(r, tr("Home"), 14.0, Act::Home(Front::Day));
        s.alt = Act::Open(What::Menu(Menu::Bar));
        s.detail = smooth_core::i18n::long_date(day) + ", " + &st.clock(minutes(st.now));
    }
    if let Some(w) = &st.weather {
        let from = f.x;
        f.gap(8.0);
        f.text(sky_glyph(w.sky, w.day), 14.0, 400, c.text);
        f.gap(5.0);
        f.text(&degrees(st, w.temp), 13.0, 600, c.text);
        f.gap(8.0);
        let r = rect(from, 5.0, f.x - from, f.h - 10.0);
        if let Some(ui) = &mut f.ui {
            let s = ui.spot(r, tr("Weather"), 14.0, Act::Home(Front::Weather));
            s.alt = Act::Open(What::Menu(Menu::Bar));
            s.detail = degrees(st, w.temp);
        }
    }
    if st.cfg.home.notifications {
        // The panel opens with them. Quiet while there are none.
        let n = st.unread();
        let from = f.x;
        f.gap(8.0);
        let quiet = st.do_not_disturb();
        f.icon(if quiet { g::BELL_OFF } else { g::BELL }, 14.0, if n > 0 && !quiet { c.text } else { c.faint });
        if n > 0 {
            f.gap(5.0);
            f.text(&if n > 99 { "99+".into() } else { n.to_string() }, 12.5, 600, if quiet { c.dim } else { c.accent });
        }
        f.gap(8.0);
        let r = rect(from, 5.0, f.x - from, f.h - 10.0);
        if let Some(ui) = &mut f.ui {
            let s = ui.spot(r, tr("Notifications"), 14.0, Act::Home(Front::Notes));
            s.alt = Act::Open(What::Menu(Menu::Bar));
            s.detail = if quiet { format!("{n}, {}", tr("Do not disturb")) } else { n.to_string() };
        }
    }
    f.gap(6.0);
    let (x, h) = (f.x, f.h);
    if let Some(ui) = f.ui.as_mut().filter(|ui| super::hub::fits(st, ui.ctx)) {
        // They open the same panel, so they are one button. Which part was meant only decides what the panel begins with.
        let whole = rect(4.0, 4.0, x - 8.0, h - 8.0);
        let mut parts: Vec<_> = ui.out.spots.iter_mut().filter(|s| s.r.right() <= x).collect();
        parts.sort_by(|a, b| a.r.x.total_cmp(&b.r.x));
        let edges: Vec<f32> = parts.windows(2).map(|w| (w[0].r.right() + w[1].r.x) / 2.0).collect();
        for (i, s) in parts.into_iter().enumerate() {
            (s.lit, s.glow) = (Some(whole), Some(whole.h / 2.0));
            // Without gaps: what lights up as one answers everywhere.
            let from = if i == 0 { 0.0 } else { edges[i - 1] };
            s.r = rect(from, 0.0, edges.get(i).copied().unwrap_or(x) - from, h);
        }
    }
}
/// How wide that is. What the pill has to say comes after it.
pub fn lead_width(st: &State, sh: &Shared) -> f32 {
    let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, h: PILL_H };
    lead(&mut f, st);
    f.x + if st.pill() == Pill::Idle { 0.0 } else { 1.0 }
}

fn pill(f: &mut Flow, st: &State) {
    let c = f.c;
    lead(f, st);
    if st.pill() != Pill::Idle {
        f.add(1.0, |ui, r| ui.p.fill(r.center(1.0, 20.0), 0.0, ui.c.line));
    }
    match st.pill() {
        Pill::Idle => {}
        Pill::Agents => {
            let list = st.busy_agents();
            let Some(a) = list.first() else { return };
            let waits = a.phase.waits();
            f.gap(11.0);
            f.add(26.0, |ui, r| match st.t3() {
                Some(a) => ui.picture(&IconRef::App(a.id.clone()), r.center(26.0, 26.0)),
                None => ui.p.icon(g::CODE, r, 16.0, c.dim),
            });
            f.gap(10.0);
            let n = list.len() as u64;
            let title = match n {
                1 => a.title.clone(),
                _ if waits => plural(n, "agent waits for you", "agents wait for you"),
                _ => plural(n, "agent at work", "agents at work"),
            };
            let w = f.sh.measure(&title, 13.0, 600, None).0.ceil() + 2.0;
            f.add(w.clamp(60.0, 230.0), |ui, r| {
                if n > 1 {
                    return ui.text(&title, r, 13.0, 600, if waits { c.warn } else { c.text });
                }
                ui.text(&title, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(doing(a.phase), rect(r.x, 23.0, r.w, 16.0), 11.5, 400, if waits { c.warn } else { c.dim });
            });
            f.gap(18.0);
        }
        Pill::Timer => {
            let Some(t) = &st.timer else { return };
            let left = t.left().as_secs_f32();
            f.gap(10.0);
            f.add(28.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, left / t.total.max(1) as f32, c.accent, c.track);
                ui.p.icon(if t.focus { g::FOCUS } else { g::TIMER }, r, 11.0, c.dim);
            });
            f.gap(10.0);
            f.sized(&countdown(left.ceil() as i64), &countdown(t.total), 15.0, 600, c.text);
            f.gap(8.0);
            f.text(
                if t.paused.is_some() {
                    tr("Paused")
                } else if t.focus {
                    tr("Focus")
                } else {
                    tr("Timer")
                },
                12.5,
                400,
                c.dim,
            );
            f.gap(10.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
                ui.icon_button(r, gl, l, Act::TimerPause);
            });
            f.gap(8.0);
        }
        Pill::Toast => {
            let Some(Toast { note: n, .. }) = &st.toast else { return };
            f.gap(16.0);
            f.add(32.0, |ui, r| match smooth_core::color::Color::parse(&n.body) {
                _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, r.center(34.0, 34.0)),
                Some(picked) => ui.p.fill(r.center(30.0, 30.0), 9.0, picked),
                None if n.app == smooth_core::APP => super::welcome::mark(ui, r.center(26.0, 26.0)),
                None => ui.p.icon(g::BELL, r, 20.0, c.dim),
            });
            f.gap(13.0);
            let body = n.body.replace('\n', " · ");
            let w = f.sh.measure(&n.title, 13.5, 600, None).0.max(f.sh.measure(&body, 12.5, 400, None).0).clamp(150.0, 330.0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(if n.title.is_empty() { &n.app } else { &n.title }, rect(r.x, 11.0, r.w, 20.0), 13.5, 600, c.text);
                ui.text(if body.is_empty() { &n.app } else { &body }, rect(r.x, 31.0, r.w, 18.0), 12.5, 400, c.dim);
            });
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                ui.icon_button(r.center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
            });
            f.gap(12.0);
        }
        Pill::Shot => {
            let Some((shot, item, place)) = st.shot.and_then(|s| Some((s, st.stash.get(s.id)?, shot_place(st)?))) else { return };
            f.gap(SHOT_GAP);
            f.add(place.w, |ui, r| {
                let r = r.center(place.w, place.h);
                match item.face().and_then(|p| st.icon(&format!("{}{p}", crate::icons::BIG))) {
                    Some(b) if !shot.away => {
                        ui.p.image(&b, r, SHOT_ROUND, 1.0);
                        ui.p.stroke(r, SHOT_ROUND, 1.0, c.line);
                    }
                    // Its place, until it is there.
                    _ => ui.p.fill(r, SHOT_ROUND, c.track),
                }
            });
            f.gap(11.0);
            let (title, sub) = (tr("Screenshot"), tr("Drag it anywhere"));
            let w = f.sh.measure(title, 13.0, 600, None).0.max(f.sh.measure(sub, 11.5, 400, None).0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(title, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(sub, rect(r.x, 23.0, r.w, 16.0), 11.5, 400, c.dim);
            });
            f.gap(20.0);
        }
        Pill::Code => {
            let Some(k) = &st.code else { return };
            f.gap(18.0);
            f.icon(g::KEY, 14.0, c.dim);
            f.gap(9.0);
            f.text(&spaced(&k.digits), 16.0, 600, c.text);
            f.gap(10.0);
            f.icon(if k.copied { g::CHECK } else { g::COPY }, 14.0, if k.copied { c.good } else { c.dim });
            f.gap(18.0);
        }
        Pill::Next(start, title) => {
            let min = (start - st.now + 59) / 60;
            f.gap(16.0);
            f.icon(g::CALENDAR, 15.0, c.accent);
            f.gap(10.0);
            let w = f.sh.measure(&title, 13.0, 600, None).0.min(210.0).ceil() + 1.0;
            f.add(w, |ui, r| ui.text(&title, r, 13.0, 600, c.text));
            f.gap(8.0);
            f.text(&if min > 0 { tr("in {}").replace("{}", &format!("{min} {}", tr("min"))) } else { tr("now").to_string() }, 12.5, 400, c.dim);
            f.gap(18.0);
        }
    }
}

/// `482913` → `482 913`.
pub fn spaced(d: &str) -> String {
    let n = d.chars().count();
    if n < 5 || d.contains(['-', ' ']) {
        return d.into();
    }
    d.chars().take(n / 2).chain([' ']).chain(d.chars().skip(n / 2)).collect()
}

/// A one-time code from a notification.
pub fn code(ui: &mut Ui) {
    let Some(k) = &ui.st.code else { return };
    let c = ui.c;
    let mut a = ui.p.area().inset(22.0, 20.0);
    let mut head = a.cut_top(22.0);
    ui.icon_button(head.cut_right(24.0), g::CLOSE, tr("Close"), Act::Close);
    ui.p.icon(g::KEY, head.cut_left(18.0), 14.0, c.dim);
    head.cut_left(8.0);
    ui.text(&tr("Code from {}").replace("{}", &k.from), head, 13.0, 400, c.dim);
    a.cut_top(16.0);
    let row = a.cut_top(60.0);
    let n = k.digits.chars().count();
    let half = if n >= 5 { n / 2 } else { n };
    let (w, gap, mid) = (((row.w - 16.0) / n as f32 - 6.0).min(48.0), 6.0, 14.0);
    let total = n as f32 * w + (n as f32 - 1.0) * gap + if half < n { mid - gap } else { 0.0 };
    let mut x = row.cx() - total / 2.0;
    for (i, ch) in k.digits.chars().enumerate() {
        let r = rect(x, row.y, w, row.h);
        ui.p.fill(r, 13.0, if k.copied { c.good.alpha(0.22) } else { c.card });
        ui.center(&ch.to_string(), r, 28.0, 600, if k.copied { c.good } else { c.text });
        x += w + if i + 1 == half { mid } else { gap };
    }
    let b = a.cut_bottom(38.0);
    let (gl, l) = if k.copied { (g::CHECK, tr("Copied")) } else { (g::COPY, tr("Copy")) };
    ui.button(b, Some(gl), l, if k.copied { Kind::Normal } else { Kind::Primary }, Act::CopyCode);
}

#[cfg(test)]
mod tests {
    #[test]
    fn show_desktop_is_a_button_without_a_panel() {
        use super::*;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let st = State::new(Default::default(), look);
        assert!(matches!(whole(&st, Island::ShowDesktop), Some((_, Act::ShowDesktop))));
    }

    #[test]
    fn codes_are_split_in_half() {
        assert_eq!(super::spaced("482913"), "482 913");
        assert_eq!(super::spaced("1234"), "1234");
        assert_eq!(super::spaced("AB-12-CD"), "AB-12-CD");
    }
}
