//! One screen: its two windows, the islands and whatever is open above them.
use crate::clips::Flight;
use crate::layout;
use crate::state::*;
use crate::surface::{px, Cx, Place, Surface};
use crate::ui::{Ctx, Spot};
use crate::views;
use crate::win;
use smooth_compose::pace::{self, Level};
use smooth_compose::parts::{Frame, Lens, Mark};
use smooth_compose::play::{Away, Carrier, Held, Touch};
use smooth_compose::{Aim, Backdrop, Behind, Bitmap, Gfx, Glass, GlassStyle, Layer, Liquid, LiquidPanel, Thumbs, OVER};
use smooth_core::config::{Edge, Island, Quality, Zone};
use smooth_core::{rect, Rect};
use smooth_motion::Motion;
use smooth_platform::taskbar::Strip;
use smooth_platform::util::Monitor;
use smooth_platform::wins::Landing;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;

/// Something open on a screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub what: What,
    pub monitor: isize,
    /// What it belongs to: an island, a button, the point of a click.
    pub from: Rect,
}

/// A window taken from the bar by its picture, on its way to another place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cargo {
    pub win: isize,
    /// The pointer, on the desktop, and where on the picture it holds it, in units of the interface.
    pub at: (i32, i32),
    pub grip: (f32, f32),
    /// The part of the desktop where letting go puts it back.
    pub home: Rect,
    /// Where it goes when it is let go now, if anywhere.
    pub to: Option<Landing>,
}

/// Which island a panel grows out of, if it does.
pub fn grows_from(st: &State, w: &What) -> Option<Island> {
    // An open folder is the bar itself, not something next to it. The notification icons are a card above their arrow.
    if st.cfg.bar.floating_panels && !matches!(w, What::AppFolder(_)) || *w == What::Quick(Quick::Icons) {
        None
    } else {
        panel_owner(w)
    }
}

/// The island that normally expands, even when the panel is set to float.
pub fn panel_owner(w: &What) -> Option<Island> {
    match w {
        What::Home | What::Start | What::Hub | What::Code | What::Clips | What::Shot | What::Update => Some(Island::Pill),
        What::Quick(_) => Some(Island::Status),
        What::AppFolder(_) => Some(Island::Apps),
        _ => None,
    }
}
/// While one of these is open, the empty places of the bar are the bar's too: a click there closes it, and does not reach the
/// window behind. Previews come and go by pointing, so they leave clicks alone.
fn holds_the_bar(w: &What) -> bool {
    matches!(w, What::Widget(_)) || panel_owner(w).is_some() && !matches!(w, What::Shot)
}
/// How soon to look again at something that moves.
const SOON: Duration = Duration::from_millis(12);
/// How far beside a part of a pill the pointer still means it.
const BETWEEN: f32 = 12.0;
/// This close beside a pill that came out alone, the pointer at the edge still means the pill. Its last button is at its end.
const BESIDE: f32 = 24.0;
/// How long a bar that hides stays after something of it was closed.
const STAY: Duration = Duration::from_secs(1);
/// Whoever has just closed something may want the next thing on the bar, so it does not leave at once.
#[derive(Default)]
struct Stay {
    used: bool,
    until: Option<Instant>,
}
impl Stay {
    fn until(&mut self, used: bool, now: Instant) -> Option<Instant> {
        if std::mem::replace(&mut self.used, used) && !used {
            self.until = Some(now + STAY);
        }
        self.until = self.until.filter(|t| *t > now);
        self.until
    }
}

/// The whole row of the bar, from one side of the screen to the other.
fn row(edge: Edge, w: f32, h: f32) -> Rect {
    rect(0.0, if edge == Edge::Bottom { h - layout::STRIP } else { 0.0 }, w, layout::STRIP)
}
pub fn in_the_middle(w: &What) -> bool {
    matches!(w, What::Settings(_) | What::Welcome(_) | What::Switcher)
}

/// How much of the bar a screen shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Here,
    /// Only the pill, because it has something to say.
    Pill,
    /// Only the one with the music, because the volume was changed.
    Sound,
    /// These two.
    Both,
    /// Nothing of it, but there is a panel in the middle of the screen.
    Panel,
    /// Nothing at all, and the window is gone too.
    Gone,
}

/// What decides about that.
#[derive(Clone, Copy, Debug, Default)]
pub struct Scene {
    /// The bar is not wanted right now.
    pub away: bool,
    /// The pointer called it back.
    pub revealed: bool,
    /// Something belonging to the bar is open.
    pub used: bool,
    pub middle: bool,
    pub news: bool,
    /// The volume was changed.
    pub loud: bool,
}
impl Side {
    pub fn of(s: Scene) -> Side {
        match s {
            _ if !s.away || s.revealed || s.used => Side::Here,
            _ if s.news && s.loud => Side::Both,
            _ if s.news => Side::Pill,
            _ if s.loud => Side::Sound,
            _ if s.middle => Side::Panel,
            _ => Side::Gone,
        }
    }
    pub fn shows(self, i: Island) -> bool {
        match self {
            Side::Here => true,
            Side::Pill => i == Island::Pill,
            Side::Sound => i == Island::Status,
            Side::Both => matches!(i, Island::Pill | Island::Status),
            Side::Panel | Side::Gone => false,
        }
    }
    /// Is there something of the bar, but not all of it?
    fn some(self) -> bool {
        matches!(self, Side::Pill | Side::Sound | Side::Both)
    }
}

fn taken(side: Side, bar: impl IntoIterator<Item = (Island, Rect)>, x: f32) -> bool {
    side.some() && bar.into_iter().any(|(i, r)| side.shows(i) && x >= r.x - BESIDE && x <= r.right() + BESIDE)
}

#[derive(Default, Clone)]
pub struct Shown {
    pub panel: Option<Panel>,
    pub menu: Option<Panel>,
    pub tip: Option<Panel>,
    /// The colour preview outlives hover and the bar itself.
    pub picker: Option<Panel>,
    /// An island under the pointer while it is being dragged, on which screen, and the pointer's place.
    pub held: Option<(isize, Island, f32)>,
    pub cargo: Option<Cargo>,
}

/// The layers of a screen, from the top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Menu,
    /// The open folder of Start.
    Fold,
    Sheet,
    Pop,
    Bar(Island),
}

pub struct Overlay {
    pub m: Monitor,
    pub scale: f32,
    pub ctx: Ctx,
    pub show: isize,
    pub input: isize,
    pub input_bounds: (i32, i32, i32, i32),
    gfx: Rc<Gfx>,
    _target: DesktopWindowTarget,
    /// The islands, and what opens above them.
    bars: ContainerVisual,
    panels: ContainerVisual,
    touch: Touch,
    style: GlassStyle,
    wall: Option<Layer>,
    lens: Lens,
    thumbs: Thumbs,
    thumbs_at: Option<Instant>,
    thumbs_for: Vec<(isize, Rect)>,
    strip: Option<Strip>,
    strip_at: Option<Instant>,
    pub bar: Vec<(Island, Surface)>,
    /// What takes each of them over the edge and back.
    carriers: Vec<(Island, Carrier)>,
    /// Live pictures of the windows under the bar, for the edge of the glass.
    behind: Option<Behind>,
    /// The glass of the apps and the drop on it, if they are drawn by us, and where the pointer is over them.
    liquid: Option<Liquid>,
    points: Option<f32>,
    /// Which pill the drop is on, and whether one that is pointed at is still too high for it, on its way back from a panel.
    on: Option<Island>,
    shrinks: bool,
    /// How much of the bar there was before this.
    before: Side,
    /// Until when islands are on their way over the edge, or back, while another one stays.
    sinks: Option<Instant>,
    /// Until when the apps are on their way back onto the screen.
    lands: Option<Instant>,
    /// How often it could not be made. Then the glass stays as it is.
    unmade: u32,
    /// Where glass was when we last looked for the windows behind it, and which there were.
    looked: Option<(Looked, Vec<isize>)>,
    /// When a panel that opens or closes has come to rest.
    rests_at: Option<Instant>,
    pop: Option<Surface>,
    sheet: Option<Surface>,
    menu: Option<Surface>,
    fold: Option<Surface>,
    tip: Option<Surface>,
    /// The picture under the pointer, and the outline and the shade of the place the window goes to.
    cargo: Option<Surface>,
    target: Option<Mark>,
    /// The same for the island that is being dragged.
    landing: Option<[Frame; 2]>,
    leaving: Vec<(Surface, Option<Carrier>)>,
    /// Drag previews fading out after a drop, and when to remove them.
    fading_drags: Vec<(ContainerVisual, Instant)>,
    /// Only one screenshot can own the pill. Fading clipboard drags are independent.
    shot_flight: Option<ContainerVisual>,
    /// What is being dragged out of the stash.
    held: Option<Held>,
    region: Vec<(i32, i32, i32, i32, i32)>,
    pub side: Side,
    /// The pill is out without the others, so it takes the middle of the screen.
    alone: bool,
    /// What was out of sight goes to its new place unseen.
    unseen: bool,
    /// Something is full screen here, and the edge belongs to it.
    kept_off: bool,
    hide_at: Option<Instant>,
    /// Takes the clicks beside what is open, and whether it is up.
    guard: (isize, bool),
    stay: Stay,
}

impl Overlay {
    pub fn new(gfx: &Rc<Gfx>, st: &State, m: &Monitor) -> Result<Overlay> {
        let (show, input) = win::pair(m.x, m.y, m.w, m.h)?;
        let made = win::guard(m.x, m.y, m.w, m.h).and_then(|guard| Self::inside(gfx, st, m, show, input, guard).inspect_err(|_| win::destroy(guard)));
        made.inspect_err(|_| {
            win::destroy(input);
            win::destroy(show);
        })
    }
    fn inside(gfx: &Rc<Gfx>, st: &State, m: &Monitor, show: isize, input: isize, guard: isize) -> Result<Overlay> {
        let scale = m.scale * st.cfg.general.size.factor();
        let c = &gfx.compositor;
        // Not the topmost layer: live pictures of windows go above it.
        let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(smooth_platform::util::hwnd(show), false)? };
        let root = c.CreateContainerVisual()?;
        target.SetRoot(&root)?;
        let (bars, panels) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        let glow = st.pal.accent;
        let touch = Touch::new(gfx, (620.0 * scale, 150.0 * scale), glow.alpha(0.55))?;
        let behind = Behind::new(
            gfx,
            show,
            (m.w as f32, m.h as f32),
            smooth_compose::glass::BAR_HAZE * scale,
            smooth_compose::glass::BAR_BEND,
            (smooth_compose::glass::HAZE.0 * scale, smooth_compose::glass::HAZE.1 * scale),
        );
        if let Some(b) = &behind {
            root.Children()?.InsertAtBottom(&b.hidden)?;
        }
        root.Children()?.InsertAtTop(&touch.visual)?;
        root.Children()?.InsertAtTop(&bars)?;
        root.Children()?.InsertAtTop(&panels)?;
        let o = Overlay {
            ctx: Ctx { apps: 0, monitor: m.id, w: m.w as f32 / scale, h: m.h as f32 / scale },
            m: m.clone(),
            scale,
            show,
            input,
            input_bounds: (0, 0, 1, 1),
            gfx: gfx.clone(),
            _target: target,
            bars,
            panels,
            touch,
            style: GlassStyle::new(gfx, Backdrop::Solid, scale, Self::shadow(st), None)?,
            behind,
            liquid: None,
            points: None,
            on: None,
            shrinks: false,
            before: Side::Here,
            sinks: None,
            lands: None,
            unmade: 0,
            looked: None,
            rests_at: None,
            wall: None,
            lens: Lens::new(gfx)?,
            thumbs: Thumbs::new(show),
            thumbs_at: None,
            thumbs_for: vec![],
            strip: None,
            strip_at: None,
            bar: vec![],
            carriers: vec![],
            pop: None,
            sheet: None,
            menu: None,
            fold: None,
            tip: None,
            cargo: None,
            target: None,
            landing: None,
            leaving: vec![],
            fading_drags: vec![],
            shot_flight: None,
            held: None,
            region: vec![],
            side: Side::Here,
            alone: false,
            unseen: false,
            kept_off: false,
            hide_at: None,
            guard: (guard, false),
            stay: Stay::default(),
        };
        win::visible(show, true);
        win::visible(input, true);
        Ok(o)
    }
    fn shadow(st: &State) -> f32 {
        if st.pal.dark {
            1.0
        } else {
            0.55
        }
    }
    /// Whether the picture of a window that is being dragged is on this screen.
    pub fn carries(&self) -> bool {
        self.cargo.is_some()
    }
    /// Pixels of the window as units of the interface.
    pub fn point(&self, x: i32, y: i32) -> (f32, f32) {
        (x as f32 / self.scale, y as f32 / self.scale)
    }
    /// Pixels of the desktop as units of the interface on this screen.
    pub fn desktop_point(&self, sx: i32, sy: i32) -> (f32, f32) {
        self.point(sx - self.m.x, sy - self.m.y)
    }

    /// Glass made of a blurred picture of the wallpaper; `None` for live blur or a plain colour.
    pub fn restyle(&mut self, st: &State, motion: Motion, solid: bool, wall: Option<&Rc<Bitmap>>) -> Result<()> {
        let backdrop = match wall {
            _ if solid => Backdrop::Solid,
            Some(b) => {
                let l = self.gfx.layer()?;
                l.paint(b.w as f32, b.h as f32, 1.0, |p| p.image(b, p.area(), 0.0, 1.0))?;
                l.stretch()?;
                let brush = l.brush().cast()?;
                self.wall = Some(l);
                Backdrop::Wallpaper(brush)
            }
            None => Backdrop::Live,
        };
        self.style = GlassStyle::new(&self.gfx, backdrop, self.scale, Self::shadow(st), self.behind.as_ref().map(|b| b.pictures()))?;
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        for s in self.bar.iter_mut().map(|b| &mut b.1).chain([&mut self.pop, &mut self.sheet, &mut self.fold, &mut self.menu, &mut self.tip, &mut self.cargo].into_iter().flatten()) {
            s.redo(&cx, &self.style)?;
        }
        if let Some((_, s)) = self.bar.iter().find(|b| b.0 == Island::Pill) {
            s.glass.glow(st.pal.accent, self.scale)?;
        }
        self.target = None;
        Ok(())
    }

    /// Keep maximised windows off the bar.
    pub fn reserve(&mut self, st: &State, on: bool) {
        if !on {
            self.strip = None;
            self.strip_at = None;
            return;
        }
        let height = (layout::STRIP * self.scale).round() as i32;
        self.strip.get_or_insert_with(|| Strip::new(self.show, win::STRIP)).set(&self.m, st.cfg.bar.edge == Edge::Top, height);
        self.strip_at = Some(Instant::now());
    }
    /// Re-apply the reserved strip if Explorer dropped it from this screen's work area.
    pub fn check_strip(&mut self, st: &State) {
        if self.strip.is_none() || self.strip_at.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) {
            return;
        }
        let height = (layout::STRIP * self.scale).round() as i32;
        let top = st.cfg.bar.edge == Edge::Top;
        if smooth_platform::taskbar::work_area(self.m.id).is_some_and(|w| smooth_platform::taskbar::strip_uncovered(w, &self.m, top, height)) {
            self.reserve(st, true);
        }
    }
    /// The part of the monitor the bar needs, down to the edge: `left, top, right, bottom`.
    pub fn area(&self, st: &State) -> (i32, i32, i32, i32) {
        let (m, h) = (&self.m, ((layout::STRIP + 4.0 - layout::MARGIN) * self.scale).round() as i32);
        match st.cfg.bar.edge {
            Edge::Bottom => (m.x, m.y + m.h - h, m.x + m.w, m.y + m.h),
            Edge::Top => (m.x, m.y, m.x + m.w, m.y + h),
        }
    }
    /// The same, with the open panel if that is where something is pointed at: what a program shows beside it is not to
    /// cover the panel.
    pub fn area_of(&self, st: &State, s: Slot) -> (i32, i32, i32, i32) {
        let bar = self.area(st);
        match self.surface(s) {
            Some(p) if beside_the_bar(s, &p.what) => with_panel(bar, st.cfg.bar.edge, px(p.rect, self.scale).offset(self.m.x as f32, self.m.y as f32), 4.0 * self.scale),
            _ => bar,
        }
    }
    pub fn bends(&self) -> bool {
        self.behind.is_some()
    }
    /// Whether any glass of the bar can be seen.
    pub fn in_sight(&self) -> bool {
        self.side != Side::Gone || self.hide_at.is_some()
    }
    /// Bring the live pictures behind the glass up to date. Returns the windows in them; none while nothing bends.
    /// `anew`: the windows may be others. Without that it is only done if the glass is somewhere else now.
    pub fn look_behind(&mut self, on: bool, anew: bool) -> Vec<isize> {
        if on && !self.in_sight() {
            // They stay as they are, or they would have to be made just when the bar slides in. Unseen they cost nothing.
            self.looked = None;
            return vec![];
        }
        // Until it is really out of sight.
        let going = self.hide_at.is_some();
        let m = &self.m;
        let around = |all: Option<Rect>| {
            all.map(|r| {
                // On its way it may swing over its place.
                let r = px(r, self.scale).inset(-40.0, -40.0);
                ((r.x as i32).max(0), (r.y as i32).max(0), (r.right() as i32).min(m.w), (r.bottom() as i32).min(m.h))
            })
        };
        let both = |a: Rect, b: Rect| {
            let (x, y) = (a.x.min(b.x), a.y.min(b.y));
            rect(x, y, a.right().max(b.right()) - x, a.bottom().max(b.bottom()) - y)
        };
        let shown = || self.bar.iter().filter(|b| going || self.side.shows(b.0)).map(|b| &b.1);
        let resting = |s: &&Surface| matches!(s.what, What::Island(_));
        let bar = around(shown().filter(resting).map(|s| s.rect).reduce(both));
        let panel = around(shown().filter(|s| !resting(s)).chain(self.pop.iter()).map(|s| s.rect).reduce(both));
        // All islands have their middle at one height, except for a pill that has grown for a message.
        let line = shown().filter(resting).map(|s| s.rect).find(|r| r.h <= views::bar::PILL_H).map(|r| r.cy() * self.scale);
        let mut over: Vec<_> = [&self.sheet, &self.menu, &self.tip].into_iter().flatten().filter_map(|s| around(Some(s.rect))).collect();
        if self.cargo.is_some() {
            // That may go anywhere.
            over.push((0, 0, m.w, m.h));
        }
        let Some(behind) = &mut self.behind else { return vec![] };
        let now = (on, bar, panel, over.clone(), line.map(|l| l as i32));
        if !anew && self.looked.as_ref().is_some_and(|l| l.0 == now) {
            return self.looked.as_ref().map(|l| l.1.clone()).unwrap_or_default();
        }
        let mut list: Vec<smooth_platform::behind::Place> = vec![];
        if on {
            for (part, high) in [(bar, false), (panel, true)] {
                let Some((l, t, r, b)) = part else { continue };
                let _ = behind.frame(high, (l, t, r, b), line.unwrap_or((t + b) as f32 / 2.0));
                // What is only under one of them goes in as well, where it belongs in the order.
                let there = smooth_platform::behind::list((l + m.x, t + m.y, r + m.x, b + m.y));
                list = smooth_platform::behind::merged(list, there);
            }
            // The same for what lies over those, or somewhere else.
            for (l, t, r, b) in over {
                list = smooth_platform::behind::merged(list, smooth_platform::behind::list((l + m.x, t + m.y, r + m.x, b + m.y)));
            }
        }
        let (dx, dy) = (self.m.x, self.m.y);
        behind.show(&list.iter().map(|(h, (l, t, r, b))| (*h, (l - dx, t - dy, r - dx, b - dy))).collect::<Vec<_>>());
        let list: Vec<isize> = list.into_iter().map(|l| l.0).collect();
        self.looked = Some((now, list.clone()));
        list
    }
    pub fn forget_strip(&mut self) {
        self.strip = None;
        self.strip_at = None;
    }

    /// Marks where the island on the pointer will go when it is let go.
    fn show_landing(&mut self, st: &State, motion: Motion, to: Option<Rect>) -> Result<()> {
        let k = self.scale;
        if let Some(r) = to {
            if self.landing.is_none() {
                let (size, accent) = ((self.m.w as f32, self.m.h as f32), st.pal.accent);
                let f = [Frame::new(&self.gfx, size, (2.0 * k).round(), accent)?, Frame::new(&self.gfx, size, 0.0, accent.alpha(0.16))?];
                for f in &f {
                    self.bars.Children()?.InsertAtBottom(&f.visual)?;
                }
                self.landing = Some(f);
            }
            for f in self.landing.iter().flatten() {
                f.go(px(r, k), r.h / 2.0 * k, motion.follow(), motion.popover())?;
            }
        } else if let Some(f) = self.landing.take() {
            for f in f {
                self.bars.Children()?.Remove(&f.visual)?;
            }
        }
        Ok(())
    }
    /// Bring everything on this screen in line with the state.
    pub fn refresh(&mut self, st: &State, motion: Motion, shown: &Shown, dirty: u32) -> Result<()> {
        let began = Instant::now();
        let sh = self.gfx.shared.clone();
        let mine = |p: &Option<Panel>| p.clone().filter(|p| p.monitor == self.m.id);
        let (panel, menu, tip) = (mine(&shown.panel), mine(&shown.menu), mine(&shown.picker).or_else(|| mine(&shown.tip)));
        let grown = panel.as_ref().and_then(|p| Some((grows_from(st, &p.what)?, views::size(st, &sh, self.ctx, &p.what))));
        // An open folder is where it was clicked, so the pointer is in it already. There it stays, whatever happens to the row meanwhile.
        let spot = panel.as_ref().and_then(|p| {
            let (What::AppFolder(id), s) = (&p.what, self.surface(Slot::Bar(Island::Apps))?) else { return None };
            let find = |f: &dyn Fn(&&Spot) -> bool| s.page.out.spots.iter().find(f).map(|b| b.r.cx() + s.rect.x);
            let more = |b: &&Spot| matches!(b.act, Act::Toggle(What::Widget(Island::Apps)));
            Some(find(&|b| b.drag.as_ref() == Some(id)).or_else(|| find(&more)).unwrap_or(s.rect.cx()))
        });
        let mut places = layout::islands_at(st, &sh, &mut self.ctx, grown, spot);
        // Adding a pin changes the width of the whole bar. Keep the switches under the pointer.
        if matches!(panel.as_ref().map(|p| &p.what), Some(What::Quick(Quick::Tray))) {
            let old = self.surface(Slot::Bar(Island::Status)).filter(|s| s.what == What::Quick(Quick::Tray));
            if let (Some(old), Some((_, new))) = (old, places.iter().find(|p| p.0 == Island::Status)) {
                let dx = old.rect.x - new.x;
                places.retain_mut(|(i, r)| {
                    r.x += dx;
                    *i == Island::Status || (r.x >= layout::MARGIN && r.right() <= self.ctx.w - layout::MARGIN)
                });
            }
        }
        if self.alone {
            let music = places.iter().find(|p| p.0 == Island::Status).map(|p| p.1).filter(|_| self.out() == Side::Both);
            if let Some(p) = places.iter_mut().find(|p| p.0 == Island::Pill) {
                let x = match layout::zone_of(st, self.m.id, Island::Pill) {
                    Zone::Left => layout::MARGIN,
                    Zone::Middle => ((self.ctx.w - p.1.w) / 2.0).round(),
                    Zone::Right => self.ctx.w - layout::MARGIN - p.1.w,
                };
                // Unless the music is there.
                if music.is_none_or(|m| x + p.1.w + layout::GAP <= m.x || m.right() + layout::GAP <= x) {
                    p.1.x = x;
                }
            }
        }
        let mut landing = None;
        let held = shown.held.filter(|h| h.0 == self.m.id).map(|h| (h.1, h.2));
        if let Some((i, x)) = held {
            if let Some(p) = places.iter_mut().find(|p| p.0 == i) {
                landing = Some(p.1);
                p.1.x = x - p.1.w / 2.0;
            }
        }
        self.show_landing(st, motion, landing)?;
        let same = |b: &(Island, Surface)| matches!(b.1.what, What::Island(_)) == !grown.is_some_and(|(owner, _)| owner == b.0);
        if !self.bar.is_empty() && (!self.bar.iter().all(same) || panel.is_some() != self.pop.is_some() && grown.is_none()) {
            self.rests_at = Some(Instant::now() + Duration::from_millis(900));
        }
        let bottom = st.cfg.bar.edge == Edge::Bottom;
        let edge = if bottom { (0.5, 1.0) } else { (0.5, 0.0) };
        // What is at a side grows and shrinks away from it, so what is on that end stays where it is.
        let side = |i| match layout::zone_of(st, self.m.id, i) {
            Zone::Left => 0.0,
            Zone::Middle => 0.5,
            Zone::Right => 1.0,
        };
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let size = (self.m.w as f32, self.m.h as f32);
        let first = self.bar.is_empty();
        let unseen = std::mem::take(&mut self.unseen);

        let mut old = std::mem::take(&mut self.bar);
        // Opening a folder closes the row of apps around it. Everything beside a changing island goes along with it, or it would run into that.
        let folder = |w: &What| matches!(w, What::AppFolder(_));
        let row = panel.as_ref().is_some_and(|p| folder(&p.what)) || old.iter().any(|b| folder(&b.1.what));
        let along = if row { motion.wobble() } else { motion.pour().map(|p| p.0) };
        for (i, r) in &places {
            let what = panel.as_ref().map(|p| &p.what).filter(|_| grown.is_some_and(|(owner, _)| owner == *i)).cloned().unwrap_or(What::Island(*i));
            match old.iter().position(|b| b.0 == *i) {
                Some(k) => {
                    let (_, mut s) = old.remove(k);
                    if s.what == What::Hub && what == What::Hub || folder(&s.what) || folder(&what) {
                        // Its sides come and go. What is between them must not move meanwhile, so that is where it is held.
                        if s.rect.w != r.w {
                            s.glass.set_anchor(((r.x - s.rect.x) / (s.rect.w - r.w)).clamp(0.0, 1.0), edge.1)?;
                        }
                    } else if *i != Island::Apps || s.rect.w != r.w {
                        // The row of apps may still be on its way back from a folder, and would stop short.
                        s.glass.set_anchor(side(*i), edge.1)?;
                    }
                    let held = held.is_some_and(|h| h.0 == *i);
                    let opens = matches!(s.what, What::Island(_)) && !matches!(what, What::Island(_));
                    // Growing swings a little, going back does not.
                    let spring = match panel {
                        _ if held || unseen => None,
                        _ if row => along,
                        None if r.w <= s.rect.w && r.h <= s.rect.h => motion.retreat(),
                        Some(_) => along,
                        None => motion.panel(),
                    };
                    s.pours = opens && !row;
                    s.update(&cx, &what, *r, dirty, spring)?;
                    if opens || held {
                        // Panels lie above the other islands.
                        if let Some((_, c)) = self.carriers.iter().find(|c| c.0 == *i) {
                            self.bars.Children()?.Remove(&c.visual)?;
                            self.bars.Children()?.InsertAtTop(&c.visual)?;
                        }
                    }
                    if *i == Island::Pill {
                        s.page.turn(&cx, panel.as_ref().is_some_and(|p| p.what.has_start()))?;
                    }
                    self.bar.push((*i, s));
                }
                None => {
                    let s = Surface::new(&cx, &self.style, size, &what, *r, (side(*i), edge.1))?;
                    if *i == Island::Pill {
                        // It tells this one from the others.
                        s.glass.glow(st.pal.accent, self.scale)?;
                    }
                    let c = Carrier::new(&self.gfx, &s.glass)?;
                    self.bars.Children()?.InsertAtTop(&c.visual)?;
                    if first || !self.side.shows(*i) {
                        c.stow()?;
                        s.glass.show()?;
                    } else {
                        s.glass.pop_in(px(*r, self.scale).center_point(), motion.popover())?;
                    }
                    self.carriers.push((*i, c));
                    self.bar.push((*i, s));
                }
            }
        }
        for (i, s) in old {
            s.glass.pop_out(motion.popover())?;
            let c = self.carriers.iter().position(|c| c.0 == i).map(|k| self.carriers.remove(k).1);
            self.leaving.push((s, c));
        }

        if first {
            self.carry(st, motion, None, |i| self.side.shows(i).then_some(true));
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };

        // What floats: at most one popover, one sheet, one menu, one tooltip.
        let floating = |p: &Option<Panel>, sheet: bool| p.clone().filter(|p| grown.is_none() && in_the_middle(&p.what) == sheet);
        // Magnified apps reach above the bar, and so does the drop that is over them.
        let high = st.cfg.bar.magnify || self.liquid.is_some();
        let apps = places.iter().find(|i| i.0 == Island::Apps && high).map(|i| i.1);
        let on_apps = |p: &Panel| apps.is_some_and(|a| a.contains(p.from.cx(), p.from.cy()));
        let dropped = self.liquid.is_some();
        let on_bar = |p: &Panel| dropped && places.iter().any(|i| i.1.contains(p.from.cx(), p.from.cy()));
        let rect_of = |p: &Panel| {
            let s = views::size(st, &sh, cx.ctx, &p.what);
            match &p.what {
                w if in_the_middle(w) => layout::middle(cx.ctx, s),
                What::Menu(_) => layout::at(st, cx.ctx, p.from.x, p.from.y, s),
                What::Tip(_) => layout::above(
                    st,
                    cx.ctx,
                    p.from,
                    s,
                    if on_apps(p) {
                        19.0
                    } else if on_bar(p) {
                        17.0
                    } else {
                        9.0
                    },
                ),
                w if st.cfg.bar.floating_panels && panel_owner(w).is_some() => layout::popover(st, cx.ctx, p.from, s),
                _ => layout::above(st, cx.ctx, p.from, s, if on_apps(p) || on_bar(p) { 17.0 } else { 10.0 }),
            }
        };
        // An open folder of Start lies over the panel, below menus.
        let start = panel.as_ref().map(|p| &p.what).filter(|w| w.has_start() && !views::start::searching(st));
        let host = start.and_then(|w| self.bar.iter().map(|b| &b.1).chain(self.pop.iter()).find(|s| s.what == *w)).map(|s| s.rect);
        let open = host.zip(st.folder.as_ref().filter(|id| st.start_folder(id).is_some())).map(|(r, id)| {
            let part = if start == Some(&What::Hub) { views::hub::start_part(st, cx.ctx, r) } else { r };
            (What::StartFolder(id.clone()), views::start::fold_place(st, id, part))
        });
        if self.fold.as_ref().is_some_and(|s| open.as_ref().is_none_or(|o| o.0 != s.what)) {
            let s = self.fold.take().unwrap();
            s.glass.pop_out(motion.popover().mul_f32(0.8))?;
            self.leaving.push((s, None));
        }
        match (&mut self.fold, open) {
            (Some(s), Some((what, r))) => s.update(&cx, &what, r, dirty, motion.panel())?,
            (fold, Some((what, r))) => {
                // Out of its tile.
                let at = (st.folder_from.cx().clamp(r.x, r.right()), st.folder_from.cy().clamp(r.y, r.bottom()));
                let s = Surface::new(&cx, &self.style, size, &what, r, ((at.0 - r.x) / r.w.max(1.0), (at.1 - r.y) / r.h.max(1.0)))?;
                self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                s.drop_in(&cx, at)?;
                *fold = Some(s);
            }
            (_, None) => {}
        }

        let slots = [(&mut self.pop, floating(&panel, false), edge), (&mut self.sheet, floating(&panel, true), (0.5, 0.5)), (&mut self.menu, menu, (0.0, 0.0)), (&mut self.tip, tip, edge)];
        for (slot, want, anchor) in slots {
            match (slot.as_mut(), want) {
                (Some(s), Some(p)) => {
                    let r = rect_of(&p);
                    let jump = matches!(p.what, What::Menu(_)) && s.what != p.what;
                    // From one app to the next the pointer is waiting for the pictures.
                    let quick = s.what == p.what || matches!((&s.what, &p.what), (What::Windows(_), What::Windows(_)));
                    s.update(&cx, &p.what, r, dirty, if jump { None } else { motion.follow().filter(|_| quick).or(motion.panel()) })?;
                }
                (None, Some(p)) if matches!(p.what, What::Menu(_)) => {
                    // It runs out of the place that was clicked, or out of the side next to that.
                    let r = rect_of(&p);
                    let at = (p.from.x.clamp(r.x, r.right()), p.from.y.clamp(r.y, r.bottom()));
                    let s = Surface::new(&cx, &self.style, size, &p.what, r, ((at.0 - r.x) / r.w.max(1.0), (at.1 - r.y) / r.h.max(1.0)))?;
                    self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                    s.drop_in(&cx, at)?;
                    *slot = Some(s);
                }
                (None, Some(p)) => {
                    let r = rect_of(&p);
                    let s = Surface::new(&cx, &self.style, size, &p.what, r, anchor)?;
                    self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                    let at = match &p.what {
                        _ if anchor == (0.5, 0.5) => (r.cx(), r.cy()),
                        _ => (p.from.cx(), if bottom { r.bottom() } else { r.y }),
                    };
                    let time = if p.what == What::Switcher { motion.popover().mul_f32(0.6) } else { motion.popover() };
                    s.glass.pop_in((at.0 * self.scale, at.1 * self.scale), time)?;
                    *slot = Some(s);
                }
                (Some(_), None) => {
                    let s = slot.take().unwrap();
                    s.glass.pop_out(motion.popover().mul_f32(0.8))?;
                    self.leaving.push((s, None));
                }
                (None, None) => {}
            }
        }
        // Everything is on its way now. The rest takes a few milliseconds, on a slow computer many, and the glass that is drawn along with it must not
        // set out before it.
        let over = [&self.pop, &self.sheet, &self.fold, &self.menu, &self.tip].into_iter().flatten();
        let moving: Vec<&Glass> = self.bar.iter().map(|b| &b.1).chain(over).chain(self.leaving.iter().map(|l| &l.0)).map(|s| &s.glass).filter(|g| g.set_out(began)).collect();
        if let Some(now) = (!moving.is_empty()).then(|| self.gfx.send()).flatten() {
            moving.iter().for_each(|g| g.sent(began, now));
        }
        self.flood(st);
        self.haul(st, motion, shown.cargo.as_ref(), dirty)?;
        if self.cargo.is_none() {
            self.pictures(motion);
        }
        self.mask(st);
        Ok(())
    }

    /// The pills are glass that is drawn by us, as long as they are pills, and over what is pointed at there is a drop.
    fn flood(&mut self, st: &State) {
        if self.liquid.as_ref().is_some_and(|l| l.dead()) {
            self.unmade += 1;
            self.liquid = None;
        }
        let want = match st.cfg.look.quality {
            Quality::Auto => None,
            Quality::Best => Some(Level::Full),
            Quality::Simple => Some(Level::Light),
        };
        // This graphics card cannot keep up with any of it. What is open stays as it is until it closes.
        let plain = want.is_none() && pace::known().is_some_and(|k| k.1 == Level::Plain) && self.liquid.as_ref().is_none_or(|l| !l.has_panes());
        if plain || !st.cfg.look.effects || self.unmade >= 3 || !matches!(self.style.backdrop, Backdrop::Live) {
            self.liquid = None;
        } else if let (None, Some(b), Ok(root)) = (&self.liquid, &self.behind, self.bars.Parent()) {
            let size = (self.m.w as f32, self.m.h as f32);
            match Liquid::new(&self.gfx, b, &root, &self.bars, size, st.cfg.bar.edge == Edge::Top, self.scale, smooth_platform::util::white(&self.m.name), want) {
                Ok(l) => self.liquid = Some(l),
                Err(_) => self.unmade += 1,
            }
        }

        if let Some(l) = &self.liquid {
            l.dress(st.pal.accent, !st.pal.dark);
            l.limit(want);
        }
        self.flow();
        if self.liquid.is_none() {
            // Nobody lies over the glass of the compositor any more.
            let over = [&self.pop, &self.sheet, &self.fold, &self.menu, &self.tip, &self.cargo].into_iter().flatten();
            self.bar.iter().map(|b| &b.1).chain(over).chain(self.leaving.iter().map(|l| &l.0)).for_each(|s| s.glass.cover(false));
        }
        for (_, s) in &mut self.bar {
            if self.liquid.is_none() {
                let _ = s.glass.bare(None);
            }
            // The drop says what is pointed at, so nothing has to light up as well.
            s.page.still = self.liquid.is_some();
        }
        for s in [&mut self.pop, &mut self.fold].into_iter().flatten() {
            s.page.still = self.liquid.is_some();
        }
        self.pane();
        self.drip();
    }
    /// Panels get the same glass while they are there.
    fn pane(&mut self) {
        let (Some(l), Some(b)) = (&mut self.liquid, &self.behind) else { return };
        fn panel(s: &Surface, grown: bool, open: bool) -> LiquidPanel<'_> {
            LiquidPanel { glass: &s.glass, grown, open, below: vec![], glides: false, drops: true, frosted: None, edge: None, rides: false, room: None }
        }
        let bars = self.bar.iter().map(|b| panel(&b.1, true, true));
        let pop = self.pop.iter().map(|s| panel(s, false, true));
        let gone = self.leaving.iter().map(|(s, c)| panel(s, c.is_some(), false));
        // These lie on others of ours, and have to show them.
        let root = |s: &Option<Surface>| s.as_ref().map(|s| s.glass.root.clone());
        let low: Vec<_> = [Some(self.bars.clone()), root(&self.pop)].into_iter().flatten().collect();
        let high: Vec<_> = low.iter().cloned().chain(root(&self.sheet)).chain(root(&self.fold)).collect();
        let dragged: Vec<_> = [Some(self.bars.clone()), self.target.as_ref().map(|t| t.visual.clone())].into_iter().flatten().collect();
        let over = [(&self.sheet, &low), (&self.fold, &low), (&self.menu, &high), (&self.tip, &high), (&self.cargo, &dragged)];
        let over = over.into_iter().filter_map(|(s, below)| {
            let s = s.as_ref()?;
            // Nothing at the edge, and all of it 15 pixels in, on a screen at 163 %.
            let frosted = match s.what {
                What::Tip(_) => Some(8.0),
                What::Menu(_) | What::StartFolder(_) | What::Carried(_) => Some(9.2),
                _ => None,
            };
            Some(LiquidPanel {
                frosted,
                below: below.clone(),
                glides: matches!(s.what, What::Tip(_)),
                rides: matches!(s.what, What::Carried(_)),
                drops: matches!(s.what, What::StartFolder(_)),
                ..panel(s, false, true)
            })
        });
        let all: Vec<_> = bars.chain(pop).chain(gone).chain(over).collect();
        if l.panels(b, &all).is_err() {
            self.unmade += 1;
            self.liquid = None;
        }
    }
    /// The drop goes to what is under the pointer. A pill that it goes around swells to its size.
    fn drip(&mut self) {
        let Some(l) = &mut self.liquid else { return };
        let k = self.scale;
        let mut news = false;
        let now = Instant::now();
        let (mut aim, mut on) = (None, None);
        self.shrinks = false;
        for (i, s) in &self.bar {
            // It was a panel, and is not as low as a pill yet.
            let high = low(&s.what) && s.glass.shape(now).rect.h > s.glass.target().rect.h + 3.0 * k;
            self.shrinks |= high;
            let over = if !low(&s.what) || high || !self.side.shows(*i) || self.sinks.is_some() {
                None
            } else if let (Island::Apps, Some(x)) = (*i, self.points) {
                // Among the apps there are no gaps.
                let far = |b: &&Spot| (b.r.cx() + s.rect.x - x).abs();
                s.page.out.spots.iter().filter(|b| b.pic.is_some() || matches!(b.act, Act::Toggle(_))).min_by(|a, b| far(a).total_cmp(&far(b))).map(|b| b.r)
            } else {
                s.page.aimed().filter(|_| *i != Island::Apps).map(|o| o.0)
            };
            let over = over.map(|r| drop_over(r.offset(s.rect.x, s.rect.y), s.rect));
            let whole = over.is_some_and(|o| o.2);
            news |= s.glass.swell(if whole { OVER * k } else { 0.0 }).unwrap_or(false);
            // The light goes with the edge: under the drop it could not be seen.
            let takes = whole && *i == Island::Pill;
            let _ = s.glass.lit(!takes);
            if let Some((r, round, _)) = over {
                on = Some(*i);
                aim = Some(Aim { x: r.cx() * k, y: r.cy() * k, w: r.w * k, h: r.h * k, round: round * k, glow: takes as u8 as f32 });
            }
        }
        let opened = self.on.is_some_and(|i| self.bar.iter().any(|b| b.0 == i && !low(&b.1.what)));
        // It would show the others where they are going to be, and not on their way.
        if aim.is_none() && (opened || self.sinks.is_some() || self.side == Side::Gone) {
            l.drop_off();
        } else {
            l.drop_to(aim);
            self.on = on;
        }
        // Another one rests on the app in use, while its pill is where it belongs.
        let still = self.sinks.is_none() && self.lands.is_none();
        let used = self.bar.iter().filter(|(i, s)| still && *i == Island::Apps && self.side.shows(*i) && low(&s.what)).find_map(|(_, s)| {
            let r = s.page.out.in_use?;
            Some((&s.glass, (r.cx() * k, s.rect.h / 2.0 * k)))
        });
        l.rest_on(used);
        // Panels have one of their own, and so does the folder that lies on Start.
        let panels = self.bar.iter().map(|b| &b.1).filter(|s| !low(&s.what)).chain(self.pop.iter()).chain(self.fold.iter());
        let within = panels.filter_map(|s| s.page.aimed().map(|(r, q)| (s, r.offset(s.rect.x, s.rect.y), q))).last();
        l.drop_within(within.map(|(s, r, q)| {
            // Its rim bends what is under it, so it keeps away from icons. Where there are only words beside it, it needs less room.
            let by = if r.w <= 44.0 {
                4.0
            } else if r.h > 80.0 && r.w < 160.0 {
                6.0
            } else {
                3.0
            };
            let r = r.inset(-by, -by);
            (&s.glass, Aim { x: r.cx() * k, y: r.cy() * k, w: r.w * k, h: r.h * k, round: (q + by) * k, glow: 0.0 })
        }));
        if news {
            self.flow();
        }
    }
    /// How much of the bar there is to be seen, also while the last of it leaves.
    fn out(&self) -> Side {
        if self.side == Side::Gone && self.hide_at.is_some() {
            self.before
        } else {
            self.side
        }
    }
    /// Tell how the pills move now.
    fn flow(&mut self) {
        let side = self.out();
        let Some(l) = &mut self.liquid else { return };
        // While all of them are away nobody looks, and they come back with the picture there is.
        // Until the last one is over the edge, it is as before.
        let away = side.some() || side == Side::Panel;
        let (k, now) = (self.scale, Instant::now());
        let here = self.bar.iter().map(|(i, s)| {
            let there = !away || side.shows(*i);
            // The drop is never on a panel. Everything that moves on one would have it drawn anew for nothing.
            let pill = low(&s.what) && s.glass.shape(now).rect.h <= s.glass.target().rect.h + 3.0 * k;
            (&s.glass, there && pill, there || self.sinks.is_some())
        });
        // Those on their way out as well.
        let pills: Vec<_> = here.chain(self.leaving.iter().filter(|l| l.1.is_some()).map(|l| (&l.0.glass, true, true))).collect();
        if l.follow(&pills).is_err() {
            self.unmade += 1;
            self.liquid = None;
        }
    }
    /// Something is picked up. The drop lets go until something is pointed at again.
    pub fn let_drop(&mut self, motion: Motion) {
        for s in self.bar.iter_mut().map(|b| &mut b.1).chain(self.pop.iter_mut()).chain(self.fold.iter_mut()) {
            s.page.let_go(motion.content_out());
        }
        self.magnify(None, motion);
    }
    /// The picture of a carried window, if any of it is on this screen.
    fn card(&self, c: &Cargo) -> Option<Rect> {
        let (x, y) = self.point(c.at.0 - self.m.x, c.at.1 - self.m.y);
        let (w, h) = views::widgets::PREVIEW;
        let r = rect(x - c.grip.0, y - c.grip.1, w, h);
        (r.right() > 0.0 && r.x < self.ctx.w && r.bottom() > 0.0 && r.y < self.ctx.h).then_some(r)
    }
    pub fn concerns(&self, c: &Cargo) -> bool {
        c.to.is_some_and(|l| l.monitor == self.m.id) || self.card(c).is_some()
    }
    /// The pointer moves with a window, or without one again. Screens next to each other each show
    /// their part of the picture.
    pub fn haul(&mut self, st: &State, motion: Motion, cargo: Option<&Cargo>, dirty: u32) -> Result<()> {
        if cargo.is_none() && self.cargo.is_none() && self.target.is_none() {
            return Ok(());
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let size = (self.m.w as f32, self.m.h as f32);
        let card = cargo.and_then(|c| Some((What::Carried(c.win), self.card(c)?)));
        match (self.cargo.as_mut(), &card) {
            (Some(s), Some((what, r))) => s.update(&cx, what, *r, dirty, None)?,
            (None, Some((what, r))) => {
                // At once: it takes the place of what the pointer was on.
                let s = Surface::new(&cx, &self.style, size, what, *r, (0.0, 0.0))?;
                self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                s.glass.show()?;
                self.cargo = Some(s);
                // Its glass, from the first moment.
                self.pane();
            }
            (Some(_), None) => {
                let s = self.cargo.take().unwrap();
                s.glass.pop_out(motion.popover())?;
                self.leaving.push((s, None));
                self.thumbs.clear();
                self.thumbs_for.clear();
            }
            (None, None) => {}
        }
        if self.cargo.is_some() {
            self.thumbs_at = None;
            self.thumbs_for.clear();
            let list = self.wanted_pictures();
            self.thumbs.show(&list, 9.0 * self.scale);
        }

        let k = self.scale;
        let to = cargo.and_then(|c| c.to).filter(|l| l.monitor == self.m.id).map(|l| l.seen.offset(-self.m.x as f32, -self.m.y as f32).inset(3.0 * k, 3.0 * k));
        match (to, &self.target) {
            (Some(to), t) => {
                if t.is_none() {
                    let m = Mark::new(&self.gfx, (1.6 * k).round(), st.pal.accent, st.pal.dark)?;
                    self.panels.Children()?.InsertAtBottom(&m.visual)?;
                    self.target = Some(m);
                }
                if let Some(m) = &self.target {
                    // It opens out of the picture.
                    m.go(to, card.as_ref().map(|(_, r)| px(*r, k)), 11.0 * k, motion.follow(), motion.popover())?;
                }
            }
            (None, Some(t)) => t.hide(motion.popover())?,
            (None, None) => {}
        }
        Ok(())
    }
    /// The open popover and what is between it and the edge, on the desktop.
    pub fn nest(&self, st: &State) -> Option<Rect> {
        let r = self.pop.as_ref()?.rect;
        let r = if st.cfg.bar.edge == Edge::Bottom { rect(r.x, r.y, r.w, self.ctx.h - r.y) } else { rect(r.x, 0.0, r.w, r.bottom()) };
        Some(px(r, self.scale).offset(self.m.x as f32, self.m.y as f32))
    }
    /// Drop the thumbnail composition device after a display or graphics reset and refresh any open preview.
    pub fn recover_thumbs(&mut self) {
        self.thumbs.recover();
        self.thumbs_for.clear();
        let list = self.wanted_pictures();
        if list.is_empty() {
            self.thumbs_at = None;
        } else {
            self.thumbs_for = list;
            self.thumbs_at = Some(Instant::now());
        }
    }
    /// After the screen was off: nothing may be left halfway.
    pub fn mend(&self) {
        for s in self.bar.iter().map(|b| &b.1).chain([&self.pop, &self.sheet, &self.menu, &self.fold, &self.tip, &self.cargo].into_iter().flatten()) {
            let _ = s.glass.mend();
        }
    }
    /// Rebuild thumbnails only when their composition device has been lost.
    pub fn check_thumbs(&mut self) {
        if !self.thumbs.healthy() {
            self.recover_thumbs();
        }
    }
    /// Live pictures of windows belong to the compositor, not to our glass, so they are placed by hand. They
    /// cannot travel with it: they go when it sets out, and come when it is there.
    fn pictures(&mut self, motion: Motion) {
        let list = self.wanted_pictures();
        let now = Instant::now();
        let there = self.pop.as_ref().map_or(Duration::ZERO, |s| s.glass.left(now));
        let delay = if self.sheet.is_some() { motion.content_out() / 2 } else { motion.popover().max(there) };
        match plan_thumbs(&list, self.thumbs.shows(&list), self.thumbs_at, &self.thumbs_for, now, delay) {
            ThumbPlan::Clear => {
                self.thumbs.clear();
                self.thumbs_at = None;
                self.thumbs_for.clear();
            }
            ThumbPlan::Shown => {
                self.thumbs_at = None;
                self.thumbs_for.clear();
            }
            ThumbPlan::Keep => {}
            ThumbPlan::Wait(at) => {
                if !self.thumbs.any(&list) {
                    // The windows of another app, whose panel this was a moment ago.
                    self.thumbs.clear();
                }
                self.thumbs_for = list;
                self.thumbs_at = Some(at);
            }
        }
    }
    fn wanted_pictures(&self) -> Vec<(isize, Rect)> {
        let k = self.scale;
        [&self.sheet, &self.pop, &self.cargo].into_iter().flatten().flat_map(|s| s.page.out.thumbs.iter().map(move |(h, r)| (*h, px(r.offset(s.rect.x, s.rect.y), k)))).collect()
    }

    fn row_held(&self) -> bool {
        self.bar.iter().map(|b| &b.1).chain(self.pop.iter()).any(|s| holds_the_bar(&s.what))
    }
    /// Is this an empty place of the bar while something is open there?
    pub fn on_the_row(&self, st: &State, x: f32, y: f32) -> bool {
        self.row_held() && row(st.cfg.bar.edge, self.ctx.w, self.ctx.h).contains(x, y)
    }
    /// Take clicks exactly where there is glass.
    fn mask(&mut self, st: &State) {
        let k = self.scale;
        let mut v: Vec<_> = vec![];
        if self.side != Side::Here && !self.kept_off {
            // A thread at the edge brings the bar back.
            let strip = (2.0 * k).round().max(2.0) as i32;
            let y = if st.cfg.bar.edge == Edge::Bottom { self.m.h - strip } else { 0 };
            v.push((0, y, self.m.w, y + strip, 0));
        }
        if self.row_held() {
            let r = px(row(st.cfg.bar.edge, self.ctx.w, self.ctx.h), k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, 0));
        }
        let resting: Vec<Rect> = self.bar.iter().filter(|b| self.side.shows(b.0) && matches!(b.1.what, What::Island(_))).map(|b| self.to_the_edge(st, b.0, b.1.rect)).collect();
        for r in resting {
            let r = px(r, k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, 0));
        }
        for s in self.bar.iter().filter(|b| self.side.shows(b.0)).map(|b| &b.1).chain([&self.pop, &self.sheet, &self.fold, &self.menu].into_iter().flatten()) {
            let r = px(s.rect, k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, (views::radius(&s.what, s.rect.h) * k) as i32));
        }
        if v != self.region {
            let bounds = smooth_core::layout::input_bounds(&v, self.m.w, self.m.h);
            if bounds != self.input_bounds {
                win::place(self.input, self.m.x + bounds.0, self.m.y + bounds.1, bounds.2, bounds.3);
                self.input_bounds = bounds;
            }
            win::region(self.input, (bounds.0, bounds.1), &v);
            self.region = v;
        }
    }

    /// The part between the middle of an island and the edge of the screen. It belongs to the island
    /// too: the edge is easy to hit, and the pointer is there when it has called the bar. The button for the
    /// desktop has all of its corner.
    fn to_the_edge(&self, st: &State, i: Island, r: Rect) -> Rect {
        let corner = i == Island::ShowDesktop && r.right() > self.ctx.w - layout::MARGIN - 1.0;
        let r = if corner { rect(r.x, r.y, self.ctx.w - r.x, r.h) } else { r };
        match st.cfg.bar.edge {
            Edge::Bottom => rect(r.x, r.cy(), r.w, self.ctx.h - r.cy()),
            Edge::Top => rect(r.x, 0.0, r.w, r.cy()),
        }
    }

    /// Is this place along the edge taken by a pill that came out alone? Whoever is busy with it does not call the rest.
    pub fn taken(&self, x: f32) -> bool {
        taken(self.side, self.bar.iter().map(|b| (b.0, b.1.rect)), x)
    }

    /// The places whose list changed under its chrome since anyone asked.
    pub fn swapped(&mut self) -> Vec<Slot> {
        let mut out = vec![];
        for (i, s) in &mut self.bar {
            if std::mem::take(&mut s.swapped) {
                out.push(Slot::Bar(*i));
            }
        }
        for (slot, s) in [(Slot::Pop, &mut self.pop), (Slot::Sheet, &mut self.sheet), (Slot::Fold, &mut self.fold), (Slot::Menu, &mut self.menu)] {
            if let Some(s) = s {
                if std::mem::take(&mut s.swapped) {
                    out.push(slot);
                }
            }
        }
        for s in [&mut self.tip, &mut self.cargo].into_iter().flatten() {
            s.swapped = false;
        }
        out
    }
    pub fn surface(&self, s: Slot) -> Option<&Surface> {
        match s {
            Slot::Menu => self.menu.as_ref(),
            Slot::Fold => self.fold.as_ref(),
            Slot::Sheet => self.sheet.as_ref(),
            Slot::Pop => self.pop.as_ref(),
            Slot::Bar(i) => self.bar.iter().find(|b| b.0 == i).map(|b| &b.1),
        }
    }
    /// Does the wheel change the volume there, at `x` along the bar?
    pub fn turns_volume(&self, st: &State, i: Island, x: f32) -> bool {
        self.island(i).is_some_and(|r| views::bar::turns_volume(st, &self.gfx.shared, self.ctx, i, x - r.x))
    }
    /// Do something to a surface that may paint.
    pub fn with<R>(&mut self, st: &State, motion: Motion, s: Slot, f: impl FnOnce(&Cx, &mut Surface) -> R) -> Option<R> {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let surface = match s {
            Slot::Menu => self.menu.as_mut(),
            Slot::Fold => self.fold.as_mut(),
            Slot::Sheet => self.sheet.as_mut(),
            Slot::Pop => self.pop.as_mut(),
            Slot::Bar(i) => self.bar.iter_mut().find(|b| b.0 == i).map(|b| &mut b.1),
        }?;
        let done = f(&cx, surface);
        if matches!(s, Slot::Bar(_) | Slot::Pop | Slot::Fold) {
            self.drip();
        }
        Some(done)
    }
    /// What is at a point, from the top layer down.
    pub fn hit(&self, st: &State, x: f32, y: f32) -> Option<(Slot, Option<Place>)> {
        let mut slots = vec![Slot::Menu, Slot::Fold, Slot::Sheet, Slot::Pop];
        // An open panel covers its neighbours.
        let (open, rest): (Vec<_>, Vec<_>) = self.bar.iter().filter(|b| self.side.shows(b.0)).partition(|b| !matches!(b.1.what, What::Island(_)));
        slots.extend(open.into_iter().chain(rest).map(|b| Slot::Bar(b.0)));
        slots.into_iter().find_map(|s| {
            let f = self.surface(s)?;
            let below = || {
                let What::Island(i) = f.what else { return None };
                self.to_the_edge(st, i, f.rect).contains(x, y).then(|| ((x - f.rect.x).min(f.rect.w - 1.0), f.rect.h / 2.0))
            };
            let (lx, ly) = f.local(x, y).or_else(below)?;
            // Above and below its buttons a pill still means them: they are lower than it is, and its edge is what one aims at.
            let level = || f.page.hit(lx, f.rect.h / 2.0).filter(|_| matches!(f.what, What::Island(_)));
            // And between two of them it means the nearer one, or whatever follows the pointer would let go there.
            let near = || {
                let there = |b: &&Spot| b.glow.is_some() && matches!(f.what, What::Island(i) if i != Island::Apps);
                let far = |b: &Spot| (b.r.x - lx).max(lx - b.r.right()).max(0.0);
                let b = f.page.out.spots.iter().filter(there).min_by(|a, b| far(a).total_cmp(&far(b))).filter(|b| far(b) <= BETWEEN)?;
                f.page.hit(b.r.cx(), b.r.cy())
            };
            Some((s, f.page.hit(lx, ly).or_else(level).or_else(near)))
        })
    }
    pub fn spot(&self, s: Slot, p: Place) -> Option<(&Spot, Rect)> {
        let f = self.surface(s)?;
        Some((f.page.spot(p)?, f.page.place(p)?.offset(f.rect.x, f.rect.y)))
    }
    pub fn island(&self, i: Island) -> Option<Rect> {
        self.bar.iter().find(|b| b.0 == i).map(|b| b.1.rect)
    }

    /// Where the card with the notification icons is, if it is open.
    fn tray_card(&self) -> Option<Rect> {
        self.pop.as_ref().filter(|s| s.what == What::Quick(Quick::Icons)).map(|s| s.rect)
    }
    /// Where a dragged notification icon would go with the pointer there: on the bar, or in the card above it.
    pub fn tray_drag(&self, st: &State, key: &str, x: f32, y: f32) -> Option<TrayDrag> {
        let bar = self.island(Island::Status)?;
        let to_bar = self.tray_card().is_none_or(|c| views::on_the_bar(c, bar, y));
        let s = self.surface(tray_slot(to_bar))?;
        let (lx, ly) = (x - s.rect.x, y - s.rect.y);
        let away = to_bar && arrow(&s.page.out.spots, key).is_some_and(|r| lx < r.right());
        let before = |r: &Rect| if to_bar { r.cx() < lx } else { r.bottom() <= ly || r.y <= ly && r.cx() < lx };
        let at = s.page.out.spots.iter().filter(|p| p.drag.as_ref().is_some_and(|k| k != key) && before(&p.r)).count();
        let (columns, rows) = st.tray_drag.as_ref().map_or_else(|| views::icon_grid_with(st, self.m.id, key), |d| (d.columns, d.rows));
        Some(TrayDrag { monitor: self.m.id, key: key.into(), to_bar, at, away, columns, rows })
    }
    /// Put the dragged icon under the pointer, on the glass it belongs to now. `painted`: that glass has it already, so the other one can
    /// forget about it.
    pub fn hold_tray(&mut self, st: &State, motion: Motion, (x, y): (f32, f32), painted: bool) {
        let Some(d) = &st.tray_drag else { return };
        let (key, scale) = (format!("tray:{}", d.key), self.scale);
        // Without the card there is only the one row.
        let closed = self.tray_card().is_none();
        let _ = self.with(st, motion, tray_slot(d.to_bar), |_, s| {
            let (lx, ly, w, h) = (x - s.rect.x, y - s.rect.y, s.rect.w, s.rect.h);
            let (lx, ly) = if closed { (lx.clamp(16.0, (w - 16.0).max(16.0)), h / 2.0) } else { (lx, ly) };
            s.page.held = Some(key.clone());
            s.page.carry_to(&key, lx, ly, scale)
        });
        if painted {
            let _ = self.with(st, motion, tray_slot(!d.to_bar), |_, s| s.page.held = None);
        }
    }
    pub fn drop_tray(&mut self) {
        for s in self.bar.iter_mut().filter(|b| b.0 == Island::Status).map(|b| &mut b.1).chain(&mut self.pop) {
            s.page.held = None;
        }
    }

    /// The pointer is over the apps, at `x` in units of the interface, or no longer there.
    pub fn magnify(&mut self, x: Option<f32>, motion: Motion) {
        self.points = x;
        self.drip();
        // Things are larger in the drop already.
        let x = x.filter(|_| self.liquid.is_none());
        let _ = match x {
            Some(x) => {
                let left = self.island(Island::Apps).map_or(0.0, |r| r.x);
                self.lens.follow((x - left) * self.scale)
            }
            None => Ok(()),
        }
        .and_then(|_| self.lens.strength(x.is_some() as u8 as f32, motion.popover()));
    }
    /// The pointer moves over an island, in units of the interface.
    pub fn shine(&self, i: Island, x: f32) {
        if let Some((_, s)) = self.bar.iter().find(|b| b.0 == i) {
            s.page.shine((x - s.rect.x) * self.scale);
        }
    }
    pub fn lens_to(&mut self, x: f32) {
        self.points = Some(x);
        self.drip();
        let left = self.island(Island::Apps).map_or(0.0, |r| r.x);
        let _ = self.lens.follow((x - left) * self.scale);
    }

    pub fn levels(&self, v: &[f32; 5], time: Duration) {
        for (_, s) in &self.bar {
            s.page.levels(v, time);
        }
    }
    pub fn has_wave(&self) -> bool {
        self.bar.iter().any(|b| self.side.shows(b.0) && b.1.page.has_wave())
    }

    /// Send islands over the edge (`false`) or bring them back (`true`), in a wave that starts at
    /// `from`, a place along the bar, or ends there. Returns how long the last one is on its way.
    fn carry(&self, st: &State, motion: Motion, from: Option<f32>, which: impl Fn(Island) -> Option<bool>) -> Duration {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let x = from.unwrap_or(self.ctx.w / 2.0);
        let dy = if st.cfg.bar.edge == Edge::Bottom { 76.0 } else { -76.0 } * self.scale;
        // What is alone comes out from below itself.
        let alone = self.side.some() || self.side != Side::Here && self.before.some();
        let far = |r: Rect| if alone { 0.0 } else { (r.x - x).max(x - r.right()).max(0.0) };
        let list: Vec<_> = self.bar.iter().filter_map(|(i, s)| Some((*i, s, &self.carriers.iter().find(|c| c.0 == *i)?.1, which(*i)?))).collect();
        let (first, last) = list.iter().map(|l| far(l.1.rect)).fold((f32::MAX, 0.0f32), |a, f| (a.0.min(f), a.1.max(f)));
        let mut longest = Duration::ZERO;
        for (i, s, c, on) in list {
            let f = far(s.rect);
            // Gathered under the pointer, from where they spread out.
            let pull = if alone { 0.0 } else { ((x - s.rect.cx()) * 0.24).clamp(-150.0, 150.0) * self.scale };
            let _ = if on {
                let after = motion.wave(f - first);
                if i == Island::Apps {
                    let _ = s.page.emerge(&cx, x - s.rect.x, after);
                }
                // What grows from less swings further, so the place of the pointer stands out.
                let near = (1.0 - f / 600.0).max(0.0);
                c.enter(Away { x: pull, y: dy, scale: 0.66 - 0.36 * near }, motion.emerge(near), after, motion.content_out())
            } else {
                // The furthest go first, the last one is where the pointer was.
                let after = motion.wave((last - f) * 0.4);
                longest = longest.max(after);
                c.leave(Away { x: pull * 0.6, y: dy, scale: 0.72 }, motion.sink(), after, motion.popover())
            };
        }
        longest + motion.popover()
    }

    /// Step aside, or come back. `from`: where along the bar the pointer is, if it is on this screen.
    pub fn step_aside(&mut self, st: &State, motion: Motion, side: Side, from: Option<f32>) {
        let was = std::mem::replace(&mut self.side, side);
        if was == side {
            return;
        }
        self.before = was;
        if side.shows(Island::Pill) {
            let alone = side.some();
            self.unseen |= !was.shows(Island::Pill) && self.alone != alone;
            self.alone = alone;
        }
        // As wide as it has to be, from the start.
        self.unseen |= side.some() && side.shows(Island::Status) && !was.shows(Island::Status);
        let time = self.carry(st, motion, from, |i| Some(side.shows(i)).filter(|on| *on != was.shows(i)));
        if side == Side::Gone {
            // Gone from the screen altogether, so the system can hand it to the video or the game.
            self.hide_at = Some(Instant::now() + time + Duration::from_millis(60));
            if !self.kept_off {
                win::raise(self.input);
            }
        } else if was == Side::Gone {
            self.wake();
        }
        // About as long as they take to come up.
        self.lands = (side.shows(Island::Apps) && !was.shows(Island::Apps)).then(|| Instant::now() + Duration::from_millis(300));
        // From out of sight nobody sinks.
        self.sinks = (was != Side::Gone && side != Side::Gone).then(|| Instant::now() + time + Duration::from_millis(60));
        self.flow();
        self.drip();
        self.mask(st);
    }
    /// The rim of the Start pill glows a little more while the pointer is on it.
    pub fn warm(&self, on: bool, motion: Motion) {
        if let Some((_, s)) = self.bar.iter().find(|b| b.0 == Island::Pill) {
            let _ = s.glass.warm(on, motion.reduced);
        }
    }
    fn wake(&mut self) {
        self.hide_at = None;
        win::visible(self.show, true);
        win::raise(self.show);
        win::raise(self.input);
    }
    /// Let the whole screen take clicks, to close what is open.
    pub fn guard(&mut self, on: bool) {
        if std::mem::replace(&mut self.guard.1, on) != on {
            win::guarding(self.guard.0, self.input, on);
        }
    }
    /// Something of the bar is open here, or not: until when does the bar stay after that?
    pub fn stays(&mut self, used: bool) -> Option<Instant> {
        self.stay.until(used, Instant::now())
    }
    /// Leave the edge to what is full screen: neither the pointer nor clicks end up with us there.
    pub fn keep_off(&mut self, st: &State, on: bool) {
        if std::mem::replace(&mut self.kept_off, on) != on {
            self.mask(st);
        }
    }
    /// The pointer touches the edge where the bar is hidden: answer at once.
    pub fn touched(&mut self, st: &State, motion: Motion, x: f32) {
        let time = motion.bloom();
        if time.is_zero() || self.side == Side::Here {
            return;
        }
        if self.side == Side::Gone {
            self.wake();
            self.hide_at = Some(Instant::now() + time);
        }
        let _ = self.touch.at(x * self.scale, if st.cfg.bar.edge == Edge::Bottom { self.m.h as f32 } else { 0.0 }, time);
    }
    /// Would something of this size show here, with the pointer there on the desktop?
    pub fn touches(&self, (w, h): (f32, f32), at: (i32, i32)) -> bool {
        // As it leans, it takes a little more.
        let (x, y, r) = (at.0 - self.m.x, at.1 - self.m.y, (w.max(h) * self.scale) as i32 + 40);
        x > -r && x < self.m.w + r && y > -r && y < self.m.h + r
    }
    /// Something of the stash hangs on the pointer. Screens next to each other show their part of it.
    pub fn hold(&mut self, motion: Motion, b: &Bitmap, size: (f32, f32), at: (i32, i32), lean: f32) -> Result<()> {
        let k = self.scale;
        if self.held.is_none() {
            if !self.touches(size, at) {
                return Ok(());
            }
            let (w, h) = ((size.0 * k).round(), (size.1 * k).round());
            // By its lower part, so that the place it goes to can be seen.
            let v = Held::new(&self.gfx, b, (w, h), (w / 2.0, h * 0.86), k, motion.follow())?;
            self.panels.Children()?.InsertAtTop(&v.root)?;
            self.held = Some(v);
            // Over windows that stay on top as well.
            self.raise();
        }
        let v = self.held.as_ref().unwrap();
        v.at((at.0 - self.m.x) as f32, (at.1 - self.m.y) as f32)?;
        v.lean(lean, motion.swing())
    }
    /// The button is up. What was held goes into the program below, or is gone at once.
    pub fn let_go(&mut self, motion: Motion, gently: bool) {
        let Some(v) = self.held.take() else { return };
        let time = if gently { motion.popover() } else { Duration::ZERO };
        if !time.is_zero() {
            let _ = v.leave(motion.retreat(), time);
        }
        self.fading_drags.push((v.root, Instant::now() + time));
    }
    pub fn end_flight(&mut self) -> bool {
        let Some(v) = self.shot_flight.take() else { return false };
        let _ = self.panels.Children().and_then(|c| c.Remove(&v));
        true
    }
    /// The picture of a screenshot flies from the pointer into the pill. Says when it is there; `None`
    /// if it cannot go.
    pub fn fly(&mut self, st: &State, motion: Motion, f: &Flight) -> Option<Duration> {
        if st.pill() != Pill::Shot {
            return None;
        }
        let (b, at) = (&f.picture, f.at);
        let time = motion.flight();
        let k = self.scale;
        let pill = self.surface(Slot::Bar(Island::Pill)).filter(|s| !time.is_zero() && self.side.shows(Island::Pill) && matches!(s.what, What::Island(_)))?.rect;
        let to = px(views::bar::shot_place(st)?.offset(pill.x + views::bar::lead_width(st, &self.gfx.shared), pill.y), k);
        // As large as the pointer can hold, and all of it on the screen.
        let w = (f.width * k).min(self.m.w as f32 / 3.0);
        let h = w * to.h / to.w;
        let on = |at: i32, size: f32, all: i32| (at as f32 - size / 2.0).clamp(12.0 * k, (all as f32 - size - 12.0 * k).max(12.0 * k));
        let from = rect(on(at.0 - self.m.x, w, self.m.w), on(at.1 - self.m.y, h, self.m.h), w, h);
        let v = smooth_compose::play::fly(&self.gfx, b, k, from, to, views::bar::SHOT_ROUND * k, f.fresh, time).ok()?;
        self.panels.Children().and_then(|c| c.InsertAtTop(&v)).ok()?;
        self.shot_flight = Some(v);
        Some(time)
    }
    /// Something has landed in an island: it gives way for a moment.
    pub fn land(&self, i: Island, motion: Motion) {
        if let Some(s) = self.surface(Slot::Bar(i)).filter(|_| !motion.reduced && self.side.shows(i)) {
            let _ = s.glass.press(true, None).and_then(|_| s.glass.press(false, motion.bounce()));
        }
    }
    /// For games: not even the thread at the edge stays.
    pub fn vanish(&self, gone: bool) {
        win::visible(self.input, !gone);
    }

    /// Finish what was scheduled. Returns when to look again.
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        let seen = self.in_sight();
        if let Some(l) = &mut self.liquid {
            l.wake(seen);
        }
        let mut next: Option<Instant> = None;
        let mut soon = |t: Option<Instant>| {
            if let Some(t) = t {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        };
        for s in self.bar.iter_mut().map(|b| &mut b.1).chain([&mut self.pop, &mut self.sheet, &mut self.fold, &mut self.menu, &mut self.tip, &mut self.cargo].into_iter().flatten()) {
            soon(s.tick(now));
        }
        self.leaving.retain_mut(|(s, c)| {
            let t = s.tick(now);
            soon(t);
            // A surface on its way out lives until its glass is hidden.
            let keep = s.glass.leaving();
            if !keep {
                let _ = match c {
                    Some(c) => self.bars.Children().and_then(|k| k.Remove(&c.visual)),
                    None => self.panels.Children().and_then(|k| k.Remove(&s.glass.root)),
                };
            }
            keep
        });
        if self.thumbs_at.is_some_and(|t| now >= t) {
            self.thumbs_at = None;
            self.thumbs_for.clear();
            let list = self.wanted_pictures();
            self.thumbs.show(&list, 9.0 * self.scale);
        }
        soon(self.thumbs_at);
        let panels = &self.panels;
        self.fading_drags.retain(|(v, t)| {
            if now >= *t {
                let _ = panels.Children().and_then(|c| c.Remove(v));
            }
            now < *t
        });
        soon(self.fading_drags.iter().map(|f| f.1).min());
        if self.hide_at.is_some_and(|t| now >= t) {
            self.hide_at = None;
            win::visible(self.show, false);
            // For when they come back.
            self.flow();
        }
        if self.rests_at.is_some_and(|t| now >= t) {
            self.rests_at = None;
            for s in self.bar.iter().map(|b| &b.1).chain(self.pop.iter()) {
                let _ = s.glass.settle();
            }
        }
        soon(self.rests_at);
        soon(self.hide_at);
        soon(self.sinks);
        soon(self.lands);
        if self.liquid.as_ref().is_some_and(|l| l.has_panes()) {
            self.pane();
            if self.liquid.as_ref().is_some_and(|l| l.waits()) {
                next = Some(next.map_or(now + SOON, |n| n.min(now + SOON)));
            }
        }
        if self.lands.is_some_and(|t| now >= t) {
            self.lands = None;
            self.drip();
        }
        if self.sinks.is_some_and(|t| now >= t) {
            self.sinks = None;
            self.flow();
            self.drip();
        }
        if self.shrinks {
            // Nothing else says when it is low enough.
            self.drip();
            if !self.shrinks {
                self.flow();
            }
            next = Some(next.map_or(now + SOON, |n| n.min(now + SOON)));
        }
        next
    }
    pub fn raise(&self) {
        if self.side != Side::Gone {
            win::raise(self.show);
            win::raise(self.input);
        } else if !self.kept_off {
            win::raise(self.input);
        }
    }
}

impl Drop for Overlay {
    fn drop(&mut self) {
        self.thumbs.clear();
        self.strip = None;
        crate::uia::forget(self.input);
        crate::drop::refuse(self.input);
        win::destroy(self.guard.0);
        win::destroy(self.input);
        win::destroy(self.show);
    }
}

type Sides = (i32, i32, i32, i32);
/// Whether anybody looks, where the bar, the panel and all else is, and how high the middle of the bar.
type Looked = (bool, Option<Sides>, Option<Sides>, Vec<Sides>, Option<i32>);

/// The glass a notification icon is on: the bar, or the card above it.
fn tray_slot(on_bar: bool) -> Slot {
    if on_bar {
        Slot::Bar(Island::Status)
    } else {
        Slot::Pop
    }
}
/// Where the arrow to the notification icons is, for an icon that is being dragged. Behind them can be a number that opens
/// the same panel.
fn arrow(spots: &[Spot], dragged: &str) -> Option<Rect> {
    let first = spots.iter().filter(|s| matches!(s.act, Act::Tray(_)) && s.drag.as_deref() != Some(dragged)).map(|s| s.r.x).reduce(f32::min);
    let opens = |s: &&Spot| matches!(s.act, Act::Toggle(What::Quick(Quick::Icons)));
    spots.iter().find(opens).map(|s| s.r).filter(|r| first.is_none_or(|x| r.x < x))
}

/// The drop over a part of a pill that is pointed at, how round it is, and whether it goes around the pill: a square over an icon, around all of the
/// pill if that is one button, and otherwise as wide as the part. It is always a little higher than the pill.
fn drop_over(part: Rect, pill: Rect) -> (Rect, f32, bool) {
    if part.w <= 44.0 {
        // The icons of the tray are close to each other.
        let side = if pill.h >= views::bar::PILL_H { pill.h + OVER * 2.0 } else { pill.h + 6.0 };
        return (rect(part.cx() - side / 2.0, pill.cy() - side / 2.0, side, side), side * 0.3, false);
    }
    let all = pill.inset(-OVER, -OVER);
    if part.w >= pill.w - 14.0 {
        return (all, all.h / 2.0, true);
    }
    // Words begin right at the edge of a part, and the rim of the drop bends what is under it.
    let (l, r) = ((part.x - 8.0).max(all.x), (part.right() + 8.0).min(all.right()));
    (rect(l, all.y, r - l, all.h), 17.0, false)
}
/// Is this as low as the bar, and part of it?
fn low(what: &What) -> bool {
    matches!(what, What::Island(_) | What::AppFolder(_))
}
/// Is this a panel at the bar? One that has grown out of its island is kept in the place of the island.
fn beside_the_bar(s: Slot, what: &What) -> bool {
    matches!(s, Slot::Pop | Slot::Bar(_)) && !matches!(what, What::Island(_))
}
/// The part of the monitor for the bar, made to reach past a panel and a gap.
fn with_panel((l, t, r, b): (i32, i32, i32, i32), edge: Edge, panel: Rect, gap: f32) -> (i32, i32, i32, i32) {
    match edge {
        Edge::Bottom => (l, t.min((panel.y - gap).round() as i32), r, b),
        Edge::Top => (l, t, r, b.max((panel.bottom() + gap).round() as i32)),
    }
}

#[derive(Debug, PartialEq)]
enum ThumbPlan {
    Clear,
    Shown,
    Keep,
    Wait(Instant),
}

/// Decide whether live window previews need a new reveal timer. Repeated refreshes while a popover
/// is still opening must keep the first deadline instead of pushing it forward indefinitely.
fn plan_thumbs(list: &[(isize, Rect)], shown: bool, pending_at: Option<Instant>, pending_for: &[(isize, Rect)], now: Instant, delay: Duration) -> ThumbPlan {
    if list.is_empty() {
        return ThumbPlan::Clear;
    }
    if shown {
        return ThumbPlan::Shown;
    }
    if pending_at.is_some() && pending_for == list {
        return ThumbPlan::Keep;
    }
    ThumbPlan::Wait(now + delay)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn popups_of_tray_icons_keep_clear_of_the_panel() {
        let icons = What::Quick(Quick::Icons);
        assert!(beside_the_bar(Slot::Pop, &icons) && beside_the_bar(Slot::Bar(Island::Status), &icons));
        assert!(!beside_the_bar(Slot::Bar(Island::Status), &What::Island(Island::Status)));
        // On a second monitor, which begins above the first.
        let (bar, low) = ((5120, 1928, 6560, 2028), (5120, -532, 6560, -432));
        assert_eq!(with_panel(bar, Edge::Bottom, rect(5200.0, 1800.0, 500.0, 212.0), 8.0), (5120, 1792, 6560, 2028));
        assert_eq!(with_panel(low, Edge::Top, rect(5200.0, -516.0, 500.0, 212.0), 8.0), (5120, -532, 6560, -296));
        // A panel that is no taller than the bar changes nothing.
        assert_eq!(with_panel(bar, Edge::Bottom, rect(5200.0, 1950.0, 500.0, 62.0), 8.0), bar);
    }
    #[test]
    fn the_drop_takes_the_shape_of_what_is_pointed_at() {
        let pill = rect(100.0, 300.0, 260.0, 40.0);
        // An icon of the tray: a square, on the middle of it.
        let (r, round, whole) = drop_over(rect(140.0, 304.0, 32.0, 32.0), pill);
        assert!(!whole && r.w == r.h && r.cx() == 156.0 && r.cy() == pill.cy() && r.h > pill.h && round < r.h / 2.0);
        // One of two parts.
        let (r, _, whole) = drop_over(rect(104.0, 304.0, 120.0, 32.0), pill);
        assert_eq!((r.x, r.right(), r.h, whole), (96.0, 232.0, 50.0, false));
        // All of it is one button.
        assert_eq!(drop_over(rect(104.0, 304.0, 252.0, 32.0), pill), (pill.inset(-5.0, -5.0), 25.0, true));
        // Nothing reaches further out than that.
        let (r, ..) = drop_over(rect(90.0, 304.0, 120.0, 32.0), pill);
        assert_eq!(r.x, 95.0);
    }
    #[test]
    fn refreshes_do_not_starve_pending_window_previews() {
        let t0 = Instant::now();
        let delay = Duration::from_millis(180);
        let a = [(1, rect(10.0, 20.0, 160.0, 90.0))];
        let b = [(2, rect(10.0, 20.0, 160.0, 90.0))];

        assert_eq!(plan_thumbs(&a, false, None, &[], t0, delay), ThumbPlan::Wait(t0 + delay));
        // Another refresh arrives before the reveal deadline: keep the original deadline.
        assert_eq!(plan_thumbs(&a, false, Some(t0 + delay), &a, t0 + Duration::from_millis(80), delay), ThumbPlan::Keep);
        // Once shown on a healthy device, no extra timer is armed.
        assert_eq!(plan_thumbs(&a, true, None, &[], t0 + delay, delay), ThumbPlan::Shown);
        // Switching to another app reschedules for the new target.
        assert_eq!(plan_thumbs(&b, false, Some(t0 + delay), &a, t0 + Duration::from_millis(100), delay), ThumbPlan::Wait(t0 + Duration::from_millis(100) + delay));
        // If the preview device is lost (`shown == false`), a refresh schedules recovery immediately.
        assert_eq!(plan_thumbs(&a, false, None, &[], t0 + Duration::from_secs(5), delay), ThumbPlan::Wait(t0 + Duration::from_secs(5) + delay));
        assert_eq!(plan_thumbs(&[], false, Some(t0 + delay), &a, t0, delay), ThumbPlan::Clear);
    }
    #[test]
    fn floating_panels_leave_their_islands_in_place() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        for floating in [false, true, false] {
            st.cfg.bar.floating_panels = floating;
            for what in [What::Start, What::Home, What::Hub, What::Clips, What::Code, What::Shot, What::Update] {
                assert_eq!(grows_from(&st, &what), (!floating).then_some(Island::Pill));
            }
            assert_eq!(grows_from(&st, &What::Quick(Quick::Main)), (!floating).then_some(Island::Status));
            assert_eq!(grows_from(&st, &What::Quick(Quick::Icons)), None);
            assert_eq!(grows_from(&st, &What::Widget(Island::Github)), None);
        }
    }
    #[test]
    fn an_open_panel_keeps_clicks_on_the_bar() {
        for what in [What::Start, What::Home, What::Hub, What::AppFolder("folder:1".into()), What::Quick(Quick::Main), What::Quick(Quick::Icons), What::Widget(Island::Cpu)] {
            assert!(holds_the_bar(&what), "{what:?}");
        }
        // At rest, and while only pointing at things, what is behind stays within reach.
        for what in [What::Island(Island::Pill), What::Windows("a".into()), What::Shot, What::Tip("a".into())] {
            assert!(!holds_the_bar(&what), "{what:?}");
        }
        assert_eq!(row(Edge::Bottom, 1920.0, 1080.0).bottom(), 1080.0);
        assert!(row(Edge::Bottom, 1920.0, 1080.0).contains(700.0, 1079.0) && !row(Edge::Bottom, 1920.0, 1080.0).contains(700.0, 900.0));
        assert!(row(Edge::Top, 1920.0, 1080.0).contains(700.0, 1.0));
    }
    #[test]
    fn the_bar_stays_a_second_after_something_was_closed() {
        let (mut s, t) = (Stay::default(), Instant::now());
        let later = |ms| t + Duration::from_millis(ms);
        // Nothing was open.
        assert_eq!(s.until(false, t), None);
        assert_eq!(s.until(true, t), None);
        assert_eq!(s.until(false, later(100)), Some(later(1100)));
        // Looking again does not make it longer.
        assert_eq!(s.until(false, later(600)), Some(later(1100)));
        assert_eq!(s.until(false, later(1100)), None);
        assert_eq!(s.until(false, later(5000)), None);
    }
    #[test]
    fn a_pill_that_came_out_alone_has_the_edge_below_it() {
        let bar = [(Island::Apps, rect(900.0, 0.0, 600.0, 48.0)), (Island::Pill, rect(1000.0, 0.0, 400.0, 48.0)), (Island::Status, rect(2000.0, 0.0, 200.0, 48.0))];
        let calls = |side, x| !taken(side, bar, x);
        // From its middle past the button at its end, with a hand that is not quite steady, and out into the open.
        let way: Vec<bool> = (1200..1500).map(|x| calls(Side::Pill, x as f32)).collect();
        assert_eq!(way.iter().position(|c| *c), Some(1425 - 1200), "not before it is well past the end");
        assert!(way[225..].iter().all(|c| *c), "and then everywhere, also where the hidden apps have their place");
        assert!(!calls(Side::Pill, 980.0) && calls(Side::Pill, 970.0));
        // Of the others only those that are out count.
        assert!(calls(Side::Pill, 2100.0) && !calls(Side::Both, 2100.0) && !calls(Side::Sound, 2100.0) && calls(Side::Sound, 1200.0));
        assert!(calls(Side::Gone, 1200.0) && calls(Side::Panel, 1200.0));
    }
    #[test]
    fn the_bar_leaves_only_when_nobody_needs_it() {
        let away = Scene { away: true, ..Default::default() };
        assert_eq!(Side::of(Scene { news: true, middle: true, ..Default::default() }), Side::Here);
        assert_eq!(Side::of(away), Side::Gone);
        assert_eq!(Side::of(Scene { revealed: true, ..away }), Side::Here);
        assert_eq!(Side::of(Scene { used: true, news: true, ..away }), Side::Here);
        assert_eq!(Side::of(Scene { news: true, middle: true, ..away }), Side::Pill);
        assert_eq!(Side::of(Scene { middle: true, ..away }), Side::Panel);
        // The volume brings out the music, and only that.
        assert_eq!(Side::of(Scene { loud: true, middle: true, ..away }), Side::Sound);
        assert_eq!(Side::of(Scene { loud: true, news: true, ..away }), Side::Both);
        assert_eq!(Side::of(Scene { loud: true, ..Default::default() }), Side::Here);
        assert!(Side::Sound.shows(Island::Status) && !Side::Sound.shows(Island::Pill) && !Side::Both.shows(Island::Apps));
        assert!(Side::Pill.shows(Island::Pill) && !Side::Pill.shows(Island::Apps));
    }
}
