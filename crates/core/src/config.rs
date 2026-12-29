//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use crate::feeds::Town;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top });
choice!(
    /// Which open apps the bar of a screen shows, when there is one on every screen. `MainAndOwn`: all of them on the
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there; pins stay on the main one.
    AppsOn { Everywhere, MainAndOwn, Own }
);
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// Which limit of an account stands for all of them.
    Number { Fullest, Session, Week }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other, or also words.
    Detail { Rings, Numbers, Names }
);
choice!(
    /// Which news of the agents in T3 Code the pill tells: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Seat { Bar, Panel, Hidden }
);
choice!(
    /// What the disk island tells: the space that is left, or how busy the drive is.
    DiskShows { Free, Activity }
);
choice!(
    /// Who shows folders. With `Arke`, Explorer does it wherever Arke is missing or does not answer.
    Manager { Arke, Explorer }
);
choice!(
    /// Whose index Start finds files with. Where the chosen one is missing, Windows does it.
    Finder { Everything, Arke, Windows }
);
choice!(Glass { Live, Wallpaper, Solid });
choice!(
    /// How live glass is drawn. Left to us, it is as good as the graphics card can do without a movement that stutters.
    Quality { Auto, Best, Simple }
);
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(Size { Normal, Small, Large, Larger });
choice!(Engine { Google, DuckDuckGo, Bing, Brave });

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    Apps,
    Memory,
    Cpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
    /// The graphics card and its memory.
    Gpu,
    /// Only in older settings, where it was an island of its own.
    Tray,
    ShowDesktop,
}

/// The bar has three parts, and every island is in one of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Zone {
    Left,
    #[default]
    Middle,
    Right,
}
impl Zone {
    /// 0 is the left end of the bar, 1 the right one.
    fn near(at: f32) -> Zone {
        match at {
            a if a < 1.0 / 3.0 => Zone::Left,
            a if a > 2.0 / 3.0 => Zone::Right,
            _ => Zone::Middle,
        }
    }
}

impl Island {
    pub const ALL: &'static [Island] =
        &[Island::Status, Island::Pill, Island::Apps, Island::Cpu, Island::Gpu, Island::Disk, Island::Network, Island::Ai, Island::Github, Island::ScreenTime, Island::Wallpaper, Island::ShowDesktop];
    /// Where it is as long as nobody has put it elsewhere. Windows has the button for the desktop in the corner too.
    pub fn home(self) -> Zone {
        match self {
            Island::ShowDesktop => Zone::Right,
            _ => Zone::Middle,
        }
    }
    /// The pill and the apps are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub feeds: Feeds,
    pub ai: Ai,
    pub arke: ArkeCfg,
}

/// What Smooth does for the look of Arke.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ArkeCfg {
    /// Give it our accent colour.
    pub colour: bool,
    /// The one it had before, to put back.
    pub was: String,
    /// Put our glass behind its windows.
    pub glass: bool,
}
impl ArkeCfg {
    /// Arke was to have the colour `asked`, and has it now; before that it was `before`, if it was another one. `true` if there is
    /// something left to put back.
    pub fn coloured(&mut self, asked: &str, before: Option<String>) -> bool {
        if !self.colour && asked == self.was {
            // Its own is back. What it gets from now on is not ours to change.
            self.was.clear();
        } else if let (Some(b), true) = (before, self.was.is_empty()) {
            // Only the first one it had is its own.
            self.was = b;
        }
        !self.colour && !self.was.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// `auto`, or the code of one of the languages in `i18n`.
    pub language: String,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    pub clock: Clock,
    pub week_starts_monday: bool,
    pub welcomed: bool,
    /// Ask GitHub for new versions.
    pub updates: bool,
    pub folders: Manager,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub glass: Glass,
    /// Live glass bends what is behind it, and a drop follows the pointer. Without that it is only blurred.
    pub effects: bool,
    pub quality: Quality,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    pub font: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub marquee: bool,
    pub album_colour: bool,
}

/// Which islands are on the bar of a screen, in what order, and at which side.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Islands {
    pub order: Vec<Island>,
    pub zones: BTreeMap<Island, Zone>,
}
impl Islands {
    /// Take an island off the bar, or put it at a side: there it is the outermost one.
    pub fn put(&mut self, i: Island, zone: Option<Zone>) {
        let was = self.order.iter().position(|o| *o == i);
        let Some(zone) = zone else {
            if !i.fixed() {
                self.order.retain(|o| *o != i);
            }
            return;
        };
        self.zones.insert(i, zone);
        if zone != Zone::Middle || was.is_none() {
            self.order.retain(|o| *o != i);
            self.order.insert(if zone == Zone::Left { 0 } else { self.order.len() }, i);
        }
    }
    /// What every bar needs, once.
    fn complete(&mut self) {
        let mut seen = std::collections::HashSet::new();
        self.order.retain(|i| seen.insert(*i));
        for (must, at) in [(Island::Pill, self.order.len() / 2), (Island::Status, 0), (Island::Apps, usize::MAX)] {
            if !self.order.contains(&must) {
                self.order.insert(at.min(self.order.len()), must);
            }
        }
    }
    /// Bring what an earlier version wrote up to date.
    fn renew(&mut self) {
        self.zones.retain(|i, z| *z != i.home());
        // The memory is part of the processor's island now. Whoever still has it there gets the graphics card next to them.
        if let Some(at) = self.order.iter().position(|i| *i == Island::Memory) {
            self.order.remove(at);
            let zone = self.zones.remove(&Island::Memory);
            if !self.order.contains(&Island::Cpu) {
                self.order.insert(at, Island::Cpu);
                self.zones.extend(zone.map(|z| (Island::Cpu, z)));
            }
            if !self.order.contains(&Island::Gpu) {
                let next = self.order.iter().position(|i| *i == Island::Cpu).map_or(at, |i| i + 1);
                self.order.insert(next, Island::Gpu);
                let zone = self.zones.get(&Island::Cpu).copied();
                self.zones.extend(zone.map(|z| (Island::Gpu, z)));
            }
        }
        // The icons are part of the status now.
        self.order.retain(|i| *i != Island::Tray);
        self.zones.remove(&Island::Tray);
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    pub order: Vec<Island>,
    /// Islands at the ends of the bar. The others are in the middle.
    pub zones: BTreeMap<Island, Zone>,
    /// Screens where that is different, by the name of their connection. All others are like the main one.
    pub screens: BTreeMap<String, Islands>,
    /// An earlier way to say that: 0 for the left end, 1 for the right one. Only read.
    #[serde(skip_serializing)]
    pub spots: BTreeMap<Island, f32>,
    pub all_screens: bool,
    /// Only with a bar on every screen.
    pub apps_on: AppsOn,
    /// Open panels beside the bar without moving its islands.
    pub floating_panels: bool,
    /// Start and Home are one panel, where there is room for both.
    pub together: bool,
    /// What Phone Link has to say next to them, if it is there.
    pub phone: bool,
    pub hide: Hide,
    /// The same for other screens than the main one, once it was changed anywhere.
    pub hides: BTreeMap<String, Hide>,
    /// Only where the bar never hides.
    pub reserve_space: bool,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    pub magnify: bool,
    pub middle_click_closes: bool,
    pub labels: bool,
    pub disk: DiskShows,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    /// Folders among the apps on the bar.
    pub app_folders: Vec<crate::start::Folder>,
    pub icons: BTreeMap<String, String>,
    /// `None` until they have been copied from Windows. Folders are among them by their id.
    pub start_pins: Option<Vec<String>>,
    pub start_folders: Vec<crate::start::Folder>,
    /// The folders of Windows have been copied, or it has been tried. Start is not opened for it again without being asked.
    pub start_read: bool,
    /// Persistent notification icon identities, in the order they were pinned.
    pub tray_pins: Vec<String>,
    /// The order of the others.
    pub tray_order: Vec<String>,
    /// Show every notification icon on the bar as long as none is pinned.
    pub tray_all: bool,
    /// The same three for other screens than the main one, once anything about them was changed anywhere.
    pub trays: BTreeMap<String, Tray>,
}

/// Which notification icons are on the bar of a screen, see `Bar::tray_pins`, `tray_order` and `tray_all`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tray {
    pub pins: Vec<String>,
    pub order: Vec<String>,
    pub all: bool,
}
impl Default for Tray {
    fn default() -> Tray {
        Tray { pins: vec![], order: vec![], all: true }
    }
}
impl Tray {
    pub fn toggle(&mut self, key: &str) {
        if self.pins.iter().any(|k| k == key) {
            self.pins.retain(|k| k != key);
        } else {
            self.pins.push(key.to_owned());
        }
    }
}

impl Bar {
    /// The order of the islands on a screen, and their sides. `screen`: `None` is the main one.
    pub fn islands(&self, screen: Option<&str>) -> (&[Island], &BTreeMap<Island, Zone>) {
        match screen.and_then(|s| self.screens.get(s)) {
            Some(own) => (&own.order, &own.zones),
            None => (&self.order, &self.zones),
        }
    }
    /// Change that. Another screen gets an arrangement of its own with the first change, and loses it when it is like the main one again.
    pub fn arrange_islands(&mut self, screen: Option<&str>, f: impl FnOnce(&mut Islands)) {
        let (order, zones) = self.islands(screen);
        let mut now = Islands { order: order.to_vec(), zones: zones.clone() };
        f(&mut now);
        now.zones.retain(|i, z| *z != i.home());
        match screen {
            None => (self.order, self.zones) = (now.order, now.zones),
            Some(s) if now.order == self.order && now.zones == self.zones => {
                self.screens.remove(s);
            }
            Some(s) => {
                self.screens.insert(s.into(), now);
            }
        }
    }
    /// Whether an island is on any bar.
    pub fn shows(&self, i: Island) -> bool {
        self.order.contains(&i) || self.screens.values().any(|s| s.order.contains(&i))
    }
    /// Put one on every bar, or take it off all of them.
    pub fn show(&mut self, i: Island, on: bool) {
        for order in self.screens.values_mut().map(|s| &mut s.order).chain([&mut self.order]) {
            if !on {
                order.retain(|o| *o != i);
            } else if !order.contains(&i) {
                order.push(i);
            }
        }
    }
    /// The notification icons of a screen; `None` is the main one.
    pub fn tray(&self, screen: Option<&str>) -> Tray {
        screen.and_then(|s| self.trays.get(s)).cloned().unwrap_or_else(|| Tray { pins: self.tray_pins.clone(), order: self.tray_order.clone(), all: self.tray_all })
    }
    /// Change them on that screen and nowhere else: the `others` keep what they show now.
    pub fn arrange_tray(&mut self, screen: Option<&str>, others: &[String], f: impl FnOnce(&mut Tray)) {
        let mut now = self.tray(screen);
        let Some(s) = screen else {
            for o in others {
                self.trays.entry(o.clone()).or_insert_with(|| now.clone());
            }
            f(&mut now);
            (self.tray_pins, self.tray_order, self.tray_all) = (now.pins, now.order, now.all);
            return;
        };
        f(&mut now);
        self.trays.insert(s.into(), now);
    }
    /// When the bar of a screen hides; `None` is the main one.
    pub fn hide_on(&self, screen: Option<&str>) -> Hide {
        screen.and_then(|s| self.hides.get(s)).copied().unwrap_or(self.hide)
    }
    /// Change that on this screen and nowhere else: the `others` go on as they did.
    pub fn hide_there(&mut self, screen: Option<&str>, others: &[String], to: Hide) {
        if let Some(s) = screen {
            self.hides.insert(s.into(), to);
            return;
        }
        for o in others {
            self.hides.entry(o.clone()).or_insert(self.hide);
        }
        self.hide = to;
    }
    pub fn toggle_tray_pin(&mut self, key: &str) {
        self.arrange_tray(None, &[], |t| t.toggle(key));
    }
    /// Change what is pinned in Start. `now`: what is there as long as nothing has been chosen.
    pub fn arrange(&mut self, now: &[String], f: impl FnOnce(&mut Vec<String>, &mut Vec<crate::start::Folder>)) {
        let mut pins = self.start_pins.take().unwrap_or_else(|| now.to_vec());
        f(&mut pins, &mut self.start_folders);
        self.start_pins = Some(pins);
    }
}

impl Bar {
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub focus_minutes: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    pub files: bool,
    pub finder: Finder,
    pub recent: bool,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    /// Our own switch, for our own banners.
    pub do_not_disturb: bool,
    /// There is only one switch, that of Windows, instead of ours.
    pub with_windows: bool,
    pub in_pill: bool,
    pub codes: bool,
    pub seconds: u32,
    pub agents: Agents,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    pub muted: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    /// Read what the Claude app and Claude Code tell.
    pub claude: bool,
    pub codex: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    pub count: Count,
    pub detail: Detail,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: crate::i18n::AUTO.into(),
            name: String::new(),
            size: Size::Normal,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            media_keys: true,
            clips_key: true,
            clock: Clock::Auto,
            week_starts_monday: true,
            welcomed: false,
            updates: true,
            folders: Manager::Arke,
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Auto,
            glass: Glass::Live,
            effects: true,
            quality: Quality::Auto,
            accent: String::new(),
            font: String::new(),
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            marquee: true,
            album_colour: true,
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            edge: Edge::Bottom,
            order: vec![Disk, Cpu, Gpu, Status, Pill, Apps, Ai],
            zones: BTreeMap::new(),
            screens: Default::default(),
            spots: BTreeMap::new(),
            all_screens: true,
            apps_on: AppsOn::Everywhere,
            floating_panels: false,
            together: true,
            phone: true,
            hide: Hide::Never,
            hides: BTreeMap::new(),
            reserve_space: true,
            icon_size: 26.0,
            magnify: true,
            middle_click_closes: false,
            labels: true,
            disk: DiskShows::Free,
            pins: None,
            hidden_apps: vec![],
            app_folders: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
            start_folders: vec![],
            start_read: false,
            tray_pins: vec![],
            tray_order: vec![],
            tray_all: true,
            trays: BTreeMap::new(),
        }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self { media: true, timer: true, stash: true, todo: true, notifications: true, calendar: true, focus_minutes: 25 }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self { engine: Engine::Google, files: true, finder: Finder::Everything, recent: true, all_apps: true }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self { do_not_disturb: false, with_windows: false, in_pill: true, codes: true, seconds: 6, agents: Agents::Off, shots: true, muted: vec![] }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], clipboard: true }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self { t3: true, claude: true, codex: true, sources: vec![], number: Number::Fullest, count: Count::Left, detail: Detail::Rings, warn: true, accounts: BTreeMap::new() }
    }
}
impl Ai {
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
impl Config {
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest.
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let mut one = toml::Table::new();
                one.insert(key.clone(), val.clone());
                if toml::Value::Table(one).try_into::<T>().is_ok() {
                    good.insert(key.clone(), val.clone());
                }
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
            arke: section(&t, "arke"),
            ai: section(&t, "ai"),
        };
        c.repair();
        c
    }
    /// Does anything need the notifications of other programs? If not, nobody reads them.
    pub fn reads_notifications(&self) -> bool {
        self.home.notifications || self.alerts.in_pill || self.alerts.codes
    }
    pub fn repair(&mut self) {
        // A language this version does not have, from a newer one or a typo, follows the system.
        if crate::i18n::find(&self.general.language).is_none() {
            self.general.language = crate::i18n::AUTO.into();
        }
        let mut main = Islands { order: std::mem::take(&mut self.bar.order), zones: std::mem::take(&mut self.bar.zones) };
        main.complete();
        let mut spots: Vec<(Island, f32)> = std::mem::take(&mut self.bar.spots).into_iter().filter(|s| s.1.is_finite()).collect();
        spots.sort_by(|a, b| a.1.total_cmp(&b.1));
        for (i, s) in spots {
            // They keep the order they were seen in.
            if let Some(at) = main.order.iter().position(|o| *o == i) {
                let i = main.order.remove(at);
                main.order.push(i);
            }
            main.zones.insert(i, Zone::near(s));
        }
        main.renew();
        (self.bar.order, self.bar.zones) = (main.order, main.zones);
        for own in self.bar.screens.values_mut() {
            own.complete();
            own.renew();
        }
        crate::groups::tidy(&mut self.bar.app_folders);
        if let Some(pins) = &mut self.bar.start_pins {
            crate::start::tidy(pins, &mut self.bar.start_folders);
        }
        self.bar.icon_size = if self.bar.icon_size.is_finite() { self.bar.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        crate::store::write_atomic(path, self.text()?.as_bytes())
    }
    /// How it is written down.
    pub fn text(&self) -> std::io::Result<String> {
        toml::to_string_pretty(self).map_err(std::io::Error::other)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arke_gets_its_own_colour_back() {
        let mut a = ArkeCfg { colour: true, ..Default::default() };
        assert!(!a.coloured("#a78bfa", Some("#8e4ec6".into())));
        // Another wallpaper, another accent: the first one is still the one to put back.
        assert!(!a.coloured("#112233", Some("#a78bfa".into())) && !a.coloured("#112233", None));
        a.colour = false;
        // Late news from before it was switched off.
        assert!(a.coloured("#112233", None) && a.was == "#8e4ec6");
        assert!(!a.coloured("#8e4ec6", Some("#112233".into())) && a.was.is_empty());
        // Switched off before the first news arrived.
        assert!(a.coloured("#a78bfa", Some("arke".into())) && a.was == "arke");
    }
    #[test]
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        assert!(!Config::parse("[bar]\nall_screens = false").bar.floating_panels);
        c.bar.floating_panels = true;
        assert!(!c.bar.order.contains(&Island::ShowDesktop));
        c.bar.order.push(Island::ShowDesktop);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn tray_pins_keep_their_order() {
        let mut c = Config::default();
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("guid:2222");
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.tray_pins, ["guid:2222", "app:chat:1"]);
    }
    #[test]
    fn memory_joins_the_processor_and_the_graphics_card_comes_along() {
        let order = |s: &str| Config::parse(&format!("[bar]\norder = [{s}]\n[bar.zones]\ncpu = \"left\"\nmemory = \"right\""));
        let c = order("\"pill\", \"apps\", \"memory\", \"cpu\", \"disk\", \"status\"");
        assert_eq!(c.bar.order, [Island::Pill, Island::Apps, Island::Cpu, Island::Gpu, Island::Disk, Island::Status]);
        assert_eq!(c.bar.zones, [(Island::Cpu, Zone::Left), (Island::Gpu, Zone::Left)].into());
        // Only the memory was on the bar.
        let c = order("\"memory\", \"pill\", \"apps\", \"status\"");
        assert_eq!(c.bar.order, [Island::Cpu, Island::Gpu, Island::Pill, Island::Apps, Island::Status]);
        assert_eq!(c.bar.zones.get(&Island::Gpu), Some(&Zone::Right));
        // Taken off the bar later, it stays off.
        let c = order("\"cpu\", \"pill\", \"apps\", \"status\"");
        assert!(!c.bar.order.contains(&Island::Gpu));
    }
    #[test]
    fn the_tray_of_older_settings_joins_the_status() {
        let c = Config::parse("[bar]\norder = [\"cpu\", \"pill\", \"apps\", \"tray\", \"status\"]\n[bar.zones]\ntray = \"left\"\nstatus = \"right\"");
        assert_eq!(c.bar.order, [Island::Cpu, Island::Pill, Island::Apps, Island::Status]);
        assert_eq!(c.bar.zones, [(Island::Status, Zone::Right)].into());
    }
    #[test]
    fn every_screen_has_a_tray_of_its_own() {
        let mut c = Config::default();
        let others = ["two".to_string(), "three".to_string()];
        let pins = |c: &Config, s: Option<&str>| c.bar.tray(s).pins;
        c.bar.arrange_tray(None, &[], |t| t.pins = vec!["a".into(), "b".into()]);
        assert_eq!(pins(&c, Some("two")), ["a", "b"], "at first it is the same");
        // Hidden on the second, it stays on the first, and the third.
        c.bar.arrange_tray(Some("two"), &others, |t| t.toggle("a"));
        assert_eq!((pins(&c, None), pins(&c, Some("two")), pins(&c, Some("three"))), (vec!["a".into(), "b".into()], vec!["b".into()], vec!["a".into(), "b".into()]));
        // And the other way round.
        c.bar.arrange_tray(None, &others, |t| t.toggle("b"));
        assert_eq!((pins(&c, None), pins(&c, Some("two")), pins(&c, Some("three"))), (vec!["a".into()], vec!["b".into()], vec!["a".into(), "b".into()]));
        c.repair();
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn a_screen_can_have_its_pills_elsewhere() {
        let mut c = Config::default();
        c.bar.arrange_islands(None, |b| b.put(Island::Status, Some(Zone::Right)));
        let main = (c.bar.order.clone(), c.bar.zones.clone());
        let on = |c: &Config, s: Option<&str>| (c.bar.islands(s).0.to_vec(), c.bar.islands(s).1.clone());
        assert_eq!(on(&c, Some("two")), main);
        c.bar.arrange_islands(Some("two"), |b| b.put(Island::Pill, Some(Zone::Left)));
        assert_eq!((c.bar.order.clone(), c.bar.zones.clone()), main, "the main one is left alone");
        let two = on(&c, Some("two"));
        assert_eq!((two.0[0], two.1.get(&Island::Pill), two.1.get(&Island::Status)), (Island::Pill, Some(&Zone::Left), Some(&Zone::Right)));
        assert_eq!(on(&c, Some("three")), main);
        // It is saved, and the main one can change without it.
        c.repair();
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.arrange_islands(None, |b| b.put(Island::Disk, None));
        assert!(!c.bar.order.contains(&Island::Disk) && on(&c, Some("two")) == two);
        assert_eq!(c.bar.shows(Island::Disk), two.0.contains(&Island::Disk));
        c.bar.show(Island::Ai, true);
        assert!(c.bar.order.contains(&Island::Ai) && c.bar.screens["two"].order.contains(&Island::Ai));
        // Like the main one again, it follows it.
        let (order, zones) = (c.bar.order.clone(), c.bar.zones.clone());
        c.bar.arrange_islands(Some("two"), |b| (b.order, b.zones) = (order, zones));
        assert!(c.bar.screens.is_empty());
        // What nobody can do without stays, whatever the file says.
        let c = Config::parse("[bar.screens.two]\norder = [\"disk\"]");
        assert!([Island::Pill, Island::Apps, Island::Status, Island::Disk].iter().all(|i| c.bar.screens["two"].order.contains(i)));
    }
    #[test]
    fn zones_are_saved() {
        let mut c = Config::default();
        c.bar.zones = [(Island::Status, Zone::Right), (Island::ScreenTime, Zone::Left)].into();
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn the_button_for_the_desktop_can_leave_its_corner() {
        let zones = |z: Zone| {
            let mut c = Config::default();
            c.bar.zones = [(Island::ShowDesktop, z)].into();
            Config::parse(&toml::to_string_pretty(&c).unwrap()).bar.zones
        };
        assert_eq!(zones(Zone::Middle), [(Island::ShowDesktop, Zone::Middle)].into());
        assert!(zones(Zone::Right).is_empty());
    }
    #[test]
    fn spots_become_zones_in_the_same_order() {
        let c =
            Config::parse("[bar]\norder = [\"cpu\", \"status\", \"pill\", \"apps\", \"tray\", \"disk\"]\n[bar.spots]\nstatus = 1.0\ntray = 0.91\ncpu = 0.04\ndisk = 0.0\npill = nan\nnetwork = -3.0");
        let zone = |z| c.bar.order.iter().filter(|i| c.bar.zones.get(i).copied().unwrap_or_default() == z).copied().collect::<Vec<_>>();
        assert_eq!(zone(Zone::Left), [Island::Disk, Island::Cpu]);
        assert_eq!(zone(Zone::Middle), [Island::Pill, Island::Apps]);
        assert_eq!(zone(Zone::Right), [Island::Status]);
        assert!(c.bar.spots.is_empty());
    }
    #[test]
    fn folders_of_start_are_saved() {
        let mut c = Config::default();
        c.bar.arrange(&["a".into(), "b".into()], |p, f| drop(crate::start::gather(p, f, "Łódź", &["b".into()])));
        assert_eq!(c.bar.start_pins.as_deref().unwrap(), ["a", "folder:1"]);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn folders_of_the_bar_are_saved() {
        let mut c = Config::default();
        c.bar.pins = Some(vec!["a".into(), "b".into()]);
        assert!(crate::groups::join(&mut c.bar.app_folders, "b", "a"));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn languages_round_trip() {
        for lang in ["auto", "en", "pl", "ru"] {
            let c = Config::parse(&format!("[general]\nlanguage = \"{lang}\"\n"));
            assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
            assert_eq!(c.general.language, lang);
        }
        assert_eq!(Config::parse("[general]\nlanguage = \"unknown\"\n").general.language, "auto");
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntheme = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.theme, c.general.name.as_str(), c.general.size), (Glass::Solid, Theme::Auto, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn the_bar_hides_on_one_screen_and_not_on_the_other() {
        let mut b = Config::parse("[bar]\nhide = \"always\"\n").bar;
        assert_eq!((b.hide_on(None), b.hide_on(Some("two"))), (Hide::Always, Hide::Always), "one setting was for all of them");
        b.hide_there(Some("two"), &[], Hide::Never);
        assert_eq!((b.hide_on(None), b.hide_on(Some("two")), b.hide_on(Some("three"))), (Hide::Always, Hide::Never, Hide::Always));
        b.hide_there(None, &["two".into(), "three".into()], Hide::Covered);
        assert_eq!((b.hide_on(None), b.hide_on(Some("two")), b.hide_on(Some("three"))), (Hide::Covered, Hide::Never, Hide::Always), "the main one changes alone");
        let kept = Config { bar: b.clone(), ..Default::default() };
        assert_eq!(Config::parse(&toml::to_string(&kept).unwrap()).bar.hides, b.hides);
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.accent.as_str(), c.alerts.seconds), ("", 2));
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }
}
