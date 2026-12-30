//! A piece of glass together with what is in it. Painting happens only here; everything that
//! moves is handed to the compositor.
use crate::state::{Field, State, What};
use crate::ui::{draw_sprite, Block, Ctx, Drawn, Fold, Out, Spot, Sprite, Ui};
use crate::views;
use smooth_compose::glass::{fade, go, scale, zoom};
use smooth_compose::parts::{glide, push, soft_edges, Caret, Frame, Lens, Marquee, Shine, Verse, Wave};
use smooth_compose::play;
use smooth_compose::reading::reads_rtl;
use smooth_compose::{Gfx, Glass, GlassStyle, Layer, Shape};
use smooth_core::color::Color;
use smooth_core::config::Edge;
use smooth_core::date::Date;
use smooth_core::{rect, Rect};
use smooth_motion::{Animated, Motion, Spring};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

/// What painting needs to know.
pub struct Cx<'a> {
    pub gfx: &'a Rc<Gfx>,
    pub st: &'a State,
    pub motion: Motion,
    pub ctx: Ctx,
    pub scale: f32,
    pub lens: &'a Lens,
}

const TILE: f32 = 480.0;
/// Where strip `i` begins and how high it is. It ends on a whole pixel, or two strips would share one,
/// and what is translucent would show a line there.
fn strip(i: i32, total: f32, k: f32) -> (f32, f32) {
    let tile = tile(k);
    let y = i as f32 * tile;
    // A hair less than whole pixels, as layers round up.
    (y, (tile - 0.01 / k).min(total - y).max(1.0))
}
fn tile(k: f32) -> f32 {
    (TILE * k).round() / k
}
/// How long a list goes on after a finger has pushed it, in seconds: by then it has lost two thirds of its speed.
const PUSHED: f32 = 0.3;
/// How wide the edge is that a list can be dragged by.
const GRIP: f32 = 8.0;

pub fn px(r: Rect, k: f32) -> Rect {
    let (x, y) = ((r.x * k).round(), (r.y * k).round());
    rect(x, y, (r.right() * k).round() - x, (r.bottom() * k).round() - y)
}

/// One of the clickable places of a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Chrome(usize),
    Body(usize),
    /// In the second list, on the right.
    Side(usize),
    /// In the list of the day.
    Day(usize),
}

/// The scrolled part. It is painted in strips, and only the ones near the view exist.
struct Body {
    clip: ContainerVisual,
    scroller: ContainerVisual,
    /// With the pictures that each of them still waits for.
    strips: BTreeMap<i32, (Layer, HashSet<String>)>,
    hover: Frame,
    ring: Option<Frame>,
    focus: Option<Frame>,
    caret: Option<Caret>,
    /// The mark that shows how far down the list is.
    thumb: SpriteVisual,
    /// The pointer is at it, so it stays in sight and can be dragged.
    held: bool,
    area: Rect,
    total: f32,
    scroll: f32,
    /// The second one of the page.
    right: bool,
    /// What was brought into the middle last.
    centre: Option<Rect>,
    /// A finger has pushed it: when, from where, how fast, and how it comes to rest.
    pushed: Option<(Instant, f32, f32, Spring)>,
    /// Whose list it is, if it is the list of a day.
    day: Option<Date>,
    /// Read from right to left, so its mark is on the left.
    rtl: bool,
    out: Out,
}

/// What shows where the pointer is: a light, or a frame in a contrast theme.
fn hover(cx: &Cx, area: (f32, f32)) -> Result<Frame> {
    let pal = &cx.st.pal;
    match pal.edge {
        Some(_) => Frame::new(cx.gfx, area, (2.0 * cx.scale).round(), pal.accent),
        None => Frame::new(cx.gfx, area, 0.0, pal.glow),
    }
}

impl Body {
    fn new(cx: &Cx, host: &ContainerVisual, area: Rect, total: f32, right: bool, day: Option<Date>) -> Result<Body> {
        let c = &cx.gfx.compositor;
        let k = cx.scale;
        let a = px(area, k);
        let clip = c.CreateContainerVisual()?;
        clip.SetOffset(Vector3 { X: a.x, Y: a.y, Z: 0.0 })?;
        clip.SetSize(Vector2 { X: a.w, Y: a.h })?;
        clip.SetClip(&c.CreateInsetClip()?)?;
        let scroller = c.CreateContainerVisual()?;
        clip.Children()?.InsertAtTop(&scroller)?;
        let hover = hover(cx, (a.w, total * k))?;
        scroller.Children()?.InsertAtTop(&hover.visual)?;
        let thumb = c.CreateSpriteVisual()?;
        thumb.SetBrush(&c.CreateColorBrushWithColor(smooth_compose::glass::ui_color(cx.st.pal.faint))?)?;
        thumb.SetOpacity(0.0)?;
        clip.Children()?.InsertAtTop(&thumb)?;
        host.Children()?.InsertAtTop(&clip)?;
        Ok(Body {
            clip,
            scroller,
            strips: BTreeMap::new(),
            hover,
            ring: None,
            focus: None,
            caret: None,
            thumb,
            held: false,
            area,
            total,
            scroll: 0.0,
            centre: None,
            pushed: None,
            right,
            day,
            rtl: cx.st.rtl,
            out: Out::default(),
        })
    }
    /// What its places are called.
    fn places(&self) -> fn(usize) -> Place {
        match (self.day, self.right) {
            (Some(_), _) => Place::Day,
            (_, true) => Place::Side,
            _ => Place::Body,
        }
    }
    fn paint(&mut self, cx: &Cx, w: &What, again: bool) -> Result<()> {
        let k = cx.scale;
        let tile = tile(k);
        let last = ((self.total / tile).ceil() as i32 - 1).max(0);
        // The first time only what is seen: that is when the panel opens, and nothing may keep that waiting. The rest comes before it is scrolled to.
        let more = if self.strips.is_empty() { 0.0 } else { tile * 0.5 };
        // All that comes past on the way.
        let (top, end) = self.pushed.filter(|p| p.0.elapsed().as_secs() < 2).map_or((self.scroll, self.scroll), |p| (p.1.min(self.scroll), p.1.max(self.scroll)));
        let from = (((top - more) / tile).floor() as i32).clamp(0, last);
        let to = (((end + self.area.h + more) / tile).floor() as i32).clamp(0, last);
        let kids = self.scroller.Children()?;
        self.strips.retain(|i, l| {
            let keep = (from - !again as i32..=to + !again as i32).contains(i);
            if !keep {
                let _ = kids.Remove(&l.0.visual);
            }
            keep
        });
        for i in from..=to {
            if self.strips.contains_key(&i) && !again {
                continue;
            }
            let y = strip(i, self.total, k).0;
            let fresh = !self.strips.contains_key(&i);
            if fresh {
                self.strips.insert(i, (cx.gfx.layer()?, HashSet::new()));
            }
            self.strip(cx, w, i)?;
            let l = &self.strips[&i].0;
            if fresh {
                let top = (y * k).round();
                l.visual.SetOffset(Vector3 { X: 0.0, Y: top, Z: 0.0 })?;
                if self.limit() > 0.0 {
                    soft_edges(cx.gfx, l, &self.scroller.cast()?, top, self.area.h * k, self.total * k, 26.0 * k)?;
                }
                kids.InsertAtBottom(&l.visual)?;
            }
        }
        match self.out.ring {
            Some((r, q)) => {
                if self.ring.is_none() {
                    let f = Frame::new(cx.gfx, (self.area.w * k, self.total * k), (2.0 * k).round(), cx.st.pal.accent)?;
                    kids.InsertAtTop(&f.visual)?;
                    self.ring = Some(f);
                }
                self.ring.as_ref().unwrap().go(px(r, k), q * k, cx.motion.follow(), Duration::ZERO)?;
            }
            None => {
                if let Some(f) = self.ring.take() {
                    kids.Remove(&f.visual)?;
                }
            }
        }
        match (self.out.caret, &self.caret) {
            (Some(r), Some(c)) => c.place(px(r, k))?,
            (Some(r), None) => {
                let c = Caret::new(cx.gfx, cx.st.pal.accent)?;
                kids.InsertAtTop(&c.visual)?;
                c.place(px(r, k))?;
                self.caret = Some(c);
            }
            (None, _) => {
                if let Some(c) = self.caret.take() {
                    kids.Remove(&c.visual)?;
                }
            }
        }
        Ok(())
    }
    fn strip(&mut self, cx: &Cx, w: &What, i: i32) -> Result<()> {
        let (y, h) = strip(i, self.total, cx.scale);
        let Some((l, lacks)) = self.strips.get_mut(&i) else { return Ok(()) };
        let (out, right, day, whole) = (&mut self.out, self.right, self.day.is_some(), rect(0.0, -y, self.area.w, self.total));
        cx.st.lacking.borrow_mut().clear();
        l.paint(whole.w, h, cx.scale, |p| {
            p.inner(whole, |p| {
                let mut ui = Ui::new(p, cx.st, cx.ctx);
                if day {
                    views::day(&mut ui);
                } else {
                    views::body(&mut ui, w, right);
                }
                *out = ui.done();
            })
        })?;
        *lacks = cx.st.lacking.take();
        Ok(())
    }
    /// Paint only the strips whose pictures have arrived. All of them for each picture would take longer than a frame.
    fn pictures(&mut self, cx: &Cx, w: &What) -> Result<()> {
        let some: Vec<i32> = self.strips.iter().filter(|(_, s)| cx.st.arrived(&s.1)).map(|s| *s.0).collect();
        some.into_iter().try_for_each(|i| self.strip(cx, w, i))
    }
    /// Keep in the middle what belongs there. A list that has only just come begins with it.
    fn middle(&mut self, cx: &Cx, w: &What) -> Result<()> {
        let before = std::mem::replace(&mut self.centre, self.out.centre);
        let Some(r) = self.centre.filter(|_| before != self.centre) else { return Ok(()) };
        let to = (r.cy() - self.area.h / 2.0).clamp(0.0, self.limit());
        if to == self.scroll {
            return Ok(());
        }
        self.scroll = to;
        self.paint(cx, w, false)?;
        let spring = cx.motion.follow().filter(|_| before.is_some()).map(|s| Spring::new(s.omega * 0.6, 1.0));
        glide(&self.scroller, 0.0, -(to * cx.scale).round(), spring)?;
        self.mark(cx.scale, spring)
    }
    /// Scroll no further than it takes to see all of `r`.
    fn show(&mut self, cx: &Cx, w: &What, r: Rect) -> Result<()> {
        let spring = cx.motion.follow().map(|s| Spring::new(s.omega, 1.0));
        // Clear of the edges, where everything fades. At the top the heading above it comes along.
        const EDGE: f32 = 24.0;
        if r.y < 60.0 {
            self.go(cx, w, 0.0, spring)
        } else if r.y - EDGE < self.scroll {
            self.go(cx, w, r.y - EDGE, spring)
        } else if r.bottom() + EDGE > self.scroll + self.area.h {
            self.go(cx, w, r.bottom() + EDGE - self.area.h, spring)
        } else {
            Ok(())
        }
    }
    fn limit(&self) -> f32 {
        (self.total - self.area.h).max(0.0)
    }
    /// Put the mark on the edge where lines end, as far down as the scrolling has got to.
    fn mark(&self, k: f32, spring: Option<Spring>) -> Result<()> {
        let (y, h) = self.marked();
        let w = if self.held { 6.0 } else { 3.0 };
        self.thumb.SetSize(Vector2 { X: (w * k).round(), Y: h * k })?;
        let x = if self.rtl { 1.0 } else { self.area.w - w - 1.0 };
        glide(&self.thumb, (x * k).round(), y * k, spring)
    }
    /// Where the mark is, and how long.
    fn marked(&self) -> (f32, f32) {
        let h = (self.area.h * self.area.h / self.total.max(1.0)).max(24.0);
        ((self.area.h - h) * self.scroll / self.limit().max(1.0), h)
    }
    fn go(&mut self, cx: &Cx, w: &What, to: f32, spring: Option<Spring>) -> Result<()> {
        let to = to.clamp(0.0, self.limit());
        if to == self.scroll {
            return Ok(());
        }
        (self.scroll, self.pushed) = (to, None);
        self.paint(cx, w, false)?;
        glide(&self.scroller, 0.0, -(to * cx.scale).round(), spring)?;
        self.mark(cx.scale, spring)?;
        self.glimpse(cx)
    }
    /// Go on as fast as a finger has pushed it, slower and slower, and no further than there is.
    fn push(&mut self, cx: &Cx, w: &What, speed: f32) -> Result<()> {
        let (was, to) = (self.scroll, (self.scroll + speed * PUSHED).clamp(0.0, self.limit()));
        if (to - was).abs() < 1.0 || cx.motion.reduced {
            return Ok(());
        }
        // With this one it neither jerks when the finger lifts nor runs over the end.
        let spring = Spring::new(speed / (to - was), 1.0);
        (self.scroll, self.pushed) = (to, Some((Instant::now(), was, speed, spring)));
        self.paint(cx, w, false)?;
        push(&self.scroller, -(to * cx.scale).round(), -speed * cx.scale, spring)?;
        self.mark(cx.scale, Some(spring))?;
        self.glimpse(cx)
    }
    /// A finger has come down on it. If it is still on its way, it stays where it is.
    fn stop(&mut self, cx: &Cx, w: &What) -> Result<bool> {
        let Some((since, from, speed, spring)) = self.pushed else { return Ok(false) };
        let at = spring.sample(from, speed, self.scroll, since.elapsed().as_secs_f32()).0;
        let far = (at - self.scroll).abs() > 2.0;
        if far {
            self.go(cx, w, at, None)?;
        }
        self.pushed = None;
        Ok(far)
    }
    /// Show for a moment where we are.
    fn glimpse(&self, cx: &Cx) -> Result<()> {
        if self.held {
            return Ok(());
        }
        let a = cx.gfx.compositor.CreateScalarKeyFrameAnimation()?;
        for (t, v) in [(0.1, 1.0), (0.6, 1.0), (1.0, 0.0)] {
            a.InsertKeyFrame(t, v)?;
        }
        a.SetDuration(smooth_compose::glass::span(Duration::from_millis(900)))?;
        self.thumb.StartAnimation(h!("Opacity"), &a)
    }
    /// Begin where the page before this one had got to.
    fn resume(&mut self, cx: &Cx, w: &What, at: f32) -> Result<()> {
        self.scroll = at.clamp(0.0, self.limit());
        self.paint(cx, w, false)?;
        glide(&self.scroller, 0.0, -(self.scroll * cx.scale).round(), None)?;
        self.mark(cx.scale, None)
    }
}

/// A sprite on screen. A picture has two parts: the outer one glides to its place and grows under
/// the pointer, the picture inside gives way and hops.
struct Live {
    sprite: Sprite,
    pic: Option<(ContainerVisual, Layer)>,
    dot: Option<Frame>,
    /// On the picture, and a part of it, so it grows and hops along. Painted apart, for it reaches over the edge.
    badge: Option<Layer>,
}
impl Live {
    fn wear(&mut self, cx: &Cx, s: &Sprite) -> Result<()> {
        let Some((_, l)) = &self.pic else { return Ok(()) };
        let Some(b) = &s.badge else {
            return self.badge.take().map_or(Ok(()), |old| l.visual.Children()?.Remove(&old.visual));
        };
        let new = self.badge.is_none();
        if new {
            let v = cx.gfx.layer()?;
            l.visual.Children()?.InsertAtTop(&v.visual)?;
            self.badge = Some(v);
        }
        let Some(v) = &self.badge else { return Ok(()) };
        if new || self.sprite.badge != s.badge || self.sprite.r.w != s.r.w || v.stale() {
            let (k, at) = (cx.scale, b.place(s.r));
            v.paint(at.w, at.h, k * 2.0, |p| b.draw(p, p.area()))?;
            v.stretch()?;
            v.visual.SetSize(Vector2 { X: at.w * k, Y: at.h * k })?;
            v.visual.SetOffset(Vector3 { X: ((at.x - s.r.x) * k).round(), Y: ((at.y - s.r.y) * k).round(), Z: 0.0 })?;
        }
        Ok(())
    }
}

/// What a finger does to a list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pull {
    /// It has come down.
    Stop,
    By(f32),
    /// Lifted while it was moving this fast.
    Push(f32),
}

/// What can happen to a picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Poke {
    Down,
    Up,
    /// So many units high.
    Hop(f32),
    Dip,
}
/// How far a hop goes when something opens, and when it only comes to the front.
pub const LEAP: f32 = 15.0;
pub const STEP: f32 = 6.0;

/// The month on its way open or closed. The page is painted as it will be, and these are pieces of that picture and of the
/// one before it. They stand in for it until everything has arrived.
struct Folding {
    group: ContainerVisual,
    /// 0 is open, 1 is closed. Everything that moves follows from this one number.
    at: Animated,
    until: Instant,
    /// How far the heading goes, in pixels.
    way: f32,
    /// The longer list, while the heading goes over it.
    list: Option<ContainerVisual>,
    _before: Layer,
}

/// The panel with the forecast on its way open or closed, out of pieces like the month.
struct Moving {
    group: ContainerVisual,
    /// From 0 to 1.
    at: Animated,
    /// Was it open?
    from: bool,
    /// The end of the longer list, while it goes under what comes up.
    list: Option<ContainerVisual>,
    until: Instant,
    _before: Layer,
}

/// One content of the glass. Another panel is a new page fading in; another list under the
/// same chrome keeps this page and cross-fades only the list.
/// While a pin is moved, all of them are pictures of their own, so that they can make room by gliding.
struct Pins {
    /// With where each is or is heading, in pixels. Told the same again, it would start over, and never arrive under a moving pointer.
    tiles: HashMap<String, (Layer, Option<(f32, f32)>)>,
    /// Whether the moved one is held.
    held: bool,
    /// Marks what the moved one lies on.
    onto: Frame,
}

pub struct Page {
    root: ContainerVisual,
    above: ContainerVisual,
    chrome: Layer,
    /// The pictures that one still waits for.
    lacks: HashSet<String>,
    size: Rect,
    body: Option<Body>,
    side: Option<Body>,
    folding: Option<Folding>,
    moving: Option<Moving>,
    /// Is the forecast open?
    sky: bool,
    /// The list of the day, which scrolls apart from the other one.
    day: Option<Body>,
    hover: Option<Frame>,
    ring: Option<Frame>,
    focus: Option<Frame>,
    caret: Option<Caret>,
    wave: Option<(Rect, Color, Wave)>,
    marquee: Option<(Rect, String, Marquee)>,
    verse: Option<(Rect, String, Verse)>,
    sprites: HashMap<String, Live>,
    /// On their way out: from where to take them, and when.
    gone: Vec<(ContainerVisual, Visual, Instant)>,
    turned: bool,
    /// The pins of Start while one of them is moved.
    pins: Option<Pins>,
    /// How far to the side what was on the page before is on the page as it is now, in pixels.
    shift: f32,
    /// Follows the pointer, so it is not told where to be.
    pub held: Option<String>,
    /// Nothing lights up under the pointer. Instead the drop goes there: `over` is what would light up, and how round it is.
    pub still: bool,
    pub over: Option<Place>,
    /// The light on a button of several parts, and how large that was when it was made.
    shine: Option<(Shine, (f32, f32))>,
    pub out: Out,
}

/// Live window pictures are drawn above our visuals, so a gliding ring would pass behind them.
fn ring_spring(follow: Option<Spring>, has_thumbs: bool) -> Option<Spring> {
    follow.filter(|_| !has_thumbs)
}

impl Page {
    fn new(cx: &Cx, glass: &Glass) -> Result<Page> {
        let c = &cx.gfx.compositor;
        let (root, above) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        let chrome = cx.gfx.layer()?;
        root.Children()?.InsertAtTop(&chrome.visual)?;
        glass.content.Children()?.InsertAtTop(&root)?;
        glass.above.Children()?.InsertAtTop(&above)?;
        Ok(Page {
            root,
            above,
            chrome,
            lacks: HashSet::new(),
            size: Rect::default(),
            body: None,
            side: None,
            folding: None,
            moving: None,
            sky: false,
            day: None,
            hover: None,
            ring: None,
            focus: None,
            caret: None,
            pins: None,
            shift: 0.0,
            wave: None,
            marquee: None,
            verse: None,
            sprites: HashMap::new(),
            gone: vec![],
            turned: false,
            held: None,
            still: false,
            over: None,
            shine: None,
            out: Out::default(),
        })
    }

    fn drop_part(&self, v: &impl Interface) {
        if let Ok(v) = v.cast::<Visual>() {
            let _ = self.root.Children().and_then(|c| c.Remove(&v));
        }
    }

    /// The list that was there fades out under the new one, then goes.
    fn retire(&mut self, cx: &Cx, old: Body) -> Result<()> {
        let out = cx.motion.content_out();
        let at = px(old.area, cx.scale);
        old.clip.SetOffset(Vector3 { X: at.x + self.shift, Y: at.y, Z: 0.0 })?;
        fade(&old.clip, None, 0.0, out, Duration::ZERO)?;
        self.gone.push((self.root.clone(), old.clip.cast()?, Instant::now() + out));
        Ok(())
    }

    /// `at`: the glass' target in units of the interface. `swap`: another list under the same
    /// chrome, so the list cross-fades and starts at its top, however alike the two lists are; the second one on its own.
    fn paint(&mut self, cx: &Cx, glass: &Glass, w: &What, at: Rect, swaps: (bool, bool)) -> Result<()> {
        let swap = swaps.0 || swaps.1;
        let k = cx.scale;
        let p = px(at, k);
        let sized = (p.w, p.h) != (self.size.w, self.size.h);
        let mut moved = (0.0, 0.0);
        let mut glass_was = f32::MAX;
        if sized {
            let was = std::mem::replace(&mut self.size, p);
            glass.pin(&self.root, p.w, p.h)?;
            glass.pin(&self.above, p.w, p.h)?;
            // The page holds on to the anchor, so what is on it has moved by this much.
            let (ax, ay) = glass.anchor();
            moved = ((p.w - was.w) * ax, (p.h - was.h) * ay);
            glass_was = if was.w > 0.0 { was.w } else { f32::MAX };
            // These are as large as the page.
            for f in [self.hover.take(), self.ring.take(), self.focus.take()].into_iter().flatten() {
                self.drop_part(&f.visual);
            }
        }
        // Opened or closed since: what it looked like is still needed.
        let sky = std::mem::replace(&mut self.sky, cx.st.sky());
        let moves = sky != self.sky && !self.out.blocks.is_empty() && !sized && !swap;
        // If the month opens or closes with the forecast, it goes along with that.
        let turns = self.out.fold.filter(|f| f.open != cx.st.month && !sized && !swap && !moves);
        // The large panel loses its sides or gets them back: they fade where they were, while the glass closes over them.
        let tucks = sized && swap && *w == What::Hub;
        self.shift = if tucks { moved.0.round() } else { 0.0 };
        if tucks {
            let next = cx.gfx.layer()?;
            self.root.Children()?.InsertAtBottom(&next.visual)?;
            let old = std::mem::replace(&mut self.chrome, next);
            let kids = self.root.Children()?;
            // All of it but the field for the search: that is in both, and twice of it would light up.
            let (field, was, left) = ((views::start::FIELD * k).round(), glass_was, (-self.shift).max(0.0));
            let middle = p.w.min(was);
            let out = cx.motion.content_out();
            for part in [rect(0.0, 0.0, left, p.h), rect(left + middle, 0.0, was - left - middle, p.h), rect(left, field, middle, p.h - field)] {
                if part.w < 1.0 {
                    continue;
                }
                let v = cx.gfx.compositor.CreateSpriteVisual()?;
                v.SetSize(Vector2 { X: was, Y: p.h })?;
                v.SetOffset(Vector3 { X: self.shift, Y: 0.0, Z: 0.0 })?;
                v.SetBrush(old.brush())?;
                v.SetClip(&cx.gfx.compositor.CreateInsetClipWithInsets(part.x, part.y, was - part.right(), p.h - part.bottom())?)?;
                kids.InsertAbove(&v, &self.chrome.visual)?;
                fade(&v, None, 0.0, out, Duration::ZERO)?;
                self.gone.push((self.root.clone(), v.cast()?, Instant::now() + out));
            }
            kids.Remove(&old.visual)?;
        }
        let before = match turns {
            _ if turns.is_some() || moves => {
                let next = cx.gfx.layer()?;
                let kids = self.root.Children()?;
                kids.InsertAtBottom(&next.visual)?;
                kids.Remove(&self.chrome.visual)?;
                Some(std::mem::replace(&mut self.chrome, next))
            }
            _ => None,
        };
        // An island a little different: the new picture is there before the old one goes, so what is in both does not move.
        let soft = swap && matches!(w, What::Island(_)) && !cx.motion.content_in().is_zero();
        if soft {
            let new = cx.gfx.layer()?;
            self.root.Children()?.InsertAbove(&new.visual, &self.chrome.visual)?;
            let old = std::mem::replace(&mut self.chrome, new);
            fade(&self.chrome.visual, Some(0.0), 1.0, cx.motion.content_in(), Duration::ZERO)?;
            self.part_out(cx, old.visual.cast()?, true)?;
        }
        let mut out = Out::default();
        cx.st.lacking.borrow_mut().clear();
        self.chrome.paint(at.w, at.h, k, |p| {
            let mut ui = Ui::new(p, cx.st, cx.ctx);
            views::draw(&mut ui, w);
            out = ui.done();
        })?;
        // The drop that rests on the app in use says so already.
        if let (true, Some(r)) = (self.still, out.in_use) {
            out.sprites.retain(|s| !matches!(s.draw, Drawn::Dot(_)) || (s.r.cx() - r.cx()).abs() > 1.0);
        }
        self.lacks = cx.st.lacking.take();
        let was = std::mem::replace(&mut self.out, out);
        let (folds, slides) = match (turns, self.out.fold, before) {
            (Some(was), Some(now), Some(before)) => (self.unfold(cx, before, was, now)?, None),
            (None, _, Some(before)) => (None, self.rearrange(cx, before, sky, &was.blocks)?),
            _ => (None, None),
        };
        self.parts(cx, soft)?;
        self.sprites(cx, moved, glass_was)?;
        // The month opens over the list next to it.
        let two = self.out.side.is_some();
        self.list(cx, w, false, swaps.0, slides.filter(|_| !two), folds.filter(|_| !two))?;
        self.list(cx, w, true, swaps.1, slides, folds)?;
        self.list_of_day(cx, w)?;
        if swap {
            // Places have new numbers: no frame may stay on the place it had.
            self.hover(cx, None)?;
            self.focus(cx, w, None)?;
        }
        Ok(())
    }

    /// The list a place is in, to change it.
    fn within(&mut self, p: Place) -> Option<&mut Body> {
        match p {
            Place::Chrome(_) => None,
            Place::Body(_) => self.body.as_mut(),
            Place::Side(_) => self.side.as_mut(),
            Place::Day(_) => self.day.as_mut(),
        }
    }
    fn shelf(&mut self, right: bool) -> &mut Option<Body> {
        if right {
            &mut self.side
        } else {
            &mut self.body
        }
    }
    fn lists(&self) -> impl Iterator<Item = &Body> {
        self.body.iter().chain(&self.side).chain(&self.day)
    }
    /// The list a place is in.
    fn of(&self, p: Place) -> Option<&Body> {
        match p {
            Place::Chrome(_) => None,
            Place::Body(_) => self.body.as_ref(),
            Place::Side(_) => self.side.as_ref(),
            Place::Day(_) => self.day.as_ref(),
        }
    }
    /// The list of the day. It stays where it was scrolled to, unless it shows another day now.
    fn list_of_day(&mut self, cx: &Cx, w: &What) -> Result<()> {
        let (was, day) = (self.day.take(), Some(cx.st.day));
        let Some((area, total)) = self.out.day else {
            was.iter().for_each(|b| self.drop_part(&b.clip));
            return Ok(());
        };
        let mut b = match was {
            Some(b) if b.area == area && b.total == total && b.day == day => b,
            was => {
                let mut b = Body::new(cx, &self.root, area, total, false, day)?;
                if let Some(old) = was {
                    self.drop_part(&old.clip);
                    b.scroll = if old.day == day { old.scroll.clamp(0.0, b.limit()) } else { 0.0 };
                    glide(&b.scroller, 0.0, -(b.scroll * cx.scale).round(), None)?;
                }
                b.mark(cx.scale, None)?;
                b
            }
        };
        b.paint(cx, w, true)?;
        self.day = Some(b);
        Ok(())
    }
    /// Bring one of the lists in line with what the page has just asked for.
    fn list(&mut self, cx: &Cx, w: &What, right: bool, swap: bool, slides: Option<(f32, Spring)>, folds: Option<(f32, Spring)>) -> Result<()> {
        let k = cx.scale;
        match if right { self.out.side } else { self.out.body } {
            Some((area, total)) => {
                if swap || self.shelf(right).as_ref().is_none_or(|b| b.area != area || b.total != total) {
                    let was = self.shelf(right).take();
                    let mut b = Body::new(cx, &self.root, area, total, right, None)?;
                    if swap {
                        b.scroll = 0.0;
                        fade(&b.clip, Some(0.0), 1.0, cx.motion.content_in(), Duration::ZERO)?;
                        if let Some(old) = was {
                            self.retire(cx, old)?;
                        }
                    } else if let (Some(old), Some((from, spring))) = (&was, slides) {
                        b.scroll = old.scroll.clamp(0.0, b.limit());
                        let (a, z) = (px(old.area, k), px(area, k));
                        // Both go the same way. The new one ends where it does now, and what the old one had more of goes under the edge that comes up.
                        let run = |o: &CompositionObject, name: &HSTRING, a: f32, z: f32| go(o, name, Some(a + (z - a) * from), z, Some(spring), Duration::ZERO);
                        let more = z.h - a.h;
                        let clip = cx.gfx.compositor.CreateInsetClip()?;
                        run(&clip.cast()?, h!("BottomInset"), more.max(0.0), 0.0)?;
                        b.clip.SetClip(&clip)?;
                        run(&b.clip.cast()?, h!("Offset.Y"), a.y, z.y)?;
                        glide(&b.scroller, 0.0, -(b.scroll * k).round(), None)?;
                        let same = b.scroll == old.scroll;
                        let old = was.unwrap();
                        match &mut self.moving {
                            Some(m) if more < 0.0 && same => {
                                let clip = cx.gfx.compositor.CreateInsetClip()?;
                                clip.SetTopInset(((area.h - 26.0) * k).round().max(0.0))?;
                                run(&clip.cast()?, h!("BottomInset"), 0.0, -more)?;
                                old.clip.SetClip(&clip)?;
                                run(&old.clip.cast()?, h!("Offset.Y"), a.y, z.y)?;
                                self.gone.push((self.root.clone(), old.clip.cast()?, m.until));
                                m.list = Some(old.clip);
                            }
                            _ => self.drop_part(&old.clip),
                        }
                    } else if let Some(old) = was {
                        b.scroll = old.scroll.clamp(0.0, b.limit());
                        glide(&b.scroller, 0.0, -(old.scroll * k).round(), None)?;
                        glide(&b.scroller, 0.0, -(b.scroll * k).round(), folds.map(|f| f.1).filter(|_| b.scroll != old.scroll))?;
                        match (folds, &mut self.folding) {
                            // The heading comes down, and uncovers more of the list.
                            (Some((from, spring)), Some(f)) if area.h > old.area.h => {
                                let clip = cx.gfx.compositor.CreateInsetClip()?;
                                go(&clip, h!("BottomInset"), Some((1.0 - from) * f.way), 0.0, Some(spring), Duration::ZERO)?;
                                b.clip.SetClip(&clip)?;
                                self.drop_part(&old.clip);
                            }
                            // It goes up, and covers what the new list no longer shows.
                            (Some((from, spring)), Some(f)) => {
                                let clip = cx.gfx.compositor.CreateInsetClip()?;
                                clip.SetTopInset(((area.h - 26.0) * k).round().max(0.0))?;
                                go(&clip, h!("BottomInset"), Some((1.0 - from) * f.way), f.way, Some(spring), Duration::ZERO)?;
                                old.clip.SetClip(&clip)?;
                                self.gone.push((self.root.clone(), old.clip.cast()?, f.until));
                                f.list = Some(old.clip);
                            }
                            _ => self.drop_part(&old.clip),
                        }
                    }
                    // It must be in its place before it is seen for the first time.
                    b.mark(k, None)?;
                    *self.shelf(right) = Some(b);
                }
                let b = self.shelf(right).as_mut().unwrap();
                b.paint(cx, w, true)?;
                b.middle(cx, w)?;
            }
            None => {
                if let Some(b) = self.shelf(right).take() {
                    if swap {
                        self.retire(cx, b)?;
                    } else {
                        self.drop_part(&b.clip);
                    }
                }
            }
        }
        Ok(())
    }

    /// Take a part away. `soft`: while another one comes in its place.
    fn part_out(&mut self, cx: &Cx, v: Visual, soft: bool) -> Result<()> {
        if !soft {
            self.drop_part(&v);
            return Ok(());
        }
        let time = cx.motion.content_in();
        fade(&v, None, 0.0, time, time.mul_f32(0.5))?;
        self.gone.push((self.root.clone(), v, Instant::now() + time.mul_f32(1.5)));
        Ok(())
    }

    fn parts(&mut self, cx: &Cx, soft: bool) -> Result<()> {
        let (k, pal, kids) = (cx.scale, &cx.st.pal, self.root.Children()?);
        let area = (self.size.w, self.size.h);
        match self.out.ring {
            Some((r, q)) => {
                if self.ring.is_none() {
                    let f = Frame::new(cx.gfx, area, (2.0 * k).round(), pal.accent)?;
                    kids.InsertAtTop(&f.visual)?;
                    self.ring = Some(f);
                }
                let spring = ring_spring(cx.motion.follow(), !self.out.thumbs.is_empty());
                self.ring.as_ref().unwrap().go(px(r, k), q * k, spring, Duration::ZERO)?;
            }
            None => {
                if let Some(f) = self.ring.take() {
                    self.drop_part(&f.visual);
                }
            }
        }
        match self.out.wave {
            Some((r, c)) => {
                let r = px(r, k);
                match &mut self.wave {
                    Some((at, col, w)) if *at == r => {
                        if *col != c {
                            *col = c;
                            w.color(cx.gfx, c)?;
                        }
                    }
                    _ => {
                        if let Some(w) = self.wave.take() {
                            self.part_out(cx, w.2.visual.cast()?, soft)?;
                        }
                        let w = Wave::new(cx.gfx, r, c)?;
                        if soft {
                            fade(&w.visual, Some(0.0), 1.0, cx.motion.content_in(), Duration::ZERO)?;
                        }
                        kids.InsertAtTop(&w.visual)?;
                        self.wave = Some((r, c, w));
                    }
                }
            }
            None => {
                if let Some(w) = self.wave.take() {
                    self.part_out(cx, w.2.visual.cast()?, soft)?;
                }
            }
        }
        match self.out.marquee.clone() {
            Some((r, t, s)) => {
                let r = px(r, k);
                if self.marquee.as_ref().is_none_or(|m| m.0 != r || m.1 != t) {
                    if let Some(m) = self.marquee.take() {
                        self.part_out(cx, m.2.visual.cast()?, soft)?;
                    }
                    let m = Marquee::new(cx.gfx, r, k, &t, s, cx.st.rtl && reads_rtl(&t))?;
                    if soft {
                        fade(&m.visual, Some(0.0), 1.0, cx.motion.content_in(), Duration::ZERO)?;
                    }
                    kids.InsertAtTop(&m.visual)?;
                    self.marquee = Some((r, t, m));
                }
            }
            None => {
                if let Some(m) = self.marquee.take() {
                    self.part_out(cx, m.2.visual.cast()?, soft)?;
                }
            }
        }
        match self.out.verse.clone() {
            Some((r, t, s)) => {
                let r = px(r, k);
                if self.verse.as_ref().is_none_or(|v| v.0 != r) {
                    if let Some(v) = self.verse.take() {
                        self.part_out(cx, v.2.visual.cast()?, soft)?;
                    }
                    let v = Verse::new(cx.gfx, r)?;
                    if soft {
                        fade(&v.visual, Some(0.0), 1.0, cx.motion.content_in(), Duration::ZERO)?;
                    }
                    kids.InsertAtTop(&v.visual)?;
                    self.verse = Some((r, String::new(), v));
                }
                // Another theme writes the same words anew.
                let now = format!("{t}\n{:?}", s.color);
                if let Some(v) = self.verse.as_mut().filter(|v| v.1 != now) {
                    let (on, time) = cx.motion.verse();
                    v.2.show(cx.gfx, k, &t, s, cx.st.rtl, on, time)?;
                    v.1 = now;
                }
            }
            None => {
                if let Some(v) = self.verse.take() {
                    self.part_out(cx, v.2.visual.cast()?, soft)?;
                }
            }
        }
        match self.out.caret {
            Some(r) => {
                if self.caret.is_none() {
                    let c = Caret::new(cx.gfx, pal.accent)?;
                    kids.InsertAtTop(&c.visual)?;
                    self.caret = Some(c);
                }
                self.caret.as_ref().unwrap().place(px(r, k))?;
            }
            None => {
                if let Some(c) = self.caret.take() {
                    self.drop_part(&c.visual);
                }
            }
        }
        Ok(())
    }

    /// Open or close the month: the heading slides, the days come out from under it above and below the week that was there,
    /// and that week goes to its place among them. Returns where on that way it starts, and the spring it is on.
    fn unfold(&mut self, cx: &Cx, before: Layer, was: Fold, now: Fold) -> Result<Option<(f32, Spring)>> {
        let to = if now.open { 0.0 } else { 1.0 };
        let mut at = Animated::new(1.0 - to);
        if let Some(m) = self.moving.take() {
            self.drop_part(&m.group);
            if let Some(l) = &m.list {
                self.drop_part(l);
            }
        }
        if let Some(f) = self.folding.take() {
            at = f.at;
            self.drop_part(&f.group);
            if let Some(l) = &f.list {
                self.drop_part(l);
            }
        }
        self.chrome.visual.SetIsVisible(true)?;
        // Where it goes it has to stop: a heading that swings would tear off the days.
        let Some(spring) = cx.motion.panel().map(|s| Spring::new(s.omega, 1.0)) else { return Ok(None) };
        let time = Instant::now();
        let from = at.value(time);
        at.go(time, to, Some(spring));

        let c = &cx.gfx.compositor;
        let y = |v: f32| (v * cx.scale).round();
        let (w, h) = (self.size.w, self.size.h);
        let (open, closed, month) = if now.open { (now, was, &self.chrome) } else { (was, now, &before) };
        let way = y(closed.top) - y(open.top);
        let left = y(now.left);
        let group = c.CreateContainerVisual()?;
        group.SetSize(Vector2 { X: w, Y: h })?;
        // A part of a picture, from one height to another.
        let piece = |l: &Layer, top: f32, bottom: f32| -> Result<(SpriteVisual, InsetClip)> {
            let (v, clip) = (c.CreateSpriteVisual()?, c.CreateInsetClip()?);
            v.SetSize(Vector2 { X: w, Y: h })?;
            v.SetBrush(l.brush())?;
            clip.SetTopInset(top)?;
            clip.SetBottomInset(h - bottom)?;
            clip.SetLeftInset(left)?;
            v.SetClip(&clip)?;
            Ok((v, clip))
        };
        let run = |o: &CompositionObject, name: &HSTRING, f: &dyn Fn(f32) -> f32| go(o, name, Some(f(from)), f(to), Some(spring), Duration::ZERO);
        let kids = group.Children()?;
        if left > 0.0 {
            let (rest, clip) = piece(&self.chrome, 0.0, h)?;
            clip.SetLeftInset(0.0)?;
            clip.SetRightInset(w - left)?;
            kids.InsertAtTop(&rest)?;
        }

        let (above, clip) = piece(&self.chrome, 0.0, y(now.top))?;
        if !now.open {
            // The heading is still up there, and must not lie on what comes out from under it.
            run(&clip.cast()?, h!("BottomInset"), &|q| h - y(open.top) - q * way)?;
        }
        kids.InsertAtTop(&above)?;
        kids.InsertAtTop(&piece(&self.chrome, y(now.end), h)?.0)?;

        let days = c.CreateContainerVisual()?;
        days.SetSize(Vector2 { X: w, Y: h })?;
        let clip = c.CreateInsetClip()?;
        clip.SetBottomInset(h - y(now.end))?;
        run(&clip.cast()?, h!("TopInset"), &|q| y(open.rows) + q * way)?;
        days.SetClip(&clip)?;
        let (rows, _) = piece(month, y(open.rows), y(open.end))?;
        run(&rows.cast()?, h!("Offset.Y"), &|q| q * (y(closed.rows) - y(open.row)))?;
        days.Children()?.InsertAtTop(&rows)?;
        kids.InsertAtTop(&days)?;

        let (heading, _) = piece(&self.chrome, y(now.top), y(now.rows))?;
        run(&heading.cast()?, h!("Offset.Y"), &|q| (q - to) * way)?;
        kids.InsertAtTop(&heading)?;

        self.root.Children()?.InsertAbove(&group, &self.chrome.visual)?;
        self.chrome.visual.SetIsVisible(false)?;
        self.folding = Some(Folding { group, at, until: time + Duration::from_secs_f32(spring.settle(0.0005) * 1.3), way, list: None, _before: before });
        Ok(Some((from, spring)))
    }

    /// The forecast opens or closes: the parts slide to their places and grow or shrink on the way. Returns where on that way it
    /// starts, and the spring it is on.
    fn rearrange(&mut self, cx: &Cx, before: Layer, from: bool, was: &[Block]) -> Result<Option<(f32, Spring)>> {
        let mut at = Animated::new(0.0);
        let time = Instant::now();
        if let Some(m) = self.moving.take() {
            self.drop_part(&m.group);
            if let Some(l) = &m.list {
                self.drop_part(l);
            }
            // Back again before it got there.
            if m.from == self.sky {
                at = Animated::new(1.0 - m.at.value(time));
            }
        }
        if let Some(f) = self.folding.take() {
            self.drop_part(&f.group);
            if let Some(l) = &f.list {
                self.drop_part(l);
            }
        }
        self.chrome.visual.SetIsVisible(true)?;
        let Some(spring) = cx.motion.panel().map(|s| Spring::new(s.omega, 1.0)) else { return Ok(None) };
        let start = at.value(time);
        at.go(time, 1.0, Some(spring));

        let c = &cx.gfx.compositor;
        let (w, h) = (self.size.w, self.size.h);
        let group = c.CreateContainerVisual()?;
        group.SetSize(Vector2 { X: w, Y: h })?;
        let kids = group.Children()?;
        let run = |o: &CompositionObject, name: &HSTRING, a: f32, b: f32| go(o, name, Some(a + (b - a) * start), b, Some(spring), Duration::ZERO);
        let fading = cx.motion.content_in() * 2;
        for b in &self.out.blocks {
            let Some(a) = was.iter().find(|a| a.id == b.id) else { continue };
            let (ra, rb) = (px(a.r, cx.scale), px(b.r, cx.scale));
            let holder = c.CreateContainerVisual()?;
            holder.SetSize(Vector2 { X: w, Y: h })?;
            // The window it is seen through grows. A box keeps its corners round.
            let geo = c.CreateRoundedRectangleGeometry()?;
            let round = if ra.h == rb.h || !b.boxed { 0.0 } else { views::ROUND * cx.scale };
            geo.SetCornerRadius(Vector2 { X: round, Y: round })?;
            geo.SetOffset(Vector2 { X: rb.x, Y: 0.0 })?;
            geo.SetSize(Vector2 { X: rb.w, Y: rb.h })?;
            run(&geo.cast()?, h!("Size.Y"), ra.h, rb.h)?;
            holder.SetClip(&c.CreateGeometricClipWithGeometry(&geo)?)?;
            run(&holder.cast()?, h!("Offset.Y"), ra.y, rb.y)?;
            // That part of a picture, at the top of the window.
            let show = |l: &Layer, r: Rect| -> Result<SpriteVisual> {
                let (v, clip) = (c.CreateSpriteVisual()?, c.CreateInsetClip()?);
                v.SetSize(Vector2 { X: w, Y: h })?;
                v.SetBrush(l.brush())?;
                clip.SetTopInset(r.y)?;
                clip.SetBottomInset(h - r.bottom())?;
                v.SetClip(&clip)?;
                v.SetOffset(Vector3 { X: 0.0, Y: -r.y, Z: 0.0 })?;
                holder.Children()?.InsertAtTop(&v)?;
                Ok(v)
            };
            if a.look == b.look {
                show(if ra.h > rb.h { &before } else { &self.chrome }, if ra.h > rb.h { ra } else { rb })?;
            } else {
                fade(&show(&before, ra)?, Some(1.0 - start), 0.0, fading, Duration::ZERO)?;
                fade(&show(&self.chrome, rb)?, Some(start), 1.0, fading, Duration::ZERO)?;
            }
            kids.InsertAtTop(&holder)?;
        }
        self.root.Children()?.InsertAbove(&group, &self.chrome.visual)?;
        self.chrome.visual.SetIsVisible(false)?;
        let until = time + Duration::from_secs_f32(spring.settle(0.0005) * 1.3);
        self.moving = Some(Moving { group, at, from, list: None, until, _before: before });
        Ok(Some((start, spring)))
    }

    /// Match the sprites on screen with the ones the view declared: move, change, add, remove. `glass`: how wide it still is.
    fn sprites(&mut self, cx: &Cx, moved: (f32, f32), glass: f32) -> Result<()> {
        let k = cx.scale;
        let kids = self.above.Children()?;
        let list = std::mem::take(&mut self.out.sprites);
        let first = self.sprites.is_empty();
        let mut old = std::mem::take(&mut self.sprites);
        // Folders that were there, and what was in them: it comes out of there now.
        let nests: Vec<(Vec<String>, Rect)> = old.values().filter(|l| !l.sprite.holds.is_empty()).map(|l| (l.sprite.holds.clone(), px(l.sprite.r, k))).collect();
        for s in &list {
            let r = px(s.r, k);
            let was = old.remove(&s.key);
            let fresh = was.is_none();
            // They are not cut off by the glass, so what is new waits until it has got there.
            let beyond = fresh && !first && (r.x < moved.0 || r.right() > moved.0 + glass);
            let mut live = was.unwrap_or(Live { sprite: s.clone(), pic: None, dot: None, badge: None });
            let q = r.h / 2.0;
            match &s.draw {
                Drawn::Dot(col) => {
                    if live.dot.is_none() {
                        let f = Frame::new(cx.gfx, (self.size.w * 4.0, self.size.h * 2.0), 0.0, *col)?;
                        kids.InsertAtBottom(&f.visual)?;
                        live.dot = Some(f);
                    }
                    let d = live.dot.as_ref().unwrap();
                    if live.sprite.draw != s.draw {
                        d.color(cx.gfx, *col)?;
                    }
                    d.go(r, q, cx.motion.follow(), cx.motion.content_in())?;
                    if beyond {
                        fade(&d.visual, Some(0.0), 1.0, cx.motion.content_in(), cx.motion.content_in())?;
                    }
                }
                _ => {
                    let changed = live.sprite.draw != s.draw || live.sprite.r.w != s.r.w;
                    if live.pic.is_none() {
                        let (holder, l) = (cx.gfx.compositor.CreateContainerVisual()?, cx.gfx.layer()?);
                        holder.Children()?.InsertAtTop(&l.visual)?;
                        kids.InsertAtTop(&holder)?;
                        live.pic = Some((holder, l));
                    }
                    let (holder, l) = live.pic.as_ref().unwrap();
                    if fresh || changed || l.stale() {
                        // Twice the pixels where the picture may grow.
                        let more = if s.magnify { 2.0 } else { 1.0 };
                        l.paint(s.r.w, s.r.h, k * more, |p| {
                            let a = p.area();
                            draw_sprite(p, &cx.st.pal, &s.draw, a)
                        })?;
                        l.stretch()?;
                        l.visual.SetSize(Vector2 { X: r.w, Y: r.h })?;
                        holder.SetSize(Vector2 { X: r.w, Y: r.h })?;
                    }
                    if fresh {
                        // It stands on the edge of the screen; the mark turns around its middle.
                        let ground = if s.draw.turns() { r.h / 2.0 } else { self.ground(cx, r.h) };
                        l.visual.SetCenterPoint(Vector3 { X: r.w / 2.0, Y: ground, Z: 0.0 })?;
                    }
                    if fresh && s.magnify {
                        holder.SetCenterPoint(Vector3 { X: r.w / 2.0, Y: self.ground(cx, r.h), Z: 0.0 })?;
                        if cx.st.cfg.bar.magnify && !cx.motion.reduced {
                            cx.lens.attach(&holder.cast()?, 92.0 * k, cx.st.cfg.bar.grows())?;
                        }
                    }
                    let nest = nests.iter().find(|n| fresh && n.0.contains(&s.key)).map(|n| n.1);
                    if self.held.as_deref() != Some(&s.key) {
                        let on = cx.motion.follow().filter(|_| !fresh || nest.is_some());
                        if let (Some(n), true) = (nest, on.is_some()) {
                            go(holder, h!("Offset.X"), Some(n.cx() - r.w / 2.0 + moved.0), r.x, on, Duration::ZERO)?;
                            go(holder, h!("Offset.Y"), Some(n.cy() - r.h / 2.0 + moved.1), r.y, on, Duration::ZERO)?;
                        } else if moved == (0.0, 0.0) || on.is_none() {
                            glide(holder, r.x, r.y, on)?;
                        } else {
                            // From where it is on the screen, not on the page.
                            let old = px(live.sprite.r, k);
                            go(holder, h!("Offset.X"), Some(old.x + moved.0), r.x, on, Duration::ZERO)?;
                            go(holder, h!("Offset.Y"), Some(old.y + moved.1), r.y, on, Duration::ZERO)?;
                        }
                    }
                    // One that is dragged here from another glass has been in sight all along.
                    if fresh && !first && self.held.as_deref() != Some(&s.key) {
                        // Not before the glass has got there.
                        let after = if (moved.1 > 0.0 || beyond) && nest.is_none() { cx.motion.content_in() } else { Duration::ZERO };
                        fade(holder, Some(0.0), 1.0, cx.motion.content_in(), after)?;
                        scale(&l.visual, Some(0.35), 1.0, cx.motion.bounce(), after)?;
                    }
                }
            }
            live.wear(cx, s)?;
            live.sprite = s.clone();
            self.sprites.insert(s.key.clone(), live);
        }
        let out = cx.motion.popover();
        for (key, l) in old {
            if let (true, Some((holder, _))) = (self.held.as_ref() == Some(&key), &l.pic) {
                // Still in the hand, but on another glass.
                kids.Remove(holder)?;
                continue;
            }
            // What is in a folder now goes into it.
            let into = list.iter().find(|s| s.holds.contains(&key)).map(|s| px(s.r, k));
            let out = if into.is_some() { out * 2 } else { out };
            let v: Visual = match (&l.pic, &l.dot) {
                (Some((holder, p)), _) => {
                    // From where it is on the screen, not on the page.
                    let own = px(l.sprite.r, k);
                    let from = (own.x + moved.0, own.y + moved.1);
                    if let Some(r) = into {
                        go(holder, h!("Offset.X"), Some(from.0), r.cx() - own.w / 2.0, cx.motion.follow(), Duration::ZERO)?;
                        go(holder, h!("Offset.Y"), Some(from.1), r.cy() - own.h / 2.0, cx.motion.follow(), Duration::ZERO)?;
                    } else if moved != (0.0, 0.0) {
                        glide(holder, from.0, from.1, None)?;
                    }
                    zoom(&p.visual, None, 0.4, out)?;
                    holder.cast()?
                }
                (_, Some(d)) => {
                    if moved != (0.0, 0.0) {
                        let r = px(l.sprite.r, k);
                        d.go(r.offset(moved.0, moved.1), r.h / 2.0, None, Duration::ZERO)?;
                    }
                    d.visual.cast()?
                }
                _ => continue,
            };
            fade(&v, None, 0.0, out, Duration::ZERO)?;
            self.gone.push((self.above.clone(), v, Instant::now() + out));
        }
        self.out.sprites = list;
        // New ones came in on top.
        self.raise_held()
    }
    fn raise_held(&self) -> Result<()> {
        if let Some((holder, _)) = self.held.as_ref().and_then(|k| self.sprites.get(k)?.pic.as_ref()) {
            let kids = self.above.Children()?;
            kids.Remove(holder)?;
            kids.InsertAtTop(holder)?;
        }
        Ok(())
    }
    /// Is there a picture of that name?
    pub fn shows(&self, key: &str) -> bool {
        self.sprites.contains_key(key)
    }
    /// Hold a sprite under the pointer, in front of the others.
    pub fn carry(&mut self, key: &str, x: f32, k: f32) -> Result<()> {
        if self.held.as_deref() != Some(key) {
            self.held = Some(key.into());
            self.raise_held()?;
        }
        if let Some((l, s)) = self.sprites.get(key).and_then(|l| Some((l.pic.as_ref()?, &l.sprite))) {
            glide(&l.0, ((x - s.r.w / 2.0) * k).round(), (s.r.y * k).round(), None)?;
        }
        Ok(())
    }

    /// Bring the pins in line with `pin_drag`. `at`: where on the page the pointer holds the moved one; without it that one goes to its
    /// place. `again`: the order is another one.
    pub fn pins(&mut self, cx: &Cx, w: &What, at: Option<(f32, f32)>, again: bool) -> Result<()> {
        let k = cx.scale;
        let Some(b) = &mut self.body else { return Ok(()) };
        let (kids, above) = (b.scroller.Children()?, self.above.Children()?);
        let Some(d) = &cx.st.pin_drag else {
            if let Some(p) = self.pins.take() {
                b.paint(cx, w, true)?;
                for (l, _) in p.tiles.values() {
                    l.visual.Parent()?.Children()?.Remove(&l.visual)?;
                }
                kids.Remove(&p.onto.visual)?;
            }
            return Ok(());
        };
        let first = self.pins.is_none();
        if first || again {
            b.paint(cx, w, true)?;
        }
        if first {
            let onto = Frame::new(cx.gfx, (b.area.w * k, b.total * k), 0.0, cx.st.pal.accent.alpha(0.3))?;
            kids.InsertAtBottom(&onto.visual)?;
            self.pins = Some(Pins { tiles: HashMap::new(), held: false, onto });
        }
        let Some(p) = &mut self.pins else { return Ok(()) };
        let places: Vec<(&String, Rect)> = b.out.spots.iter().filter_map(|s| Some((s.drag.as_ref()?, s.r))).collect();
        for (id, r) in &places {
            let held = **id == d.id;
            let fresh = !p.tiles.contains_key(*id);
            if fresh {
                let l = cx.gfx.layer()?;
                l.paint(r.w, r.h, k, |p| views::start::alone(&mut Ui::new(p, cx.st, cx.ctx), id))?;
                l.visual.SetCenterPoint(Vector3 { X: r.w * k / 2.0, Y: r.h * k / 2.0, Z: 0.0 })?;
                // The held one can leave the list, so it is not cut off by it.
                if held {
                    above.InsertAtTop(&l.visual)?;
                } else {
                    kids.InsertAtTop(&l.visual)?;
                }
                p.tiles.insert(id.to_string(), (l, None));
            }
            let Some((l, to)) = p.tiles.get_mut(*id) else { continue };
            let v: Visual = l.visual.cast()?;
            if held && std::mem::replace(&mut p.held, at.is_some()) != at.is_some() {
                scale(&v, None, if at.is_some() { 1.12 } else { 1.0 }, cx.motion.feedback(), Duration::ZERO)?;
            }
            if let Some((x, y)) = at.filter(|_| held) {
                *to = None;
                glide(&v, ((x - r.w / 2.0) * k).round(), ((y - r.h * 0.4) * k).round(), None)?;
                continue;
            }
            let home = if held { r.offset(b.area.x, b.area.y - b.scroll) } else { *r };
            let new = ((home.x * k).round(), (home.y * k).round());
            let was = to.replace(new);
            if was == Some(new) {
                continue;
            }
            match was {
                // To another row: across all the others it would be in their way.
                Some(was) if (was.1 - new.1).abs() > 1.0 => {
                    let side = if new.1 > was.1 { -1.0 } else { 1.0 };
                    glide(&v, new.0 + (side * 22.0 * k).round(), new.1, None)?;
                    glide(&v, new.0, new.1, cx.motion.panel())?;
                    fade(&v, Some(0.0), 1.0, cx.motion.content_in(), Duration::ZERO)?;
                }
                _ => glide(&v, new.0, new.1, cx.motion.panel().filter(|_| !fresh))?,
            }
        }
        match d.onto.as_ref().and_then(|on| places.iter().find(|p| p.0 == on)) {
            Some((_, r)) => p.onto.go(px(*r, k), 16.0 * k, None, cx.motion.content_in()),
            None => p.onto.hide(cx.motion.content_out()),
        }
    }

    /// The same for one that can go anywhere. It lies over the others.
    pub fn carry_to(&self, key: &str, x: f32, y: f32, k: f32) -> Result<()> {
        if let Some((l, s)) = self.sprites.get(key).and_then(|l| Some((l.pic.as_ref()?, &l.sprite))) {
            let kids = self.above.Children()?;
            kids.Remove(&l.0)?;
            kids.InsertAtTop(&l.0)?;
            glide(&l.0, ((x - s.r.w / 2.0) * k).round(), ((y - s.r.h / 2.0) * k).round(), None)?;
        }
        Ok(())
    }

    /// The side of a picture that is towards the edge of the screen.
    fn ground(&self, cx: &Cx, h: f32) -> f32 {
        if cx.st.cfg.bar.edge == Edge::Bottom {
            h
        } else {
            0.0
        }
    }
    /// Let a picture feel what happened to it.
    pub fn poke(&self, cx: &Cx, key: &str, p: Poke) -> Result<()> {
        let Some((_, l)) = self.sprites.get(key).and_then(|l| l.pic.as_ref()) else { return Ok(()) };
        let up = if cx.st.cfg.bar.edge == Edge::Bottom { cx.scale } else { -cx.scale };
        let v: Visual = l.visual.cast()?;
        match p {
            _ if cx.motion.reduced => Ok(()),
            Poke::Down => scale(&v, None, 0.8, cx.motion.feedback(), Duration::ZERO),
            Poke::Up => scale(&v, None, 1.0, cx.motion.bounce(), Duration::ZERO),
            Poke::Hop(_) if cx.motion.hop().is_zero() => scale(&v, None, 1.0, cx.motion.bounce(), Duration::ZERO),
            // A smaller hop takes less time.
            Poke::Hop(high) => play::hop(&v, high * up, cx.motion.hop().mul_f32((high / LEAP).sqrt().min(1.0))),
            Poke::Dip => play::dip(&v, 7.0 * up, cx.motion.bounce()),
        }
    }
    /// The pictures come out one after another, starting at the pointer. `x` is where that is on the page.
    pub fn emerge(&self, cx: &Cx, x: f32, after: Duration) -> Result<()> {
        let down = if cx.st.cfg.bar.edge == Edge::Bottom { 30.0 } else { -30.0 } * cx.scale;
        for l in self.sprites.values().filter(|l| l.sprite.magnify) {
            let Some((_, p)) = &l.pic else { continue };
            let far = (l.sprite.r.cx() - x).abs();
            let after = after + cx.motion.wave(far * 2.2);
            let on = cx.motion.emerge((1.0 - far / 400.0).max(0.0));
            go(&p.visual, h!("Offset.Y"), on.map(|_| down), 0.0, on, after)?;
            scale(&p.visual, on.map(|_| 0.3), 1.0, on, after)?;
        }
        Ok(())
    }
    /// The mark lies on its side while Start is open.
    pub fn turn(&mut self, cx: &Cx, on: bool) -> Result<()> {
        if std::mem::replace(&mut self.turned, on) == on {
            return Ok(());
        }
        match self.sprites.values().find(|l| l.sprite.draw.turns()).and_then(|l| l.pic.as_ref()) {
            Some((_, l)) => go(&l.visual, h!("RotationAngleInDegrees"), None, if on { 90.0 } else { 0.0 }, cx.motion.panel(), Duration::ZERO),
            None => Ok(()),
        }
    }

    /// A place gives way under the finger and lights up from there; `None` when it is let go.
    pub fn press(&mut self, cx: &Cx, p: Place, at: Option<(f32, f32)>) -> Result<()> {
        let k = cx.scale;
        let frame = match p {
            Place::Chrome(_) => self.hover.as_ref(),
            _ => self.of(p).map(|b| &b.hover),
        };
        if let Some(f) = frame {
            let (by, on) = if at.is_some() { (2.0 * k, cx.motion.feedback()) } else { (0.0, cx.motion.bounce()) };
            f.squeeze(by, on)?;
        }
        let time = cx.motion.bloom();
        let Some(((x, y), (r, q))) = at.zip(self.spot(p).and_then(|s| Some((s.lit.unwrap_or(s.r), s.glow?)))).filter(|_| !time.is_zero()) else { return Ok(()) };
        let c = cx.st.pal.glow;
        let light = c.alpha((c.a * 3.2).min(0.5));
        // Above what is painted, below what moves.
        let (host, above, x, y): (_, Visual, _, _) = match self.of(p) {
            Some(b) => (b.scroller.clone(), b.hover.visual.cast()?, x - b.area.x, y - b.area.y + b.scroll),
            _ => (self.root.clone(), self.chrome.visual.cast()?, x, y),
        };
        let v = play::bloom(cx.gfx, px(r, k), q * k, (x * k, y * k), light, time)?;
        host.Children()?.InsertAbove(&v, &above)?;
        self.gone.push((host, v.cast()?, Instant::now() + time));
        Ok(())
    }

    pub fn levels(&self, v: &[f32; 5], time: Duration) {
        if let Some(w) = &self.wave {
            let _ = w.2.set(v, time);
        }
    }
    pub fn has_wave(&self) -> bool {
        self.wave.is_some()
    }

    /// What is at a point of the page. Later spots lie on top of earlier ones.
    pub fn hit(&self, x: f32, y: f32) -> Option<Place> {
        if let Some(b) = self.lists().find(|b| b.area.contains(x, y)) {
            let (bx, by) = (x - b.area.x, y - b.area.y + b.scroll);
            return b.out.spots.iter().rposition(|s| s.r.contains(bx, by)).map(b.places());
        }
        self.out.spots.iter().rposition(|s| s.r.contains(x, y)).map(Place::Chrome)
    }
    pub fn spot(&self, p: Place) -> Option<&Spot> {
        match p {
            Place::Chrome(i) => self.out.spots.get(i),
            Place::Body(i) | Place::Side(i) | Place::Day(i) => self.of(p)?.out.spots.get(i),
        }
    }
    /// Where a spot is on the page, scrolling included.
    pub fn place(&self, p: Place) -> Option<Rect> {
        let r = self.spot(p)?.r;
        Some(self.of(p).map_or(r, |b| r.offset(b.area.x, b.area.y - b.scroll)))
    }
    /// Where the drop is to be on the page, and how round that place is. In a list, only as far as that can be seen.
    pub fn aimed(&self) -> Option<(Rect, f32)> {
        let p = self.over?;
        let s = self.spot(p)?;
        let (r, q) = (s.lit.unwrap_or(s.r), s.glow?);
        let Some(b) = self.of(p) else { return Some((r, q)) };
        let r = r.offset(b.area.x, b.area.y - b.scroll);
        let (t, e) = (r.y.max(b.area.y), r.bottom().min(b.area.bottom()));
        (e - t > 12.0).then(|| (rect(r.x, t, r.w, e - t), q))
    }
    /// Whether a place can be seen, or has been scrolled away. `r` is where it is on the page.
    pub fn in_view(&self, p: Place, r: Rect) -> bool {
        self.of(p).is_none_or(|b| r.bottom() > b.area.y + 2.0 && r.y < b.area.bottom() - 2.0)
    }
    /// All places in reading order: what is above a scrolled part, the part itself, the rest. With two of them, first everything on
    /// the left.
    pub fn order(&self) -> Vec<Place> {
        // `lists` from top to bottom, with what is around them.
        let around = |mut all: Vec<usize>, lists: [Option<&Body>; 2]| -> Vec<Place> {
            let mut order = vec![];
            for b in lists.into_iter().flatten() {
                let (top, bottom) = all.into_iter().partition(|i| self.out.spots[*i].r.y < b.area.y);
                all = bottom;
                order.extend(Vec::into_iter(top).map(Place::Chrome).chain((0..b.out.spots.len()).map(b.places())));
            }
            order.extend(all.into_iter().map(Place::Chrome));
            order
        };
        let all: Vec<usize> = (0..self.out.spots.len()).collect();
        let Some(s) = &self.side else { return around(all, [self.body.as_ref(), self.day.as_ref()]) };
        let (left, right) = all.into_iter().partition(|i| self.out.spots[*i].r.cx() < s.area.x);
        [around(left, [self.body.as_ref(), None]), around(right, [Some(s), self.day.as_ref()])].concat()
    }
    /// The place of a field's text on the page and the size of its letters.
    pub fn edit(&self, f: Field) -> Option<(Rect, f32)> {
        let find = |o: &Out| o.edits.iter().find(|e| e.0 == f).map(|e| (e.1, e.2));
        find(&self.out).or_else(|| self.lists().find_map(|b| find(&b.out).map(|(r, s)| (r.offset(b.area.x, b.area.y - b.scroll), s))))
    }
    /// The caret on the page, for input methods.
    pub fn caret(&self) -> Option<Rect> {
        self.out.caret.or_else(|| self.lists().find_map(|b| b.out.caret.map(|r| r.offset(b.area.x, b.area.y - b.scroll))))
    }

    pub fn hover(&mut self, cx: &Cx, p: Option<Place>) -> Result<()> {
        let k = cx.scale;
        let glow = p.and_then(|p| self.spot(p).and_then(|s| Some((p, s.lit.unwrap_or(s.r), s.glow?))));
        self.over = glow.filter(|_| self.still).map(|g| g.0);
        let glow = glow.filter(|_| !self.still);
        // Several parts that look like one button: the drop goes around all of it, and light shows where in it the pointer is.
        let parts = p.filter(|_| self.still).and_then(|p| self.spot(p)).is_some_and(|s| s.lit.is_some_and(|l| l.w > s.r.w + 1.0));
        self.lighten(cx, parts)?;
        let (time, spring) = (cx.motion.content_in().mul_f32(0.6), cx.motion.feedback());
        // Within a list the highlight slides, across the page it does not.
        let near = |f: &Frame, r: Rect| spring.filter(|_| f.seen().is_some_and(|a| hover_neighbors(a, r)));
        match glow {
            Some((Place::Chrome(_), r, q)) => {
                if self.hover.is_none() {
                    let f = hover(cx, (self.size.w, self.size.h))?;
                    self.root.Children()?.InsertAbove(&f.visual, &self.chrome.visual)?;
                    self.hover = Some(f);
                }
                let f = self.hover.as_ref().unwrap();
                let r = px(r, k);
                f.go(r, q * k, near(f, r), time)?;
            }
            Some((p, r, q)) => {
                if let Some(b) = self.of(p) {
                    let r = px(r, k);
                    b.hover.go(r, q * k, near(&b.hover, r), time)?;
                }
            }
            None => {}
        }
        let on = glow.map(|g| g.0);
        // Over nothing it may only be on its way to the next one.
        let wait = if on.is_some() { Duration::ZERO } else { time.mul_f32(0.5) };
        if let Some(f) = self.hover.as_ref().filter(|_| !matches!(on, Some(Place::Chrome(_)))) {
            f.hide_after(time, wait)?;
        }
        for b in self.lists().filter(|b| !on.is_some_and(|p| self.of(p).is_some_and(|o| std::ptr::eq(o, *b)))) {
            b.hover.hide_after(time, wait)?;
        }
        Ok(())
    }

    fn lighten(&mut self, cx: &Cx, on: bool) -> Result<()> {
        let size = (self.size.w, self.size.h);
        if on && self.shine.as_ref().is_none_or(|s| s.1 != size) {
            if let Some((old, _)) = self.shine.take() {
                self.root.Children()?.Remove(&old.visual)?;
            }
            let s = Shine::new(cx.gfx, size, cx.scale, cx.st.pal.accent)?;
            // Under what is painted.
            self.root.Children()?.InsertBelow(&s.visual, &self.chrome.visual)?;
            self.shine = Some((s, size));
        }
        self.shine.as_ref().map_or(Ok(()), |(s, _)| s.show(on, cx.motion.content_in()))
    }
    /// Nothing is pointed at any more: neither the drop nor the light stays.
    pub fn let_go(&mut self, time: Duration) {
        self.over = None;
        if let Some((s, _)) = &self.shine {
            let _ = s.show(false, time);
        }
    }
    /// The pointer is that far from the left side of the page, in pixels.
    pub fn shine(&self, x: f32) {
        if let Some((s, _)) = &self.shine {
            let _ = s.to(x);
        }
    }

    /// The frame that shows where the keyboard is.
    pub fn focus(&mut self, cx: &Cx, w: &What, p: Option<Place>) -> Result<()> {
        if let Some(f) = &self.focus {
            f.hide(Duration::ZERO)?;
        }
        for f in self.lists().filter_map(|b| b.focus.as_ref()) {
            f.hide(Duration::ZERO)?;
        }
        let Some((p, r, q)) = p.and_then(|p| self.spot(p).map(|s| (p, s.r, s.glow.unwrap_or(10.0)))) else { return Ok(()) };
        let k = cx.scale;
        let make = |w: f32, h: f32| Frame::new(cx.gfx, (w, h), (2.0 * k).round(), cx.st.pal.text);
        match p {
            Place::Chrome(_) => {
                if self.focus.is_none() {
                    let f = make(self.size.w, self.size.h)?;
                    self.root.Children()?.InsertAtTop(&f.visual)?;
                    self.focus = Some(f);
                }
                self.focus.as_ref().unwrap().go(px(r, k), q * k, None, Duration::ZERO)
            }
            _ => {
                let Some(b) = self.within(p) else { return Ok(()) };
                if b.focus.is_none() {
                    let f = make(b.area.w * k, b.total * k)?;
                    b.scroller.Children()?.InsertAtTop(&f.visual)?;
                    b.focus = Some(f);
                }
                b.focus.as_ref().unwrap().go(px(r, k), q * k, None, Duration::ZERO)?;
                b.show(cx, w, r)
            }
        }
    }

    /// Bring what is selected in the scrolled part into view.
    pub fn reveal(&mut self, cx: &Cx, w: &What) -> Result<()> {
        match self.body.as_mut().and_then(|b| Some((b.out.ring?.0, b))) {
            Some((r, b)) => b.show(cx, w, r),
            None => Ok(()),
        }
    }
    /// Bring row `i` of the list of the day into view.
    pub fn reveal_event(&mut self, cx: &Cx, w: &What, i: usize) -> Result<()> {
        match &mut self.day {
            Some(b) => b.show(cx, w, views::day_row(b.area.w, i)),
            None => Ok(()),
        }
    }
    /// Returns whether there was anything to scroll. The list of the day scrolls when the pointer is on it, the others from
    /// anywhere on the page: `at` says which of two is meant.
    pub fn scroll(&mut self, cx: &Cx, w: &What, at: Option<(f32, f32)>, turn: crate::win::Wheel) -> Result<bool> {
        // A touchpad brings its own momentum. With a spring on top the list would trail behind the fingers.
        let spring = cx.motion.follow().filter(|_| !turn.fine).map(|s| Spring::new(s.omega, 1.0));
        match self.rolls(at) {
            Some(b) => b.go(cx, w, b.scroll + turn.distance(crate::win::wheel_lines(), b.area.h), spring).map(|_| true),
            None => Ok(false),
        }
    }
    fn rolls(&mut self, at: Option<(f32, f32)>) -> Option<&mut Body> {
        let day = self.day.as_mut().filter(|b| b.limit() > 0.0 && at.is_some_and(|(x, y)| b.area.contains(x, y)));
        let right = self.side.as_ref().is_some_and(|b| at.is_some_and(|(x, _)| x >= b.area.x - 18.0));
        day.or(if right { self.side.as_mut() } else { self.body.as_mut() }).filter(|b| b.limit() > 0.0)
    }
    /// The same with a finger that came down at `at`.
    pub fn finger(&mut self, cx: &Cx, w: &What, at: Option<(f32, f32)>, does: Pull) -> Result<bool> {
        match (self.rolls(at), does) {
            (None, _) => Ok(false),
            (Some(b), Pull::Stop) => b.stop(cx, w),
            (Some(b), Pull::By(d)) => b.go(cx, w, b.scroll + d, None).map(|_| true),
            (Some(b), Pull::Push(speed)) => b.push(cx, w, speed).map(|_| true),
        }
    }
    /// The edge a list is dragged by, if that is where the point is: how far down the mark it is held.
    pub fn edge(&self, x: f32, y: f32) -> Option<f32> {
        let b = self.body.as_ref().filter(|b| b.limit() > 0.0)?;
        let ((top, h), down) = (b.marked(), y - b.area.y);
        let on = rect(if b.rtl { b.area.x } else { b.area.right() - GRIP }, b.area.y, GRIP, b.area.h).contains(x, y);
        on.then(|| if (top..=top + h).contains(&down) { down - top } else { h / 2.0 })
    }
    /// The pointer has come to that edge, or left it.
    pub fn hold(&mut self, cx: &Cx, on: bool) -> Result<()> {
        let Some(b) = &mut self.body else { return Ok(()) };
        b.held = on;
        b.mark(cx.scale, None)?;
        fade(&b.thumb, None, on as u8 as f32, cx.motion.content_in(), Duration::ZERO)
    }
    /// Scroll until the mark is at `top`.
    pub fn drag(&mut self, cx: &Cx, w: &What, top: f32) -> Result<()> {
        let Some(b) = &mut self.body else { return Ok(()) };
        let room = (b.area.h - b.marked().1).max(1.0);
        b.go(cx, w, (top - b.area.y) / room * b.limit(), None)
    }

    fn leave(&self, time: Duration) -> Result<()> {
        fade(&self.root, None, 0.0, time, Duration::ZERO)?;
        fade(&self.above, None, 0.0, time, Duration::ZERO)
    }
    fn remove(&self, glass: &Glass) {
        let _ = glass.content.Children().and_then(|c| c.Remove(&self.root));
        let _ = glass.above.Children().and_then(|c| c.Remove(&self.above));
    }
    fn tick(&mut self, now: Instant) -> Option<Instant> {
        if self.folding.as_ref().is_some_and(|f| now >= f.until) {
            if let Some(f) = self.folding.take() {
                self.drop_part(&f.group);
                let _ = self.chrome.visual.SetIsVisible(true);
            }
        }
        if self.moving.as_ref().is_some_and(|m| now >= m.until) {
            if let Some(m) = self.moving.take() {
                self.drop_part(&m.group);
                let _ = self.chrome.visual.SetIsVisible(true);
            }
        }
        // Touching the compositor without need would wake this thread again, forever.
        self.gone.retain(|(host, v, t)| {
            if now >= *t {
                let _ = host.Children().and_then(|c| c.Remove(v));
            }
            now < *t
        });
        self.gone.iter().map(|g| g.2).chain(self.folding.as_ref().map(|f| f.until)).chain(self.moving.as_ref().map(|m| m.until)).min()
    }
}

/// How much rounder the corners of a panel get on its way, and how large the drop is that a menu begins as.
const SWELL: f32 = 46.0;
const DROP: f32 = 30.0;

pub struct Surface {
    pub what: What,
    key: views::Key,
    /// The list under the chrome changed since anyone asked: places have new numbers.
    pub swapped: bool,
    pub glass: Glass,
    pub page: Page,
    old: Vec<(Page, Instant)>,
    /// Where it is or is heading, in units of the interface.
    pub rect: Rect,
    /// The next change of shape runs like a drop.
    pub pours: bool,
}

impl Surface {
    /// `anchor`: the point that stays while the glass grows.
    pub fn new(cx: &Cx, style: &GlassStyle, overlay: (f32, f32), what: &What, r: Rect, anchor: (f32, f32)) -> Result<Surface> {
        let glass = Glass::new(cx.gfx, overlay)?;
        if matches!(what, What::Menu(_) | What::StartFolder(_)) {
            glass.over()?;
        }
        // Only what lies over other things casts one.
        if !matches!(what, What::Menu(_) | What::StartFolder(_) | What::Tip(_) | What::Carried(_)) {
            glass.flat()?;
        }
        // A tip is so small that it would be more shadow than tip.
        if matches!(what, What::Tip(_)) {
            glass.unshaded()?;
        }
        glass.style(style, &cx.st.pal)?;
        glass.set_anchor(anchor.0, anchor.1)?;
        let mut s = Surface { what: what.clone(), key: views::key(cx.st, what, cx.ctx.monitor), swapped: false, page: Page::new(cx, &glass)?, glass, old: vec![], rect: r, pours: false };
        s.glass.move_to(s.shape(cx, r), None)?;
        s.page.paint(cx, &s.glass, what, r, (false, false))?;
        Ok(s)
    }
    fn shape(&self, cx: &Cx, r: Rect) -> Shape {
        Shape { rect: px(r, cx.scale), radius: views::radius(cx.st, &self.what, r.h) * cx.scale }
    }
    /// Show `what` at `r`. Paints only when `dirty` touches what is shown.
    pub fn update(&mut self, cx: &Cx, what: &What, r: Rect, dirty: u32, spring: Option<Spring>) -> Result<()> {
        let key = views::key(cx.st, what, cx.ctx.monitor);
        let mut change = views::change(&self.key, &key);
        let other = self.what != *what;
        // The words of a bubble that stays where it is simply change.
        let stays = matches!(what, What::Tip(_)) && (self.rect.cx() - r.cx()).abs() < 1.0 && self.rect.y == r.y;
        if change == views::Change::InPlace && other && !stays && !views::flows(&self.what, what) {
            change = views::Change::Page;
        }
        self.what = what.clone();
        let sized = (px(r, cx.scale).w, px(r, cx.scale).h) != (self.page.size.w, self.page.size.h);
        if change == views::Change::Content {
            // The chrome is painted again where it stands; only the list cross-fades.
            let swaps = self.key.lists(&key);
            self.key = key;
            self.swapped = true;
            self.page.paint(cx, &self.glass, what, r, swaps)?;
        } else if change == views::Change::Page {
            self.key = key;
            let mut next = Page::new(cx, &self.glass)?;
            // Half a page must not stay behind.
            next.paint(cx, &self.glass, what, r, (false, false)).inspect_err(|_| next.remove(&self.glass))?;
            let (out, into) = (cx.motion.content_out(), cx.motion.content_in());
            let enter = || -> Result<()> {
                if into.is_zero() {
                    return Ok(());
                }
                let (ax, ay) = self.glass.anchor();
                for v in [&next.root, &next.above] {
                    fade(v, Some(0.0), 1.0, into, out.mul_f32(0.5))?;
                    // It opens up together with the glass.
                    v.SetCenterPoint(Vector3 { X: next.size.w * ax, Y: next.size.h * ay, Z: 0.0 })?;
                    zoom(v, Some(0.95), 1.0, into * 3)?;
                }
                Ok(())
            };
            // The pages change places even if they do not move: one of them would stay for good.
            let entered = enter();
            let was = std::mem::replace(&mut self.page, next);
            let left = was.leave(out);
            self.old.push((was, Instant::now() + out));
            entered.and(left)?;
        } else if !sized && !other && dirty & views::topics(what) == views::topic::ICONS && (what.has_start() || matches!(what, What::StartFolder(_))) && !cx.st.arrived(&self.page.lacks) {
            [&mut self.page.body, &mut self.page.side].into_iter().flatten().try_for_each(|b| b.pictures(cx, what))?;
        } else if sized || other || dirty & views::topics(what) != 0 {
            self.page.paint(cx, &self.glass, what, r, (false, false))?;
        }
        self.rect = r;
        let shape = self.shape(cx, r);
        match cx.motion.pour().filter(|_| std::mem::take(&mut self.pours) && spring.is_some()) {
            Some(both) => self.glass.pour(shape, both, cx.motion.swell(SWELL * cx.scale)),
            None => self.glass.move_to(shape, spring),
        }
    }
    /// Run out of a point like a drop. It has to be the anchor.
    pub fn drop_in(&self, cx: &Cx, at: (f32, f32)) -> Result<()> {
        // There it goes again when it is closed.
        self.glass.leaves_to((at.0 * cx.scale, at.1 * cx.scale))?;
        let Some(both) = cx.motion.drip() else { return self.glass.show() };
        let (ax, ay) = self.glass.anchor();
        let d = DROP.min(self.rect.w).min(self.rect.h);
        self.glass.move_to(Shape { rect: px(rect(at.0 - d * ax, at.1 - d * ay, d, d), cx.scale), radius: d / 2.0 * cx.scale }, None)?;
        self.glass.show()?;
        for v in [&self.page.root, &self.page.above] {
            fade(v, Some(0.0), 1.0, cx.motion.content_in(), cx.motion.content_out())?;
        }
        self.glass.pour(self.shape(cx, self.rect), both, None)
    }
    /// Colours or sizes changed: start over, without a transition.
    pub fn redo(&mut self, cx: &Cx, style: &GlassStyle) -> Result<()> {
        self.glass.style(style, &cx.st.pal)?;
        for (p, _) in self.old.drain(..) {
            p.remove(&self.glass);
        }
        let mut next = Page::new(cx, &self.glass)?;
        next.paint(cx, &self.glass, &self.what, self.rect, (false, false)).inspect_err(|_| next.remove(&self.glass))?;
        for (b, old) in [(&mut next.body, &self.page.body), (&mut next.side, &self.page.side), (&mut next.day, &self.page.day)] {
            if let (Some(b), Some(old)) = (b, old) {
                b.resume(cx, &self.what, old.scroll)?;
            }
        }
        std::mem::replace(&mut self.page, next).remove(&self.glass);
        Ok(())
    }
    /// A point of the overlay as a point of the page, if it is on this glass.
    pub fn local(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        self.rect.contains(x, y).then_some((x - self.rect.x, y - self.rect.y))
    }
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        let glass = &self.glass;
        self.old.retain(|(p, t)| {
            if now >= *t {
                p.remove(glass);
            }
            now < *t
        });
        let a = self.glass.tick(now).ok().flatten();
        let b = self.page.tick(now);
        self.old.iter().map(|o| o.1).chain(a).chain(b).min()
    }
}

fn hover_neighbors(a: Rect, r: Rect) -> bool {
    // Rounding both edges in px can give equal logical slots widths one pixel apart.
    let dx = (a.cx() - r.cx()).abs();
    let dy = (a.cy() - r.cy()).abs();
    (a.w - r.w).abs() <= 1.0 && dx.min(dy) < 1.0 && dx.hypot(dy) < r.w.max(r.h) * 1.6
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tray_hover_slides_in_both_directions_at_110_dpi() {
        let [a, b, c] = [5.0, 37.0, 69.0].map(|x| px(rect(x, 0.0, 32.0, 32.0), 110.0 / 96.0));
        for (from, to) in [(a, b), (b, a), (b, c), (c, b)] {
            assert!(hover_neighbors(from, to));
        }
        assert!(!hover_neighbors(a, c));
        assert!(!hover_neighbors(a, b.offset(0.0, 2.0)));
        assert!(!hover_neighbors(a, rect(b.x, b.y, a.w + 2.0, b.h)));
    }
    #[test]
    fn strips_meet_without_sharing_a_pixel() {
        for screen in [1.0, 1.25, 1.5, 1.75, 2.0, 2.25, 3.0] {
            for size in [0.88, 1.0, 1.14, 1.3] {
                let k: f32 = screen * size;
                for i in 0..20 {
                    let (y, h) = strip(i, 1e5, k);
                    let next = strip(i + 1, 1e5, k).0;
                    assert_eq!((y * k).round() + (h * k).ceil(), (next * k).round(), "strip {i} at {k}");
                    assert!(((y * k) - (y * k).round()).abs() < 0.01);
                }
            }
        }
    }

    #[test]
    fn ring_skips_glide_when_live_thumbnails_are_present() {
        let s = Some(Spring::new(18.0, 0.9));
        assert_eq!(ring_spring(s, false), s);
        assert_eq!(ring_spring(s, true), None);
        assert_eq!(ring_spring(None, false), None);
        assert_eq!(ring_spring(None, true), None);
    }
}
