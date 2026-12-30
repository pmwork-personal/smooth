//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::agents::Maker;
use crate::color::Color;
use crate::feeds::Town;
use crate::stash::Stash;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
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
    /// An app with several windows: a click goes to the next one, shows all to choose from, or each has its own icon.
    Several { Next, Show, Apart }
);
choice!(
    /// Which apps show their windows while somebody points at them.
    Previews { Always, Several, Never }
);
choice!(
    /// What is under the icon of an open app. Without marks there is still one when the app wants attention.
    Marks { Dots, Lines, None }
);
choice!(
    /// What the wheel does over an app of the bar: nothing, go through its windows, or change how loud it is.
    Wheel { Nothing, Windows, Volume }
);
choice!(
    /// Ready-made places for the islands: all in the middle, or Start and the apps on the left and the clock on the right.
    Layout { Middle, Windows }
);
choice!(
    /// Whether the bar lies on one strip of glass from side to side: never, while a window fills the screen, or always.
    Backing { Off, Filled, Always }
);
choice!(
    /// The shape of that: a pill around the islands, one from side to side, or a strip along the whole edge of the screen.
    Piece { Pill, Wide, Strip }
);
choice!(
    /// Where Alt+Tab opens.
    SwitcherAt { Middle, Bar }
);
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// Which screens tell about something new: all with a bar, the main one, or the one that is worked on.
    TellOn { All, Main, Used }
);
choice!(
    /// The corner of the screen where notifications have a card of their own, if any.
    Corner { Off, TopLeft, TopRight, BottomLeft, BottomRight }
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
    /// How much of the AI limits the bar shows: only rings, one inside the other or side by side, or also numbers, with symbols or names.
    Detail { Rings, Apart, Numbers, Marks, Names }
);
choice!(
    /// Which news of the agents in a program the pill tells: none, only when one cannot go on alone, or also when one is done.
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
    /// What the island of the graphics card tells.
    GpuShows { Load, Memory, Temperature }
);
choice!(
    /// How much the meters say: all, a ring with one number, or only the number.
    Meters { Full, Compact, Number }
);
choice!(
    /// Who shows folders. With `Arke`, Explorer does it wherever Arke is missing or does not answer.
    Manager { Arke, Explorer }
);
choice!(
    /// Whose index Start finds files with. Where the chosen one is missing, Windows does it.
    Finder { Everything, Arke, Windows }
);
choice!(
    /// How the virtual desktops look on their island.
    Desks { Dots, Numbers }
);
choice!(
    /// What the wheel does over the bar: change the volume, over the pill and the status, or go to another virtual desktop.
    Scrolling { Volume, Desktops }
);
choice!(
    /// When the status island names the language of the keyboard. `Auto`: when there is something to choose from.
    Shows { Auto, Always, Never }
);
choice!(
    /// What the status island shows, unless it is hidden. The microphone and the camera only while they are in use.
    Symbol { Clock, Weather, Network, Sound, Battery, Microphone, Camera }
);
choice!(
    /// When the battery has its percentage next to it.
    Percentage { Always, Low, Never }
);
choice!(
    /// The date on the bar: `Thu 14`, the short one of Windows, or that one with the day of the week in front.
    DateShows { Day, Windows, Full, Off }
);
choice!(Glass { Live, Wallpaper, Solid });
choice!(
    /// The thin line around the glass.
    Border { Normal, Clear, Off }
);
choice!(
    /// How live glass is drawn. Left to us, it is as good as the graphics card can do without a movement that stutters.
    Quality { Auto, Best, Simple }
);
choice!(Theme { Dark, Light, Auto });
choice!(
    /// Whether things move: as Windows is told to, in any case, or not at all.
    Animations { Windows, On, Off }
);
choice!(MotionStyle { Springy, Calm });
choice!(
    /// Whether to go easy on the battery: while Windows does, in any case, or never.
    Saving { Windows, Always, Never }
);
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(
    /// The day a week begins with. `Auto`: the one Windows has for the region.
    Week { Auto, Monday, Saturday, Sunday }
);
choice!(
    /// The calendars a day can be shown in. `Off` is only for the second one.
    Calendar { Off, Gregorian, Persian, Islamic, Hebrew, Chinese, Vietnamese, Korean }
);
impl Calendar {
    /// Those whose months can be the ones on show.
    pub const MAIN: [Self; 4] = [Self::Gregorian, Self::Persian, Self::Islamic, Self::Hebrew];
}
choice!(Units { Celsius, Fahrenheit });
choice!(
    /// What the Start button looks like. `Picture`: the one chosen for it under `icons`.
    StartButton { Smooth, Squares, Picture, Hidden }
);
choice!(Engine { Google, DuckDuckGo, Bing, Brave, Qwant, Startpage, Ecosia, Kagi, Own });

impl Engine {
    /// Those with an address of their own.
    pub const KNOWN: [(Engine, &str, &str); 8] = [
        (Engine::Google, "Google", "https://www.google.com/search?q=%s"),
        (Engine::DuckDuckGo, "DuckDuckGo", "https://duckduckgo.com/?q=%s"),
        (Engine::Bing, "Bing", "https://www.bing.com/search?q=%s"),
        (Engine::Brave, "Brave", "https://search.brave.com/search?q=%s"),
        (Engine::Qwant, "Qwant", "https://www.qwant.com/?q=%s"),
        (Engine::Startpage, "Startpage", "https://www.startpage.com/do/search?q=%s"),
        (Engine::Ecosia, "Ecosia", "https://www.ecosia.org/search?q=%s"),
        (Engine::Kagi, "Kagi", "https://kagi.com/search?q=%s"),
    ];
}

/// The site of an address to search with, which has `%s` where the words go.
pub fn site(address: &str) -> Option<&str> {
    let rest = address.strip_prefix("https://").or_else(|| address.strip_prefix("http://"))?;
    let (host, path) = rest.split_at(rest.find(['/', '?', '#'])?);
    let plain = |s: &str| !s.contains(|c: char| c.is_whitespace() || c.is_control());
    (!host.is_empty() && !host.contains(['%', '@']) && path.contains("%s") && plain(rest)).then(|| host.strip_prefix("www.").unwrap_or(host))
}

impl SearchCfg {
    /// What searches the web, and its address for `q`. Without a usable address of one's own it is the first of the known ones.
    pub fn web(&self, q: &str) -> (&str, String) {
        let known = Engine::KNOWN.iter().find(|k| k.0 == self.engine).map(|k| (k.1, k.2));
        let own = || site(&self.own).map(|name| (name, self.own.as_str()));
        let (name, address) = known.or_else(own).unwrap_or((Engine::KNOWN[0].1, Engine::KNOWN[0].2));
        (name, address.replace("%s", &crate::search::encode(q)))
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
    /// The graphics card and its memory.
    Gpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
    /// Only in older settings, where it was an island of its own.
    Tray,
    Desktops,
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
    pub const ALL: &'static [Island] = &[
        Island::Status,
        Island::Pill,
        Island::Apps,
        Island::Cpu,
        Island::Gpu,
        Island::Disk,
        Island::Network,
        Island::Ai,
        Island::Github,
        Island::ScreenTime,
        Island::Wallpaper,
        Island::Desktops,
        Island::ShowDesktop,
    ];
    /// Where it is as long as nobody has put it elsewhere. Windows has the button for the desktop in the corner too.
    pub fn home(self) -> Zone {
        match self {
            Island::ShowDesktop => Zone::Right,
            _ => Zone::Middle,
        }
    }
    /// Those that measure the computer.
    pub fn meter(self) -> bool {
        matches!(self, Island::Memory | Island::Cpu | Island::Gpu | Island::Disk | Island::Network)
    }
    /// The pill, the apps and the clock are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status)
    }
}

/// A tile of quick settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Tile {
    Network,
    Bluetooth,
    Sound,
    Power,
    Vpn,
    Quiet,
    Focus,
    Theme,
    Screenshot,
    ColourPicker,
    NightLight,
    DarkMode,
    Airplane,
    Hotspot,
    BatterySaver,
    Microphones,
    Cast,
    Project,
    Accessibility,
}

impl Tile {
    pub const ALL: &'static [Tile] = &[
        Tile::Network,
        Tile::Bluetooth,
        Tile::Sound,
        Tile::Power,
        Tile::Vpn,
        Tile::Quiet,
        Tile::Focus,
        Tile::Theme,
        Tile::Screenshot,
        Tile::ColourPicker,
        Tile::NightLight,
        Tile::DarkMode,
        Tile::Airplane,
        Tile::Hotspot,
        Tile::BatterySaver,
        Tile::Microphones,
        Tile::Cast,
        Tile::Project,
        Tile::Accessibility,
    ];
    /// The wide ones come first, and also say how things stand.
    pub fn wide(self) -> bool {
        matches!(self, Tile::Network | Tile::Bluetooth | Tile::Sound | Tile::Power | Tile::Vpn)
    }
}

/// A list without the names that this version does not know. They come from a newer one, or are typos.
fn known<'a, D: Deserializer<'a>, T: DeserializeOwned>(d: D) -> Result<Vec<T>, D::Error> {
    Ok(Vec::<toml::Value>::deserialize(d)?.into_iter().filter_map(|v| v.try_into().ok()).collect())
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub switcher: Switcher,
    pub quick: QuickCfg,
    pub status: Status,
    pub pill: PillCfg,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub feeds: Feeds,
    pub ai: Ai,
    pub arke: ArkeCfg,
    pub tools: Tools,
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

/// Something of Windows another program can stand in for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    TaskManager,
    Files,
    Settings,
}
/// Those programs. Empty is the one of Windows.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tools {
    pub task_manager: String,
    pub file_manager: String,
    /// Gets the address of the page, such as `ms-settings:display`.
    pub settings: String,
}
impl Tools {
    pub fn slot(&mut self, t: Tool) -> &mut String {
        match t {
            Tool::TaskManager => &mut self.task_manager,
            Tool::Files => &mut self.file_manager,
            Tool::Settings => &mut self.settings,
        }
    }
    /// The path of the program that was chosen. "Copy as path" puts quotes around it.
    pub fn chosen(&self, t: Tool) -> Option<&str> {
        let p = match t {
            Tool::TaskManager => &self.task_manager,
            Tool::Files => &self.file_manager,
            Tool::Settings => &self.settings,
        };
        Some(p.trim().trim_matches('"').trim()).filter(|p| !p.is_empty())
    }
}
impl Tool {
    /// Whose work it is to open this, and the words the program gets for it.
    pub fn of(target: &str, folder: bool) -> Option<(Tool, String)> {
        let low = target.to_lowercase();
        if low.starts_with("ms-settings:") {
            return Some((Tool::Settings, target.to_owned()));
        }
        match low.rsplit('\\').next() {
            Some("taskmgr.exe") => Some((Tool::TaskManager, String::new())),
            Some("explorer.exe") => Some((Tool::Files, String::new())),
            // After a single backslash the quote would belong to the path, as in "D:\".
            _ if folder => Some((Tool::Files, format!("\"{target}{}\"", if target.ends_with('\\') { "\\" } else { "" }))),
            _ => None,
        }
    }
}

/// Up to 0.6 there were four sizes, and they had names.
fn percent<'a, D: serde::Deserializer<'a>>(d: D) -> Result<f32, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Size {
        Number(f32),
        Name(String),
    }
    Ok(match Size::deserialize(d)? {
        Size::Number(n) => n,
        Size::Name(n) if n == "small" => 88.0,
        Size::Name(n) if n == "large" => 114.0,
        Size::Name(n) if n == "larger" => 130.0,
        Size::Name(_) => 100.0,
    })
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// `auto`, or the code of one of the languages in `i18n`.
    pub language: String,
    pub name: String,
    /// Of everything Smooth shows, in per cent.
    #[serde(deserialize_with = "percent")]
    pub size: f32,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    /// Win+S opens our search, not that of Windows.
    pub search_key: bool,
    pub clock: Clock,
    pub week: Week,
    /// What months, days and years are counted by.
    pub calendar: Calendar,
    /// Another one, whose days stand below those of the month.
    pub second_calendar: Calendar,
    pub welcomed: bool,
    /// Ask GitHub for new versions.
    pub updates: bool,
    pub folders: Manager,
}

/// Alt+Tab, unless it is left to Windows.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Switcher {
    pub place: SwitcherAt,
    /// Pointing at a window does not choose it.
    pub by_click: bool,
    /// Leave out the windows on other screens.
    pub this_screen: bool,
    /// Alt and the key above Tab goes through the windows of the app in front.
    pub same_app: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub glass: Glass,
    /// Live glass bends what is behind it, and a drop follows the pointer. Without that it is only blurred.
    pub effects: bool,
    pub quality: Quality,
    /// How dark the shadows are, in per cent. At 0 there are none.
    pub shadows: f32,
    /// How round the corners of islands and panels are, in per cent. At 0 they are square.
    pub corners: f32,
    pub border: Border,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    pub font: String,
    pub animations: Animations,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub marquee: bool,
    pub saving: Saving,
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
    /// The islands in the middle, and those at the two ends of the screen, each from left to right. None is there twice.
    pub order: Vec<Island>,
    /// Islands at the ends of the bar. The others are in the middle.
    pub zones: BTreeMap<Island, Zone>,
    /// Screens where that is different, by the name of their connection. All others are like the main one.
    pub screens: BTreeMap<String, Islands>,
    /// An earlier way to say that: 0 for the left end, 1 for the right one. Only read.
    #[serde(skip_serializing)]
    pub spots: BTreeMap<Island, f32>,
    /// Other screens that have no bar, by the name of their connection.
    pub bare_screens: Vec<String>,
    /// Neither islands nor apps can be dragged to another place.
    pub locked: bool,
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
    /// The edge lights up under the pointer that calls the bar.
    pub edge_glow: bool,
    /// A thin line stays at the edge while the bar is hidden.
    pub line: bool,
    /// It comes out while a program wants the user.
    pub on_alert: bool,
    /// The same for other screens than the main one, once it was changed anywhere.
    pub hides: BTreeMap<String, Hide>,
    /// Only where the bar never hides.
    pub reserve_space: bool,
    /// How far the bar is from the edge of the screen, in units of the interface.
    pub distance: f32,
    pub backing: Backing,
    pub piece: Piece,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    pub magnify: bool,
    /// How many times its size an icon has under the pointer.
    pub growth: f32,
    /// Icons hop on a click, while an app starts and when it wants attention.
    pub hop: bool,
    /// Icons that are full squares, such as those of many games, get round corners.
    pub round_icons: bool,
    /// Behind the apps.
    pub recycle_bin: bool,
    pub middle_click_closes: bool,
    pub several: Several,
    pub wheel: Wheel,
    pub marks: Marks,
    /// So many apps that were used lately stay at the end.
    pub recent: u8,
    /// Their titles next to the icons, when each window has its own.
    pub titles: bool,
    pub labels: bool,
    /// The menu of an app has what the app offers there: recent folders, things to do.
    pub jumps: bool,
    /// The numbers and small pictures programs put on their icons, such as unread messages.
    pub badges: bool,
    pub previews: Previews,
    /// Show a window whole while pointing at its preview.
    pub peek: bool,
    pub meters: Meters,
    pub disk: DiskShows,
    /// Which drive the disk island is about, by its letter. Empty is the first one, `all` all of them together.
    pub drive: String,
    /// The id of the network adapter to measure. Empty is the one that leads to the internet.
    pub adapter: String,
    /// Speeds as those who sell connections tell them, in bits.
    pub bits: bool,
    pub desktops: Desks,
    pub scrolling: Scrolling,
    pub gpu: GpuShows,
    /// The name of the graphics card to measure. Empty is the busiest one.
    pub card: String,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    /// Folders among the apps on the bar.
    pub app_folders: Vec<crate::start::Folder>,
    /// Apps whose windows are shown even if they ask to be left out.
    pub always_show: Vec<String>,
    pub icons: BTreeMap<String, String>,
    /// The profiles of browsers among the pins and `hidden_apps`, for when they have no window to ask.
    pub profiles: BTreeMap<String, Profile>,
    /// `None` until they have been copied from Windows. Folders are among them by their id.
    pub start_pins: Option<Vec<String>>,
    pub start_folders: Vec<crate::start::Folder>,
    /// The folders of Windows have been copied, or it has been tried. Start is not opened for it again without being asked.
    pub start_read: bool,
    pub start_button: StartButton,
    /// Persistent notification icon identities, in the order they were pinned: `guid:…`, or what `tray_key` says.
    pub tray_pins: Vec<String>,
    /// The order of the others.
    pub tray_order: Vec<String>,
    /// Show every notification icon on the bar as long as none is pinned.
    pub tray_all: bool,
    /// Apps that are brought back by their icon in the notification area while they have no window. Starting them again would
    /// give a second one.
    pub by_tray: Vec<String>,
    /// Those that nobody wants to see, on any screen.
    pub tray_hidden: Vec<String>,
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
    pub const ALL_DRIVES: &'static str = "all";
    /// The drives the disk island is about. One that is not there may come back; until then it is the first.
    pub fn drives<'a, T>(&self, all: &'a [T], letter: impl Fn(&T) -> char) -> &'a [T] {
        let one = |d: &T| self.drive.len() == 1 && self.drive.starts_with(letter(d));
        match all.iter().find(|d| one(d)) {
            Some(d) => std::slice::from_ref(d),
            None if self.drive == Self::ALL_DRIVES => all,
            None => &all[..all.len().min(1)],
        }
    }
    /// Is there a bar on this screen? `screen`: as in `islands`. On the main one there always is, for without any nobody could get to the
    /// settings.
    pub fn has_bar(&self, screen: Option<&str>) -> bool {
        screen.is_none_or(|s| self.all_screens && !self.bare_screens.iter().any(|b| b == s))
    }
    /// Give one of the other screens a bar, or take it away.
    pub fn give_bar(&mut self, screen: &str, on: bool) {
        self.bare_screens.retain(|b| b != screen);
        if on {
            self.all_screens = true;
        } else {
            self.bare_screens.push(screen.into());
        }
    }
    /// Which row of the main screen an island is in, if it is on the bar at all.
    pub fn zone(&self, i: Island) -> Option<Zone> {
        self.shows(i).then(|| self.zones.get(&i).copied().unwrap_or(i.home()))
    }
    /// Which of the ready-made layouts this is, in whatever order the islands are.
    pub fn layout(&self) -> Option<Layout> {
        if !self.screens.is_empty() {
            return None;
        }
        if self.zones.is_empty() {
            return Some(Layout::Middle);
        }
        let at = [Island::Apps, Island::Pill, Island::Status].map(|i| self.zone(i));
        (at == [Some(Zone::Left), Some(Zone::Middle), Some(Zone::Right)]).then_some(Layout::Windows)
    }
    /// Put the islands that are there into the places of a ready-made layout, on every screen. Nothing changes if it is this one already.
    pub fn lay_out(&mut self, to: Layout) {
        if self.layout() == Some(to) {
            return;
        }
        use Island::*;
        self.screens.clear();
        let there = std::mem::take(&mut self.order);
        let widgets = || there.iter().copied().filter(|i| !i.fixed() && *i != ShowDesktop);
        let button = there.contains(&ShowDesktop).then_some(ShowDesktop);
        (self.order, self.zones) = match to {
            // As at the beginning: the limits come after the apps, all the others before the status.
            Layout::Middle => (widgets().filter(|i| *i != Ai).chain([Status, Pill, Apps]).chain(widgets().filter(|i| *i == Ai)).chain(button).collect(), BTreeMap::new()),
            Layout::Windows => {
                let right: Vec<_> = widgets().chain([Status]).collect();
                let zones = right.iter().map(|i| (*i, Zone::Right)).chain([(Apps, Zone::Left)]).collect();
                ([Apps, Pill].into_iter().chain(right).chain(button).collect(), zones)
            }
        };
    }
    /// The islands of the beginning in their places, on every screen. What was pinned stays pinned.
    pub fn reset_layout(&mut self) {
        let new = Bar::default();
        (self.order, self.zones, self.screens) = (new.order, new.zones, new.screens);
    }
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
            self.tray_hidden.retain(|k| !now.pins.contains(k));
            (self.tray_pins, self.tray_order, self.tray_all) = (now.pins, now.order, now.all);
            return;
        };
        f(&mut now);
        self.tray_hidden.retain(|k| !now.pins.contains(k));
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
    /// Whoever hides an icon does not want it on any bar.
    pub fn toggle_tray_hidden(&mut self, key: &str) {
        if self.tray_hidden.iter().any(|k| k == key) {
            self.tray_hidden.retain(|k| k != key);
        } else {
            self.trays.values_mut().map(|t| &mut t.pins).chain([&mut self.tray_pins]).for_each(|p| p.retain(|k| k != key));
            self.tray_hidden.push(key.to_owned());
        }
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

/// How a tray icon without a GUID is remembered: by its owner, such as `app:chat`, and the number it has there. Some programs take
/// the handle of a window or an address in memory for that number, and have another one after every start. Nobody counts that
/// far, so a large number is left out.
pub fn tray_key(owner: &str, number: u32) -> String {
    if number > 0xFFFF {
        format!("{owner}:any")
    } else {
        format!("{owner}:{number}")
    }
}
/// The same for one that was written down with such a number.
fn lasting(key: &str) -> String {
    let named = !key.starts_with("guid:");
    key.rsplit_once(':').filter(|_| named).and_then(|(owner, n)| Some(tray_key(owner, n.parse().ok()?))).unwrap_or_else(|| key.into())
}
/// A browser as one of its profiles, in the words of the windows of that profile.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    /// The browser.
    pub app: String,
    pub name: String,
    /// The file of its icon, if it has one.
    pub icon: String,
    /// The command line that opens a window of this profile.
    pub command: String,
}

impl Profile {
    /// The program that opens it, and what to tell it.
    pub fn start(&self) -> (String, String) {
        crate::removal::split(&self.command, |p| Path::new(p).is_file())
    }
}

impl Bar {
    pub const DISTANCE_MAX: f32 = 24.0;
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;
    pub const GROWTH_MIN: f32 = 1.1;
    pub const GROWTH_MAX: f32 = 1.8;
    pub const RECENT_MAX: u8 = 5;

    /// How far an icon really grows: big ones have less room before they lie on their neighbours.
    pub fn grows(&self) -> f32 {
        self.growth.min(47.0 / self.icon_size)
    }
}

/// What the island with the clock shows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Status {
    pub seconds: bool,
    pub date: DateShows,
    /// The date goes below the time.
    pub two_lines: bool,
    /// A click on the clock opens the calendar, and not all that the pill has.
    pub calendar: bool,
    pub hidden: Vec<Symbol>,
    pub battery_percent: Percentage,
    /// A ring for the battery of each Bluetooth device that is connected.
    pub devices: bool,
    pub keyboard: Shows,
    /// The pill names the new language when it changes.
    pub keyboard_pill: bool,
}
impl Status {
    /// With so much left a battery is low.
    pub const LOW: u8 = 20;
    pub fn shows(&self, s: Symbol) -> bool {
        !self.hidden.contains(&s)
    }
    pub fn show(&mut self, s: Symbol, on: bool) {
        self.hidden.retain(|x| *x != s);
        if !on {
            self.hidden.push(s);
        }
    }
    /// Is the language of the keyboard worth a place, with these layouts to choose from? One that writes in two ways is
    /// enough.
    pub fn names_keyboard(&self, layouts: &[isize]) -> bool {
        match self.keyboard {
            Shows::Auto => layouts.len() > 1 || layouts.iter().any(|l| crate::keyboard::writes_two_ways(*l)),
            Shows::Always => true,
            Shows::Never => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PillCfg {
    /// Show the brightness, and not the bubble of Windows.
    pub brightness: bool,
    /// Caps Lock, Num Lock and another sound output show for a moment.
    pub changes: bool,
    pub music: bool,
    /// Players whose music it leaves out, by the names Windows has for them.
    pub quiet: Vec<String>,
    /// Keys for the music while it is pointed at.
    pub keys: bool,
    /// A line that shows how far the song is.
    pub progress: bool,
    /// A click on the music opens the player alone, not all of Home.
    pub player: bool,
    /// The words of the song, line by line. They come from the internet.
    pub lyrics: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct QuickCfg {
    /// Those that are shown, in their order.
    #[serde(deserialize_with = "known")]
    pub tiles: Vec<Tile>,
    /// Write on the sliders how far they are.
    pub percent: bool,
    /// The brightness slider sets every screen, and not only the one it is on.
    pub all_screens: bool,
    /// Play the sound of Windows when the volume slider is let go.
    pub chime: bool,
    /// What can be pulled out, while there is something.
    pub drives: bool,
}

impl QuickCfg {
    pub fn toggle(&mut self, t: Tile) {
        if self.tiles.contains(&t) {
            self.tiles.retain(|x| *x != t);
        } else {
            self.tiles.push(t);
        }
    }
    /// Change places with the one before or after it. Wide ones and small ones stand apart.
    pub fn step(&mut self, t: Tile, back: bool) {
        let alike: Vec<usize> = (0..self.tiles.len()).filter(|i| self.tiles[*i].wide() == t.wide()).collect();
        let Some(n) = alike.iter().position(|i| self.tiles[*i] == t) else { return };
        if let Some(to) = if back { n.checked_sub(1) } else { Some(n + 1) }.and_then(|m| alike.get(m)) {
            self.tiles.swap(alike[n], *to);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    /// The pill shows a new song for a moment, whatever else it has to say.
    pub new_songs: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub focus_minutes: i64,
    /// The break that starts by itself afterwards; 0 for none.
    pub break_minutes: i64,
    /// Minutes on the two buttons for a timer.
    pub timers: [i64; 2],
    /// So many minutes before an event the pill tells; 0 for never.
    pub remind_minutes: i64,
    /// Ring when a timer ends, instead of a short sound.
    pub ring: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
    /// How clean the air is, too.
    pub air: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    /// The address of a search of one's own, with `%s` in it.
    pub own: String,
    pub files: bool,
    pub finder: Finder,
    /// The Windows key and the button open the Start menu of Windows.
    pub windows_start: bool,
    pub recent: bool,
    /// Buttons for the user's own folders at the bottom of Start.
    pub places: bool,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
    /// App ids that are not among them; the search still finds those.
    pub hidden: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    /// Our own switch, for our own banners.
    pub do_not_disturb: bool,
    /// There is only one switch, that of Windows, instead of ours.
    pub with_windows: bool,
    /// Quiet while others can see the screen.
    pub quiet_shared: bool,
    /// New ones show by themselves.
    pub in_pill: bool,
    /// On a card there instead of in the pill.
    pub card: Corner,
    /// Keep the banners of Windows off the screen meanwhile.
    pub only_ours: bool,
    /// Tell about a window that flashes, too.
    pub flashing: bool,
    /// Where, while the bar is on every screen.
    pub screen: TellOn,
    pub codes: bool,
    /// Also over a video or a game.
    pub over_full: bool,
    pub seconds: u32,
    /// Those of T3 Code.
    pub agents: Agents,
    /// The sessions of GitHub Copilot, and those of OpenCode.
    pub copilot: Agents,
    pub opencode: Agents,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    /// So do files that were downloaded.
    pub downloads: bool,
    pub muted: Vec<String>,
    /// Apps whose flashing means nothing. Their notifications still count.
    pub no_flash: Vec<String>,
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
    /// Leave out what looks like a key, a token or a private key.
    pub skip_secrets: bool,
    /// Days after which it is forgotten, except for what is kept; 0 for never.
    pub forget_days: u32,
    /// How many texts and files are remembered; pictures are fewer, see `Stash::pictures`.
    pub remember: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    /// Read what the Claude app and Claude Code tell.
    pub claude: bool,
    pub codex: bool,
    /// Ask Claude Code itself, which starts it for a moment. The same for Codex.
    pub ask_claude: bool,
    pub ask_codex: bool,
    /// Read what Orca writes down.
    pub orca: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    /// The session and the week next to each other, whatever `number` says.
    pub both: bool,
    pub count: Count,
    pub detail: Detail,
    /// In the panel one card for each service, with its accounts in short lines.
    pub grouped: bool,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
}

impl General {
    pub const SIZE_MIN: f32 = 70.0;
    pub const SIZE_MAX: f32 = 150.0;
    /// The size for a place on the slider. It moves in steps, so that a whole number is easy to hit.
    pub fn size_at(v: f32) -> f32 {
        ((Self::SIZE_MIN + (Self::SIZE_MAX - Self::SIZE_MIN) * v) / 5.0).round() * 5.0
    }
}
impl Default for General {
    fn default() -> Self {
        Self {
            language: crate::i18n::AUTO.into(),
            name: String::new(),
            size: 100.0,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            media_keys: true,
            clips_key: true,
            search_key: true,
            clock: Clock::Auto,
            week: Week::Auto,
            calendar: Calendar::Gregorian,
            second_calendar: Calendar::Off,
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
            shadows: 100.0,
            corners: 100.0,
            border: Border::Normal,
            accent: String::new(),
            font: String::new(),
            animations: Animations::Windows,
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            saving: Saving::Windows,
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
            bare_screens: vec![],
            locked: false,
            all_screens: true,
            apps_on: AppsOn::Everywhere,
            floating_panels: false,
            together: true,
            phone: true,
            hide: Hide::Never,
            hides: BTreeMap::new(),
            edge_glow: true,
            line: false,
            on_alert: false,
            reserve_space: true,
            distance: 8.0,
            backing: Backing::Off,
            piece: Piece::Wide,
            icon_size: 26.0,
            magnify: true,
            growth: 1.4,
            hop: true,
            round_icons: false,
            recycle_bin: false,
            middle_click_closes: false,
            several: Several::Next,
            wheel: Wheel::Nothing,
            marks: Marks::Dots,
            recent: 0,
            titles: false,
            labels: true,
            jumps: true,
            badges: true,
            previews: Previews::Always,
            peek: false,
            meters: Meters::Full,
            disk: DiskShows::Free,
            drive: String::new(),
            adapter: String::new(),
            bits: false,
            desktops: Desks::Dots,
            scrolling: Scrolling::Volume,
            gpu: GpuShows::Load,
            card: String::new(),
            pins: None,
            hidden_apps: vec![],
            app_folders: vec![],
            always_show: vec![],
            icons: BTreeMap::new(),
            start_button: StartButton::Smooth,
            profiles: BTreeMap::new(),
            start_pins: None,
            start_folders: vec![],
            start_read: false,
            tray_pins: vec![],
            tray_order: vec![],
            by_tray: vec![],
            tray_all: true,
            tray_hidden: vec![],
            trays: BTreeMap::new(),
        }
    }
}
impl Default for QuickCfg {
    fn default() -> Self {
        use Tile::*;
        Self {
            tiles: vec![Network, Bluetooth, Sound, Power, Quiet, Focus, Theme, Screenshot, ColourPicker, NightLight, Cast, Accessibility],
            percent: false,
            all_screens: false,
            chime: false,
            drives: true,
        }
    }
}
impl Default for Status {
    fn default() -> Self {
        Self {
            seconds: false,
            date: DateShows::Day,
            two_lines: false,
            calendar: false,
            hidden: vec![],
            battery_percent: Percentage::Always,
            devices: false,
            keyboard: Shows::Auto,
            keyboard_pill: true,
        }
    }
}
impl Default for PillCfg {
    fn default() -> Self {
        Self { brightness: true, changes: false, music: true, quiet: vec![], keys: true, progress: false, player: false, lyrics: false }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self {
            media: true,
            new_songs: false,
            timer: true,
            stash: true,
            todo: true,
            notifications: true,
            calendar: true,
            focus_minutes: 25,
            break_minutes: 0,
            timers: [5, 15],
            remind_minutes: 0,
            ring: false,
        }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius, air: false }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self { engine: Engine::Google, own: String::new(), files: true, finder: Finder::Everything, windows_start: false, recent: true, places: false, all_apps: true, hidden: vec![] }
    }
}
impl Alerts {
    pub fn of(&self, by: Maker) -> Agents {
        match by {
            Maker::T3 => self.agents,
            Maker::Copilot => self.copilot,
            Maker::OpenCode => self.opencode,
        }
    }
    pub fn any_agents(&self) -> bool {
        Maker::ALL.iter().any(|m| self.of(*m) != Agents::Off)
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self {
            do_not_disturb: false,
            with_windows: false,
            quiet_shared: true,
            in_pill: true,
            card: Corner::Off,
            only_ours: false,
            flashing: false,
            screen: TellOn::All,
            codes: true,
            over_full: false,
            seconds: 6,
            agents: Agents::Off,
            copilot: Agents::Off,
            opencode: Agents::Off,
            shots: true,
            downloads: false,
            muted: vec![],
            no_flash: vec![],
        }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], clipboard: true, skip_secrets: true, forget_days: 0, remember: Stash::OTHERS }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self {
            t3: true,
            claude: true,
            codex: true,
            ask_claude: false,
            ask_codex: false,
            orca: false,
            sources: vec![],
            number: Number::Fullest,
            both: false,
            count: Count::Left,
            detail: Detail::Rings,
            grouped: false,
            warn: true,
            accounts: BTreeMap::new(),
        }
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
            // Drop the keys that do not parse, keep the rest. A list only loses the entries that do not.
            let one = |k: &str, v: &toml::Value| toml::Value::Table(toml::Table::from_iter([(k.to_string(), v.clone())]));
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let fits = |v: &toml::Value| one(key, v).try_into::<T>().is_ok();
                let mut val = val.clone();
                if !fits(&val) {
                    match &mut val {
                        toml::Value::Array(a) => a.retain(|x| fits(&toml::Value::Array(vec![x.clone()]))),
                        toml::Value::Table(t) => t.retain(|k, x| fits(&one(k, x))),
                        _ => continue,
                    }
                    // With nothing left it says nothing.
                    if val.as_array().is_some_and(|a| a.is_empty()) || !fits(&val) {
                        continue;
                    }
                }
                good.insert(key.clone(), val);
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            switcher: section(&t, "switcher"),
            quick: section(&t, "quick"),
            status: section(&t, "status"),
            pill: section(&t, "pill"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
            arke: section(&t, "arke"),
            ai: section(&t, "ai"),
            tools: section(&t, "tools"),
        };
        // Up to 0.6 a week began on Monday or on Sunday, whatever Windows said.
        if let Some(monday) = t.get("general").filter(|g| g.get("week").is_none()).and_then(|g| g.get("week_starts_monday")?.as_bool()) {
            c.general.week = if monday { Week::Monday } else { Week::Sunday };
        }
        c.repair();
        c
    }
    /// Without ours, those of Windows are all there is.
    pub fn hides_banners(&self) -> bool {
        self.alerts.in_pill && self.alerts.only_ours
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
        if !Calendar::MAIN.contains(&self.general.calendar) {
            self.general.calendar = Calendar::Gregorian;
        }
        let size = &mut self.general.size;
        *size = if size.is_finite() { size.clamp(General::SIZE_MIN, General::SIZE_MAX).round() } else { 100.0 };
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
        self.bar.distance = if self.bar.distance.is_finite() { self.bar.distance.clamp(0.0, Bar::DISTANCE_MAX).round() } else { 8.0 };
        self.bar.growth = if self.bar.growth.is_finite() { self.bar.growth.clamp(Bar::GROWTH_MIN, Bar::GROWTH_MAX) } else { 1.4 };
        self.bar.recent = self.bar.recent.min(Bar::RECENT_MAX);
        let b = &self.bar;
        let kept = |id: &String| {
            let folders = b.app_folders.iter().chain(&b.start_folders).flat_map(|f| &f.apps);
            b.pins.iter().chain(&b.start_pins).flatten().chain(&b.hidden_apps).chain(folders).any(|p| p == id)
        };
        let gone: Vec<String> = b.profiles.keys().filter(|id| !kept(id)).cloned().collect();
        gone.iter().for_each(|id| _ = self.bar.profiles.remove(id));
        let b = &mut self.bar;
        let own = b.trays.values_mut().flat_map(|t| [&mut t.pins, &mut t.order]);
        for keys in [&mut b.tray_pins, &mut b.tray_order, &mut b.tray_hidden].into_iter().chain(own) {
            let mut seen = std::collections::HashSet::new();
            *keys = keys.iter().map(|k| lasting(k)).filter(|k| seen.insert(k.clone())).collect();
        }
        b.tray_hidden.retain(|k| !b.tray_pins.contains(k));
        let mut seen = std::collections::HashSet::new();
        self.quick.tiles.retain(|t| seen.insert(*t));
        self.bar.icon_size = if self.bar.icon_size.is_finite() { self.bar.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
        for part in [&mut self.look.shadows, &mut self.look.corners] {
            *part = if part.is_finite() { part.clamp(0.0, 100.0).round() } else { 100.0 };
        }
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
        self.home.break_minutes = self.home.break_minutes.clamp(0, 60);
        self.home.remind_minutes = self.home.remind_minutes.clamp(0, 24 * 60);
        self.home.timers = self.home.timers.map(|m| m.clamp(1, 180));
        self.feeds.remember = self.feeds.remember.clamp(10, 1000);
    }
    /// The settings after somebody else changed the file. `None` while it is not whole: an editor may be halfway through, and a slip
    /// must not throw away what is in use.
    pub fn changed(text: &str) -> Option<Config> {
        let t = text.trim_start_matches('\u{feff}');
        (!t.trim().is_empty() && t.parse::<toml::Table>().is_ok()).then(|| Config::parse(t))
    }
    /// Settings from a file that the user picked. `None` if there are none in it, so that a wrong file does not reset everything.
    pub fn given(text: &str) -> Option<Config> {
        let t: toml::Table = text.trim_start_matches('\u{feff}').parse().ok()?;
        let ours = toml::Table::try_from(Config::default()).ok()?;
        t.iter().any(|(k, v)| v.is_table() && ours.contains_key(k)).then(|| Config::parse(text.trim_start_matches('\u{feff}')))
    }
    /// The same with one thing changed, written like `status.date="full"`.
    pub fn with(&self, change: &str) -> Option<Config> {
        let mut t = toml::Table::try_from(self).ok()?;
        let new = change.parse::<toml::Table>().ok()?;
        for (section, keys) in new {
            t.get_mut(&section)?.as_table_mut()?.extend(keys.try_into::<toml::Table>().ok()?);
        }
        Some(Config::parse(&t.to_string()))
    }
    /// The same with these keys as they are at first. They are written like `bar.hide`.
    pub fn reset(&self, keys: &[&str]) -> Config {
        let (Ok(mut t), Ok(first)) = (toml::Table::try_from(self), toml::Table::try_from(Config::default())) else { return self.clone() };
        for (section, key) in keys.iter().filter_map(|k| k.split_once('.')) {
            let Some(part) = t.get_mut(section).and_then(|s| s.as_table_mut()) else { continue };
            match first.get(section).and_then(|s| s.get(key)) {
                Some(v) => part.insert(key.into(), v.clone()),
                None => part.remove(key),
            };
        }
        Config::parse(&t.to_string())
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    /// What the settings file says.
    pub fn text(&self) -> std::io::Result<String> {
        toml::to_string_pretty(self).map_err(std::io::Error::other)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        crate::store::write_atomic(path, self.text()?.as_bytes())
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
    fn a_reset_touches_only_what_it_names() {
        let mut c = Config::default();
        c.bar.pins = Some(vec!["a".into()]);
        (c.bar.hide, c.bar.icon_size, c.look.corners) = (Hide::Always, 30.0, 40.0);
        let new = c.reset(&["bar.hide", "look.corners"]);
        assert_eq!(new, Config { look: Look { corners: Look::default().corners, ..c.look.clone() }, bar: Bar { hide: Bar::default().hide, ..c.bar.clone() }, ..c.clone() });
        assert_eq!(c.reset(&["bar.pins", "bar.none", "none.at_all"]).bar.pins, None);
    }
    #[test]
    fn timers_of_ones_own_stay_sensible() {
        let c = Config::parse("[home]\nbreak_minutes = 999\ntimers = [0, 45]\n");
        assert_eq!((c.home.break_minutes, c.home.timers, c.home.focus_minutes), (60, [1, 45], 25));
    }
    #[test]
    fn tiles_from_another_version_do_not_take_the_others_along() {
        use Tile::*;
        let c = Config::parse("[quick]\ntiles = [\"sound\", \"teleport\", \"night-light\", 7, \"sound\"]");
        assert_eq!(c.quick.tiles, [Sound, NightLight]);
        assert_eq!(Config::parse("[quick]\ntiles = []").quick.tiles, []);
        assert_eq!(Config::parse("[quick]\ntiles = 3").quick, QuickCfg::default());
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn a_tile_changes_places_only_with_its_like() {
        use Tile::*;
        let mut q = QuickCfg { tiles: vec![Network, Quiet, Sound, Focus], ..Default::default() };
        q.step(Sound, true);
        assert_eq!(q.tiles, [Sound, Quiet, Network, Focus]);
        q.step(Quiet, false);
        assert_eq!(q.tiles, [Sound, Focus, Network, Quiet]);
        // The first and the last have nobody there, and one that is not shown has no place.
        for (t, back) in [(Sound, true), (Network, false), (Quiet, false), (Cast, true)] {
            q.step(t, back);
            assert_eq!(q.tiles, [Sound, Focus, Network, Quiet]);
        }
        q.toggle(Focus);
        q.toggle(Cast);
        assert_eq!(q.tiles, [Sound, Network, Quiet, Cast]);
    }
    #[test]
    fn a_drive_that_is_gone_can_come_back() {
        let shown = |bar: &str, all: &'static str| {
            let bar = Config::parse(&format!("[bar]\ndrive = '{bar}'")).bar;
            bar.drives(&all.chars().collect::<Vec<_>>(), |d| *d).iter().collect::<String>()
        };
        assert_eq!([shown("", "ACD"), shown("D", "ACD"), shown("all", "ACD")], ["A", "D", "ACD"]);
        assert_eq!([shown("X", "ACD"), shown("Data", "CD"), shown("D", ""), shown("", "")], ["A", "C", "", ""]);
    }
    #[test]
    fn a_program_stands_in_for_one_of_windows() {
        let all = [Tool::TaskManager, Tool::Files, Tool::Settings];
        assert!(all.iter().all(|t| Config::default().tools.chosen(*t).is_none()));
        let mut c = Config::parse("[tools]\ntask_manager = ' \"C:\\Tools\\Tasks.exe\" '\nfile_manager = '\"\"'\nsettings = 5");
        assert_eq!(all.map(|t| c.tools.chosen(t)), [Some(r"C:\Tools\Tasks.exe"), None, None]);
        *c.tools.slot(Tool::Settings) = r"D:\Set.exe".into();
        assert_eq!(c.tools.chosen(Tool::Settings), Some(r"D:\Set.exe"));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn knows_what_a_program_can_stand_in_for() {
        let of = |t, folder| Tool::of(t, folder).unzip();
        assert_eq!(of("ms-settings:display", false), (Some(Tool::Settings), Some("ms-settings:display".into())));
        assert_eq!(of(r"C:\Windows\System32\Taskmgr.exe", false), (Some(Tool::TaskManager), Some(String::new())));
        assert_eq!(of(r"C:\Windows\explorer.exe", false), (Some(Tool::Files), Some(String::new())));
        assert_eq!(of(r"C:\My things", true).1.as_deref(), Some(r#""C:\My things""#));
        assert_eq!(of(r"D:\", true).1.as_deref(), Some(r#""D:\\""#));
        for other in ["https://example.org/explorer.exe?", "ms-settings-connectabledevices:devicediscovery", r"C:\a.txt", "ms-gamebar:"] {
            assert_eq!(Tool::of(other, false), None, "{other}");
        }
    }
    #[test]
    fn one_thing_is_changed_and_the_rest_stays() {
        let c = Config::default().with("status.date = \"full\"").unwrap();
        assert_eq!(c.status, Status { date: DateShows::Full, ..Default::default() });
        assert_eq!((c.bar, c.general), Default::default());
        assert!(Config::default().with("nothing.date = 1").is_none() && Config::default().with("full").is_none());
    }
    #[test]
    fn symbols_stay_until_they_are_hidden() {
        let mut c = Config::parse("[status]\nseconds = true");
        assert!(Symbol::ALL.iter().all(|s| c.status.shows(*s)));
        c.status.show(Symbol::Sound, false);
        c.status.show(Symbol::Clock, false);
        c.status.show(Symbol::Clock, true);
        let c = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert_eq!((c.status.hidden, c.status.seconds), (vec![Symbol::Sound], true));
        assert_eq!(Config::parse("[status]\nhidden = [\"toaster\"]\nseconds = true").status, Status { seconds: true, ..Default::default() });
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
    fn a_file_that_is_not_whole_changes_nothing() {
        for t in ["", " \n", "[bar", "[bar]\nhide = "] {
            assert_eq!(Config::changed(t), None, "{t:?}");
        }
        assert_eq!(Config::changed("\u{feff}[bar]\nhide = \"always\"").unwrap().bar.hide, Hide::Always);
        let c = Config::default();
        assert_eq!(Config::changed(&toml::to_string_pretty(&c).unwrap()), Some(c));
    }

    #[test]
    fn a_week_begins_as_before() {
        let week = |t: &str| Config::parse(t).general.week;
        assert_eq!([week(""), week("[general]\nweek_starts_monday = true"), week("[general]\nweek_starts_monday = false")], [Week::Auto, Week::Monday, Week::Sunday]);
        assert_eq!(week("[general]\nweek_starts_monday = true\nweek = \"saturday\""), Week::Saturday, "what was chosen since counts");
    }
    #[test]
    fn not_every_calendar_can_be_the_main_one() {
        let of = |main: &str| Config::parse(&format!("[general]\ncalendar = \"{main}\"\nsecond_calendar = \"chinese\"")).general;
        let read = ["persian", "chinese", "off", "maya"].map(|c| (of(c).calendar, of(c).second_calendar));
        assert_eq!(read, [Calendar::Persian, Calendar::Gregorian, Calendar::Gregorian, Calendar::Gregorian].map(|c| (c, Calendar::Chinese)));
    }
    #[test]
    fn a_file_of_another_program_holds_no_settings() {
        for t in ["", "[package]\nname = \"smooth\"", "bar = 3", "[bar"] {
            assert_eq!(Config::given(t), None, "{t:?}");
        }
        assert_eq!(Config::given("[bar]\nhide = \"always\"").unwrap().bar.hide, Hide::Always);
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        c.bar.always_show.push("chat".into());
        c.bar.profiles.insert("a".into(), Profile { name: "Work".into(), command: "\"C:\\b.exe\" --profile=2".into(), ..Default::default() });
        assert!(!Config::parse("[bar]\nall_screens = false").bar.floating_panels);
        c.bar.floating_panels = true;
        assert!(!c.bar.order.contains(&Island::ShowDesktop));
        c.bar.order.push(Island::ShowDesktop);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.pins = Some(vec![]);
        assert!(Config::parse(&toml::to_string_pretty(&c).unwrap()).bar.profiles.is_empty(), "nobody needs it any more");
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
    fn a_tray_icon_is_pinned_or_hidden() {
        let mut b = Config::default().bar;
        b.toggle_tray_pin("a");
        b.toggle_tray_pin("b");
        b.arrange_tray(Some("other"), &[], |t| t.toggle("c"));
        b.toggle_tray_hidden("a");
        assert!(b.tray_pins == ["b"] && b.tray_hidden == ["a"] && b.trays["other"].pins == ["b", "c"]);
        b.toggle_tray_pin("a");
        assert!(b.tray_pins == ["b", "a"] && b.tray_hidden.is_empty(), "whoever pins it wants to see it");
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
    fn a_tray_icon_is_known_again_after_a_restart() {
        assert_eq!(tray_key("app:chat", 1), "app:chat:1");
        assert_eq!(tray_key("app:chat", 0xFFFF), "app:chat:65535");
        assert_eq!(tray_key("app:synth", 0x000A_04D2), tray_key("app:synth", 0x0021_0B3C), "the handle of a window");
        // What earlier versions have written down, with a number for every start.
        let c = Config::parse(
            r#"[bar]
            tray_pins = ["app:synth:656594", "app:chat:1", "guid:00000000000000000000000000656594", "app:synth:2165564"]
            tray_order = ["app:chat:2", "class:Some:Window:7340038"]
            tray_hidden = ["app:synth:99999", "app:chat:2", "app:old:88888"]"#,
        );
        assert_eq!(c.bar.tray_pins, ["app:synth:any", "app:chat:1", "guid:00000000000000000000000000656594"]);
        assert_eq!(c.bar.tray_order, ["app:chat:2", "class:Some:Window:any"]);
        assert_eq!(c.bar.tray_hidden, ["app:chat:2", "app:old:any"], "what is pinned is not hidden");
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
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
    fn a_ready_made_layout_moves_what_is_there() {
        use Island::*;
        let mut b = Bar::default();
        assert_eq!(b.layout(), Some(Layout::Middle));
        let start = (b.order.clone(), b.zones.clone());
        b.show(ShowDesktop, true);
        b.lay_out(Layout::Windows);
        assert_eq!([Apps, Pill, Status, Cpu, ShowDesktop].map(|i| b.zone(i).unwrap()), [Zone::Left, Zone::Middle, Zone::Right, Zone::Right, Zone::Right]);
        assert_eq!((b.layout(), b.order.last()), (Some(Layout::Windows), Some(&ShowDesktop)), "the button keeps its corner");
        assert!(!b.shows(Github), "nothing comes that was not there");
        b.lay_out(Layout::Middle);
        assert_eq!((b.layout(), b.zones.len(), b.zone(Status)), (Some(Layout::Middle), 0, Some(Zone::Middle)));
        b.arrange_islands(None, |b| b.put(Status, Some(Zone::Right)));
        assert_eq!(b.layout(), None);
        b.reset_layout();
        assert_eq!((b.order, b.zones), start);
    }
    #[test]
    fn a_bar_on_some_screens() {
        let mut c = Config::default();
        assert!(c.bar.has_bar(None) && c.bar.has_bar(Some("left")), "as before there was a choice");
        c.bar.give_bar("left", false);
        let mut c = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert_eq!([None, Some("left"), Some("strip")].map(|s| c.bar.has_bar(s)), [true, false, true]);
        c.bar.all_screens = false;
        assert_eq!([None, Some("left"), Some("strip")].map(|s| c.bar.has_bar(s)), [true, false, false]);
        c.bar.give_bar("left", true);
        assert!(c.bar.has_bar(Some("left")) && c.bar.bare_screens.is_empty());
    }
    #[test]
    fn a_size_with_a_name_is_understood() {
        for (raw, is) in
            [("'small'", 88.0), ("'normal'", 100.0), ("'large'", 114.0), ("'larger'", 130.0), ("'huge'", 100.0), ("85", 85.0), ("92.4", 92.0), ("7", 70.0), ("900", 150.0), ("true", 100.0)]
        {
            assert_eq!(Config::parse(&format!("[general]\nsize = {raw}")).general.size, is, "size = {raw}");
        }
        assert_eq!([0.0, 0.374, 0.38, 1.0].map(General::size_at), [70.0, 100.0, 100.0, 150.0]);
    }
    #[test]
    fn the_distance_stays_sane() {
        for (raw, is) in [("20", 20.0), ("-4.0", 0.0), ("90.0", 24.0), ("7.6", 8.0), ("nan", 8.0), ("'lots'", 8.0)] {
            assert_eq!(Config::parse(&format!("[bar]\ndistance = {raw}")).bar.distance, is, "distance = {raw}");
        }
    }
    #[test]
    fn the_language_of_the_keyboard_is_named_when_there_is_a_choice() {
        let status = |s: &str| Config::parse(s).status;
        let (pl, en, zh) = (0x0415_0415, 0x0409_0409, 0x0804_0804);
        let auto = status("");
        assert_eq!([auto.names_keyboard(&[pl]), auto.names_keyboard(&[pl, en]), auto.names_keyboard(&[zh])], [false, true, true]);
        assert!(status("[status]\nkeyboard = \"always\"").names_keyboard(&[pl]));
        let never = status("[status]\nkeyboard = \"never\"\nkeyboard_pill = 7");
        assert!(!never.names_keyboard(&[pl, en]) && never.keyboard_pill);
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
        assert_eq!((c.look.glass, c.look.theme, c.general.name.as_str(), c.general.size), (Glass::Solid, Theme::Auto, "Ola", 100.0));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn one_unknown_entry_does_not_cost_the_list() {
        // An island of a newer version, after going back to this one.
        let c = Config::parse("[bar]\norder = [\"tray\", \"status\", \"from-tomorrow\", \"apps\", \"pill\"]\npins = [\"a\", 7, \"b\"]\n");
        assert_eq!(c.bar.order, [Island::Status, Island::Apps, Island::Pill]);
        assert_eq!(c.bar.pins, Some(vec!["a".into(), "b".into()]));
        let c = Config::parse("[ai.accounts]\nclaude = \"hidden\"\ncodex = \"somewhere\"\n");
        assert_eq!(c.ai.accounts, BTreeMap::from([("claude".into(), Seat::Hidden)]));
        // Nothing in it makes sense, or it is only whole with all its parts.
        assert_eq!(Config::parse("[bar]\norder = [\"x\", 1]\n").bar.order, Bar::default().order);
        assert_eq!(Config::parse("[weather.town]\nname = \"Rome\"\nregion = \"\"\nlat = \"x\"\nlon = 1.0\n").weather.town, None);
    }
    #[test]
    fn no_program_is_asked_unless_somebody_wants_it() {
        let ai = |s: &str| Config::parse(s).ai;
        assert!(!ai("[ai]\ncodex = false\n").ask_claude && !ai("").ask_codex && !ai("").orca && ai("[ai]\nask_codex = true\n").ask_codex);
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
    fn the_web_is_searched_with_what_was_chosen() {
        assert_eq!(SearchCfg::default().web("a b"), ("Google", "https://www.google.com/search?q=a%20b".into()));
        let own = |address: &str| SearchCfg { engine: Engine::Own, own: address.into(), ..Default::default() };
        assert_eq!(own("https://www.find.example/s?q=%s&l=en").web("50%s"), ("find.example", "https://www.find.example/s?q=50%25s&l=en".into()));
        for wrong in ["", "find.example/?q=%s", "https://find.example/", "https://%s/", "javascript:alert('%s')", "file:///c:/%s", "https://find.example/? %s", "https://me@find.example/?%s"] {
            assert_eq!(own(wrong).web("x").0, "Google", "{wrong}");
        }
        assert!(Engine::KNOWN.iter().all(|k| site(k.2).is_some()));
        assert_eq!(Engine::KNOWN.len() + 1, Engine::ALL.len());
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.accent.as_str(), c.alerts.seconds), ("", 2));
        for (key, part) in [("shadows", (|l| l.shadows) as fn(&Look) -> f32), ("corners", |l| l.corners)] {
            let of = |v: &str| part(&Config::parse(&format!("[look]\n{key} = {v}")).look);
            assert_eq!(["0", "35.4", "-3", "1000.0", "nan", "\"dark\""].map(of), [0.0, 35.0, 0.0, 100.0, 100.0, 100.0]);
        }
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }
}
