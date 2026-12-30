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
use smooth_compose::{Aim, Backdrop, Behind, Bitmap, Gfx, Glass, GlassStyle, Layer, Liquid, LiquidPanel, Shape, Thumbs, OVER};
use smooth_core::color::Color;
use smooth_core::config::{Backing, Corner, Edge, Island, Piece, Quality, SwitcherAt, Zone};
use smooth_core::{rect, Rect};
use smooth_motion::Motion;
use smooth_platform::taskbar::Strip;
use smooth_platform::util::Monitor;
use smooth_platform::wins::Landing;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::RECT;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

/// The three buttons of a window together, in pixels at 100 % scaling.
const BUTTONS: f32 = 138.0;

/// Pixels those buttons take on a screen. They follow its scaling, not the size chosen for the bar.
fn buttons(scale: f32, width: i32) -> i32 {
    ((BUTTONS * scale).round() as i32).min(width)
}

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
        What::Quick(_) | What::Player => Some(Island::Status),
        What::Calendar => Some(Island::Pill),
        What::AppFolder(_) => Some(Island::Apps),
        _ => layout::widget_owner(w),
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
fn row(st: &State, w: f32, h: f32) -> Rect {
    let strip = layout::strip(st);
    rect(0.0, if st.cfg.bar.edge == Edge::Bottom { h - strip } else { 0.0 }, w, strip)
}
pub fn in_the_middle(w: &What) -> bool {
    matches!(w, What::Settings(_) | What::Welcome(_) | What::Switcher)
}

/// Room around the bar for its shadow, for magnified apps and for the light where the pointer calls it.
const REACH: f32 = 40.0;

/// Tie what is drawn to the edge of the window that stays where it is when its height changes.
fn pin(desk: &ContainerVisual, edge: Edge, h: i32) -> Result<()> {
    let (part, y) = if edge == Edge::Bottom { (1.0, -h as f32) } else { (0.0, 0.0) };
    desk.SetRelativeOffsetAdjustment(Vector3 { X: 0.0, Y: part, Z: 0.0 })?;
    desk.SetOffset(Vector3 { X: 0.0, Y: y, Z: 0.0 })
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
    /// An island that is being dragged: on which screen, and where its middle is. On the others it only changes places.
    pub held: Option<(isize, Island, f32)>,
    pub cargo: Option<Cargo>,
}

/// The layers of a screen, from the top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Menu,
    /// The open folder of Start.
    Fold,
    /// The card of a notification in a corner.
    Note,
    Sheet,
    Pop,
    Bar(Island),
}

/// How often to ask again for the same strip. Explorer may have its reasons, and asking moves maximised windows.
const STRIP_TRIES: u8 = 5;
/// After those only every so many looks, which is about once a minute. Never again would leave maximised windows under the bar for good.
const STRIP_REST: u8 = 30;

/// Whether to ask Explorer for the strip once more. It gets a few tries, then one now and then, and all of them again once the
/// strip has held.
fn ask_again(tries: &mut u8, lost: bool) -> bool {
    *tries = match *tries {
        _ if !lost => 0,
        n if n >= STRIP_TRIES + STRIP_REST => STRIP_TRIES + 1,
        n => n + 1,
    };
    lost && (*tries <= STRIP_TRIES || *tries == STRIP_TRIES + STRIP_REST)
}

pub struct Overlay {
    pub m: Monitor,
    pub scale: f32,
    pub ctx: Ctx,
    pub show: isize,
    /// How much of the screen `show` covers, from the edge of the bar.
    show_h: i32,
    /// Holds everything at its place on the screen, whatever the height of `show`.
    desk: ContainerVisual,
    edge: Edge,
    /// How far the bar reaches from the edge, in units of the interface.
    depth: f32,
    pub input: isize,
    pub input_bounds: (i32, i32, i32, i32),
    gfx: Rc<Gfx>,
    _target: DesktopWindowTarget,
    /// A point of glass above the bar, see `feel`.
    feeler: SpriteVisual,
    /// One piece of glass from side to side, under the islands.
    band: Option<(Glass, Carrier)>,
    /// The island that is on the pointer, and so not on that.
    lifted: Option<Island>,
    /// It goes or comes with everything on it, in one piece.
    as_one: bool,
    /// A window fills this screen, up to the bar.
    pub filled: bool,
    /// The thin line where a hidden bar is, and its colour.
    line: Option<(Frame, Color)>,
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
    strip_tries: u8,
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
    note: Option<Surface>,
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
    /// Every click on this screen ends up with us.
    covers: bool,
    /// Pixels at the right end of that edge which are left to the buttons of a window.
    spared: i32,
    /// What a tray icon has opened, while this is to stay below it.
    guest: isize,
    hide_at: Option<Instant>,
    /// Takes the clicks beside what is open, and whether it is up.
    guard: (isize, bool),
    stay: Stay,
    /// The showing window is gone from the screen.
    out: bool,
}

impl Overlay {
    /// `covered`: something is full screen there, so it starts out of sight. `game`: as after `vanish`.
    pub fn new(gfx: &Rc<Gfx>, st: &State, m: &Monitor, covered: bool, game: bool) -> Result<Overlay> {
        let (show, input) = win::pair(m.x, m.y, m.w, m.h)?;
        let made = win::guard(m.x, m.y, m.w, m.h).and_then(|guard| Self::inside(gfx, st, m, [show, input, guard], covered, game).inspect_err(|_| win::destroy(guard)));
        made.inspect_err(|_| {
            win::destroy(input);
            win::destroy(show);
        })
    }
    fn inside(gfx: &Rc<Gfx>, st: &State, m: &Monitor, [show, input, guard]: [isize; 3], covered: bool, game: bool) -> Result<Overlay> {
        let scale = m.scale * st.cfg.general.size / 100.0;
        let c = &gfx.compositor;
        // Not the topmost layer: live pictures of windows go above it.
        let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(smooth_platform::util::hwnd(show), false)? };
        let root = c.CreateContainerVisual()?;
        root.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
        target.SetRoot(&root)?;
        let desk = c.CreateContainerVisual()?;
        root.Children()?.InsertAtTop(&desk)?;
        pin(&desk, st.cfg.bar.edge, m.h)?;
        let (bars, panels) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        let touch = Touch::new(gfx, (620.0 * scale, 150.0 * scale), Self::glow(st))?;
        let behind = Behind::new(
            gfx,
            show,
            (m.w as f32, m.h as f32),
            smooth_compose::glass::BAR_HAZE * scale,
            smooth_compose::glass::BAR_BEND,
            (smooth_compose::glass::HAZE.0 * scale, smooth_compose::glass::HAZE.1 * scale),
        );
        if let Some(b) = &behind {
            desk.Children()?.InsertAtBottom(&b.hidden)?;
        }
        let feeler = c.CreateSpriteVisual()?;
        feeler.SetSize(Vector2 { X: 1.0, Y: 1.0 })?;
        desk.Children()?.InsertAtTop(&feeler)?;
        desk.Children()?.InsertAtTop(&touch.visual)?;
        desk.Children()?.InsertAtTop(&bars)?;
        desk.Children()?.InsertAtTop(&panels)?;
        let o = Overlay {
            ctx: Ctx { apps: 0, monitor: m.id, w: m.w as f32 / scale, h: m.h as f32 / scale },
            m: m.clone(),
            scale,
            show,
            show_h: m.h,
            desk,
            edge: st.cfg.bar.edge,
            depth: layout::strip(st),
            input,
            input_bounds: (0, 0, 1, 1),
            gfx: gfx.clone(),
            _target: target,
            feeler,
            band: None,
            lifted: None,
            as_one: false,
            line: None,
            filled: false,
            bars,
            panels,
            touch,
            style: GlassStyle::new(gfx, Backdrop::Solid, scale, Self::shadow(st), st.cfg.bar.edge == Edge::Top, None)?,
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
            strip_tries: 0,
            bar: vec![],
            carriers: vec![],
            pop: None,
            sheet: None,
            menu: None,
            fold: None,
            note: None,
            tip: None,
            cargo: None,
            target: None,
            landing: None,
            leaving: vec![],
            fading_drags: vec![],
            shot_flight: None,
            held: None,
            region: vec![],
            side: if covered { Side::Gone } else { Side::Here },
            alone: false,
            unseen: false,
            kept_off: covered,
            covers: false,
            spared: 0,
            guest: 0,
            hide_at: None,
            guard: (guard, false),
            stay: Stay::default(),
            out: false,
        };
        if !covered {
            win::visible(show, true);
        }
        if !game {
            win::visible(input, true);
        }
        Ok(o)
    }
    /// Where the icon of an app rests, in pixels of the desktop.
    pub fn icon(&self, id: &str) -> Option<[i16; 4]> {
        let bar = self.surface(Slot::Bar(Island::Apps)).filter(|_| self.side.shows(Island::Apps))?;
        let r = bar.page.out.sprites.iter().find(|s| s.key == id)?.r.offset(bar.rect.x, bar.rect.y);
        pixels(r, self.scale, (self.m.x, self.m.y))
    }
    /// How strong the shadows are, and how round.
    fn shadow(st: &State) -> (f32, f32) {
        (if st.pal.edge.is_some() { 0.0 } else { st.cfg.look.shadows / 100.0 } * if st.pal.dark { 1.0 } else { 0.55 }, st.cfg.look.corners / 100.0)
    }
    /// Whether the picture of a window that is being dragged is on this screen.
    pub fn carries(&self) -> bool {
        self.cargo.is_some()
    }
    fn glow(st: &State) -> Color {
        st.pal.accent.alpha(0.55)
    }
    /// Pixels of the window as units of the interface.
    pub fn point(&self, x: i32, y: i32) -> (f32, f32) {
        (x as f32 / self.scale, y as f32 / self.scale)
    }
    /// The keyboard on the screen covers this part of the desktop: everything moves above it.
    pub fn make_room(&mut self, keyboard: Option<(i32, i32, i32, i32)>) {
        let m = &self.m;
        let free = keyboard.map_or(m.h, |r| smooth_core::layout::above_keyboard((m.x, m.y, m.x + m.w, m.y + m.h), r));
        self.ctx.h = free as f32 / self.scale;
    }
    /// Pixels of the desktop as units of the interface on this screen.
    pub fn desktop_point(&self, sx: i32, sy: i32) -> (f32, f32) {
        self.point(sx - self.m.x, sy - self.m.y)
    }
    /// The other way round: a point, and the rectangle it is in.
    pub fn on_desktop(&self, at: (f32, f32), r: Rect) -> (i32, i32, RECT) {
        let point = |x: f32, y: f32| (self.m.x + (x * self.scale).round() as i32, self.m.y + (y * self.scale).round() as i32);
        let ((x, y), (left, top), (right, bottom)) = (point(at.0, at.1), point(r.x, r.y), point(r.right(), r.bottom()));
        (x, y, RECT { left, top, right, bottom })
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
        self.style = GlassStyle::new(&self.gfx, backdrop, self.scale, Self::shadow(st), st.cfg.bar.edge == Edge::Top, self.behind.as_ref().map(|b| b.pictures()))?;
        self.feel(st)?;
        let mut done = Ok(());
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        for s in self.bar.iter_mut().map(|b| &mut b.1).chain([&mut self.pop, &mut self.sheet, &mut self.fold, &mut self.menu, &mut self.note, &mut self.tip, &mut self.cargo].into_iter().flatten()) {
            // As in `refresh`, one that fails does not keep the others from it.
            done = done.and(s.redo(&cx, &self.style));
        }
        if let Some((_, s)) = self.bar.iter().find(|b| b.0 == Island::Pill) {
            s.glass.glow(st.pal.accent, self.scale)?;
        }
        if let Some((b, _)) = &self.band {
            b.style(&self.style, &st.pal)?;
        }
        self.target = None;
        if let Some((l, _)) = self.line.take() {
            self.bars.Children()?.Remove(&l.visual)?;
        }
        done.and(self.touch.tint(Self::glow(st)))
    }

    /// Keep maximised windows off the bar.
    pub fn reserve(&mut self, st: &State, on: bool) {
        if !on {
            self.forget_strip();
            return;
        }
        let height = (layout::strip(st) * self.scale).round() as i32;
        self.strip.get_or_insert_with(|| Strip::new(self.show, win::STRIP)).set(&self.m, st.cfg.bar.edge == Edge::Top, height);
    }
    /// Reserve the strip again if Explorer dropped it from this screen's work area. As a new one, since the old one may still
    /// be on Explorer's list without counting.
    pub fn check_strip(&mut self, st: &State) {
        // With several screens Explorer takes seconds for all of them. A strip it has not come to yet is not lost.
        if self.strip.is_none() || !smooth_platform::taskbar::calm(Duration::from_secs(1)) {
            return;
        }
        let height = (layout::strip(st) * self.scale).round() as i32;
        let top = st.cfg.bar.edge == Edge::Top;
        let Some(work) = smooth_platform::taskbar::work_area(self.m.id) else { return };
        if ask_again(&mut self.strip_tries, smooth_platform::taskbar::strip_uncovered(work, &self.m, top, height)) {
            self.strip = None;
            self.reserve(st, true);
        }
    }
    /// The part of the monitor the bar needs, down to the edge: `left, top, right, bottom`.
    pub fn area(&self, st: &State) -> (i32, i32, i32, i32) {
        let (m, h) = (&self.m, ((st.cfg.bar.distance + views::bar::PILL_H) * self.scale).round() as i32);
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
        self.strip_tries = 0;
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
    /// The bar is one piece now. What is full screen has nothing of the kind next to it.
    fn whole(&self, st: &State) -> bool {
        let wanted = match st.cfg.bar.backing {
            Backing::Off => false,
            Backing::Filled => self.filled,
            Backing::Always => !self.kept_off,
        };
        wanted && self.side == Side::Here
    }
    /// Where that piece is and how round, in pixels. A strip is all that is kept free for the bar: exactly as high as `reserve` has it, or a line
    /// of the desktop would show.
    fn band_place(&self, st: &State) -> Shape {
        let (k, top) = (self.scale, st.cfg.bar.edge == Edge::Top);
        if st.cfg.bar.piece == Piece::Strip {
            let h = (layout::strip(st) * k).round();
            return Shape { rect: rect(0.0, if top { 0.0 } else { self.m.h as f32 - h }, self.m.w as f32, h), radius: 0.0 };
        }
        // Around everything that is there. Under a panel it goes on, so that it stays as it is while one is open.
        let (mut from, mut to) = (f32::MAX, f32::MIN);
        for (_, s) in self.bar.iter().filter(|b| self.side.shows(b.0) && self.lifted != Some(b.0)) {
            (from, to) = (from.min(s.rect.x), to.max(s.rect.right()));
        }
        let by = st.cfg.bar.distance;
        if st.cfg.bar.piece == Piece::Wide || from > to {
            (from, to) = (from.min(by), to.max(self.ctx.w - by));
        }
        let h = views::bar::PILL_H;
        let r = rect(from, if top { by } else { self.ctx.h - by - h }, to - from, h);
        Shape { rect: px(r, k), radius: views::radius(st, &What::Island(Island::Pill), h) * k }
    }
    /// Is this point, in units of the interface, on the bar while that is one piece? There may be no island there.
    pub fn on_band(&self, st: &State, x: f32, y: f32) -> bool {
        self.whole(st) && self.band_place(st).rect.contains(x * self.scale, y * self.scale)
    }
    /// Live glass is blurred together with what lies around it, but only as far as there is glass in the same window. The
    /// islands would get brighter or darker whenever something opens above them, so a point of it lies there at all times.
    fn feel(&self, st: &State) -> Result<()> {
        let live = matches!(self.style.backdrop, Backdrop::Live) && self.side == Side::Here;
        if live {
            let (r, far) = (self.band_place(st).rect, (REACH - 2.0) * self.scale);
            let y = if st.cfg.bar.edge == Edge::Bottom { r.y - far } else { r.bottom() + far };
            self.feeler.SetOffset(Vector3 { X: self.m.w as f32 / 2.0, Y: y.round(), Z: 0.0 })?;
            if let (Err(_), Ok(b)) = (self.feeler.Brush(), self.gfx.compositor.CreateHostBackdropBrush()) {
                self.feeler.SetBrush(&b)?;
            }
        }
        self.feeler.SetIsVisible(live)
    }
    /// One strip of glass with everything on it, or a piece for each island.
    fn unite(&mut self, st: &State, motion: Motion, held: Option<Island>) -> Result<()> {
        self.lifted = held;
        let (whole, time) = (self.whole(st), motion.popover());
        if whole && self.band.is_none() {
            let b = Glass::new(&self.gfx, (self.m.w as f32, self.m.h as f32))?;
            b.style(&self.style, &st.pal)?;
            b.unshaded()?;
            let c = Carrier::new(&self.gfx, &b)?;
            self.bars.Children()?.InsertAtBottom(&c.visual)?;
            self.band = Some((b, c));
        }
        let place = self.band_place(st);
        // Out of sight it stays as it was, like what is on it.
        if let Some((b, _)) = self.band.as_ref().filter(|_| self.side != Side::Gone) {
            // Past the edges of the screen, so that its rim only shows towards the windows.
            const OVER: f32 = 4.0;
            let r = place.rect;
            if st.cfg.bar.piece == Piece::Strip {
                let y = if st.cfg.bar.edge == Edge::Bottom { r.y } else { r.y - OVER };
                // The liquid one is round at its ends, whatever it is told, so those are off the screen.
                b.move_to(Shape { rect: rect(r.x - r.h, y, r.w + 2.0 * r.h, r.h + OVER), radius: 0.0 }, None)?;
            } else {
                // With what is on it.
                b.move_to(place, motion.panel().filter(|_| b.visible()))?;
            }
            match (whole, b.visible()) {
                (true, false) => b.fade_in(time)?,
                (false, true) => b.fade_out(time)?,
                _ => {}
            }
        }
        // Islands that are leaving stay as they are.
        if self.side != Side::Gone {
            for (i, s) in &self.bar {
                // A panel, a message that is higher than the strip and what hangs on the pointer have glass of their own.
                let flat = matches!(s.what, What::Island(_)) && s.rect.h <= views::bar::PILL_H && held != Some(*i);
                s.glass.lie(whole && flat, time)?;
            }
        }
        Ok(())
    }

    /// Leave a thin line where the bar went, or take it away. The window stays with it.
    fn trace(&mut self, st: &State, motion: Motion) -> Result<()> {
        let (wanted, time) = (st.cfg.bar.line && !self.kept_off, motion.popover());
        if self.side == Side::Gone {
            if !wanted {
                self.hide_at = self.hide_at.or((!self.out).then(|| Instant::now() + time));
            } else if self.out {
                self.wake();
            } else {
                self.hide_at = None;
            }
        }
        if !wanted || self.side == Side::Here {
            return self.line.as_ref().map_or(Ok(()), |l| l.0.hide(time));
        }
        // The island that would turn amber is away, so the line does.
        let color = if st.alerts(self.m.id) { st.pal.warn } else { st.pal.accent.alpha(0.8) };
        if self.line.is_none() {
            let f = Frame::new(&self.gfx, (self.m.w as f32, self.m.h as f32), 0.0, color)?;
            self.bars.Children()?.InsertAtBottom(&f.visual)?;
            self.line = Some((f, color));
        }
        let Some((line, was)) = &mut self.line else { return Ok(()) };
        if std::mem::replace(was, color) != color {
            line.color(&self.gfx, color)?;
        }
        // Where the pill comes out.
        const SIZE: (f32, f32) = (120.0, 3.0);
        let y = if st.cfg.bar.edge == Edge::Bottom { self.ctx.h - 2.0 * SIZE.1 } else { SIZE.1 };
        line.go(px(rect(layout::alone(st, self.ctx, SIZE.0), y, SIZE.0, SIZE.1), self.scale), SIZE.1 * self.scale / 2.0, None, time)
    }

    /// Bring everything on this screen in line with the state.
    pub fn refresh(&mut self, st: &State, motion: Motion, shown: &Shown, dirty: u32) -> Result<()> {
        let began = Instant::now();
        let sh = self.gfx.shared.clone();
        let mine = |p: &Option<Panel>| p.clone().filter(|p| p.monitor == self.m.id);
        let (panel, menu, tip) = (mine(&shown.panel), mine(&shown.menu), mine(&shown.picker).or_else(|| mine(&shown.tip)));
        let card = self.card(st).map(|c| Panel { what: What::Note, monitor: self.m.id, from: layout::corner(st, self.ctx, c, views::size(st, &sh, self.ctx, &What::Note)) });
        // On a screen where its island is left out, a panel floats.
        let owner = |w: &What| grows_from(st, w).filter(|o| st.order_on(self.m.id).contains(o));
        let grown = panel.as_ref().and_then(|p| Some((owner(&p.what)?, views::size(st, &sh, self.ctx, &p.what))));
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
                let (dx, margin) = (old.rect.x - new.x, st.cfg.bar.distance);
                places.retain_mut(|(i, r)| {
                    r.x += dx;
                    *i == Island::Status || (r.x >= margin && r.right() <= self.ctx.w - margin)
                });
            }
        }
        if self.alone {
            let music = places.iter().find(|p| p.0 == Island::Status).map(|p| p.1).filter(|_| self.out() == Side::Both);
            if let Some(p) = places.iter_mut().find(|p| p.0 == Island::Pill) {
                let x = layout::alone(st, self.ctx, p.1.w);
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
                p.1.x = (x - p.1.w / 2.0).clamp(0.0, (self.ctx.w - p.1.w).max(0.0));
            }
        }
        self.depth = layout::strip(st);
        if self.edge != st.cfg.bar.edge {
            self.edge = st.cfg.bar.edge;
            // The whole screen is the same from both edges.
            self.span(self.m.h);
            pin(&self.desk, self.edge, self.m.h)?;
        }
        self.show_landing(st, motion, landing)?;
        let same = |b: &(Island, Surface)| matches!(b.1.what, What::Island(_)) == !grown.is_some_and(|(owner, _)| owner == b.0);
        if !self.bar.is_empty() && (!self.bar.iter().all(same) || panel.is_some() != self.pop.is_some() && grown.is_none()) {
            self.rests_at = Some(Instant::now() + Duration::from_millis(900));
        }
        let bottom = st.cfg.bar.edge == Edge::Bottom;
        if self.whole(st) {
            for (_, r) in places.iter_mut().filter(|p| p.1.h <= views::bar::PILL_H) {
                r.y += if bottom { layout::sink(st) } else { -layout::sink(st) };
            }
        }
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

        // One island that cannot be painted must not take the others with it: each one stays known, or it could never be
        // taken away again. The first thing that went wrong is told at the end.
        let mut failed = Ok(());
        let mut note = |r: Result<()>| {
            if failed.is_ok() {
                failed = r;
            }
        };
        let mut shut = false;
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
                    shut |= !matches!(s.what, What::Island(_)) && matches!(what, What::Island(_));
                    // Growing swings a little, going back does not.
                    let spring = match panel {
                        _ if held || unseen => None,
                        _ if row => along,
                        None if r.w <= s.rect.w && r.h <= s.rect.h => motion.retreat(),
                        Some(_) => along,
                        None => motion.panel(),
                    };
                    s.pours = opens && !row;
                    let mut update = || -> Result<()> {
                        // It is raised in any case: when painting is tried again, it counts as open already.
                        let painted = s.update(&cx, &what, *r, dirty, spring);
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
                        painted
                    };
                    note(update());
                    self.bar.push((*i, s));
                }
                None => {
                    let make = || -> Result<(Surface, Carrier)> {
                        let s = Surface::new(&cx, &self.style, size, &what, *r, (side(*i), edge.1))?;
                        if *i == Island::Pill {
                            // It tells this one from the others.
                            s.glass.glow(st.pal.accent, self.scale)?;
                        }
                        let c = Carrier::new(&self.gfx, &s.glass)?;
                        self.bars.Children()?.InsertAtTop(&c.visual)?;
                        Ok((s, c))
                    };
                    match make() {
                        Ok((s, c)) => {
                            note(if first || !self.side.shows(*i) { c.stow().and_then(|_| s.glass.show()) } else { s.glass.pop_in(px(*r, self.scale).center_point(), motion.popover()) });
                            self.carriers.push((*i, c));
                            self.bar.push((*i, s));
                        }
                        Err(e) => note(Err(e)),
                    }
                }
            }
        }
        if shut && self.liquid.is_none() {
            self.freshen();
        }
        for (i, s) in old {
            note(s.glass.pop_out(motion.popover()));
            let c = self.carriers.iter().position(|c| c.0 == i).map(|k| self.carriers.remove(k).1);
            self.leaving.push((s, c));
        }

        self.unite(st, motion, held.map(|h| h.0))?;
        self.trace(st, motion)?;
        self.feel(st)?;
        if first {
            self.carry(st, motion, None, |i| self.side.shows(i).then_some(true));
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };

        // What floats: at most one popover, one sheet, one menu, one tooltip.
        let floating =
            |p: &Option<Panel>, sheet: bool| p.clone().filter(|p| grown.is_none() && in_the_middle(&p.what) == sheet).map(|p| Panel { from: layout::anchored(&p.what, p.from, &places), ..p });
        // Magnified apps reach above the bar, and so does the drop that is over them.
        let high = st.cfg.bar.magnify || self.liquid.is_some();
        let apps = places.iter().find(|i| i.0 == Island::Apps && high).map(|i| i.1);
        let on_apps = |p: &Panel| apps.is_some_and(|a| a.contains(p.from.cx(), p.from.cy()));
        let dropped = self.liquid.is_some();
        let on_bar = |p: &Panel| dropped && places.iter().any(|i| i.1.contains(p.from.cx(), p.from.cy()));
        let at_bar = st.cfg.switcher.place == SwitcherAt::Bar && panel.as_ref().is_some_and(|p| p.what == What::Switcher);
        let rect_of = |p: &Panel| {
            let s = views::size(st, &sh, cx.ctx, &p.what);
            match &p.what {
                What::Settings(_) => layout::aside(cx.ctx, s, st.settings_at).0,
                What::Switcher if at_bar => layout::above(st, cx.ctx, rect(cx.ctx.w / 2.0, if bottom { cx.ctx.h } else { 0.0 }, 0.0, 0.0), s, 10.0),
                w if in_the_middle(w) => layout::middle(cx.ctx, s),
                What::Note => p.from,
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

        let slots = [
            (&mut self.pop, floating(&panel, false), edge),
            (&mut self.sheet, floating(&panel, true), if at_bar { edge } else { (0.5, 0.5) }),
            (&mut self.menu, menu, (st.rtl as u8 as f32, 0.0)),
            (&mut self.note, card, (0.5, 0.5)),
            (&mut self.tip, tip, edge),
        ];
        for (slot, want, anchor) in slots {
            match (slot.as_mut(), want) {
                (Some(s), Some(p)) => {
                    let r = rect_of(&p);
                    let jump = matches!(p.what, What::Menu(_)) && s.what != p.what;
                    // From one app to the next the pointer is waiting for the pictures.
                    let quick = s.what == p.what || matches!((&s.what, &p.what), (What::Windows(_), What::Windows(_)));
                    note(s.update(&cx, &p.what, r, dirty, if jump { None } else { motion.follow().filter(|_| quick).or(motion.panel()) }));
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
                    let make = || -> Result<Surface> {
                        let s = Surface::new(&cx, &self.style, size, &p.what, r, anchor)?;
                        // A notification must not cover what somebody has opened.
                        let all = self.panels.Children()?;
                        if p.what == What::Note {
                            all.InsertAtBottom(&s.glass.root)?
                        } else {
                            all.InsertAtTop(&s.glass.root)?
                        }
                        Ok(s)
                    };
                    let s = match make() {
                        Ok(s) => s,
                        Err(e) => {
                            note(Err(e));
                            continue;
                        }
                    };
                    let at = match &p.what {
                        _ if anchor == (0.5, 0.5) => (r.cx(), r.cy()),
                        What::Switcher => (r.cx(), if bottom { r.bottom() } else { r.y }),
                        _ => (p.from.cx(), if bottom { r.bottom() } else { r.y }),
                    };
                    // Alt+Tab has waited already, and somebody is waiting for it.
                    let time = if p.what == What::Switcher { motion.popover().mul_f32(0.4) } else { motion.popover() };
                    note(s.glass.pop_in((at.0 * self.scale, at.1 * self.scale), time));
                    *slot = Some(s);
                }
                (Some(_), None) => {
                    let s = slot.take().unwrap();
                    note(s.glass.pop_out(motion.popover().mul_f32(0.8)));
                    self.leaving.push((s, None));
                }
                (None, None) => {}
            }
        }
        // Everything is on its way now. The rest takes a few milliseconds, on a slow computer many, and the glass that is drawn along with it must not
        // set out before it.
        let over = [&self.pop, &self.sheet, &self.fold, &self.menu, &self.note, &self.tip].into_iter().flatten();
        let moving: Vec<&Glass> = self.bar.iter().map(|b| &b.1).chain(over).chain(self.leaving.iter().map(|l| &l.0)).map(|s| &s.glass).filter(|g| g.set_out(began)).collect();
        if let Some(now) = (!moving.is_empty()).then(|| self.gfx.send()).flatten() {
            moving.iter().for_each(|g| g.sent(began, now));
        }
        self.flood(st);
        note(self.haul(st, motion, shown.cargo.as_ref(), dirty));
        if self.cargo.is_none() {
            self.pictures(motion);
        }
        self.mask(st);
        failed
    }

    /// Take the settings along with the pointer, without a spring. Returns how far from the middle they are now.
    pub fn move_settings(&mut self, st: &State, motion: Motion, by: (f32, f32)) -> (f32, f32) {
        let Some(s) = self.sheet.as_mut().filter(|s| matches!(s.what, What::Settings(_))) else { return by };
        let (r, by) = layout::aside(self.ctx, (s.rect.w, s.rect.h), by);
        if r != s.rect {
            let what = s.what.clone();
            let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
            let _ = s.update(&cx, &what, r, 0, None);
            self.mask(st);
        }
        by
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
            let over = [&self.pop, &self.sheet, &self.fold, &self.menu, &self.note, &self.tip, &self.cargo].into_iter().flatten();
            self.bar.iter().map(|b| &b.1).chain(over).chain(self.leaving.iter().map(|l| &l.0)).for_each(|s| s.glass.cover(false));
        }
        if let (None, Some((b, _))) = (&self.liquid, &self.band) {
            let _ = b.bare(None);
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
        let over = [(&self.sheet, &low), (&self.fold, &low), (&self.menu, &high), (&self.note, &high), (&self.tip, &high), (&self.cargo, &dragged)];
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
            let _ = s.glass.lit(!takes && !s.glass.lies());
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
            (&s.glass, there && pill, (there || self.sinks.is_some()) && !s.glass.lies())
        });
        // The one piece they all lie on.
        let band = self.band.iter().map(|b| &b.0).filter(|b| b.visible() || b.leaving()).map(|b| (b, true, true));
        // Those on their way out as well.
        let pills: Vec<_> = band.chain(here).chain(self.leaving.iter().filter(|l| l.1.is_some()).map(|l| (&l.0.glass, true, true))).collect();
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
    /// The corner of this screen that a notification shows in now, if it has a card.
    pub fn card(&self, st: &State) -> Option<Corner> {
        st.card(self.m.id).filter(|_| !self.kept_off || st.cfg.alerts.over_full)
    }

    /// The picture of a carried window, if any of it is on this screen.
    fn carried(&self, c: &Cargo) -> Option<Rect> {
        let (x, y) = self.point(c.at.0 - self.m.x, c.at.1 - self.m.y);
        let (w, h) = views::widgets::PREVIEW;
        let r = rect(x - c.grip.0, y - c.grip.1, w, h);
        (r.right() > 0.0 && r.x < self.ctx.w && r.bottom() > 0.0 && r.y < self.ctx.h).then_some(r)
    }
    pub fn concerns(&self, c: &Cargo) -> bool {
        c.to.is_some_and(|l| l.monitor == self.m.id) || self.carried(c).is_some()
    }
    /// The pointer moves with a window, or without one again. Screens next to each other each show
    /// their part of the picture.
    pub fn haul(&mut self, st: &State, motion: Motion, cargo: Option<&Cargo>, dirty: u32) -> Result<()> {
        if cargo.is_none() && self.cargo.is_none() && self.target.is_none() {
            return Ok(());
        }
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let size = (self.m.w as f32, self.m.h as f32);
        let card = cargo.and_then(|c| Some((What::Carried(c.win), self.carried(c)?)));
        match (self.cargo.as_mut(), &card) {
            (Some(s), Some((what, r))) => s.update(&cx, what, *r, dirty, None)?,
            (None, Some((what, r))) => {
                // At once: it takes the place of what the pointer was on.
                let s = Surface::new(&cx, &self.style, size, what, *r, (0.0, 0.0))?;
                self.panels.Children()?.InsertAtTop(&s.glass.root)?;
                let shown = s.glass.show();
                self.cargo = Some(s);
                // Its glass, from the first moment.
                self.pane();
                shown?;
            }
            (Some(_), None) => {
                let s = self.cargo.take().unwrap();
                let gone = s.glass.pop_out(motion.popover());
                self.leaving.push((s, None));
                self.thumbs.clear();
                self.thumbs_for.clear();
                gone?;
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
        for s in self.bar.iter().map(|b| &b.1).chain([&self.pop, &self.sheet, &self.menu, &self.note, &self.fold, &self.tip, &self.cargo].into_iter().flatten()) {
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
        self.row_held() && row(st, self.ctx.w, self.ctx.h).contains(x, y)
    }
    /// How thick the part of a hidden bar is that waits for the pointer.
    fn strip(&self) -> i32 {
        (2.0 * self.scale).round().max(2.0) as i32
    }

    /// Take clicks exactly where there is glass.
    fn mask(&mut self, st: &State) {
        let k = self.scale;
        let mut v: Vec<_> = vec![];
        if self.covers {
            v.push((0, 0, self.m.w, self.m.h, 0));
        }
        if self.side != Side::Here && !self.kept_off {
            // A thread at the edge brings the bar back.
            let strip = self.strip();
            let y = if st.cfg.bar.edge == Edge::Bottom { self.m.h - strip } else { 0 };
            v.push((0, y, self.m.w - self.spared, y + strip, 0));
        }
        if self.whole(st) {
            let Shape { rect: r, radius } = self.band_place(st);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, radius as i32));
        }
        if self.row_held() {
            let r = px(row(st, self.ctx.w, self.ctx.h), k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, 0));
        }
        let resting: Vec<Rect> = self.bar.iter().filter(|b| self.side.shows(b.0) && matches!(b.1.what, What::Island(_))).map(|b| self.to_the_edge(st, b.1.rect)).collect();
        for r in resting {
            let r = px(r, k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, 0));
        }
        for s in self.bar.iter().filter(|b| self.side.shows(b.0)).map(|b| &b.1).chain([&self.pop, &self.sheet, &self.fold, &self.note, &self.menu].into_iter().flatten()) {
            let r = px(s.rect, k);
            v.push((r.x as i32, r.y as i32, r.right() as i32, r.bottom() as i32, (views::radius(st, &s.what, s.rect.h) * k) as i32));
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
    /// too: the edge is easy to hit, and the pointer is there when it has called the bar. The first and the last one
    /// have all of their corner.
    fn to_the_edge(&self, st: &State, r: Rect) -> Rect {
        let margin = st.cfg.bar.distance + 1.0;
        let left = if r.x < margin { 0.0 } else { r.x };
        let right = if r.right() > self.ctx.w - margin { self.ctx.w } else { r.right() };
        let r = rect(left, r.y, right - left, r.h);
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
        for (slot, s) in [(Slot::Pop, &mut self.pop), (Slot::Sheet, &mut self.sheet), (Slot::Fold, &mut self.fold), (Slot::Menu, &mut self.menu), (Slot::Note, &mut self.note)] {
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
            Slot::Note => self.note.as_ref(),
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
            Slot::Note => self.note.as_mut(),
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
        let mut slots = vec![Slot::Menu, Slot::Fold, Slot::Sheet, Slot::Pop, Slot::Note];
        // An open panel covers its neighbours.
        let (open, rest): (Vec<_>, Vec<_>) = self.bar.iter().filter(|b| self.side.shows(b.0)).partition(|b| !matches!(b.1.what, What::Island(_)));
        slots.extend(open.into_iter().chain(rest).map(|b| Slot::Bar(b.0)));
        slots.into_iter().find_map(|s| {
            let f = self.surface(s)?;
            let below = || {
                if !matches!(f.what, What::Island(_)) || !self.to_the_edge(st, f.rect).contains(x, y) {
                    return None;
                }
                // Out in the corner it is the button next to it that is meant.
                let inside = f.rect.h / 2.0;
                let lx = if f.rect.x <= x && x < f.rect.right() { x - f.rect.x } else { (x - f.rect.x).clamp(inside, (f.rect.w - inside).max(inside)) };
                Some((lx, inside))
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
    /// Whether a list can be dragged by its edge there, and how far down the mark that is.
    pub fn edge(&self, s: Slot, x: f32, y: f32) -> Option<f32> {
        let f = self.surface(s)?;
        f.page.edge(x - f.rect.x, y - f.rect.y)
    }
    pub fn island(&self, i: Island) -> Option<Rect> {
        self.bar.iter().find(|b| b.0 == i).map(|b| b.1.rect)
    }
    /// Where an island goes once no panel is open on the bar.
    pub fn resting_island(&self, st: &State, i: Island) -> Option<Rect> {
        let mut ctx = self.ctx;
        layout::islands(st, &self.gfx.shared, &mut ctx, None).into_iter().find(|(k, _)| *k == i).map(|(_, r)| r)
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
    /// The pill, or its place at the edge while it is not on the bar.
    pub fn anchor(&self, st: &State) -> Rect {
        let y = if st.cfg.bar.edge == Edge::Bottom { self.ctx.h - st.cfg.bar.distance } else { st.cfg.bar.distance };
        self.island(Island::Pill).unwrap_or(rect(layout::alone(st, self.ctx, 0.0), y, 0.0, 0.0))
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

    /// How far an island goes to be over the edge of the screen.
    fn below(&self, st: &State) -> f32 {
        let far = (68.0 + st.cfg.bar.distance) * self.scale;
        if st.cfg.bar.edge == Edge::Bottom {
            far
        } else {
            -far
        }
    }
    /// Send islands over the edge (`false`) or bring them back (`true`), in a wave that starts at
    /// `from`, a place along the bar, or ends there. Returns how long the last one is on its way.
    fn carry(&self, st: &State, motion: Motion, from: Option<f32>, which: impl Fn(Island) -> Option<bool>) -> Duration {
        let cx = Cx { gfx: &self.gfx, st, motion, ctx: self.ctx, scale: self.scale, lens: &self.lens };
        let x = from.unwrap_or(self.ctx.w / 2.0);
        let dy = self.below(st);
        // What is alone comes out from below itself.
        let alone = self.side.some() || self.side != Side::Here && self.before.some();
        let far = |r: Rect| if alone { 0.0 } else { (r.x - x).max(x - r.right()).max(0.0) };
        let list: Vec<_> = self.bar.iter().filter_map(|(i, s)| Some((*i, s, &self.carriers.iter().find(|c| c.0 == *i)?.1, which(*i)?))).collect();
        let (first, last) = list.iter().map(|l| far(l.1.rect)).fold((f32::MAX, 0.0f32), |a, f| (a.0.min(f), a.1.max(f)));
        let mut longest = Duration::ZERO;
        for (i, s, c, on) in list {
            let f = far(s.rect);
            // Gathered under the pointer, from where they spread out.
            let pull = if alone || self.as_one { 0.0 } else { ((x - s.rect.cx()) * 0.24).clamp(-150.0, 150.0) * self.scale };
            let near = (1.0 - f / 600.0).max(0.0);
            let _ = if self.as_one {
                let to = Away { x: 0.0, y: dy, scale: 1.0 };
                if on {
                    c.enter(to, motion.emerge(0.0), Duration::ZERO, motion.content_out())
                } else {
                    c.leave(to, motion.sink(), Duration::ZERO, motion.sinking(), None)
                }
            } else if on {
                let after = motion.wave(f - first);
                if i == Island::Apps {
                    let _ = s.page.emerge(&cx, x - s.rect.x, after);
                }
                // What grows from less swings further, so the place of the pointer stands out.
                c.enter(Away { x: pull, y: dy, scale: 0.66 - 0.36 * near }, motion.emerge(near), after, motion.content_out())
            } else {
                // The furthest go first, the last one is where the pointer was.
                let after = motion.wave((last - f) * 0.4);
                longest = longest.max(after);
                // Not beside something full screen, which is to have the edge at once.
                let run_up = motion.run_up(near).filter(|_| !alone && !self.kept_off);
                c.leave(Away { x: pull * 0.6, y: dy, scale: 0.72 }, motion.sink(), after, motion.sinking(), run_up)
            };
        }
        longest + motion.sinking()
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
        // One pill goes and comes as one, with everything on it.
        let there = self.band.as_ref().is_some_and(|b| b.0.visible());
        let one = match (was, side) {
            (Side::Here, Side::Gone) => there,
            (Side::Gone, Side::Here) => self.whole(st),
            _ => false,
        };
        if side != Side::Gone {
            if let (Side::Gone, false, Some((b, c))) = (was, one, &self.band) {
                let _ = b.hide().and_then(|_| c.enter(Away { x: 0.0, y: 0.0, scale: 1.0 }, None, Duration::ZERO, Duration::ZERO));
            }
            let _ = self.unite(st, motion, None);
        }
        if let (true, Some((b, c))) = (one, &self.band) {
            let far = Away { x: 0.0, y: self.below(st), scale: 1.0 };
            let _ = if side == Side::Gone {
                c.leave(far, motion.sink(), Duration::ZERO, motion.sinking(), None)
            } else {
                // One that has only been made now has not left yet.
                if !there {
                    let _ = c.stow().and_then(|_| b.show());
                }
                c.enter(far, motion.emerge(0.0), Duration::ZERO, motion.content_out())
            };
        }
        self.as_one = one;
        let time = self.carry(st, motion, from, |i| Some(side.shows(i)).filter(|on| *on != was.shows(i)));
        if side == Side::Gone {
            // Gone from the screen altogether, so the system can hand it to the video or the game.
            self.hide_at = Some(Instant::now() + time + Duration::from_millis(60));
            if !self.kept_off {
                self.lift_up(self.input);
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
        self.out = false;
        win::visible(self.show, true);
        self.lift_up(self.show);
        self.lift_up(self.input);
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
    /// Returns whether that is news.
    pub fn keep_off(&mut self, st: &State, on: bool) -> bool {
        let news = std::mem::replace(&mut self.kept_off, on) != on;
        if news {
            self.mask(st);
        }
        news
    }
    /// Take the clicks of the whole screen, or only those on what is there. At once, and not with the next picture: what
    /// lies below must never be out of reach for longer than there is something to close.
    pub fn cover(&mut self, st: &State, on: bool) {
        if std::mem::replace(&mut self.covers, on) != on {
            if on {
                self.lift_up(self.input);
            }
            self.mask(st);
        }
    }
    /// The part of the strip at the top that lies over the buttons of a window in the right corner.
    pub fn corner(&self) -> (i32, i32, i32, i32) {
        let (m, w) = (&self.m, buttons(self.m.scale, self.m.w));
        (m.x + m.w - w, m.y, m.x + m.w, m.y + self.strip())
    }
    /// Leave that corner to the window there, so its buttons can be pointed at and clicked.
    pub fn spare(&mut self, st: &State, on: bool) {
        let w = if on { buttons(self.m.scale, self.m.w) } else { 0 };
        if std::mem::replace(&mut self.spared, w) != w {
            self.mask(st);
        }
    }
    /// Is this place along the desktop in a corner that was left? A bar that is out has all of its edge.
    pub fn spares(&self, x: i32) -> bool {
        self.side != Side::Here && x >= self.m.x + self.m.w - self.spared
    }
    /// The pointer touches the edge where the bar is hidden: answer at once.
    pub fn touched(&mut self, st: &State, motion: Motion, x: f32) {
        let time = motion.bloom();
        if time.is_zero() || self.side == Side::Here {
            return;
        }
        // With a line there the window is up anyway, and stays.
        if self.side == Side::Gone && (self.out || self.hide_at.is_some()) {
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
        if st.pill(self.m.id) != Pill::Shot {
            return None;
        }
        let (b, at) = (&f.picture, f.at);
        let time = motion.flight();
        let k = self.scale;
        let pill = self.surface(Slot::Bar(Island::Pill)).filter(|s| !time.is_zero() && self.side.shows(Island::Pill) && matches!(s.what, What::Island(_)))?.rect;
        let place = views::bar::shot_place(st)?.offset(views::bar::lead_width(st, &self.gfx.shared, self.m.id), 0.0);
        let to = px(if st.rtl { place.mirror(pill.w) } else { place }.offset(pill.x, pill.y), k);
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

    fn span(&mut self, h: i32) {
        if h != self.show_h {
            self.show_h = h;
            let y = if self.edge == Edge::Bottom { self.m.h - h } else { 0 };
            win::place(self.show, self.m.x, self.m.y + y, self.m.w, h);
        }
    }
    /// Cover no more of the screen than what is drawn needs. Whoever lets you pick a window, like the Snipping Tool,
    /// takes the topmost one under the pointer, and would find nothing but ours. Returns when to look again.
    fn fit(&mut self, now: Instant) -> Option<Instant> {
        let open = [&self.pop, &self.sheet, &self.fold, &self.menu, &self.note, &self.tip, &self.cargo].into_iter().any(|s| s.is_some())
            || self.bar.iter().any(|b| !matches!(b.1.what, What::Island(_)))
            || !self.leaving.is_empty()
            || !self.fading_drags.is_empty()
            || self.shot_flight.is_some()
            || self.held.is_some()
            || self.target.is_some();
        let tallest = self.bar.iter().map(|b| if self.edge == Edge::Bottom { self.ctx.h - b.1.rect.y } else { b.1.rect.bottom() }).fold(self.depth, f32::max);
        let rest = (!open).then(|| ((tallest + REACH) * self.scale).ceil() as i32);
        let left = self.bar.iter().map(|b| b.1.glass.left(now)).max().unwrap_or_default();
        let h = |still| smooth_core::layout::show_height(self.show_h, rest, self.m.h, still);
        let (to, then) = (h(left.is_zero()), h(true));
        self.span(to);
        (to != then).then(|| now + left)
    }

    /// What was open is gone, but the blur of the islands may still be the one from before.
    fn freshen(&self) {
        if matches!(self.style.backdrop, Backdrop::Live) {
            for (_, s) in &self.bar {
                let _ = s.glass.freshen();
            }
        }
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
        for s in self.bar.iter_mut().map(|b| &mut b.1).chain([&mut self.pop, &mut self.sheet, &mut self.fold, &mut self.menu, &mut self.note, &mut self.tip, &mut self.cargo].into_iter().flatten()) {
            soon(s.tick(now));
        }
        soon(self.band.as_ref().and_then(|b| b.0.tick(now).ok().flatten()));
        let mut gone = false;
        self.leaving.retain_mut(|(s, c)| {
            let t = s.tick(now);
            soon(t);
            // A surface on its way out lives until its glass is hidden.
            let keep = s.glass.leaving();
            if !keep {
                // Tips come and go all the time, and are too small for it.
                gone |= !matches!(s.what, What::Tip(_));
                let _ = match c {
                    Some(c) => self.bars.Children().and_then(|k| k.Remove(&c.visual)),
                    None => self.panels.Children().and_then(|k| k.Remove(&s.glass.root)),
                };
            }
            keep
        });
        if gone {
            self.freshen();
        }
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
            self.out = true;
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
                soon(Some(now + SOON));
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
            soon(Some(now + SOON));
        }
        soon(self.fit(now));
        next
    }
    pub fn raise(&self) {
        if !self.out {
            self.lift_up(self.show);
        }
        if self.side != Side::Gone || !self.kept_off {
            self.lift_up(self.input);
        }
    }
    fn lift_up(&self, h: isize) {
        if self.guest != 0 && smooth_platform::wins::exists(self.guest) {
            win::below(h, self.guest);
        } else {
            win::raise(h);
        }
    }
    /// Stay below this window, or go on top again (0).
    pub fn make_way(&mut self, guest: isize) {
        if std::mem::replace(&mut self.guest, guest) != guest {
            self.raise();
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

/// A place on a screen as pixels of the desktop, the short numbers Windows wants for it.
fn pixels(r: Rect, scale: f32, (x, y): (i32, i32)) -> Option<[i16; 4]> {
    let at = |from: i32, v: f32| i16::try_from(from + (v * scale).round() as i32).ok();
    Some([at(x, r.x)?, at(y, r.y)?, at(x, r.right())?, at(y, r.bottom())?])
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
    fn an_icon_has_a_place_on_the_desktop() {
        let icon = rect(300.0, 20.0, 24.0, 24.0);
        assert_eq!(pixels(icon, 1.25, (-1920, 120)), Some([-1545, 145, -1515, 175]));
        assert_eq!(pixels(icon, 1.5, (0, -1080)), Some([450, -1050, 486, -1014]));
        assert_eq!(pixels(icon, 1.0, (32700, 0)), None, "never at the other end of the desktop");
    }
    #[test]
    fn a_lost_strip_is_asked_for_a_few_times_and_then_seldom() {
        let mut tries = 0;
        assert!(!ask_again(&mut tries, false));
        let asked: Vec<usize> = (1..=600).filter(|_| ask_again(&mut tries, true)).collect();
        let (few, rest) = (STRIP_TRIES as usize, STRIP_REST as usize);
        assert_eq!(asked[..few], [1, 2, 3, 4, 5]);
        assert!(asked[few..].iter().enumerate().all(|(i, at)| *at == few + (i + 1) * rest) && asked.len() == few + (600 - few) / rest, "{asked:?}");
        // It is back, so the next loss is a new one.
        assert!(!ask_again(&mut tries, false));
        assert!(ask_again(&mut tries, true));
    }
    #[test]
    fn the_buttons_of_a_window_follow_the_scaling_of_its_screen() {
        assert_eq!([1.0, 1.25, 1.5, 2.0].map(|k| buttons(k, 3840)), [138, 173, 207, 276]);
        assert_eq!(buttons(2.0, 200), 200);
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
            for what in [What::Quick(Quick::Main), What::Player] {
                assert_eq!(grows_from(&st, &what), (!floating).then_some(Island::Status));
            }
            for i in [Island::Gpu, Island::Cpu, Island::Disk, Island::Network, Island::Ai, Island::Github, Island::ScreenTime, Island::Wallpaper] {
                assert_eq!(grows_from(&st, &What::Widget(i)), (!floating).then_some(i), "{i:?}");
            }
            assert_eq!(grows_from(&st, &What::Widget(Island::Apps)), None);
            assert_eq!(grows_from(&st, &What::Windows("app".into())), None);
            assert_eq!(grows_from(&st, &What::Quick(Quick::Icons)), None);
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
        let mut st = crate::ui::tests::state();
        st.cfg.bar.edge = Edge::Bottom;
        assert_eq!(row(&st, 1920.0, 1080.0).bottom(), 1080.0);
        assert!(row(&st, 1920.0, 1080.0).contains(700.0, 1079.0) && !row(&st, 1920.0, 1080.0).contains(700.0, 900.0));
        st.cfg.bar.edge = Edge::Top;
        assert!(row(&st, 1920.0, 1080.0).contains(700.0, 1.0));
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
