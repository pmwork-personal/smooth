//! The pill's main panel: things kept, the day.
use super::bar::greeting;
use super::weather;
use crate::state::*;
use crate::ui::*;
use smooth_compose::Align;
use smooth_core::date::{minutes, part, Part};
use smooth_core::i18n::{capital, pair, tr, weekday_short};
use smooth_core::stash::StashKind;
use smooth_core::{rect, Rect};

pub const W: f32 = 456.0;
const PAD: f32 = 18.0;
/// Three notifications and the buttons above them.
const LIST: f32 = TOP + 3.0 * 62.0;
const TOP: f32 = 36.0;
const EVENT: f32 = 40.0;
const TIMER: f32 = 52.0;

fn tabs(st: &State) -> Vec<Tab> {
    let h = &st.cfg.home;
    [(h.notifications, Tab::Notes), (h.todo, Tab::Todo), (h.stash, Tab::Stash)].into_iter().filter(|t| t.0).map(|t| t.1).collect()
}
/// The tab on show; the chosen one may have been switched off.
fn tab(st: &State) -> Option<Tab> {
    let t = tabs(st);
    t.iter().copied().find(|x| *x == st.tab).or(t.first().copied())
}
fn weeks(st: &State) -> usize {
    if !st.month {
        return 1;
    }
    let (first, len) = st.month_of(st.day);
    let start = first.week_start(st.first_day());
    ((first.days() - start.days() + len) as usize).div_ceil(7)
}
/// Is there room for the whole month, with something above and below it?
pub fn month_fits(st: &State, ctx: Ctx) -> bool {
    ctx.h >= 670.0 + below(st) + if st.weather.is_some() { weather::LINE + 10.0 } else { 0.0 }
}
/// How tall the weather is, with the space under it. Opened it leaves something of the list and of the day.
fn sky(st: &State, ctx: Ctx) -> f32 {
    let list = tab(st).is_some();
    let room = if list { size(st, ctx).1 } else { ctx.h - 24.0 } - frame(st, weeks(st)) - 10.0;
    let others = if list { TOP + 62.0 } else { 0.0 } + if st.cfg.home.calendar { EVENT } else { 0.0 };
    match st.weather {
        None => 0.0,
        Some(_) if st.sky() => weather::opened(st, room - others) + 10.0,
        Some(_) => weather::LINE + 10.0,
    }
}
/// How tall the list is, and how many things of the day are shown under the calendar. The panel keeps its height: the
/// month and the day open over the list.
fn shape(st: &State, ctx: Ctx) -> (f32, usize) {
    let (least, most) = if st.month { (TOP + 62.0, 8) } else { (if st.sky() { TOP + 62.0 } else { LIST }, 4) };
    let list = tab(st).is_some();
    let room = if list { size(st, ctx).1 } else { ctx.h - 24.0 } - frame(st, weeks(st)) - sky(st, ctx);
    let mut events = if st.cfg.home.calendar { st.agenda(st.day).len().clamp(1, most) } else { 0 };
    while events > 1 && if list { least } else { 0.0 } + events as f32 * EVENT > room {
        events -= 1;
    }
    (if list { (room - events as f32 * EVENT).max(TOP + 62.0) } else { 0.0 }, events)
}
/// The timer at the bottom, and the space above it.
fn below(st: &State) -> f32 {
    if st.cfg.home.timer {
        TIMER + 8.0
    } else {
        0.0
    }
}
/// Everything but those two and the weather.
fn frame(st: &State, weeks: usize) -> f32 {
    let mut y = PAD + 50.0 + 12.0;
    if tab(st).is_some() {
        // A single list needs no switch above it.
        y += if tabs(st).len() > 1 { 36.0 + 10.0 } else { 0.0 } + 10.0;
    }
    if st.cfg.home.calendar {
        y += 34.0 + 22.0 + weeks as f32 * 40.0 + 8.0 + 8.0 + 40.0 + PAD - 4.0;
    }
    y + below(st)
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let h = if tab(st).is_some() {
        // Nine notifications over a week with nothing planned. The weather takes the place of one, and so does the timer.
        frame(st, 1) - below(st) + TOP + 9.0 * 62.0 + if st.cfg.home.calendar { EVENT } else { 0.0 }
    } else {
        frame(st, weeks(st)) + sky(st, ctx) + shape(st, ctx).1 as f32 * EVENT
    };
    (W, h.min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let h = &st.cfg.home;
    let all = ui.p.area();
    // What moves when the forecast opens. The parts are as wide as the panel, only the weather is a box.
    let block = |ui: &mut Ui, id, top: f32, bottom: f32, look: bool| ui.out.blocks.push(Block { id, r: rect(0.0, top, all.w, bottom - top), look: look as u8, boxed: false });
    let mut a = all.inset(PAD, PAD);
    let mut head = a.cut_top(50.0);
    a.cut_top(12.0);
    block(ui, 0, 0.0, a.y, false);
    let set = head.cut_right(36.0);
    ui.icon_button(set.center(34.0, 34.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General)));
    if let Some(r) = st.update.newer() {
        let b = head.cut_right(36.0).center(30.0, 30.0);
        ui.chosen(b, 15.0);
        ui.p.icon(g::DOWNLOAD, b, 14.0, c.accent);
        ui.spot(b, &tr("Update to {}").replace("{}", &r.version.to_string()), 15.0, Act::Open(What::Update));
        head.cut_right(8.0);
    }
    let time = st.clock(minutes(st.now));
    let w = ui.p.measure(&time, 30.0, 600) + 6.0;
    ui.right(&time, head.cut_right(w), 30.0, 600, c.text);
    head.cut_right(10.0);
    ui.text(&greeting(st), rect(head.x, head.y + 2.0, head.w, 26.0), 19.0, 600, c.text);
    let mut date = capital(&st.long_date(st.today()));
    if let Some(d) = st.second(st.today()) {
        date += &format!(" · {}", d.full);
    }
    ui.text(&date, rect(head.x, head.y + 28.0, head.w, 18.0), 12.5, 400, c.dim);

    if st.weather.is_some() {
        let mut r = a.cut_top(sky(st, ui.ctx));
        r.cut_bottom(10.0);
        ui.out.blocks.push(Block { id: 1, r, look: st.sky() as u8, boxed: true });
        weather::draw(ui, r);
    }
    if let Some(on) = tab(st) {
        let top = a.y;
        if tabs(st).len() > 1 {
            let items: Vec<_> = tabs(st)
                .into_iter()
                .map(|t| {
                    let (name, n) = match t {
                        Tab::Stash => (tr("Stash"), 0),
                        Tab::Todo => (tr("To do"), st.todos.iter().filter(|t| !t.done).count()),
                        Tab::Notes => (tr("Notifications"), st.unread()),
                    };
                    (if n > 0 { format!("{name}  {n}") } else { name.to_string() }, t == on, Act::Tab(t))
                })
                .collect();
            ui.segments(a.cut_top(36.0), &items);
            a.cut_top(10.0);
        }
        let mut list = a.cut_top(shape(st, ui.ctx).0);
        a.cut_top(10.0);
        if on == Tab::Todo {
            ui.field(list.cut_bottom(36.0), Field::Todo, tr("Add a to-do"), Some(g::ADD), 13.0);
            list.cut_bottom(6.0);
        }
        let rows = rows(st, on);
        let mut buttons = list.y;
        if on == Tab::Notes && !st.notes_denied {
            // Above the list, where it is in sight however many there are.
            let mut top = list.cut_top(30.0);
            let quiet = st.do_not_disturb();
            let mut button = |ui: &mut Ui, left: bool, glyph, label: &str, kind, act| {
                let w = ui.p.measure(label, 13.0, 600) + 44.0;
                ui.button(if left { top.cut_left(w) } else { top.cut_right(w) }, Some(glyph), label, kind, act);
            };
            button(ui, true, if quiet { g::BELL_OFF } else { g::BELL }, tr("Do not disturb"), if quiet { Kind::Primary } else { Kind::Normal }, Act::Quiet(!quiet));
            if let Some(s) = ui.out.spots.last_mut() {
                s.role = Role::Toggle(quiet);
            }
            if rows > 0 {
                button(ui, false, g::DELETE, tr("Clear all"), Kind::Normal, Act::NotesClear);
            }
            list.cut_top(6.0);
            buttons = list.y;
        }
        block(ui, 2, top, buttons, false);
        block(ui, 3, buttons, a.y, st.sky());
        if rows == 0 {
            match on {
                Tab::Stash => ui.empty(list, g::STASH, tr("Nothing here yet"), tr("What you copy waits here for you")),
                Tab::Todo => ui.empty(list, g::TODO, tr("All done"), tr("Write down what you must not forget")),
                Tab::Notes if st.notes_denied => {
                    ui.empty(rect(list.x, list.y, list.w, list.h - 40.0), g::BELL, tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"));
                    let b = rect(list.cx() - 80.0, list.bottom() - 44.0, 160.0, 32.0);
                    ui.button(b, None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-notifications".into()));
                }
                Tab::Notes if st.do_not_disturb() => ui.empty(list, g::BELL_OFF, tr("No notifications"), tr("New ones arrive here without a banner")),
                Tab::Notes => ui.empty(list, g::BELL, tr("No notifications"), tr("Enjoy the quiet")),
            }
        } else {
            let extra = if on == Tab::Stash { 34.0 } else { 0.0 };
            ui.out.body = Some((list, rows as f32 * row_height(on) + extra));
        }
    }
    let foot = if h.timer { all.bottom() - PAD + 4.0 - TIMER } else { all.bottom() };
    // What is planned stays where it is, under the month as under the week.
    let days = if h.calendar { a.y + 34.0 + 22.0 + weeks(st) as f32 * 40.0 } else { foot };
    block(ui, 4, a.y, days, st.month);
    block(ui, 6, days, foot, false);
    block(ui, 5, foot, all.bottom(), false);
    if h.calendar {
        calendar(ui, a, None);
    }
    if h.timer {
        timer(ui, rect(a.x, all.bottom() - PAD + 4.0 - TIMER, a.w, TIMER));
    }
}

/// How many weeks the calendar of the clock shows: always as many as the longest month has, so that it stays as it is while
/// one turns its leaves.
const WEEKS: usize = 6;
fn month_events(st: &State, ctx: Ctx) -> (usize, f32) {
    let rest = PAD + 34.0 + 22.0 + WEEKS as f32 * 40.0 + 8.0 + 8.0 + 40.0 + PAD - 4.0;
    let most = ((ctx.h - 24.0 - rest) / EVENT).max(1.0) as usize;
    let n = st.agenda(st.day).len().clamp(1, 4).min(most);
    (n, rest + n as f32 * EVENT)
}
pub fn month_size(st: &State, ctx: Ctx) -> (f32, f32) {
    (384.0, month_events(st, ctx).1)
}
/// The month on its own, for the clock.
pub fn month(ui: &mut Ui) {
    let a = ui.p.area().inset(PAD, PAD);
    calendar(ui, a, Some((month_events(ui.st, ui.ctx).0, WEEKS)));
}

#[test]
fn the_month_opens_over_the_list() {
    let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
    let mut st = State::new(Default::default(), look);
    let on = |h| Ctx { apps: 0, monitor: 0, w: 1920.0, h };
    for h in [730.0, 744.0, 900.0, 1080.0, 1440.0] {
        assert!(month_fits(&st, on(h)));
        (st.month, st.own) = (false, vec![]);
        let (tall, before) = (size(&st, on(h)), shape(&st, on(h)).0);
        let day = st.day;
        for busy in [false, true] {
            if busy {
                st.own = (0..12).map(|i| smooth_core::store::OwnEvent { title: "x".into(), start: day.at(60 * i) }).collect();
            }
            for month in [false, true] {
                st.month = month;
                let (list, events) = shape(&st, on(h));
                assert_eq!(size(&st, on(h)), tall);
                assert!(list >= TOP + 62.0 && events >= 1);
                assert!((frame(&st, weeks(&st)) + list + events as f32 * EVENT - tall.1).abs() < 0.1, "{month} {busy} on {h}");
                assert!(!month || list < before);
            }
        }
        assert!(h < 1080.0 || shape(&st, on(h)).1 >= 6, "more of the day");
    }
    // Without a list it is as tall as the calendar.
    (st.cfg.home.notifications, st.cfg.home.todo, st.cfg.home.stash) = (false, false, false);
    let month = size(&st, on(1080.0)).1;
    st.month = false;
    assert!(size(&st, on(1080.0)).1 < month);
}

#[test]
fn the_forecast_opens_over_the_list() {
    let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
    let mut st = State::new(Default::default(), look);
    let on = |h| Ctx { apps: 0, monitor: 0, w: 1920.0, h };
    let bare = size(&st, on(1300.0));
    let day = st.day;
    let days = (0..7).map(|n| smooth_core::feeds::Day { date: day.add(n), low: 10.0, high: 20.0, sky: smooth_core::feeds::Sky::Clear, rain: 0.0, uv: None, sun: None }).collect();
    st.weather =
        Some(smooth_core::feeds::Weather { at: (day, 0), air: None, temp: 17.0, feels: 15.0, wind: 14.0, humidity: 62.0, sky: smooth_core::feeds::Sky::Partly, day: true, hours: vec![], days });
    assert_eq!(size(&st, on(1300.0)), bare, "the panel does not grow for it");
    for h in [744.0, 800.0, 900.0, 1080.0, 1300.0] {
        for busy in [false, true] {
            st.own = (0..if busy { 12 } else { 0 }).map(|i| smooth_core::store::OwnEvent { title: "x".into(), start: day.at(60 * i) }).collect();
            let all = [(Front::Notes, false), (Front::Weather, false), (Front::Day, true)].map(|(front, month)| {
                if month && !month_fits(&st, on(h)) {
                    return None;
                }
                (st.front, st.month) = (front, month);
                let (list, events) = shape(&st, on(h));
                let tall = size(&st, on(h));
                assert!(list >= TOP + 62.0 && events >= 1, "{front:?} {busy} on {h}: {list}");
                assert!((frame(&st, weeks(&st)) + sky(&st, on(h)) + list + events as f32 * EVENT - tall.1).abs() < 0.1, "{front:?} {busy} on {h}");
                Some((tall, sky(&st, on(h))))
            });
            let (rest, open) = (all[0].unwrap(), all[1].unwrap());
            assert!(rest.0 == open.0 && open.1 > rest.1 && all[2].is_none_or(|d| d == rest));
        }
    }
    // All seven days, and three notifications under them. The timer takes the place of one here as well.
    (st.front, st.month, st.own) = (Front::Weather, false, vec![]);
    st.cfg.home.timer = false;
    assert!(sky(&st, on(1300.0)) == weather::opened(&st, 2000.0) + 10.0 && shape(&st, on(1300.0)).0 >= LIST);
    st.weather = None;
    assert!(!st.sky() && sky(&st, on(1300.0)) == 0.0);
}

fn rows(st: &State, t: Tab) -> usize {
    match t {
        Tab::Stash => st.stash.items.len(),
        Tab::Todo => st.todos.len(),
        Tab::Notes => st.notes.len(),
    }
}
fn row_height(t: Tab) -> f32 {
    match t {
        Tab::Stash => 46.0,
        Tab::Todo => 36.0,
        Tab::Notes => 62.0,
    }
}
pub fn ago(st: &State, utc: i64) -> String {
    let s = (super::bar::utc(st) - utc).max(0);
    match s {
        0..=59 => tr("now").into(),
        60..=3599 => format!("{} {}", s / 60, tr("min")),
        3600..=86399 => format!("{} {}", s / 3600, tr("h")),
        _ => smooth_core::i18n::plural((s / 86400) as u64, "day", "days"),
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = tab(st) else { return };
    let mut a = ui.p.area();
    let h = row_height(t);
    match t {
        Tab::Stash => {
            for i in &st.stash.items {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                let title = super::clips::title(i);
                let sub = if matches!(i.kind, StashKind::Code { .. }) { super::clips::about(i) } else { String::new() };
                let s = ui.spot(hit, &pair(tr("Copy"), &title), 12.0, Act::StashCopy(i.id));
                s.alt = Act::Open(What::Menu(Menu::Stash(i.id)));
                s.take = Some(i.id);
                r.cut_left(6.0);
                super::clips::tile(ui, i, r.cut_left(34.0).center(34.0, 34.0), 9.0);
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Delete"), Act::StashDelete(i.id));
                if i.pinned {
                    ui.p.icon(g::PIN, r.cut_right(20.0), 12.0, c.accent);
                }
                ui.right(&ago(st, i.at), r.cut_right(58.0), 11.5, 400, c.faint);
                r.cut_right(8.0);
                if sub.is_empty() {
                    ui.p.verbatim(|| ui.text(&title, r, 13.0, 400, c.text));
                } else {
                    ui.p.verbatim(|| ui.text(&title, rect(r.x, r.y + 5.0, r.w, 20.0), 14.0, 600, c.text));
                    ui.text(&sub, rect(r.x, r.y + 24.0, r.w, 16.0), 11.5, 400, c.dim);
                }
            }
            let [more, clear] = a.center(a.w.min(340.0), 28.0).columns(2, 8.0)[..] else { return };
            ui.button(more, None, tr("Show everything"), Kind::Quiet, Act::Open(What::Clips));
            ui.button(clear, None, tr("Clear everything"), Kind::Quiet, Act::StashClear);
        }
        Tab::Todo => {
            for (i, t) in st.todos.iter().enumerate() {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                let s = ui.spot(hit, &t.text, 10.0, Act::TodoDone(i));
                s.role = Role::Toggle(t.done);
                r.cut_left(8.0);
                let b = r.cut_left(20.0).center(18.0, 18.0);
                if t.done {
                    ui.p.fill(b, 6.0, c.accent);
                    ui.p.icon(g::CHECK, b, 11.0, c.on_accent);
                } else {
                    ui.p.stroke(b, 6.0, 1.6, c.faint);
                }
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::TodoDelete(i));
                ui.text(&t.text, r, 13.0, 400, if t.done { c.faint } else { c.text });
            }
        }
        Tab::Notes => {
            let rows = st.note_rows();
            if let Some(first) = rows.iter().position(|r| r.open) {
                let n = rows.iter().filter(|r| r.open).count();
                ui.plate(rect(a.x, a.y + first as f32 * h + 1.0, a.w, n as f32 * h - 2.0), 12.0, c.card);
            }
            for row in rows {
                let n = &st.notes[row.i];
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                ui.spot(hit, &pair(n.whole_sender(), format!("{}. {}", n.title, n.body)), 12.0, Act::NoteOpen(n.id)).alt = super::note::about(st, n, false).unwrap_or(Act::None);
                r.cut_left(8.0);
                ui.sender(n, r.cut_left(34.0).center(32.0, 32.0));
                r.cut_left(10.0);
                let close = r.cut_right(30.0).center(28.0, 28.0);
                if row.open || row.behind.is_empty() {
                    ui.icon_button(close, g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
                } else {
                    ui.icon_button(close, g::CLOSE, tr("Dismiss all"), Act::NotesDismiss(std::iter::once(n.id).chain(row.behind.iter().copied()).collect()));
                }
                ui.right(&ago(st, n.at), rect(r.right() - 60.0, r.y + 8.0, 56.0, 16.0), 11.5, 400, c.faint);
                ui.headline(&n.title, n.source.as_deref(), rect(r.x, r.y + 6.0, r.w - 64.0, 20.0), 13.0);
                let body = if n.body.is_empty() { n.app.clone() } else { n.body.replace('\n', " ") };
                let mut words = rect(r.x, r.y + 25.0, r.w, 32.0);
                if let Some(from) = row.group {
                    let b = words.cut_right(60.0);
                    let b = rect(b.x + 4.0, b.y + 3.0, 54.0, 24.0);
                    let label = if row.open { tr("Only the newest") } else { tr("Show all of them") };
                    ui.plate(b, 12.0, c.card);
                    ui.p.icon(if row.open { g::UP } else { g::DOWN }, rect(b.right() - 24.0, b.y, 20.0, b.h), 10.0, c.dim);
                    ui.right(&format!("+{}", row.behind.len()), rect(b.x, b.y, b.w - 26.0, b.h), 11.5, 600, c.dim);
                    ui.spot(b, label, 12.0, Act::Unfold(from)).detail = n.app.clone();
                }
                ui.p.text(&body, words, smooth_compose::TextStyle { size: 12.0, weight: 400, align: Align::Left, color: c.dim, wrap: true });
            }
        }
    }
}

/// The timer, or what to start it with.
fn timer(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.card(r);
    let mut a = r.inset(10.0, 9.0);
    if let Some(t) = &st.timer {
        let (time, full) = t.shown();
        let ring = a.cut_left(34.0);
        ui.p.ring(ring.cx(), ring.cy(), 13.0, 3.2, full, c.accent, c.track);
        a.cut_left(10.0);
        ui.text(&time, a.cut_left(86.0), 20.0, 600, c.text);
        ui.icon_button(a.cut_right(34.0), g::CLOSE, tr("End"), Act::TimerStop);
        a.cut_right(4.0);
        let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
        ui.icon_button(a.cut_right(34.0), gl, l, Act::TimerPause);
        let what = match t {
            t if t.focus => tr("Focus: alerts are quiet"),
            t if t.counts_up() => tr("Stopwatch"),
            _ => tr("Timer"),
        };
        ui.text(what, a, 12.5, 400, c.dim);
        return;
    }
    let focus = a.cut_right(116.0);
    let m = st.cfg.home.focus_minutes;
    ui.button(focus, Some(g::FOCUS), &format!("{} {m}", tr("Focus")), Kind::Primary, Act::Focus);
    a.cut_right(8.0);
    // A time that was typed can be started without Enter too, and has more room.
    if st.drafts.get(&Field::Timer).is_some_and(|t| !t.composing() && smooth_core::quickadd::duration(&t.text).is_some()) {
        ui.icon_button(a.cut_right(34.0), g::PLAY, tr("Set a timer"), Act::Submit(Field::Timer));
    } else {
        for n in st.cfg.home.timers.into_iter().rev() {
            let label = format!("{n} {}", tr("min"));
            let w = (ui.p.measure(&label, 13.0, 600) + 24.0).max(55.0);
            ui.button(a.cut_right(w), None, &label, Kind::Normal, Act::Timer(n * 60)).label = format!("{} {label}", tr("Timer"));
            a.cut_right(6.0);
        }
    }
    ui.spot(a, tr("Set a timer"), 10.0, Act::Field(Field::Timer)).role = Role::Field;
    ui.icon_button(a.cut_left(24.0).center(28.0, 28.0), g::TIMER, tr("Stopwatch"), Act::Stopwatch).tip = Some(tr("Stopwatch").into());
    a.cut_left(4.0);
    ui.edit(a, Field::Timer, tr("Timer: 1h 30…"), 13.0);
}

/// `fixed`: so many things of the day, and so many weeks of the whole month, whatever is chosen for the panel of the pill.
fn calendar(ui: &mut Ui, mut a: Rect, fixed: Option<(usize, usize)>) {
    let (st, c) = (ui.st, ui.c);
    let (whole, weeks) = (fixed.is_some() || st.month, fixed.map_or_else(|| weeks(st), |f| f.1));
    let today = st.today();
    ui.out.leaves = Some(rect(a.x, a.y, a.w, 34.0 + 22.0 + weeks as f32 * 40.0));
    let above = a.y;
    let mut head = a.cut_top(34.0);
    let step = |n: i64| Act::Day(st.leaf(n, whole));
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::RIGHT, tr("Later"), step(1));
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::LEFT, tr("Earlier"), step(-1));
    if st.day != today {
        ui.button(head.cut_right(68.0).inset(2.0, 3.0), None, tr("Today"), Kind::Normal, Act::Day(today));
    }
    let title = st.month_year(st.day);
    let w = ui.p.measure(&title, 14.0, 600) + 34.0;
    let mut t = head.cut_left(w);
    if fixed.is_none() {
        // The rim of the drop bends what is under it, so words keep away from that.
        ui.spot(t.inset(-ROOM, 1.0), tr("Whole month"), 12.0, Act::Month).role = Role::Toggle(st.month);
        ui.p.icon(if st.month { g::UP } else { g::DOWN }, t.cut_right(20.0), 10.0, c.dim);
        head.cut_left(8.0);
    }
    ui.text(&title, t, 14.0, 600, c.text);
    // What the chosen day is called in the second calendar, if that fits.
    if let Some(d) = st.second(st.day).filter(|d| ui.p.measure(&d.full, 12.0, 400) <= head.w) {
        ui.text(&d.full, head, 12.0, 400, c.faint);
    }

    let (from, len) = st.month_of(st.day);
    let first = if whole { from } else { st.day }.week_start(st.first_day());
    let names = a.cut_top(22.0).columns(7, 4.0);
    for (i, r) in names.into_iter().enumerate() {
        ui.center(weekday_short(first.add(i as i64).weekday()).trim_end_matches('.'), r, 11.5, 400, c.faint);
    }
    let rows = a.y;
    for week in 0..weeks {
        for (i, r) in a.cut_top(40.0).inset(0.0, 1.0).columns(7, 4.0).into_iter().enumerate() {
            let d = first.add((week * 7 + i) as i64);
            let on = d == st.day;
            let q = r.center(36.0, 36.0);
            if on {
                ui.slab(q, 12.0, Slab::Full);
            } else if d == today {
                ui.p.stroke(q, 12.0, 1.5, c.accent);
            }
            let col = if whole && !(0..len).contains(&(d.days() - from.days())) { c.faint } else { c.text };
            let mut number = rect(q.x, q.y - 1.0, q.w, q.h - 4.0);
            let mut dots = q.bottom() - 6.5;
            let mut detail = String::new();
            // The day of the second calendar goes between the two, so that the month needs no more room.
            if let Some(o) = st.second(d) {
                number.y -= 4.5;
                dots += 2.5;
                let color = if on || col == c.faint {
                    col
                } else if o.marked(st.cfg.general.second_calendar) {
                    c.accent
                } else {
                    c.dim
                };
                // The first of a month says which one it is.
                let short = if o.first() && ui.p.measure(&o.title, 9.0, 400) <= r.w { &o.title } else { &o.number };
                ui.center(short, rect(r.x, q.y + 18.0, r.w, 12.0), 9.0, 400, color);
                detail = o.full.clone();
            }
            ui.center(&st.day_number(d), number, 13.5, 600, col);
            let n = st.count(d, 3);
            for k in 0..n {
                ui.p.circle(q.cx() + (k as f32 - (n as f32 - 1.0) / 2.0) * 5.0, dots, 1.7, if on { c.text } else { c.accent });
            }
            let spot = ui.spot(q, &st.long_date(d), 12.0, Act::Day(d));
            spot.role = Role::Radio(on);
            spot.detail = detail;
        }
    }
    if let (Some(t), None) = (tab(st), fixed) {
        // The field under the to-dos goes with it.
        let top = above - if t == Tab::Todo { 48.0 } else { 6.0 };
        let row = rows + ((st.day.days() - first.days()) / 7) as f32 * 40.0;
        ui.out.fold = Some(Fold { open: st.month, top, rows, end: a.y, row, left: 0.0 });
    }
    a.cut_top(8.0);
    let list = a.cut_top(fixed.map_or_else(|| shape(st, ui.ctx).1, |f| f.0) as f32 * EVENT);
    match st.agenda(st.day).len() {
        0 => ui.text(tr("Nothing planned"), list.inset(4.0, 0.0), 13.0, 400, c.dim),
        n => ui.out.day = Some((list, n as f32 * EVENT)),
    }
    a.cut_top(8.0);
    let hint = if st.day == today { tr("Add to today: lunch 13:00") } else { tr("Add to this day: lunch 13:00") };
    ui.field(a.cut_top(40.0), Field::Agenda, hint, Some(g::ADD), 13.0);
}

/// Where a row of the list of the day is.
pub fn day_row(w: f32, i: usize) -> Rect {
    rect(0.0, i as f32 * EVENT, w, EVENT)
}
/// The list of the day, which scrolls when it is long.
pub fn day(ui: &mut Ui) {
    let (st, c, w) = (ui.st, ui.c, ui.p.area().w);
    let list = st.agenda(st.day);
    let times: Vec<(bool, String)> = list
        .iter()
        .map(|(start, end, _, _, own, _)| match part(*start, *end, st.day) {
            Part::Whole => (true, tr("All day").into()),
            // One of your own without a time is kept at midnight.
            Part::From(0) if own.is_some() => (true, tr("All day").into()),
            Part::From(m) => (false, st.clock(m)),
            Part::Until(m) => (false, format!("– {}", st.clock(m))),
        })
        .collect();
    // The titles stay in line, also behind a long time.
    let wide = times.iter().map(|t| ui.p.measure(&t.1, 12.5, 600) + 8.0).fold(62.0, f32::max);
    for (i, ((_, end, title, place, own, link), (all_day, when))) in list.iter().zip(&times).enumerate() {
        let mut r = day_row(w, i).inset(0.0, 2.0);
        ui.slab(r, 11.0, Slab::Rest);
        let past = st.day < st.today() || !all_day && *end < st.now;
        ui.p.fill(rect(r.x + 7.0, r.y + 8.0, 3.0, r.h - 16.0), 1.5, if past { c.faint } else { c.accent });
        r.cut_left(18.0);
        ui.text(when, r.cut_left(wide), 12.5, 600, c.dim);
        if let Some(k) = own {
            ui.icon_button(r.cut_right(32.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::EventDelete(*k));
        }
        if let Some(link) = link.as_ref().filter(|_| !past) {
            let w = ui.p.measure(tr("Join"), 12.5, 600) + 22.0;
            ui.button(r.cut_right(w + 5.0).center(w, 26.0), None, tr("Join"), Kind::Normal, Act::Join(link.clone())).detail = title.clone();
            r.cut_right(6.0);
        }
        let w = ui.p.measure(title, 13.0, 400).min(r.w);
        ui.text(title, r, 13.0, 400, if past { c.dim } else { c.text });
        if !place.is_empty() && r.w - w > 60.0 {
            ui.text(place, rect(r.x + w + 10.0, r.y, r.w - w - 18.0, r.h), 12.0, 400, c.faint);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::{screen, state, Easel};
    use smooth_platform::notify::Note;

    fn notes(n: u32) -> Vec<Note> {
        (1..=n)
            .map(|id| Note { id, app: "Mail".into(), aumid: String::new(), title: "Hi".into(), body: String::new(), at: 0, face: None, click: None, source: None, tray: None, asks: false })
            .collect()
    }

    #[test]
    fn many_notifications_do_not_push_the_button_to_clear_them_out_of_sight() {
        let easel = Easel::new();
        let mut st = state();
        st.tab = Tab::Notes;
        let clear = |out: &Out| out.spots.iter().find(|s| matches!(s.act, Act::NotesClear)).map(|s| s.r);
        let ctx = screen(1080.0);
        assert!(clear(&easel.draw(&st, ctx, size(&st, ctx), draw)).is_none(), "nothing to clear");
        st.notes = notes(5);
        let out = easel.draw(&st, ctx, size(&st, ctx), draw);
        let (list, total) = out.body.unwrap();
        assert!(clear(&out).unwrap().bottom() <= list.y);
        assert!(clear(&easel.draw(&st, ctx, (list.w, total), body)).is_none(), "one is enough");
    }
    #[test]
    fn a_typed_time_has_one_button_to_start_it() {
        let easel = Easel::new();
        let (ctx, mut st) = (screen(1080.0), state());
        st.drafts.insert(Field::Timer, smooth_core::edit::TextBox::new("1h 30"));
        let out = easel.draw(&st, ctx, size(&st, ctx), draw);
        let buttons: Vec<_> = out.spots.iter().filter(|s| s.label == tr("Set a timer") && s.role != Role::Field).map(|s| &s.act).collect();
        assert!(matches!(buttons[..], [Act::Submit(Field::Timer)]), "{} buttons", buttons.len());
    }
    #[test]
    fn every_event_of_a_full_day_can_be_reached() {
        let easel = Easel::new();
        let mut st = state();
        st.own = (8..15).map(|h| smooth_core::store::OwnEvent { title: "Lunch".into(), start: st.day.at(h * 60) }).collect();
        let ctx = screen(1080.0);
        let (list, total) = easel.draw(&st, ctx, size(&st, ctx), draw).day.unwrap();
        assert_eq!((list.h, total), (shape(&st, ctx).1 as f32 * EVENT, 7.0 * EVENT));
        let rows = easel.draw(&st, ctx, (list.w, total), day).spots;
        assert_eq!(rows.iter().filter(|s| matches!(s.act, Act::EventDelete(_))).count(), 7);
    }
    #[test]
    fn the_month_of_the_clock_keeps_its_height() {
        let easel = Easel::new();
        let mut st = state();
        for h in [1080.0, 617.0, 540.0] {
            let ctx = screen(h);
            // Four, five and six weeks.
            let tall: Vec<f32> = [(2027, 2), (2026, 9), (2026, 8)]
                .map(|(y, m)| {
                    st.day = smooth_core::date::Date::new(y, m, 1);
                    month_size(&st, ctx).1
                })
                .into();
            assert!(tall.iter().all(|t| *t == tall[0] && *t <= ctx.h - 24.0), "{tall:?} on {h}");
            let out = easel.draw(&st, ctx, month_size(&st, ctx), month);
            assert_eq!(out.spots.iter().filter(|s| matches!(s.role, Role::Radio(_))).count(), 42);
            assert!(out.spots.iter().any(|s| matches!(s.act, Act::Field(Field::Agenda)) && s.r.bottom() <= tall[0]));
        }
    }
    #[test]
    fn a_new_event_can_be_typed_on_a_low_screen() {
        let easel = Easel::new();
        let mut st = state();
        // Six weeks, and more on that day than is ever shown.
        st.day = smooth_core::date::Date::new(2026, 8, 14);
        st.own = (8..14).map(|h| smooth_core::store::OwnEvent { title: "Lunch".into(), start: st.day.at(h * 60) }).collect();
        st.track = Some(smooth_platform::media::Track {
            app: String::new(),
            title: "Song".into(),
            artist: String::new(),
            cover: None,
            playing: false,
            position: 0.0,
            duration: 60.0,
            at: std::time::Instant::now(),
            can_next: false,
            can_prev: false,
            can_seek: false,
            source: Some(0),
            sources: 1,
        });
        // 1080 lines at 100, 125, 150, 175 and 200 %, and a small laptop.
        for h in [1080.0, 864.0, 768.0, 720.0, 617.0, 540.0] {
            for (month, floating) in [(false, false), (true, false), (false, true), (true, true)] {
                (st.month, st.cfg.bar.floating_panels) = (month, floating);
                let ctx = screen(h);
                if h < 730.0 {
                    continue;
                }
                let (w, tall) = size(&st, ctx);
                let field = easel.draw(&st, ctx, (w, tall), draw).spots.into_iter().find(|s| matches!(s.act, Act::Field(Field::Agenda))).unwrap().r;
                assert!(field.h >= 36.0 && field.bottom() <= tall, "{field:?} in {tall} on {h}, month: {month}");
            }
        }
    }
}
