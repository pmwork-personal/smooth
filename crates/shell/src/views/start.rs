//! Start and search are one panel: typing turns the first into the second.
use crate::state::*;
use crate::ui::*;
use smooth_compose::{Align, TextStyle};
use smooth_core::i18n::tr;
use smooth_core::start::{self, Folder};
use smooth_core::{rect, Rect};
use std::rc::Rc;

const PAD: f32 = 18.0;
/// The field for the search ends above this.
pub const FIELD: f32 = PAD + 48.0 + 4.0;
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
pub fn pinned(st: &State) -> &[String] {
    st.cfg.bar.start_pins.as_deref().unwrap_or_else(|| st.pins())
}
/// Whether that is one of the user's, and not one among all apps.
fn own(st: &State, f: &Folder) -> bool {
    start::folder(&st.cfg.bar.start_folders, &f.id).is_some()
}
/// A change to what is pinned.
pub fn arrange(st: &State, f: impl Fn(&mut Vec<String>, &mut Vec<Folder>) + 'static) -> Act {
    let now = pinned(st).to_vec();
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
/// The apps listed below the pins: the folders, and the rest by first letters. The list takes a moment after the start.
fn listed(st: &State) -> Option<&start::Listed> {
    Some(&st.listed).filter(|l| st.cfg.search.all_apps && !(l.folders.is_empty() && l.loose.is_empty()))
}
/// The line with a letter.
const LETTER: f32 = 30.0;
fn listed_height(st: &State, cols: usize) -> f32 {
    let rows = |n: usize| n.div_ceil(cols) as f32 * TILE;
    listed(st).map_or(0.0, |l| 34.0 + rows(l.folders.len()) + l.loose.iter().map(|(_, apps)| LETTER + rows(apps.len())).sum::<f32>())
}
pub fn searching(st: &State) -> bool {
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
    let apps = if listed(st).is_none() { 0.0 } else { 34.0 + 2.4 * TILE };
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
    let cols = columns(a.w);
    let all = 30.0 + pinned(st).len().div_ceil(cols).max(1) as f32 * TILE + if recent(st) > 0 { 34.0 + recent(st).div_ceil(2) as f32 * 48.0 } else { 0.0 } + listed_height(st, cols);
    ui.out.body = Some((a, all));

    // From the right. The first one behind a menu, so that no single click turns the computer off.
    let mut buttons =
        vec![(g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power))), (g::LOCK, tr("Lock"), Act::Session(Session::Lock)), (g::SETTINGS, tr("Windows settings"), Act::Url("ms-settings:".into()))];
    if st.cfg.search.places {
        // By the names Windows has for them, wherever they are.
        buttons.extend(
            [(g::PICTURE, tr("Pictures"), "shell:My Pictures"), (g::DOWNLOAD, tr("Downloads"), "shell:Downloads"), (g::FILE, tr("Documents"), "shell:Personal")]
                .map(|(gl, l, at)| (gl, l, Act::Url(at.into()))),
        );
    }
    let me = foot.cut_left((foot.w - 40.0 * buttons.len() as f32).min(260.0));
    let pic = rect(me.x, me.cy() - 15.0, 30.0, 30.0);
    let name = Some(st.cfg.general.name.trim()).filter(|n| !n.is_empty()).unwrap_or(&st.user);
    match st.user_picture.as_ref().and_then(|p| st.icon(p)) {
        Some(b) => ui.p.image(&b, pic, 15.0, 1.0),
        None => {
            ui.p.fill(pic, 15.0, c.accent);
            let initial: String = name.chars().next().unwrap_or('S').to_uppercase().collect();
            ui.center(&initial, pic, 13.5, 600, c.on_accent);
        }
    }
    ui.text(name, rect(pic.right() + 10.0, me.y, me.w - 40.0, me.h), 13.0, 600, c.text);
    ui.spot(me.inset(-ROOM, -1.0), tr("Account settings"), 19.0, Act::Url("ms-settings:yourinfo".into()));
    for (gl, l, act) in buttons {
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

/// The name of a tile, in up to two lines. In one, long names that begin alike look the same.
fn label(ui: &Ui, q: Rect, name: &str) {
    let r = rect(q.x + 3.0, q.y + 52.0, q.w - 6.0, 33.0);
    ui.p.text(name, r, TextStyle { wrap: true, ..Ui::style(12.0, 400, ui.c.text, Align::Center) });
}
/// Its first four apps, in small.
fn folder(ui: &mut Ui, q: Rect, f: &Folder, bare: bool) {
    let inside = f.apps.iter().map(|a| ui.st.app_name(a)).collect::<Vec<_>>().join(", ");
    let own = own(ui.st, f);
    let s = ui.spot(q, &f.name, 16.0, Act::StartFolder(Some(f.id.clone())));
    if own {
        s.alt = Act::Open(What::Menu(Menu::StartFolder(f.id.clone())));
        s.drag = Some(f.id.clone());
    }
    s.detail = inside;
    if bare {
        return;
    }
    let b = rect(q.cx() - 22.0, q.y + 5.0, 44.0, 44.0);
    ui.slab(b, 13.0, Slab::Rest);
    for (n, id) in f.apps.iter().take(4).enumerate() {
        ui.picture(&IconRef::App(id.clone()), rect(b.x + 4.0 + (n % 2) as f32 * 19.0, b.y + 4.0 + (n / 2) as f32 * 19.0, 17.0, 17.0));
    }
    label(ui, q, &f.name);
}
/// `pin`: it can be dragged to another place. `bare`: only its place, because it is on its way and painted on its own.
fn tile(ui: &mut Ui, r: Rect, id: &str, pin: bool, bare: bool) {
    let q = r.inset(4.0, 3.0);
    if let Some(f) = start::folder(&ui.st.cfg.bar.start_folders, id) {
        return folder(ui, q, f, bare);
    }
    let name = ui.st.app_name(id);
    let s = ui.spot(q, &name, 16.0, Act::Launch(id.into()));
    s.alt = Act::Open(What::Menu(Menu::StartApp(id.into())));
    s.drag = pin.then(|| id.into());
    if bare {
        return;
    }
    ui.picture(&IconRef::App(id.into()), rect(q.cx() - 20.0, q.y + 7.0, 40.0, 40.0));
    label(ui, q, &name);
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    let cols = columns(a.w);
    ui.text(tr("Pinned"), a.cut_top(30.0).inset(6.0, 0.0), 13.0, 600, c.dim);
    let moves = moving(st, None);
    let pins = moves.map_or_else(|| pinned(st).to_vec(), |d| d.list.clone());
    if pins.is_empty() {
        ui.text(tr("Right-click an app to pin it here"), a.cut_top(TILE).inset(6.0, 0.0), 13.0, 400, c.faint);
    }
    tiles(ui, &mut a, cols, &pins, true, moves.is_some());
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
    let Some(l) = listed(st) else { return };
    ui.text(tr("All apps"), a.cut_top(34.0).inset(6.0, 0.0), 13.0, 600, c.dim);
    for row in l.folders.chunks(cols) {
        for (f, r) in row.iter().zip(a.cut_top(TILE).columns(cols, 0.0)) {
            folder(ui, r.inset(4.0, 3.0), f, false);
        }
    }
    for (letter, apps) in &l.loose {
        let mut r = a.cut_top(LETTER).inset(6.0, 0.0);
        ui.text(&letter.to_string(), r.cut_left(20.0), 13.0, 600, c.dim);
        ui.p.fill(r.center(r.w, 1.0), 0.0, c.line);
        tiles(ui, &mut a, cols, apps, false, false);
    }
}
/// The pin on its way in this list: that of all pins, or of a folder.
fn moving<'a>(st: &'a State, folder: Option<&str>) -> Option<&'a PinDrag> {
    st.pin_drag.as_ref().filter(|d| d.folder.as_deref() == folder)
}
/// One tile on its own, as large as its place.
pub fn alone(ui: &mut Ui, id: &str) {
    let a = ui.p.area();
    tile(ui, rect(-4.0, -3.0, a.w + 8.0, a.h + 6.0), id, true, false);
}

// An open folder is a card over the page, with the page still there around it.

const HEAD: f32 = 46.0;
const EDGE: f32 = 14.0;
/// How many next to each other, so that it is about as wide as it is high.
fn fold_columns(n: usize, w: f32) -> usize {
    let most = (((w - EDGE * 2.0) / TILE) as usize).max(3);
    match n {
        0..=3 => 3,
        4..=8 => 4,
        9..=15 => 5,
        _ => 6,
    }
    .min(most)
}
fn inside(st: &State, id: &str) -> Vec<String> {
    moving(st, Some(id)).map(|d| d.list.clone()).or_else(|| st.start_folder(id).map(|f| f.apps.clone())).unwrap_or_default()
}
/// Where it lies: over the middle of Start, as near to its tile as there is room. `on`: that part of the panel.
pub fn fold_place(st: &State, id: &str, on: Rect) -> Rect {
    let n = inside(st, id).len();
    let on = on.inset(18.0, 18.0);
    let cols = fold_columns(n, on.w);
    let (w, h) = (cols as f32 * TILE + EDGE * 2.0, (HEAD + n.div_ceil(cols) as f32 * TILE + EDGE * 2.0).min(on.h));
    let y = (st.folder_from.cy() - h / 2.0).clamp(on.y, (on.bottom() - h).max(on.y));
    rect((on.cx() - w / 2.0).round(), y.round(), w, h)
}
pub fn fold(ui: &mut Ui, id: &str) {
    let (st, c) = (ui.st, ui.c);
    let Some(f) = st.start_folder(id) else { return };
    let mut a = ui.p.area().inset(EDGE, EDGE);
    let head = a.cut_top(HEAD).cut_top(HEAD - 10.0);
    if own(st, f) {
        ui.field(head, Field::Folder, tr("Name of the folder"), None, 14.0);
    } else {
        ui.center(&f.name, head, 15.0, 600, c.text);
    }
    let cols = ((a.w / TILE).round() as usize).max(1);
    ui.out.body = Some((a, inside(st, id).len().div_ceil(cols) as f32 * TILE));
}
pub fn fold_body(ui: &mut Ui, id: &str) {
    let st = ui.st;
    let mut a = ui.p.area();
    let cols = ((a.w / TILE).round() as usize).max(1);
    let own = st.start_folder(id).is_some_and(|f| own(st, f));
    tiles(ui, &mut a, cols, &inside(st, id), own, moving(st, Some(id)).is_some());
}
fn tiles(ui: &mut Ui, a: &mut Rect, cols: usize, ids: &[String], pin: bool, bare: bool) {
    for row in ids.chunks(cols) {
        for (id, r) in row.iter().zip(a.cut_top(TILE).columns(cols, 0.0)) {
            tile(ui, r, id, pin, bare);
        }
    }
}

fn results(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut foot = a.cut_bottom(20.0);
    for (key, what) in [("Enter", tr("Open")), ("Ctrl + Enter", tr("As administrator")), ("↑ ↓", tr("Choose")), ("Esc", tr("Close"))] {
        let w = ui.p.measure(key, 11.0, 600) + 12.0;
        let k = foot.cut_left(w);
        ui.plate(k, 6.0, c.track);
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
