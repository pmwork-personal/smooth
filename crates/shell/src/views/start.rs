//! Start and search are one panel: typing turns the first into the second.
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::start::{self, Folder};
use smooth_core::{rect, Rect};
use std::rc::Rc;

const PAD: f32 = 18.0;
pub const W: f32 = 640.0;
const TILE: f32 = 92.0;
/// How many tiles fit next to each other.
fn columns(w: f32) -> usize {
    ((w / TILE) as usize).clamp(3, 6)
}
pub const ROWS: usize = 7;
const ROW: f32 = 50.0;
/// The card next to the results: its picture, names and button, and a line for everything else that can be done.
const CARD: f32 = 198.0;
const LINE: f32 = 34.0;

/// What is pinned in Start: the user's choice, or else the taskbar's pins.
pub fn pinned(st: &State) -> Vec<String> {
    match &st.cfg.bar.start_pins {
        Some(p) => p.clone(),
        None => st.pins().to_vec(),
    }
}
/// The folder that is open.
fn open(st: &State) -> Option<&Folder> {
    st.folder.as_ref().and_then(|id| start::folder(&st.cfg.bar.start_folders, id))
}
/// A change to what is pinned.
pub fn arrange(st: &State, f: impl Fn(&mut Vec<String>, &mut Vec<Folder>) + 'static) -> Act {
    let now = pinned(st);
    Act::Set(Rc::new(move |c| c.bar.arrange(&now, &f)))
}
/// What the menu of an app says about folders.
pub fn folder_items(st: &State, id: &str) -> Vec<(char, String, Act)> {
    let folders = &st.cfg.bar.start_folders;
    let home = start::home(folders, id);
    let mut v = vec![];
    if home.is_some() {
        let app = id.to_string();
        v.push((g::BACK, tr("Take out of the folder").into(), arrange(st, move |p, f| start::take_out(p, f, &app))));
    }
    // With more of them than that, dragging is easier than reading.
    for f in folders.iter().filter(|f| home.is_none_or(|h| h.id != f.id)).take(10) {
        let (app, to) = (id.to_string(), f.id.clone());
        v.push((g::FOLDER, tr("Move to {}").replace("{}", &f.name), arrange(st, move |p, f| start::put(p, f, &app, &to))));
    }
    let app = id.to_string();
    v.push((g::ADD, tr("New folder").into(), arrange(st, move |p, f| drop(start::gather(p, f, tr("New folder"), std::slice::from_ref(&app))))));
    v
}
/// The apps listed below the pins.
fn listed(st: &State) -> &[smooth_platform::apps::App] {
    if st.cfg.search.all_apps {
        &st.apps
    } else {
        &[]
    }
}
fn searching(st: &State) -> bool {
    !st.draft(Field::Search).trim().is_empty()
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    if searching(st) {
        let list = (st.results.len().min(ROWS) as f32 * ROW).max(CARD + 3.0 * LINE);
        // Enough for any of them, so that it stays as it is while going through the list.
        let list = st.results.iter().take(ROWS).map(|h| CARD + h.more.len() as f32 * LINE).fold(list, f32::max);
        return (800.0f32.min(ctx.w - 24.0), PAD + 48.0 + 12.0 + list + 12.0 + 20.0 + PAD);
    }
    let pins = pinned(st).len().div_ceil(columns(W - PAD * 2.0)).clamp(1, 3) as f32;
    let recent = if st.cfg.search.recent { st.recent.len().min(6).div_ceil(2) as f32 } else { 0.0 };
    // Pins, recent files and the beginning of all apps, so that it is clear there is more below.
    let apps = if listed(st).is_empty() { 0.0 } else { 34.0 + 2.4 * TILE };
    let list = 30.0 + pins * TILE + if recent > 0.0 { 34.0 + recent * 48.0 } else { 0.0 } + apps;
    (W, (PAD + 48.0 + 12.0 + list + 10.0 + 40.0 + PAD).min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let top = a.cut_top(48.0);
    ui.field(top, Field::Search, tr("Search apps, files and the web"), Some(g::SEARCH), 15.0);
    a.cut_top(12.0);
    if searching(st) {
        return results(ui, a);
    }
    let mut foot = a.cut_bottom(40.0);
    a.cut_bottom(10.0);
    if open(st).is_some() {
        let mut head = a.cut_top(44.0);
        ui.icon_button(head.cut_left(36.0).center(36.0, 36.0), g::BACK, tr("All pins"), Act::StartFolder(None));
        head.cut_left(8.0);
        ui.field(head.center(head.w, 36.0), Field::Folder, tr("Name of the folder"), None, 14.0);
        a.cut_top(8.0);
    }
    let cols = columns(a.w);
    let all = 30.0
        + pinned(st).len().div_ceil(cols).max(1) as f32 * TILE
        + if recent(st) > 0 { 34.0 + recent(st).div_ceil(2) as f32 * 48.0 } else { 0.0 }
        + if listed(st).is_empty() { 0.0 } else { 34.0 + listed(st).len().div_ceil(cols) as f32 * TILE };
    let list = open(st).map_or(all, |f| f.apps.len().div_ceil(cols) as f32 * TILE);
    ui.out.body = Some((a, list));

    let me = foot.cut_left(260.0);
    let pic = rect(me.x, me.cy() - 15.0, 30.0, 30.0);
    ui.p.fill(pic, 15.0, c.accent);
    let name = if st.user.is_empty() { &st.cfg.general.name } else { &st.user };
    let initial: String = name.chars().next().unwrap_or('S').to_uppercase().collect();
    ui.center(&initial, pic, 13.5, 600, c.on_accent);
    ui.text(name, rect(pic.right() + 10.0, me.y, me.w - 40.0, me.h), 13.0, 600, c.text);
    ui.spot(me.inset(-4.0, 1.0), tr("Account settings"), 16.0, Act::Url("ms-settings:yourinfo".into()));
    for (gl, l, act) in [
        // Behind a menu, so that no single click turns the computer off.
        (g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power))),
        (g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
        (g::SETTINGS, tr("Windows settings"), Act::Url("ms-settings:".into())),
    ] {
        let b = foot.cut_right(40.0);
        ui.icon_button(b.center(36.0, 36.0), gl, l, act).tip = Some(l.into());
    }
}
fn recent(st: &State) -> usize {
    if st.cfg.search.recent {
        st.recent.len().min(6)
    } else {
        0
    }
}

/// Its first four apps, in small.
fn folder(ui: &mut Ui, q: Rect, f: &Folder) {
    let inside = f.apps.iter().map(|a| ui.st.app_name(a)).collect::<Vec<_>>().join(", ");
    let s = ui.spot(q, &f.name, 16.0, Act::StartFolder(Some(f.id.clone())));
    s.alt = Act::Open(What::Menu(Menu::StartFolder(f.id.clone())));
    s.drag = Some(f.id.clone());
    s.detail = inside;
    let b = rect(q.cx() - 23.0, q.y + 9.0, 46.0, 46.0);
    ui.p.fill(b, 13.0, ui.c.track);
    for (n, id) in f.apps.iter().take(4).enumerate() {
        let key = ui.st.cfg.bar.icons.get(id).map_or(id, |s| s);
        ui.picture(&IconRef::App(key.clone()), rect(b.x + 5.0 + (n % 2) as f32 * 19.0, b.y + 5.0 + (n / 2) as f32 * 19.0, 17.0, 17.0));
    }
    ui.center(&f.name, rect(q.x + 5.0, q.bottom() - 28.0, q.w - 10.0, 20.0), 12.0, 400, ui.c.text);
}
/// `pin`: it can be dragged to another place.
fn tile(ui: &mut Ui, r: Rect, id: &str, pin: bool) {
    let q = r.inset(4.0, 3.0);
    if let Some(f) = start::folder(&ui.st.cfg.bar.start_folders, id) {
        return folder(ui, q, f);
    }
    let name = ui.st.app_name(id);
    let s = ui.spot(q, &name, 16.0, Act::Launch(id.into()));
    s.alt = Act::Open(What::Menu(Menu::StartApp(id.into())));
    s.drag = pin.then(|| id.into());
    let key = ui.st.cfg.bar.icons.get(id).map_or(id, |s| s.as_str());
    ui.picture(&IconRef::App(key.into()), rect(q.cx() - 20.0, q.y + 12.0, 40.0, 40.0));
    ui.center(&name, rect(q.x + 5.0, q.bottom() - 28.0, q.w - 10.0, 20.0), 12.0, 400, ui.c.text);
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    let cols = columns(a.w);
    if let Some(f) = open(st) {
        for row in f.apps.chunks(cols) {
            for (id, r) in row.iter().zip(a.cut_top(TILE).columns(cols, 0.0)) {
                tile(ui, r, id, true);
            }
        }
        return;
    }
    ui.text(tr("Pinned"), a.cut_top(30.0).inset(6.0, 0.0), 13.0, 600, c.dim);
    let pins = pinned(st);
    if pins.is_empty() {
        ui.text(tr("Right-click an app to pin it here"), a.cut_top(TILE).inset(6.0, 0.0), 13.0, 400, c.faint);
    }
    for row in pins.chunks(cols) {
        for (id, r) in row.iter().zip(a.cut_top(TILE).columns(cols, 0.0)) {
            tile(ui, r, id, true);
        }
    }
    if recent(st) > 0 {
        ui.text(tr("Recent"), a.cut_top(34.0).inset(6.0, 0.0), 13.0, 600, c.dim);
        for row in st.recent[..recent(st)].chunks(2) {
            for ((name, path), mut r) in row.iter().zip(a.cut_top(48.0).columns(2, 6.0)) {
                r = r.inset(2.0, 2.0);
                ui.spot(r, name, 12.0, Act::Url(path.clone())).alt = Act::Open(What::Menu(Menu::File(path.clone())));
                r.cut_left(8.0);
                ui.picture(&IconRef::File(path.clone()), r.cut_left(28.0).center(26.0, 26.0));
                r.cut_left(10.0);
                ui.text(name, r, 12.5, 400, c.text);
            }
        }
    }
    // The list takes a moment after the start.
    if !listed(st).is_empty() {
        ui.text(tr("All apps"), a.cut_top(34.0).inset(6.0, 0.0), 13.0, 600, c.dim);
    }
    for row in listed(st).chunks(cols) {
        for (app, r) in row.iter().zip(a.cut_top(TILE).columns(cols, 0.0)) {
            tile(ui, r, &app.id, false);
        }
    }
}

fn results(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut foot = a.cut_bottom(20.0);
    for (key, what) in [("Enter", tr("Open")), ("Ctrl + Enter", tr("As administrator")), ("↑ ↓", tr("Choose")), ("Esc", tr("Close"))] {
        let w = ui.p.measure(key, 11.0, 600) + 12.0;
        let k = foot.cut_left(w);
        ui.p.fill(k, 6.0, c.track);
        ui.center(key, k, 11.0, 600, c.dim);
        foot.cut_left(7.0);
        let w = ui.p.measure(what, 11.5, 400) + 18.0;
        if foot.w < w {
            break;
        }
        ui.text(what, foot.cut_left(w), 11.5, 400, c.faint);
    }
    a.cut_bottom(12.0);
    // The card is no higher than its lines, however high the panel, and not there at all where it is narrow.
    let wide = a.w > 480.0;
    let high = st.results.iter().take(ROWS).map(|h| CARD + h.more.len() as f32 * LINE).fold(CARD + 3.0 * LINE, f32::max);
    let mut side = a.cut_right(if wide { a.w * 0.4 } else { 0.0 });
    side = side.cut_top(high.min(side.h));
    a.cut_right(if wide { 14.0 } else { 0.0 });
    if st.results.is_empty() {
        ui.empty(a, g::SEARCH, tr("Nothing found"), st.draft(Field::Search));
        return;
    }
    for (i, h) in st.results.iter().take(ROWS).enumerate() {
        let r = a.cut_top(ROW);
        let q = r.inset(0.0, 1.5);
        if i == st.selected {
            ui.out.ring = Some((q, 13.0));
        }
        let s = ui.spot(q, &format!("{}. {}", h.title, h.kind), 13.0, Act::Result(i));
        s.role = Role::Radio(i == st.selected);
        s.alt = match (&h.act, &h.icon) {
            (Act::Launch(id), _) => Act::Open(What::Menu(Menu::StartApp(id.clone()))),
            (_, IconRef::File(p)) => Act::Open(What::Menu(Menu::File(p.clone()))),
            _ => Act::None,
        };
        let mut r = q.inset(10.0, 0.0);
        ui.picture(&h.icon, r.cut_left(30.0).center(28.0, 28.0));
        r.cut_left(12.0);
        let w = ui.p.measure(h.kind, 11.5, 400) + 4.0;
        ui.right(h.kind, r.cut_right(w), 11.5, 400, c.faint);
        r.cut_right(8.0);
        if h.sub.is_empty() {
            ui.text(&h.title, r, 13.5, 600, c.text);
        } else {
            ui.text(&h.title, rect(r.x, r.y + 5.0, r.w, 20.0), 13.5, 600, c.text);
            ui.text(&h.sub, rect(r.x, r.y + 24.0, r.w, 17.0), 11.5, 400, c.dim);
        }
    }
    let Some(h) = st.results.get(st.selected).filter(|_| wide) else { return };
    ui.card(side);
    side = side.inset(14.0, 16.0);
    let file = matches!(h.icon, IconRef::File(_));
    let pic = side.cut_top(if file { 76.0 } else { 62.0 });
    match &h.icon {
        IconRef::File(p) => ui.picture(&IconRef::File(format!("preview:{p}")), pic.center(110.0, 72.0)),
        i => ui.picture(i, pic.center(58.0, 58.0)),
    }
    side.cut_top(10.0);
    ui.center(&h.title, side.cut_top(24.0), 16.0, 600, c.text);
    ui.center(if h.sub.is_empty() { h.kind } else { &h.sub }, side.cut_top(20.0), 12.0, 400, c.dim);
    side.cut_top(12.0);
    ui.button(side.cut_top(36.0), None, tr("Open"), Kind::Primary, Act::Result(st.selected));
    for (gl, l, act) in &h.more {
        if side.h < LINE {
            break;
        }
        side.cut_top(2.0);
        let mut r = side.cut_top(32.0);
        let bad = *gl == g::DELETE;
        ui.spot(r, l, 10.0, act.clone());
        r.cut_left(10.0);
        ui.p.icon(*gl, r.cut_left(18.0), 14.0, if bad { c.bad } else { c.dim });
        r.cut_left(10.0);
        ui.text(l, r, 13.0, 400, if bad { c.bad } else { c.text });
    }
}
