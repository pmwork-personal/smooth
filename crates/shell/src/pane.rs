//! The glass of the panels behind the windows of Arke: a window of our own right behind each of theirs, that goes wherever that goes.
//!
//! Arke's surfaces let through what is behind them. Windows puts Mica or Acrylic there; while our glass is there, that is switched off, and it
//! comes back with whatever takes the glass away. Windows animates a window that opens, is minimized or fills the screen, and our glass would be
//! ahead of that. So for that long it is Arke's own again.
use smooth_compose::glass::{self, Backdrop, Glass, GlassStyle, Shape};
use smooth_compose::{Behind, Gfx, Liquid, LiquidPanel};
use smooth_core::color::{Color, Palette};
use smooth_core::rect;
use smooth_platform::arke::{self, Look};
use smooth_platform::behind::{self, Place};
use smooth_platform::util::{self, hwnd, id};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::ContainerVisual;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows_numerics::Vector2;

const CLASS: PCWSTR = w!("SmoothPane");
/// How long Windows may take to animate a window.
const RESTS: Duration = Duration::from_millis(320);
/// So long our glass gets to be drawn, before it is seen.
const DRAWS: Duration = Duration::from_millis(90);
/// How often to look whether Arke has set its own again.
const LOOKS: Duration = Duration::from_millis(1000);
/// While something moves, everything but its place is looked at this often.
const STEP: Duration = Duration::from_millis(16);
/// The corners of a window, in units.
const CORNER: f32 = 8.0;
/// A window that gets larger gets a new sheet each time it has grown by so much, in pixels.
const ROOM: f32 = 512.0;

type Sides = (i32, i32, i32, i32);

#[derive(Clone, PartialEq)]
pub struct Wish {
    /// The windows of Arke.
    pub windows: Vec<isize>,
    pub accent: Color,
    /// Our own version of Arke takes it on as well.
    pub colour: bool,
    /// Put glass behind them. Otherwise it is only about the colour.
    pub glass: bool,
}
impl Wish {
    fn told(&self) -> Option<u32> {
        self.colour.then(|| u32::from_str_radix(self.accent.hex().trim_start_matches('#'), 16).ok()).flatten()
    }
}
/// Runs as long as this is there.
pub struct Panes {
    tx: Option<Sender<Wish>>,
    id: Arc<AtomicU32>,
    thread: Option<std::thread::JoinHandle<()>>,
}
impl Panes {
    pub fn new(wish: Wish) -> Panes {
        let (tx, rx) = channel();
        let _ = tx.send(wish);
        let number = Arc::new(AtomicU32::new(0));
        let told = number.clone();
        let thread = std::thread::Builder::new().name("pane".into()).spawn(move || {
            told.store(unsafe { GetCurrentThreadId() }, Relaxed);
            if let Err(e) = run(&rx) {
                if std::env::var_os("SMOOTH_TEST").is_some() {
                    eprintln!("pane: {e}");
                }
            }
            // Whatever has happened: nothing is left see-through.
            arke::own_backdrop();
        });
        Panes { tx: Some(tx), id: number, thread: thread.ok() }
    }
    pub fn tell(&self, wish: Wish) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(wish);
        }
        self.wake();
    }
    fn wake(&self) {
        unsafe {
            let _ = PostThreadMessageW(self.id.load(Relaxed), WM_NULL, WPARAM(0), LPARAM(0));
        }
    }
}
impl Drop for Panes {
    fn drop(&mut self) {
        self.tx = None;
        self.wake();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// What a window looks like from outside.
#[derive(Clone, Copy, PartialEq)]
struct Seen {
    /// Its visible frame on the desktop.
    at: Sides,
    /// How far that is inside of what Windows takes for the window.
    inset: Sides,
    /// It fills the screen, or a part of that. Then it has no round corners.
    square: bool,
}
fn seen(h: HWND) -> Option<Seen> {
    unsafe {
        let (at, mut r) = (behind::shown(h)?, RECT::default());
        GetWindowRect(h, &mut r).ok()?;
        Some(Seen { at, inset: (at.0 - r.left, at.1 - r.top, at.2 - r.right, at.3 - r.bottom), square: IsZoomed(h).as_bool() || arke::snapped(h) })
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    /// There is none, or it is not shown.
    Off,
    /// From then on it may come.
    Waits(Instant),
    /// It is there, under what is Arke's own. From then on that can go.
    Draws(Instant),
    On,
}
/// The glass and what it takes to draw it, for one screen.
struct Made {
    screen: isize,
    /// A window larger than this needs another one.
    most: (f32, f32),
    scale: f32,
    glass: Glass,
    liquid: Liquid,
    behind: Behind,
    root: ContainerVisual,
    _target: DesktopWindowTarget,
}
struct Pane {
    arke: HWND,
    win: HWND,
    made: Option<Made>,
    stage: Stage,
    seen: Option<Seen>,
    look: Option<Look>,
    /// The colour our own version of Arke has been told, if it has glass of its own.
    said: Option<Option<u32>>,
    /// The windows behind, on the desktop.
    places: Vec<Place>,
}
impl Pane {
    fn new(arke: isize) -> Result<Pane> {
        let ex = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP;
        let win = unsafe { CreateWindowExW(ex, CLASS, None, WS_POPUP, 0, 0, 0, 0, None, None, None, None)? };
        Ok(Pane { arke: hwnd(arke), win, made: None, stage: Stage::Off, seen: None, look: None, said: None, places: vec![] })
    }
    /// Right behind the window of Arke, and as large.
    fn put(&self, s: &Seen, how: SET_WINDOW_POS_FLAGS) {
        let (x, y, r, b) = s.at;
        unsafe {
            let _ = SetWindowPos(self.win, Some(self.arke), x, y, r - x, b - y, SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOSENDCHANGING | how);
        }
    }
    /// It goes, and what is Arke's own is back before that.
    fn off(&mut self) {
        if self.said.take().is_some_and(|c| c.is_some()) {
            arke::say_to(self.arke, false, None);
        }
        if matches!(self.stage, Stage::On | Stage::Draws(_)) {
            if arke::ours(self.arke) {
                // It is solid again before there is nothing behind it.
                arke::say_to(self.arke, false, None);
            }
            if let Some(l) = self.look {
                arke::set_backdrop(self.arke, l.backdrop);
            }
            unsafe {
                let _ = ShowWindow(self.win, SW_HIDE);
            }
        }
        self.stage = Stage::Off;
    }
    /// The window moves: this has to be quick.
    fn follow(&mut self) {
        let (Stage::On | Stage::Draws(_), Some(mut s)) = (self.stage, self.seen) else { return };
        let mut r = RECT::default();
        if unsafe { GetWindowRect(self.arke, &mut r) }.is_err() {
            return;
        }
        let i = s.inset;
        let at = (r.left + i.0, r.top + i.1, r.right + i.2, r.bottom + i.3);
        if at == s.at || at.2 <= at.0 || at.3 <= at.1 {
            return;
        }
        let same = (at.2 - at.0, at.3 - at.1) == (s.at.2 - s.at.0, s.at.3 - s.at.1);
        s.at = at;
        self.put(&s, if same { SWP_NOSIZE | SWP_NOZORDER } else { SWP_NOZORDER });
        self.seen = Some(s);
        if !same {
            let _ = self.shape();
        }
        self.scene();
    }
    /// The glass is as large as the window.
    fn shape(&mut self) -> Result<()> {
        let (Some(m), Some(s)) = (&mut self.made, self.seen) else { return Ok(()) };
        let (w, h) = ((s.at.2 - s.at.0) as f32, (s.at.3 - s.at.1) as f32);
        if w > m.most.0 || h > m.most.1 {
            // It does not fit any more. `look` makes another one.
            return Ok(());
        }
        let radius = if s.square { 0.0 } else { (CORNER * m.scale).round() };
        m.glass.move_to(Shape { rect: rect(0.0, 0.0, w, h), radius }, None)?;
        let panel = LiquidPanel { glass: &m.glass, grown: false, open: true, below: vec![], glides: false, rides: false, drops: false, frosted: None, edge: None, room: Some(ROOM) };
        m.liquid.panels(&m.behind, &[panel])
    }
    /// What is behind, where it is from here.
    fn scene(&mut self) {
        let (Some(m), Some(s)) = (&mut self.made, self.seen) else { return };
        let (x, y) = (s.at.0, s.at.1);
        let list: Vec<Place> = self.places.iter().map(|(h, p)| (*h, (p.0 - x, p.1 - y, p.2 - x, p.3 - y))).collect();
        m.behind.show(&list);
    }
    fn make(&mut self, gfx: &Rc<Gfx>, screen: &util::Monitor, (w, h): (f32, f32), pal: &Palette) -> Result<()> {
        self.made = None;
        let (c, k) = (&gfx.compositor, screen.scale);
        let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(self.win, false)? };
        let root = c.CreateContainerVisual()?;
        root.SetSize(Vector2 { X: w, Y: h })?;
        target.SetRoot(&root)?;
        let haze = (glass::HAZE.0 * k, glass::HAZE.1 * k);
        let behind = Behind::new(gfx, id(self.win), (w, h), glass::BAR_HAZE * k, glass::BAR_BEND, haze).ok_or(Error::from(E_NOTIMPL))?;
        root.Children()?.InsertAtBottom(&behind.hidden)?;
        let bars = c.CreateContainerVisual()?;
        root.Children()?.InsertAtTop(&bars)?;
        let liquid = Liquid::new(gfx, &behind, &root, &bars, (w, h), false, k, util::white(&screen.name), None)?;
        let glass = Glass::new(gfx, (w, h))?;
        root.Children()?.InsertAtTop(&glass.root)?;
        glass.set_anchor(0.0, 0.0)?;
        glass.style(&GlassStyle::new(gfx, Backdrop::Live, k, (0.0, 1.0), false, Some(behind.pictures()))?, pal)?;
        glass.flat()?;
        liquid.dress(pal.accent, !pal.dark);
        self.made = Some(Made { screen: screen.id, most: (w, h), scale: k, glass, liquid, behind, root, _target: target });
        self.shape()?;
        if let Some(m) = &self.made {
            m.glass.show()?;
        }
        Ok(())
    }
}
impl Drop for Pane {
    fn drop(&mut self) {
        // The thread of the glass still draws on it.
        if let Some(m) = self.made.take() {
            let _ = m.root.Children().and_then(|k| k.RemoveAll());
        }
        unsafe {
            let _ = DestroyWindow(self.win);
        }
    }
}

/// How large the glass can get before another one is made: a window may reach over the edge of its screen, and be wider than that. One that is
/// larger than every screen gets some more, as it may still grow.
fn room(screens: &[util::Monitor], (w, h): (f32, f32)) -> (f32, f32) {
    let (a, b) = screens.iter().fold((0f32, 0f32), |(a, b), m| (a.max(m.w as f32), b.max(m.h as f32)));
    let most = |screen: f32, v: f32| if v > screen { v + ROOM } else { screen };
    (most(a, w), most(b, h))
}

struct All {
    gfx: Rc<Gfx>,
    wish: Wish,
    /// What the settings of Arke say.
    look: Option<Look>,
    /// When they were read last.
    read: Option<Instant>,
    panes: Vec<Pane>,
    /// Whose moves are heard about, by the threads of the windows.
    heard: Vec<(u32, HWINEVENTHOOK)>,
}
thread_local! {
    static ALL: RefCell<Option<All>> = const { RefCell::new(None) };
    static NEWS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

impl All {
    /// Look at everything anew. Says when to do so again at the latest.
    fn look(&mut self) -> Duration {
        if self.read.is_none_or(|t| t.elapsed() >= LOOKS) {
            self.read = Some(Instant::now());
            self.look = arke::look();
        }
        let wanted: Vec<isize> = self.wish.windows.iter().copied().filter(|h| unsafe { IsWindow(Some(hwnd(*h))).as_bool() }).collect();
        self.panes.retain_mut(|p| {
            let stays = wanted.contains(&id(p.arke));
            if !stays {
                p.off();
            }
            stays
        });
        for h in wanted {
            if !self.panes.iter().any(|p| id(p.arke) == h) {
                if let Ok(p) = Pane::new(h) {
                    self.panes.push(p);
                }
            }
        }
        let now = Instant::now();
        let mut next = LOOKS;
        let screens = std::cell::OnceCell::new();
        for p in &mut self.panes {
            let look = if self.wish.glass { arke::look_of(p.arke, self.look) } else { None };
            if look != p.look {
                // Another theme, or nothing shines through any more.
                if look.is_some() {
                    p.look = look;
                }
                p.off();
                (p.made, p.look) = (None, look);
            }
            // It has glass of its own, or is to have none: then there is only the colour.
            let only = look.is_none() && arke::ours(p.arke);
            let colour = self.wish.told();
            if only && p.said != Some(colour) {
                arke::say_to(p.arke, false, colour);
            }
            p.said = only.then_some(colour);
            let Some(look) = look else { continue };
            let Some(mut s) = seen(p.arke) else {
                p.off();
                p.seen = None;
                continue;
            };
            // It fills the screen now, or no longer does: Windows animates that.
            let jumps = p.seen.is_some_and(|w| w.square != s.square);
            p.seen = Some(s);
            if jumps {
                p.off();
            }
            let there = unsafe { MonitorFromWindow(p.arke) };
            let size = ((s.at.2 - s.at.0) as f32, (s.at.3 - s.at.1) as f32);
            if p.made.as_ref().is_some_and(|m| m.screen != there || size.0 > m.most.0 || size.1 > m.most.1) {
                p.off();
                p.made = None;
            }
            if p.stage == Stage::Off {
                p.stage = Stage::Waits(now + RESTS);
            }
            p.places = behind::below(p.arke, s.at);
            if let Stage::Waits(t) = p.stage {
                if now < t {
                    next = next.min(t - now);
                    continue;
                }
                // A window that has nothing behind it shows nothing of it. That may change.
                if !arke::ours(p.arke) && !arke::backdrop(p.arke).is_some_and(|b| b == arke::NOTHING || (2..=4).contains(&b)) {
                    p.stage = Stage::Waits(now + LOOKS);
                    continue;
                }
                let ready = p.made.is_some() || {
                    let all: &Vec<util::Monitor> = screens.get_or_init(util::monitors);
                    all.iter().find(|m| m.id == there).is_some_and(|m| p.make(&self.gfx, m, room(all, size), &Palette::new(look.dark, self.wish.accent)).is_ok())
                };
                if !ready {
                    // It stays as Arke has made it.
                    p.stage = Stage::Waits(now + LOOKS * 30);
                    continue;
                }
                // It may have been moved while the glass was made.
                match seen(p.arke) {
                    Some(new) if new.square == s.square => (s, p.seen) = (new, Some(new)),
                    _ => continue,
                }
                let _ = p.shape();
                p.scene();
                p.put(&s, SWP_SHOWWINDOW);
                p.stage = Stage::Draws(now + DRAWS);
            }
            if p.made.as_ref().is_some_and(|m| m.liquid.dead()) {
                p.off();
                p.made = None;
                p.stage = Stage::Waits(now + LOOKS);
                continue;
            }
            p.put(&s, SET_WINDOW_POS_FLAGS(0));
            let _ = p.shape();
            p.scene();
            match p.stage {
                Stage::Draws(t) if now < t => next = next.min(t - now),
                Stage::Draws(_) => {
                    p.stage = Stage::On;
                    arke::set_backdrop(p.arke, arke::NOTHING);
                    if arke::ours(p.arke) {
                        arke::say_to(p.arke, true, self.wish.told());
                    }
                }
                Stage::On if arke::backdrop(p.arke) != Some(arke::NOTHING) => arke::set_backdrop(p.arke, arke::NOTHING),
                _ => {}
            }
        }
        self.hear();
        next.max(Duration::from_millis(5))
    }
    /// Hear about every move of the windows of Arke, and of those behind them.
    fn hear(&mut self) {
        let all = self.panes.iter().flat_map(|p| std::iter::once(id(p.arke)).chain(p.places.iter().map(|x| x.0)));
        let mut threads: Vec<u32> = all.map(|h| unsafe { GetWindowThreadProcessId(hwnd(h), None) }).filter(|t| *t != 0).collect();
        threads.sort_unstable();
        threads.dedup();
        self.heard.retain(|(t, hook)| {
            let stays = threads.contains(t);
            if !stays {
                unsafe {
                    let _ = UnhookWinEvent(*hook);
                }
            }
            stays
        });
        for t in threads {
            if !self.heard.iter().any(|h| h.0 == t) {
                let e = EVENT_OBJECT_LOCATIONCHANGE;
                self.heard.push((t, unsafe { SetWinEventHook(e, e, None, Some(moved), 0, t, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS) }));
            }
        }
    }
}

unsafe extern "system" fn moved(_: HWINEVENTHOOK, _: u32, h: HWND, obj: i32, child: i32, _: u32, _: u32) {
    if obj != OBJID_WINDOW.0 || child != 0 || h.is_invalid() {
        return;
    }
    let top = unsafe { GetAncestor(h, GA_ROOT) };
    if top != h {
        return;
    }
    ALL.with(|a| {
        // It may come while something of ours waits for an answer.
        if let Ok(mut a) = a.try_borrow_mut() {
            if let Some(p) = a.as_mut().and_then(|a| a.panes.iter_mut().find(|p| p.arke == h)) {
                p.follow();
            }
        }
    });
    NEWS.set(true);
}
unsafe extern "system" fn changed(_: HWINEVENTHOOK, _: u32, h: HWND, obj: i32, child: i32, _: u32, _: u32) {
    // The order of the windows is told of the desktop.
    if obj != OBJID_WINDOW.0 && obj != OBJID_CLIENT.0 || child != 0 || h.is_invalid() {
        return;
    }
    let top = unsafe { GetAncestor(h, GA_ROOT) };
    if obj == OBJID_CLIENT.0 || top.is_invalid() || top == h {
        NEWS.set(true);
    }
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        _ => unsafe { DefWindowProcW(h, m, w, l) },
    }
}

fn run(rx: &Receiver<Wish>) -> Result<()> {
    use std::sync::mpsc::TryRecvError;
    unsafe {
        RoInitialize(RO_INIT_SINGLETHREADED)?;
        let _queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?;
        // From the second time on it is there already.
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), lpszClassName: CLASS, ..Default::default() });
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        let Ok(wish) = rx.recv() else { return Ok(()) };
        let all = All { gfx: Gfx::new()?, wish, look: None, read: None, panes: vec![], heard: vec![] };
        ALL.set(Some(all));
        let kinds = [
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
            (EVENT_OBJECT_DESTROY, EVENT_OBJECT_REORDER),
            (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
        ];
        let hooks = kinds.map(|(a, b)| SetWinEventHook(a, b, None, Some(changed), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS));
        NEWS.set(true);
        let mut next = Instant::now();
        let mut soonest = next;
        'on: loop {
            let until = if NEWS.get() { soonest.min(next) } else { next };
            // Rounded up, or it would go round and round for the last bit of it.
            let left = until.saturating_duration_since(Instant::now()).as_micros().div_ceil(1000) as u32;
            if left > 0 {
                MsgWaitForMultipleObjects(None, false, left, QS_ALLINPUT);
            }
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&m);
            }
            loop {
                match rx.try_recv() {
                    Ok(w) => {
                        ALL.with_borrow_mut(|a| {
                            if let Some(a) = a {
                                // Glass with the light of another colour.
                                if a.wish.accent != w.accent {
                                    a.panes.iter().filter_map(|p| Some((p.made.as_ref()?, p.look?))).for_each(|(m, l)| m.liquid.dress(w.accent, !l.dark));
                                }
                                let news = a.wish.told() != w.told();
                                a.wish = w;
                                if news {
                                    a.panes.iter().filter(|p| p.stage == Stage::On && arke::ours(p.arke)).for_each(|p| arke::say_to(p.arke, true, a.wish.told()));
                                }
                            }
                        });
                        NEWS.set(true);
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => break 'on,
                }
            }
            let now = Instant::now();
            if NEWS.get() && now >= soonest || now >= next {
                NEWS.set(false);
                soonest = now + STEP;
                next = Instant::now() + ALL.with_borrow_mut(|a| a.as_mut().map_or(LOOKS, |a| a.look()));
            }
        }
        for h in hooks {
            let _ = UnhookWinEvent(h);
        }
        if let Some(mut a) = ALL.take() {
            a.panes.iter_mut().for_each(|p| p.off());
            for (_, h) in &a.heard {
                let _ = UnhookWinEvent(*h);
            }
        }
        Ok(())
    }
}

#[allow(non_snake_case)]
unsafe fn MonitorFromWindow(h: HWND) -> isize {
    use windows::Win32::Graphics::Gdi::{MonitorFromWindow, MONITOR_DEFAULTTONEAREST};
    unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST).0 as isize }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_window_wider_than_its_screen_has_room() {
        let screen = |w, h| util::Monitor { id: 0, name: String::new(), x: 0, y: 0, w, h, scale: 1.0, primary: false };
        let two = [screen(5120, 2160), screen(1440, 2560)];
        assert_eq!(room(&two, (1481.0, 899.0)), (5120.0, 2560.0));
        assert_eq!(room(&two[1..], (1481.0, 899.0)), (1481.0 + ROOM, 2560.0));
        assert_eq!(room(&two, (6400.0, 800.0)), (6400.0 + ROOM, 2560.0));
    }
}
