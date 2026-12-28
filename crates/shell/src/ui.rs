//! The controls. A view is a function that draws itself and says what can be clicked;
//! anything that has to move is declared here and carried out by the compositor.
use crate::state::*;
use smooth_compose::{Align, Bitmap, Painter, TextStyle};
use smooth_core::color::{Color, Palette};
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub mod g {
    //! Glyphs of Segoe Fluent Icons.
    pub const SETTINGS: char = '\u{E713}';
    pub const SEARCH: char = '\u{E721}';
    pub const REFRESH: char = '\u{E72C}';
    pub const WIFI: [char; 5] = ['\u{EB5E}', '\u{E872}', '\u{E873}', '\u{E874}', '\u{E701}'];
    pub const ETHERNET: char = '\u{E839}';
    pub const OFFLINE: char = '\u{F384}';
    pub const BLUETOOTH: char = '\u{E702}';
    pub const VOLUME: [char; 4] = ['\u{E992}', '\u{E993}', '\u{E994}', '\u{E995}'];
    pub const MUTE: char = '\u{E74F}';
    pub const POWER: char = '\u{E7E8}';
    pub const LOCK: char = '\u{E72E}';
    pub const MOON: char = '\u{E708}';
    pub const RESTART: char = '\u{E777}';
    pub const SIGN_OUT: char = '\u{F3B1}';
    pub const PLAY: char = '\u{F5B0}';
    pub const PAUSE: char = '\u{F8AE}';
    pub const NEXT: char = '\u{F8AD}';
    pub const PREV: char = '\u{F8AC}';
    pub const BELL: char = '\u{EA8F}';
    pub const BELL_OFF: char = '\u{E7ED}';
    pub const CALENDAR: char = '\u{E787}';
    pub const ADD: char = '\u{E710}';
    pub const DOWNLOAD: char = '\u{E896}';
    pub const DELETE: char = '\u{E74D}';
    pub const PIN: char = '\u{E718}';
    pub const UNPIN: char = '\u{E77A}';
    pub const CLOSE: char = '\u{E711}';
    pub const CHECK: char = '\u{E73E}';
    pub const RIGHT: char = '\u{E76C}';
    pub const LEFT: char = '\u{E76B}';
    pub const DOWN: char = '\u{E70D}';
    pub const UP: char = '\u{E70E}';
    pub const BACK: char = '\u{E72B}';
    pub const FOLDER: char = '\u{E8B7}';
    pub const FILE: char = '\u{E8A5}';
    pub const GLOBE: char = '\u{E774}';
    pub const CALC: char = '\u{E8EF}';
    pub const COPY: char = '\u{E8C8}';
    pub const PASTE: char = '\u{E77F}';
    pub const CAMERA: char = '\u{E722}';
    pub const MIC: char = '\u{E720}';
    pub const SUN: char = '\u{E706}';
    pub const NIGHT: char = '\u{F08C}';
    pub const TIMER: char = '\u{E916}';
    pub const CLOCK: char = '\u{E823}';
    pub const MEMORY: char = '\u{EEA0}';
    pub const DISK: char = '\u{EDA2}';
    pub const NETWORK: char = '\u{E968}';
    pub const HEADPHONES: char = '\u{E7F6}';
    pub const SPEAKER: char = '\u{E7F5}';
    pub const KEYBOARD: char = '\u{E765}';
    pub const PERSON: char = '\u{E77B}';
    pub const BRUSH: char = '\u{E771}';
    pub const APPS: char = '\u{E71D}';
    pub const INFO: char = '\u{E946}';
    pub const LINK: char = '\u{E71B}';
    pub const SHIELD: char = '\u{EA18}';
    pub const PICTURE: char = '\u{E8B9}';
    pub const TEXT: char = '\u{E8D2}';
    pub const MORE: char = '\u{E712}';
    pub const LEAF: char = '\u{EC0A}';
    pub const SPEED: char = '\u{EC4A}';
    pub const CODE: char = '\u{E943}';
    pub const HOME: char = '\u{E80F}';
    pub const HIDE: char = '\u{ED1A}';
    pub const WINDOW: char = '\u{E8A7}';
    pub const FOCUS: char = '\u{F272}';
    pub const TODO: char = '\u{E9D5}';
    pub const STASH: char = '\u{F0E3}';
    pub const BOLT: char = '\u{E945}';
    pub const SCREEN: char = '\u{E7F4}';
    pub const PLACE: char = '\u{E707}';
    pub const CAST: char = '\u{EC15}';
    pub const PICKER: char = '\u{EF3C}';
    pub const ACCESS: char = '\u{E776}';
    pub const EDIT: char = '\u{E70F}';
    pub const KEY: char = '\u{E8D7}';
    pub const STOP: char = '\u{E71A}';
    pub const BATTERY: [char; 11] = ['\u{E850}', '\u{E851}', '\u{E852}', '\u{E853}', '\u{E854}', '\u{E855}', '\u{E856}', '\u{E857}', '\u{E858}', '\u{E859}', '\u{E83F}'];
    pub const CHARGING: [char; 11] = ['\u{E85A}', '\u{E85B}', '\u{E85C}', '\u{E85D}', '\u{E85E}', '\u{E85F}', '\u{E860}', '\u{E861}', '\u{E862}', '\u{E83E}', '\u{EA93}'];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Button,
    Toggle(bool),
    Radio(bool),
    Slider,
    Field,
}

#[derive(Clone)]
pub struct Spot {
    pub r: Rect,
    pub act: Act,
    /// Right click.
    pub alt: Act,
    /// For screen readers.
    pub label: String,
    /// What it shows at the moment, also for them; may change while the button is held.
    pub detail: String,
    pub role: Role,
    /// Corner radius of the hover highlight; `None`: no highlight.
    pub glow: Option<f32>,
    /// A slider's value.
    pub value: f32,
    /// Shown in a bubble while hovering.
    pub tip: Option<String>,
    /// Can be dragged along the bar.
    pub drag: Option<String>,
    /// Something of the stash that can be dragged into other programs.
    pub take: Option<u64>,
    /// The sprite that gives way when this is pressed.
    pub pic: Option<String>,
    /// What lights up instead of it: several places can look like one button.
    pub lit: Option<Rect>,
}

/// A picture that keeps its identity between redraws, so it can glide to its new place.
#[derive(Clone)]
pub struct Sprite {
    pub key: String,
    pub r: Rect,
    pub draw: Drawn,
    /// Grows when the pointer comes near.
    pub magnify: bool,
    /// What is inside: pictures with these keys come out of this one, and go into it.
    pub holds: Vec<String>,
}
#[derive(Clone)]
pub enum Drawn {
    Icon(Rc<Bitmap>, f32),
    /// Name to take a letter from while there is no icon.
    Letter(String),
    Dot(Color),
    /// The mark of Start.
    Mark,
    /// The first pictures of a folder.
    Folder(Vec<Drawn>),
}
impl PartialEq for Drawn {
    fn eq(&self, o: &Self) -> bool {
        match (self, o) {
            (Drawn::Icon(a, x), Drawn::Icon(b, y)) => Rc::ptr_eq(a, b) && x == y,
            (Drawn::Letter(a), Drawn::Letter(b)) => a == b,
            (Drawn::Dot(a), Drawn::Dot(b)) => a == b,
            (Drawn::Mark, Drawn::Mark) => true,
            (Drawn::Folder(a), Drawn::Folder(b)) => a == b,
            _ => false,
        }
    }
}

/// A part of a page that can move and grow when another is shown whole. One that keeps its `look` is only uncovered.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub id: u8,
    pub r: Rect,
    pub look: u8,
    /// It has round corners of its own.
    pub boxed: bool,
}

/// Something that opens over the list above it, and closes again: the days of the month. All of it are heights on the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fold {
    pub open: bool,
    /// Where it begins, heading and all.
    pub top: f32,
    /// Its rows, from here to there.
    pub rows: f32,
    pub end: f32,
    /// The one that is also there when it is closed.
    pub row: f32,
    /// What is left of this stays as it is.
    pub left: f32,
}

/// Everything a view declares besides what it paints.
#[derive(Default, Clone)]
pub struct Out {
    pub spots: Vec<Spot>,
    /// Where the scrolled part goes and how tall it is.
    pub body: Option<(Rect, f32)>,
    /// The same for a second one, on the right.
    pub side: Option<(Rect, f32)>,
    pub caret: Option<Rect>,
    /// The selection frame; it glides between places.
    pub ring: Option<(Rect, f32)>,
    pub sprites: Vec<Sprite>,
    pub wave: Option<(Rect, Color)>,
    /// The place of the app in use.
    pub in_use: Option<Rect>,
    pub thumbs: Vec<(isize, Rect)>,
    /// Text too long for its place: it scrolls by.
    pub marquee: Option<(Rect, String, TextStyle)>,
    pub fold: Option<Fold>,
    /// Parts that change places and sizes.
    pub blocks: Vec<Block>,
    /// Text fields: where the text starts, how wide it is, its size.
    pub edits: Vec<(Field, Rect, f32)>,
}

pub struct Ui<'a, 'p> {
    pub p: &'a mut Painter<'p>,
    pub st: &'a State,
    pub c: Palette,
    pub out: Out,
    pub ctx: Ctx,
}

/// What depends on the screen the view is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ctx {
    /// How many app buttons fit in the bar.
    pub apps: usize,
    pub monitor: isize,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Primary,
    Normal,
    Quiet,
}

/// How far words are from the edge of a place that has nothing around them. Nearer, the rim of the drop would bend them.
pub const ROOM: f32 = 11.0;
/// What a tile, a field or a button looks like on the glass.
#[derive(Clone, Copy, PartialEq)]
pub enum Slab {
    /// Something that lies there.
    Rest,
    /// Something to put things in: a field, the tube of a slider.
    Sunk,
    /// It is on, and has words on it.
    Tinted,
    /// It is on, and that is all it says.
    Full,
}

impl<'a, 'p> Ui<'a, 'p> {
    /// A piece of glass on the glass: hardly any body, and light along its edge.
    pub fn slab(&self, r: Rect, q: f32, look: Slab) {
        slab(self.p, &self.c, r, q, look);
    }
    pub fn new(p: &'a mut Painter<'p>, st: &'a State, ctx: Ctx) -> Self {
        Ui { p, st, c: st.pal, out: Out::default(), ctx }
    }
    /// Draw another view in a part of this one. `right`: its list is the second one.
    pub fn part(&mut self, at: Rect, right: bool, draw: impl FnOnce(&mut Ui)) {
        let (st, ctx) = (self.st, self.ctx);
        let mut out = Out::default();
        self.p.inner(at, |p| {
            let mut ui = Ui::new(p, st, ctx);
            draw(&mut ui);
            out = ui.out;
        });
        let to = |r: Rect| r.offset(at.x, at.y);
        let all = &mut self.out;
        all.spots.extend(out.spots.into_iter().map(|s| Spot { r: to(s.r), lit: s.lit.map(to), ..s }));
        all.sprites.extend(out.sprites.into_iter().map(|s| Sprite { r: to(s.r), ..s }));
        all.edits.extend(out.edits.into_iter().map(|(f, r, s)| (f, to(r), s)));
        all.thumbs.extend(out.thumbs.into_iter().map(|(h, r)| (h, to(r))));
        all.blocks.extend(out.blocks.into_iter().map(|b| Block { r: to(b.r), ..b }));
        all.caret = out.caret.map(to).or(all.caret);
        all.ring = out.ring.map(|(r, q)| (to(r), q)).or(all.ring);
        all.wave = out.wave.map(|(r, c)| (to(r), c)).or(all.wave);
        all.marquee = out.marquee.map(|(r, t, s)| (to(r), t, s)).or(all.marquee.take());
        all.fold = out.fold.map(|f| Fold { top: f.top + at.y, rows: f.rows + at.y, end: f.end + at.y, row: f.row + at.y, left: f.left + at.x, ..f }).or(all.fold);
        let list = if right { &mut all.side } else { &mut all.body };
        *list = out.body.map(|(r, h)| (to(r), h)).or(*list);
    }
    pub fn style(size: f32, weight: u16, color: Color, align: Align) -> TextStyle {
        TextStyle { size, weight, align, color, wrap: false }
    }
    pub fn text(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Left));
    }
    pub fn center(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Center));
    }
    pub fn right(&self, s: &str, r: Rect, size: f32, weight: u16, color: Color) {
        self.p.text(s, r, Self::style(size, weight, color, Align::Right));
    }
    /// Wrapped text. Returns its height.
    pub fn para(&self, s: &str, r: Rect, size: f32, color: Color) -> f32 {
        let h = self.p.shared().measure(s, size, 400, Some(r.w)).1;
        self.p.text(s, rect(r.x, r.y, r.w, h.min(r.h) + 1.0), TextStyle { size, weight: 400, align: Align::Left, color, wrap: true });
        h
    }
    pub fn card(&self, r: Rect) {
        self.slab(r, 16.0, Slab::Rest);
    }
    /// Make an area clickable.
    pub fn spot(&mut self, r: Rect, label: &str, glow: f32, act: Act) -> &mut Spot {
        self.out.spots.push(Spot {
            r,
            act,
            alt: Act::None,
            label: label.into(),
            detail: String::new(),
            role: Role::Button,
            glow: Some(glow),
            value: 0.0,
            tip: None,
            drag: None,
            take: None,
            pic: None,
            lit: None,
        });
        self.out.spots.last_mut().unwrap()
    }
    pub fn icon_button(&mut self, r: Rect, glyph: char, label: &str, act: Act) -> &mut Spot {
        self.p.icon(glyph, r, 15.0, self.c.dim);
        self.spot(r, label, r.h / 2.0, act)
    }
    pub fn button(&mut self, r: Rect, glyph: Option<char>, label: &str, kind: Kind, act: Act) -> &mut Spot {
        let (look, fg) = match kind {
            Kind::Primary => (Some(Slab::Full), self.c.text),
            Kind::Normal => (Some(Slab::Rest), self.c.text),
            Kind::Quiet => (None, self.c.dim),
        };
        let q = (r.h / 2.0).min(14.0);
        if let Some(look) = look {
            self.slab(r, q, look);
        }
        match glyph {
            Some(gl) if label.is_empty() => self.p.icon(gl, r, 14.0, fg),
            Some(gl) => {
                let w = self.p.measure(label, 13.0, 600) + 22.0;
                let mut row = r.center(w.min(r.w - 12.0), r.h);
                self.p.icon(gl, row.cut_left(16.0), 14.0, fg);
                row.cut_left(6.0);
                self.text(label, row, 13.0, 600, fg);
            }
            None => self.center(label, r.inset(8.0, 0.0), 13.0, 600, fg),
        }
        self.spot(r, label, q, act)
    }
    /// The whole row is interactive. Padding positions only the switch itself.
    pub fn toggle(&mut self, r: Rect, pad: f32, radius: f32, on: bool, label: &str, act: Act) {
        self.draw_toggle(r, pad, on);
        self.spot(r, label, radius, act).role = Role::Toggle(on);
    }
    fn draw_toggle(&self, r: Rect, pad: f32, on: bool) {
        let t = rect(r.right() - pad - 42.0, r.cy() - 12.0, 42.0, 24.0);
        self.slab(t, 12.0, if on { Slab::Full } else { Slab::Sunk });
        let x = if on { t.right() - 12.0 } else { t.x + 12.0 };
        self.p.circle(
            x,
            t.cy(),
            8.5,
            if on {
                if self.c.dark {
                    self.c.text
                } else {
                    Color::WHITE
                }
            } else {
                self.c.dim
            },
        );
    }
    /// A thick slider with an icon inside.
    pub fn slider(&mut self, r: Rect, value: f32, glyph: Option<char>, label: &str, slide: Slide) {
        let v = value.clamp(0.0, 1.0);
        let q = r.h / 2.0;
        self.slab(r, q, Slab::Sunk);
        let fill = rect(r.x, r.y, (r.h + (r.w - r.h) * v).max(r.h), r.h);
        self.slab(fill, q, Slab::Full);
        // What to take hold of. It is thin, so that it never lies on the icon.
        let (w, h) = (4.0f32.min(r.h * 0.2), r.h * 0.42);
        self.p.fill(rect(fill.right() - r.h * 0.2 - w, r.cy() - h / 2.0, w, h), w / 2.0, if self.c.dark { self.c.text.alpha(0.9) } else { Color::WHITE });
        if let Some(gl) = glyph {
            self.p.icon(gl, rect(r.x, r.y, r.h, r.h), (r.h * 0.44).min(17.0), self.c.text);
        }
        let s = self.spot(r, label, q, Act::Slide(slide));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
    }
    pub fn segments(&mut self, r: Rect, items: &[(String, bool, Act)]) {
        self.slab(r, 12.0, Slab::Sunk);
        let cells = r.inset(3.0, 3.0).columns(items.len(), 3.0);
        for ((label, on, act), cell) in items.iter().zip(cells) {
            if *on {
                self.p.fill(cell, 9.5, self.c.raised.alpha(self.c.raised.a * 0.6));
                self.slab(cell, 9.5, Slab::Rest);
            }
            self.center(label, cell.inset(4.0, 0.0), 12.5, if *on { 600 } else { 400 }, if *on { self.c.text } else { self.c.dim });
            let s = self.spot(cell, label, 9.5, act.clone());
            s.role = Role::Radio(*on);
        }
    }
    pub fn field(&mut self, r: Rect, f: Field, placeholder: &str, glyph: Option<char>, size: f32) {
        let on = self.st.field == Some(f);
        let q = (r.h / 2.0).min(14.0);
        self.slab(r, q, Slab::Sunk);
        if on {
            self.p.fill(r, q, self.c.raised.alpha(self.c.raised.a * 0.5));
        }
        let mut a = r.inset(14.0, 0.0);
        if let Some(gl) = glyph {
            self.p.icon(gl, a.cut_left(18.0), 15.0, self.c.dim);
            a.cut_left(8.0);
        }
        let s = self.spot(r, placeholder, 14.0, Act::Field(f));
        s.role = Role::Field;
        s.glow = None;
        self.edit(a, f, placeholder, size);
    }
    /// The text of a field, its selection, inline IME composition and caret.
    pub fn edit(&mut self, a: Rect, f: Field, placeholder: &str, size: f32) {
        let empty = Default::default();
        let t = self.st.drafts.get(&f).unwrap_or(&empty);
        let on = self.st.field == Some(f);
        let secret = f == Field::WifiPassword;
        let mask = |s: String| if secret { "•".repeat(s.chars().count()) } else { s };
        let shown = mask(if on { t.display_text() } else { t.text.clone() });
        if shown.is_empty() {
            self.text(placeholder, a, size, 400, self.c.faint);
        }
        let x = |at: usize| {
            let prefix: String = shown.chars().take(at).collect();
            self.p.measure(&prefix, size, 400)
        };
        let caret = x(if on { t.display_caret() } else { t.caret });
        let preedit = on.then(|| t.preedit_range()).flatten().map(|(l, r)| (x(l), x(r)));
        let marked = if preedit.is_some() {
            None
        } else {
            let m = t.selection();
            (m.0 != m.1).then(|| (x(m.0), x(m.1)))
        };
        // Keep the caret in view.
        let shift = (caret - a.w + 4.0).max(0.0);
        self.out.edits.push((f, rect(a.x - shift, a.y, a.w + shift, a.h), size));
        self.p.clip(a.inset(-1.0, 0.0));
        if let Some((l, r)) = marked.filter(|_| on) {
            self.p.fill(rect(a.x + l - shift, a.cy() - size * 0.75, r - l, size * 1.5), 4.0, self.c.accent.alpha(0.35));
        }
        if !shown.is_empty() {
            self.text(&shown, rect(a.x - shift, a.y, a.w + shift + 1000.0, a.h), size, 400, self.c.text);
        }
        if let Some((l, r)) = preedit {
            let y = a.cy() + size * 0.65;
            self.p.fill(rect(a.x + l - shift, y, (r - l).max(2.0), 1.5), 0.75, self.c.accent.alpha(0.85));
        }
        self.p.unclip();
        if on {
            self.out.caret = Some(rect(a.x + caret - shift, a.cy() - size * 0.7, 1.6, size * 1.4));
        }
    }
    /// Draw an app or file picture, or its first letter until it arrives.
    pub fn picture(&self, i: &IconRef, r: Rect) {
        // Far out of sight there is no need to load anything either. A little way off, it is there before one gets to it.
        if !self.p.sees(r) {
            if let IconRef::App(k) = i {
                if self.p.soon(r, AHEAD) {
                    self.st.ask(k);
                }
            }
            return;
        }
        match i {
            IconRef::Glyph(gl) => self.p.icon(*gl, r, r.h * 0.56, self.c.text),
            IconRef::App(k) | IconRef::File(k) => match self.st.icon(k) {
                Some(b) => self.p.image_fit(&b, r, 1.0),
                None => letter(self.p, &self.c, &self.st.app_name(k), r),
            },
        }
    }
    /// Who a notification is from: their picture with the app in the corner, or just the app.
    pub fn sender(&self, n: &smooth_platform::notify::Note, r: Rect) {
        let app = if n.aumid.is_empty() { IconRef::Glyph(g::BELL) } else { IconRef::App(self.st.sender(n)) };
        match n.face.as_ref().filter(|_| self.p.sees(r)).and_then(|f| Some((self.st.icon(&format!("{}{}", crate::icons::FACE, f.path))?, f.round))) {
            Some((b, round)) => {
                self.p.image(&b, r, if round { r.h / 2.0 } else { r.h * 0.26 }, 1.0);
                if !n.aumid.is_empty() {
                    let s = (r.h * 0.5).round();
                    self.picture(&app, rect(r.right() - s + 3.0, r.bottom() - s + 3.0, s, s));
                }
            }
            None => self.picture(&app, r),
        }
    }
    pub fn empty(&self, r: Rect, glyph: char, title: &str, sub: &str) {
        let a = r.center(r.w - 40.0, 78.0);
        self.p.icon(glyph, rect(a.x, a.y, a.w, 26.0), 22.0, self.c.faint);
        self.center(title, rect(a.x, a.y + 32.0, a.w, 20.0), 13.0, 600, self.c.dim);
        self.center(sub, rect(a.x, a.y + 52.0, a.w, 18.0), 12.0, 400, self.c.faint);
    }
}

/// How high the light on something that is on can be, in units of the interface.
const GLOW: f32 = 62.0;
/// See `Ui::slab`. Only an edge, with light from above on it. What is on is lit by the accent from below, as the Start pill is.
pub fn slab(p: &Painter, c: &Palette, r: Rect, q: f32, look: Slab) {
    if !p.sees(r) {
        return;
    }
    let a = |v: f32| c.accent.alpha(v);
    // Light on black glass, and shade on white.
    let line = |v: f32| if c.dark { Color::WHITE.alpha(v) } else { Color::BLACK.alpha(v * 0.7) };
    // The light is no higher than this. Spread over something tall, each of its few steps would be a stripe one can see, above all in HDR.
    let tall = r.h > GLOW + 4.0;
    let up = |v: f32| 1.0 - GLOW / r.h.max(1.0) * (1.0 - v);
    let lit = |least: f32, most: f32, tile: [f32; 2]| match tall {
        true => vec![(0.0, a(least)), (up(0.25), a(least)), (up(0.55), a(least + (most - least) * 0.18)), (1.0, a(most))],
        false => vec![(0.0, a(least)), (0.4, a(tile[0])), (0.75, a(tile[1])), (1.0, a(most))],
    };
    let (fill, rim) = match look {
        Slab::Rest => {
            let (top, low) = match (c.dark, tall) {
                (true, true) => (0.013, 0.013),
                (true, false) => (0.02, 0.008),
                _ => (0.16, 0.064),
            };
            (vec![(0.0, Color::WHITE.alpha(top)), (1.0, Color::WHITE.alpha(low))], [(0.0, line(0.19)), (0.5, line(0.07)), (1.0, line(0.12))])
        }
        // Light collects at the bottom.
        Slab::Sunk => {
            let deep = if c.dark { Color::WHITE } else { Color::BLACK };
            (vec![(0.0, deep.alpha(0.03)), (1.0, deep.alpha(0.075))], [(0.0, line(0.08)), (0.5, line(0.06)), (1.0, line(0.2))])
        }
        Slab::Tinted => (lit(0.0, 0.46, [0.03, 0.17]), [(0.0, line(0.19)), (0.5, a(0.3)), (1.0, a(1.0))]),
        Slab::Full => (lit(0.05, 0.75, [0.14, 0.4]), [(0.0, line(0.24)), (0.5, a(0.5)), (1.0, a(1.0))]),
    };
    p.fill_gradient(r, q, &fill, false);
    p.stroke_gradient(r, q, 1.0, &rim);
}
/// How far from what shows the pictures are loaded.
const AHEAD: f32 = 1200.0;
pub fn letter(p: &Painter, c: &Palette, name: &str, r: Rect) {
    slab(p, c, r, r.h * 0.26, Slab::Rest);
    let l: String = name.chars().next().unwrap_or('?').to_uppercase().collect();
    p.text(&l, r, Ui::style(r.h * 0.5, 600, c.dim, Align::Center));
}

pub fn draw_sprite(p: &Painter, c: &Palette, d: &Drawn, r: Rect) {
    match d {
        Drawn::Icon(b, o) => p.image_fit(b, r, *o),
        Drawn::Letter(n) => letter(p, c, n, r),
        Drawn::Dot(col) => p.fill(r, r.h / 2.0, *col),
        Drawn::Folder(all) => {
            p.fill(r, r.h * 0.28, c.track);
            let (edge, gap) = (r.h * 0.13, r.h * 0.07);
            let s = (r.h - 2.0 * edge - gap) / 2.0;
            for (n, d) in all.iter().take(4).enumerate() {
                draw_sprite(p, c, d, rect(r.x + edge + (n % 2) as f32 * (s + gap), r.y + edge + (n / 2) as f32 * (s + gap), s, s));
            }
        }
        // Four drops around a point.
        Drawn::Mark => {
            for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                // Together a little smaller than the icons of apps beside it: full squares look larger than those.
                let (s, gap) = (r.h * 0.395, r.h * 0.052);
                let q = rect(r.cx() + if dx < 0.0 { -s - gap } else { gap }, r.cy() + if dy < 0.0 { -s - gap } else { gap }, s, s);
                p.fill(q, s * 0.38, if dx * dy > 0.0 { c.accent } else { c.accent.mix(c.text, 0.55) });
            }
        }
    }
}

/// `1,5 GB` style, short.
pub fn bytes(n: u64) -> String {
    let n = n as f64;
    let (v, u) = match n {
        n if n >= 1e12 => (n / 1099511627776.0, "TB"),
        n if n >= 1e9 => (n / 1073741824.0, "GB"),
        n if n >= 1e6 => (n / 1048576.0, "MB"),
        _ => (n / 1024.0, "KB"),
    };
    let s = if v >= 100.0 || u == "KB" { format!("{v:.0}") } else { format!("{v:.1}") };
    format!("{} {}", if smooth_core::i18n::decimal_comma() { s.replace('.', ",") } else { s }, smooth_core::i18n::tr(u))
}
