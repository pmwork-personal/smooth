//! How much the glass may cost. Movement comes first: the graphics card is timed while a panel is on its way, and where it needs too much of the
//! time there is for a picture, the glass gets simpler before anybody sees it lag behind.
use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::{DCompositionGetFrameId, DCompositionGetStatistics, COMPOSITION_FRAME_ID_CREATED, COMPOSITION_FRAME_STATS};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIDevice, IDXGIFactory1};
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};

/// How the glass is made.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// By the compositor alone. It bends nothing, but never lags behind either.
    Plain,
    /// By us, with a simpler bend, over pictures half as large.
    Light,
    #[default]
    Full,
}
impl Level {
    pub fn name(self) -> &'static str {
        match self {
            Level::Plain => "plain",
            Level::Light => "light",
            Level::Full => "full",
        }
    }
    pub fn from_name(s: &str) -> Option<Level> {
        [Level::Plain, Level::Light, Level::Full].into_iter().find(|l| l.name() == s)
    }
}

/// So many pictures are one look: a tenth of a second at 120 a second.
const LOOKS: usize = 12;
/// How many times as much full glass takes as light glass. Measured, and rounded up.
const TIMES: f32 = 3.0;
/// When to step down and up again.
#[derive(Clone, Copy, Debug)]
struct Rules {
    /// What part of the time for one picture full glass may take, and light glass. The compositor and all else on screen need the rest.
    most: (f32, f32),
    /// So many looks in a row have to be too much.
    bad: u32,
    /// It gets better only if that would take no more than this, and only after so many good looks.
    room: f32,
    good: u32,
    /// How often it may turn out that full glass is too much after all, before it is not tried again.
    tries: u32,
    /// It never gets simpler than this.
    least: Level,
}
/// A small card inside the processor. It shares the memory with that, and what is too much for it is seen at once.
const SMALL: Rules = Rules { most: (0.30, 0.45), bad: 1, room: 0.20, good: 6, tries: 1, least: Level::Plain };
/// A card of its own. At rest it runs slowly, so the first pictures of a movement take several times as long as the later ones, and nothing about that
/// can be seen. Only one that really cannot keep up, for as long as a panel takes to open, gets simpler glass, and glass it stays: where such a card
/// is slow, somebody else has it at work, and that passes.
const LARGE: Rules = Rules { most: (0.65, 0.80), bad: 4, room: 0.60, good: 4, tries: 3, least: Level::Light };

/// Decides on the level from what the pictures took.
#[derive(Debug)]
pub struct Governor {
    level: Level,
    rules: Rules,
    took: Vec<f32>,
    good: u32,
    bad: u32,
    /// How often full glass was too much.
    burnt: u32,
}
impl Governor {
    /// `shares`: see `card`.
    pub fn new(level: Level, shares: bool) -> Governor {
        Governor { level, rules: if shares { SMALL } else { LARGE }, took: vec![], good: 0, bad: 0, burnt: 0 }
    }
    pub fn level(&self) -> Level {
        self.level
    }
    /// One picture of a panel on its way took so many milliseconds, of the `period` there is for it. Returns the new level if it changes.
    pub fn see(&mut self, ms: f32, period: f32) -> Option<Level> {
        self.took.push(ms / period.max(1.0));
        if self.took.len() < LOOKS {
            return None;
        }
        self.took.sort_by(f32::total_cmp);
        // A single slow one is somebody else's work.
        let share = self.took[LOOKS / 2];
        self.took.clear();
        let r = self.rules;
        let too_much = share > if self.level == Level::Full { r.most.0 } else { r.most.1 };
        let plenty = self.level == Level::Light && self.burnt < r.tries && share * TIMES < r.room;
        self.bad = if too_much { self.bad + 1 } else { 0 };
        self.good = if plenty { self.good + 1 } else { 0 };
        let to = match self.level {
            Level::Full if self.bad >= r.bad => {
                self.burnt += 1;
                Level::Light
            }
            Level::Light if self.bad >= r.bad && r.least == Level::Plain => Level::Plain,
            Level::Light if self.good >= r.good => Level::Full,
            _ => return None,
        };
        (self.level, self.good, self.bad) = (to, 0, 0);
        Some(to)
    }
}

/// What is known of a graphics card: its name, and the level that suits it.
pub type Known = (String, Level);
static KNOWN: Mutex<Option<Known>> = Mutex::new(None);
/// From the last run, or found out just now.
pub fn know(k: Option<Known>) {
    if let Ok(mut n) = KNOWN.lock() {
        *n = k;
    }
}
pub fn known() -> Option<Known> {
    KNOWN.lock().ok().and_then(|k| k.clone())
}
/// The name of the card this draws on, and whether it shares the memory of the processor, as small ones do.
pub fn card(dev: &ID3D11Device) -> (String, bool) {
    unsafe {
        let name = dev.cast::<IDXGIDevice>().and_then(|d| d.GetAdapter()?.GetDesc()).map(|d| String::from_utf16_lossy(&d.Description).trim_end_matches('\0').to_string());
        let mut o = D3D11_FEATURE_DATA_D3D11_OPTIONS2::default();
        let shares = dev.CheckFeatureSupport(D3D11_FEATURE_D3D11_OPTIONS2, &mut o as *mut _ as _, size_of_val(&o) as u32).is_ok() && o.UnifiedMemoryArchitecture.as_bool();
        (name.unwrap_or_default(), shares)
    }
}
/// The name of the card that glass will be drawn on.
pub fn first() -> Option<String> {
    let d = unsafe { CreateDXGIFactory1::<IDXGIFactory1>().ok()?.EnumAdapters(0).ok()?.GetDesc().ok()? };
    Some(String::from_utf16_lossy(&d.Description).trim_end_matches('\0').to_string())
}
/// Where to begin on this card. One that is not known yet begins with what it can do for sure.
pub fn begin(name: &str, shares: bool, known: Option<&Known>) -> Level {
    match known {
        Some((n, l)) if n == name => *l,
        _ if shares => Level::Light,
        _ => Level::Full,
    }
}

/// A picture of the compositor: when it began with it, and how long there is for each.
#[derive(Clone, Copy, Debug)]
pub struct Beat {
    pub start: Instant,
    pub period: Duration,
}
impl Beat {
    /// The one it works on now. `None` where Windows does not say.
    pub fn now() -> Option<Beat> {
        unsafe {
            let mut s = COMPOSITION_FRAME_STATS::default();
            // Of the newest one nothing is known yet at times. They follow each other evenly, so an older one will do.
            let id = DCompositionGetFrameId(COMPOSITION_FRAME_ID_CREATED).ok()?;
            (0..4).find(|n| DCompositionGetStatistics(id.saturating_sub(*n), &mut s, 0, None, None).is_ok() && s.framePeriod > 0)?;
            let (mut f, mut q) = (0i64, 0i64);
            QueryPerformanceFrequency(&mut f).ok()?;
            QueryPerformanceCounter(&mut q).ok()?;
            let now = Instant::now();
            let long = |n: i64| Duration::from_secs_f64(n as f64 / f.max(1) as f64);
            let period = long(s.framePeriod as i64);
            let gone = q - s.startTime as i64;
            let start = if gone >= 0 { now.checked_sub(long(gone))? } else { now + long(-gone) };
            (Duration::from_millis(1)..Duration::from_millis(100)).contains(&period).then(|| Beat { start, period }.at(now))
        }
    }
    /// The one that is being made at this moment.
    fn at(&self, t: Instant) -> Beat {
        if t < self.start {
            return *self;
        }
        Beat { start: self.after(t).checked_sub(self.period).unwrap_or(self.start), ..*self }
    }
    /// The first one that begins after this moment.
    pub fn after(&self, t: Instant) -> Instant {
        let gone = t.saturating_duration_since(self.start).as_secs_f64() / self.period.as_secs_f64();
        self.start + self.period.mul_f64(gone.floor() + 1.0)
    }
}
/// The time there is for one picture, in milliseconds.
pub fn period() -> f32 {
    Beat::now().map_or(1000.0 / 60.0, |b| b.period.as_secs_f32() * 1000.0)
}

/// Times the card. It answers some pictures later, and nobody waits for that.
pub struct Meter {
    dc: ID3D11DeviceContext,
    free: RefCell<Vec<Lap>>,
    out: RefCell<VecDeque<(Lap, bool)>>,
}
struct Lap {
    whole: ID3D11Query,
    from: ID3D11Query,
    to: ID3D11Query,
}
impl Meter {
    pub fn new(dev: &ID3D11Device, dc: &ID3D11DeviceContext) -> Result<Meter> {
        let one = |kind: D3D11_QUERY| -> Result<ID3D11Query> {
            let mut q = None;
            unsafe { dev.CreateQuery(&D3D11_QUERY_DESC { Query: kind, MiscFlags: 0 }, Some(&mut q))? };
            q.ok_or(E_FAIL.into())
        };
        let laps = (0..6).map(|_| Ok(Lap { whole: one(D3D11_QUERY_TIMESTAMP_DISJOINT)?, from: one(D3D11_QUERY_TIMESTAMP)?, to: one(D3D11_QUERY_TIMESTAMP)? })).collect::<Result<_>>()?;
        Ok(Meter { dc: dc.clone(), free: RefCell::new(laps), out: Default::default() })
    }
    /// Whether this one is timed.
    pub fn start(&self) -> bool {
        let free = self.free.borrow();
        let Some(l) = free.last() else { return false };
        unsafe {
            self.dc.Begin(&l.whole);
            self.dc.End(&l.from);
        }
        true
    }
    /// `counts`: it is one of those that decide.
    pub fn stop(&self, counts: bool) {
        let Some(l) = self.free.borrow_mut().pop() else { return };
        unsafe {
            self.dc.End(&l.to);
            self.dc.End(&l.whole);
            // Or the end of it goes to the card with the next picture, and counts the time until then.
            self.dc.Flush();
        }
        self.out.borrow_mut().push_back((l, counts));
    }
    /// The next answer that has come, in milliseconds.
    pub fn answer(&self) -> Option<f32> {
        loop {
            let mut out = self.out.borrow_mut();
            let (l, counts) = out.front()?;
            let (mut d, mut a, mut b) = (D3D11_QUERY_DATA_TIMESTAMP_DISJOINT::default(), 0u64, 0u64);
            // `S_FALSE` is not there yet, and no error either.
            let there = |q: &ID3D11Query, to: *mut core::ffi::c_void, size: usize| unsafe {
                (Interface::vtable(&self.dc).GetData)(Interface::as_raw(&self.dc), Interface::as_raw(q), to, size as u32, D3D11_ASYNC_GETDATA_DONOTFLUSH.0 as u32) == S_OK
            };
            if !(there(&l.whole, &mut d as *mut _ as _, size_of_val(&d)) && there(&l.from, &mut a as *mut _ as _, 8) && there(&l.to, &mut b as *mut _ as _, 8)) {
                return None;
            }
            let good = *counts && !d.Disjoint.as_bool() && d.Frequency > 0 && b >= a;
            if let Some((l, _)) = out.pop_front() {
                self.free.borrow_mut().push(l);
            }
            if good {
                return Some((b - a) as f32 * 1000.0 / d.Frequency as f32);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// At 120 pictures a second.
    const P: f32 = 1000.0 / 120.0;
    fn go(g: &mut Governor, ms: f32, looks: usize) -> Vec<Level> {
        (0..looks * LOOKS).filter_map(|_| g.see(ms, P)).collect()
    }
    #[test]
    fn a_small_card_gets_simpler_glass_at_once() {
        let mut g = Governor::new(Level::Full, true);
        // Within the first tenth of a second, and it stays there: full glass would only lag again.
        assert_eq!(go(&mut g, 4.0, 1), [Level::Light]);
        assert_eq!(go(&mut g, 0.1, 400), []);
        // Too much even so.
        assert_eq!(go(&mut g, 5.0, 1), [Level::Plain]);
        assert_eq!(go(&mut g, 0.1, 400), []);
    }
    #[test]
    fn a_large_card_keeps_all_of_it() {
        let mut g = Governor::new(Level::Full, false);
        // Out of its sleep: slow at first, for two looks of each opening, and with a fast screen.
        for _ in 0..200 {
            assert_eq!((0..2 * LOOKS).filter_map(|_| g.see(4.5, 1000.0 / 165.0)).count(), 0);
            assert_eq!((0..3 * LOOKS).filter_map(|_| g.see(1.3, 1000.0 / 165.0)).count(), 0);
        }
        // One slow picture now and then is not the glass.
        for n in 0..900 {
            assert_eq!(g.see(if n % 6 == 0 { 30.0 } else { 0.7 }, P), None);
        }
    }
    #[test]
    fn a_large_card_that_cannot_keep_up_says_so_and_may_try_again() {
        let mut g = Governor::new(Level::Full, false);
        assert_eq!(go(&mut g, 7.0, 3), []);
        assert_eq!(go(&mut g, 7.0, 1), [Level::Light]);
        // Something else was busy then.
        assert_eq!(go(&mut g, 1.0, 4), [Level::Full]);
        // It is the glass after all, and in the end that is settled.
        for _ in 0..2 {
            assert_eq!(go(&mut g, 7.0, 4), [Level::Light]);
            go(&mut g, 1.0, 4);
        }
        assert_eq!((g.level(), go(&mut g, 1.0, 400)), (Level::Light, vec![]));
        // Glass it stays, whatever else keeps the card busy.
        assert_eq!(go(&mut g, 60.0, 400), []);
    }
    #[test]
    fn a_small_card_gets_better_glass_only_with_plenty_of_room() {
        let mut g = Governor::new(Level::Light, true);
        assert_eq!(go(&mut g, 0.3, 5), []);
        assert_eq!(go(&mut g, 0.3, 1), [Level::Full]);
        // What is good enough for light glass is not enough for more.
        let mut g = Governor::new(Level::Light, true);
        assert_eq!(go(&mut g, 1.0, 400), []);
    }
    #[test]
    fn the_next_picture() {
        let start = Instant::now();
        let b = Beat { start, period: Duration::from_millis(8) };
        let ms = Duration::from_millis;
        assert_eq!((b.after(start), b.after(start + ms(3)), b.after(start + ms(17))), (start + ms(8), start + ms(8), start + ms(24)));
        assert_eq!((b.at(start + ms(17)).start, b.at(start + ms(3)).start), (start + ms(16), start));
    }
    #[test]
    fn where_a_card_begins() {
        let k = ("Small".to_string(), Level::Plain);
        assert_eq!(begin("Small", true, Some(&k)), Level::Plain);
        assert_eq!((begin("Other", true, Some(&k)), begin("Other", false, Some(&k)), begin("Other", false, None)), (Level::Light, Level::Full, Level::Full));
        assert!([Level::Plain, Level::Light, Level::Full].iter().all(|l| Level::from_name(l.name()) == Some(*l)) && Level::from_name("x").is_none());
    }
}
