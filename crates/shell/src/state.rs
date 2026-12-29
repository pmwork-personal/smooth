//! Everything the interface can show, and everything it can ask for.
use smooth_compose::Bitmap;
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, AppsOn, Config, Hide, Island, Zone};
use smooth_core::date::{minutes, Date};
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Town, Weather};
use smooth_core::groups::{Cell, Split};
use smooth_core::i18n::tr;
use smooth_core::ics::Event;
use smooth_core::release::{Release, Version};
use smooth_core::stash::{Sort, Stash};
use smooth_core::store::{OwnEvent, ScreenTime, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::Plan;
use smooth_core::Rect;
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Something that can be shown in a piece of glass.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Island(Island),
    Home,
    Start,
    /// Both of them next to each other.
    Hub,
    Code,
    /// What was copied, to choose from.
    Clips,
    /// The screenshot that was just taken.
    Shot,
    /// A new version, and what is new in it.
    Update,
    Switcher,
    Quick(Quick),
    Widget(Island),
    /// A folder on the bar, open: the bar shows only the apps in it.
    AppFolder(String),
    /// A folder of Start, over the page it is on.
    StartFolder(String),
    /// The windows of one app.
    Windows(String),
    /// One of them, taken from there by the pointer.
    Carried(isize),
    Menu(Menu),
    Tip(String),
    Settings(Page),
    Welcome(u8),
}

impl What {
    pub fn has_start(&self) -> bool {
        matches!(self, What::Start | What::Hub)
    }
    pub fn has_home(&self) -> bool {
        matches!(self, What::Home | What::Hub)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    /// Only the notification icons.
    Icons,
    Tray,
    Wifi,
    Bluetooth,
    Sound,
    Power,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    App(String),
    StartApp(String),
    StartFolder(String),
    /// A folder on the bar.
    AppFolder(String),
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    File(String),
    Bar,
    Power,
    /// The languages to choose from.
    Language,
    Stash(u64),
    /// A program that may have nothing but its icon in the notification area.
    Tray(Option<u32>, String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Look,
    Bar,
    Home,
    Search,
    Alerts,
    Keys,
    Ai,
    Feeds,
    Privacy,
    About,
}
impl Page {
    pub const ALL: [Page; 11] = [Page::General, Page::Look, Page::Bar, Page::Home, Page::Search, Page::Alerts, Page::Keys, Page::Ai, Page::Feeds, Page::Privacy, Page::About];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    Stash,
    Todo,
    #[default]
    Notes,
}

/// A pin being moved in Start.
#[derive(Clone, Debug, PartialEq)]
pub struct PinDrag {
    pub id: String,
    /// Everything next to it, in the order it would have if it was let go now.
    pub list: Vec<String>,
    /// The folder it is in.
    pub folder: Option<String>,
    /// The one whose middle the pointer is over. After a moment there, it lies on that one.
    pub rests: Option<String>,
    /// What it lies on, to go into one folder with that.
    pub onto: Option<String>,
    /// Where the pointer is: the screen, and the point on it.
    pub at: (usize, f32, f32),
}

/// A screen with a bar.
#[derive(Clone, Debug, PartialEq)]
pub struct Display {
    pub monitor: isize,
    /// What the settings call it, see `util::connection`.
    pub key: String,
    /// In pixels.
    pub size: (i32, i32),
}

/// A notification icon on its way to another place.
#[derive(Clone, Debug, PartialEq)]
pub struct TrayDrag {
    /// The screen it is on. The others are not concerned.
    pub monitor: isize,
    pub key: String,
    pub to_bar: bool,
    /// How many come before it there.
    pub at: usize,
    /// It is over the arrow: let go of there, it is put away. Until then it keeps its room on the bar, or the arrow would
    /// move from under it.
    pub away: bool,
    /// How the panel was laid out when it was picked up. It must not change under the pointer.
    pub columns: usize,
    pub rows: usize,
}

/// What Home was opened for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Front {
    /// The bell: a long list.
    #[default]
    Notes,
    /// The time: the whole month, over most of the list.
    Day,
    /// The weather: its forecast, and a shorter list under it.
    Weather,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Search,
    /// The name of the open folder of Start.
    Folder,
    Todo,
    Agenda,
    Timer,
    WifiPassword,
    Town,
    Github,
    Calendar,
    /// A file or address with limits.
    Limits,
    Name,
    Font,
    Filter,
    /// The search in what was copied.
    Clips,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    Volume,
    Brightness(isize),
    App(String),
    Seek,
    IconSize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    SignOut,
    Restart,
    ShutDown,
}

/// A change to the settings.
pub type Change = Rc<dyn Fn(&mut Config)>;

/// Which programs of Claude tell its limits. Claude Code has to be connected; the app is read as well then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Claude {
    Off,
    App,
    Code,
}

/// What happens when something is clicked.
#[derive(Clone)]
pub enum Act {
    None,
    Open(What),
    Toggle(What),
    Close,
    App(String),
    Windows(String),
    Launch(String),
    Admin(String),
    NewWindow(String),
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    /// Show what is in a folder of Start, or leave it.
    StartFolder(Option<String>),
    /// Open a folder on the bar, or close it.
    AppFolder(String),
    /// Copy the pins from the Start of Windows.
    StartCopy,
    Uninstall(String),
    HideApp(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    Window(isize),
    ShowDesktop,
    CloseWindow(isize),
    Media(os::media::Cmd),
    Timer(i64),
    Focus,
    TimerPause,
    TimerStop,
    Tab(Tab),
    /// Copy it and put it where the user was writing.
    Paste(u64),
    StashCopy(u64),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    Sort(Sort),
    /// Draw on a picture.
    Edit(String),
    TodoDone(usize),
    TodoDelete(usize),
    NoteOpen(u32),
    /// Show a thread of T3 Code.
    Agent(String),
    NoteDismiss(u32),
    NotesClear,
    /// Open Home, with this in front.
    Home(Front),
    /// Turn "Do not disturb" on or off.
    Quiet(bool),
    CopyCode,
    Day(Date),
    Month,
    /// Open the forecast in the panel, or close it.
    Sky,
    EventDelete(usize),
    Field(Field),
    Submit(Field),
    Slide(Slide),
    Result(usize),
    Session(Session),
    Wifi(bool),
    RefreshWifi,
    Bluetooth(bool),
    Connect(String, bool),
    Disconnect,
    Output(String),
    Mixer,
    Mute,
    MuteApp(String, bool),
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayMenu(usize),
    Wallpaper(String),
    ScreenDay(i64),
    Url(String),
    Reveal(String),
    Copy(String),
    Town(Town),
    Set(Change),
    Autostart(bool),
    Claude(Claude),
    /// Ask for a new version now.
    LookForUpdate,
    Update,
    ColorPicker,
    Quit,
    RestartExplorer,
    /// The Explorer of Windows, past whoever else opens folders.
    WindowsExplorer,
    /// Fetch Arke and install it.
    ArkeGet,
    /// Choose the notification icons of this screen, on its bar.
    TrayIcons(isize),
    /// Show the islands of this screen in the settings.
    Display(isize),
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    pub kind: &'static str,
    /// Further things to do: glyph, name, action.
    pub more: Vec<(char, &'static str, Act)>,
    pub score: i32,
}

#[derive(Clone, Debug)]
pub struct Timer {
    pub total: i64,
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
    }
}

/// Something the pill says for a few seconds.
#[derive(Clone, Debug)]
pub struct Toast {
    pub note: os::notify::Note,
    pub until: Instant,
    /// Where a click leads.
    pub to: To,
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// Whoever sent it.
    Sender,
    /// A thread of T3 Code.
    Thread(String),
    Update,
}

/// What is known about new versions.
#[derive(Clone, Debug, Default)]
pub struct Update {
    /// The newest one, which may be the one that is running.
    pub release: Option<Release>,
    pub stage: Stage,
    /// When GitHub answered last, in local time.
    pub looked: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Fetching(f32),
    /// In place; this copy is about to end.
    Ready,
    Failed(String),
}
impl Update {
    /// A version newer than this one.
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    pub fn busy(&self) -> bool {
        matches!(self.stage, Stage::Fetching(_) | Stage::Ready)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub digits: String,
    pub from: String,
    pub copied: bool,
    pub until: Instant,
}

/// A screenshot the pill has on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    /// Its picture is still on the way there.
    pub away: bool,
}

/// What the pill is showing while closed; the first that applies.
/// How long the pill still shows music after it was paused.
const PAUSED: Duration = Duration::from_secs(20);
/// How long the bar says how loud it is, and how much of that is for leaving, if it came out only for this.
pub const LOUD: Duration = Duration::from_millis(1700);
pub const LEAVES: Duration = Duration::from_millis(200);

#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    /// Agents that wait or work, when there is nothing else to tell.
    Agents,
    Toast,
    Shot,
    Code,
    Timer,
    /// When it starts, and its title.
    Next(i64, String),
    Idle,
}

pub struct State {
    pub cfg: Config,
    pub look: os::util::SystemLook,
    pub pal: Palette,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// Local time in seconds.
    pub now: i64,
    pub user: String,

    pub apps: Vec<os::apps::App>,
    /// The same in the order in which Start shows them.
    pub listed: smooth_core::start::Listed,
    pub wins: Vec<os::wins::Win>,
    /// Window → app id.
    pub owner: HashMap<isize, String>,
    pub names: HashMap<String, String>,
    pub active: isize,
    pub attention: HashSet<isize>,
    pub tasks: Vec<Task>,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    /// The same pins as Windows keeps them.
    pub shortcuts: Vec<smooth_core::tasks::Shortcut>,
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    pub wanted: RefCell<HashSet<String>>,
    /// Pictures that were not there yet when something was painted, since anyone looked.
    pub lacking: RefCell<HashSet<String>>,
    /// Where each app is in the list.
    places: HashMap<String, usize>,

    /// "Do not disturb" of Windows; `None` where it does not say.
    pub hushed: Option<bool>,
    /// Paused music is shown until then.
    pub music_until: Option<Instant>,
    pub track: Option<os::media::Track>,
    pub players: Vec<os::media::Player>,
    pub cover: Option<(Arc<Pixels>, Rc<Bitmap>, Option<Color>)>,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    pub mixer: bool,
    pub net: os::net::Net,
    pub battery: Option<os::power::Battery>,
    pub screens: Vec<os::power::Screen>,
    pub mode: Option<os::power::Mode>,
    pub plans: Vec<os::power::Plan>,
    pub in_use: os::privacy::InUse,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    pub gpu: VecDeque<f32>,
    pub traffic: VecDeque<(f32, f32)>,
    pub top: Vec<os::stats::Process>,

    pub notes: Vec<os::notify::Note>,
    pub notes_denied: bool,
    pub toast: Option<Toast>,
    /// The threads of T3 Code, once they are known.
    pub agents: Option<Vec<Agent>>,
    pub code: Option<Code>,
    pub shot: Option<Shot>,
    pub volume_until: Option<Instant>,
    pub tray: Vec<os::tray::Icon>,
    pub tray_drag: Option<TrayDrag>,
    /// The screen on which the icons that are not on the bar are open.
    pub tray_open: Option<isize>,
    /// Something pinned in Start is on its way to another place there.
    pub pin_drag: Option<PinDrag>,
    /// The tile that the open folder of Start came out of.
    pub folder_from: Rect,
    /// The app or folder, on the bar or behind the button for more, that a dragged app lies on.
    pub onto: Option<String>,
    /// The open folder of Start.
    pub folder: Option<String>,
    /// An island being dragged, on which screen, and the zone it would go to.
    pub moving: Option<(isize, Island, Zone)>,

    pub weather: Option<Weather>,
    pub towns: Vec<Town>,
    pub events: Vec<Event>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub accounts: Vec<Plan>,
    pub found: crate::jobs::Found,
    pub github: Vec<(Date, u8, u32)>,
    pub update: Update,
    pub wallpaper: Option<Rc<Bitmap>>,
    pub wallpapers: Vec<String>,
    pub recent: Vec<(String, String)>,
    /// The windows by when they were used, the last one first. Also those that are in no list right now, because they
    /// are on another virtual desktop.
    pub used: Vec<isize>,
    /// What Phone Link says, and its pictures.
    pub phone: Option<(smooth_core::phone::Phone, Vec<Option<Rc<Bitmap>>>)>,
    pub timer: Option<Timer>,

    // The interface itself.
    pub tab: Tab,
    pub front: Front,
    pub day: Date,
    pub month: bool,
    pub drafts: BTreeMap<Field, TextBox>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    pub sort: Sort,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    pub screen_day: i64,
    pub wifi_ask: Option<String>,
    pub switch: Vec<isize>,
    pub monitor: isize,
    /// The main one of the screens with a bar.
    pub main: isize,
    /// The screens with a bar, the main one first.
    pub displays: Vec<Display>,
    /// The one whose islands the settings show.
    pub display: isize,
    pub claude_ready: bool,
    pub arke: os::folders::Arke,
    /// How far it is on its way here.
    pub arke_comes: Stage,
    /// Whether the one that finds files can be asked; `None` until it is known.
    pub finds: Option<bool>,
    pub autostart: bool,
}

impl State {
    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = smooth_core::color::rgb(0x7aa2f7);
        let now = os::util::local_now();
        State {
            pal: Palette::new(true, accent),
            cfg,
            look,
            accent,
            now,
            user: String::new(),
            apps: vec![],
            listed: Default::default(),
            wins: vec![],
            owner: Default::default(),
            names: Default::default(),
            active: 0,
            attention: Default::default(),
            agents: None,
            tasks: vec![],
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            icons: Default::default(),
            wanted: Default::default(),
            lacking: Default::default(),
            places: Default::default(),
            track: None,
            hushed: None,
            music_until: None,
            players: vec![],
            cover: None,
            levels: Default::default(),
            sound: Default::default(),
            mixer: false,
            net: Default::default(),
            battery: None,
            screens: vec![],
            mode: None,
            plans: vec![],
            in_use: Default::default(),
            stats: Default::default(),
            cpu: Default::default(),
            gpu: Default::default(),
            traffic: Default::default(),
            top: vec![],
            notes: vec![],
            notes_denied: false,
            toast: None,
            code: None,
            shot: None,
            volume_until: None,
            tray: vec![],
            tray_drag: None,
            tray_open: None,
            pin_drag: None,
            folder_from: Rect::default(),
            onto: None,
            folder: None,
            moving: None,
            weather: None,
            towns: vec![],
            events: vec![],
            own: vec![],
            todos: vec![],
            stash: Default::default(),
            screen: Default::default(),
            accounts: vec![],
            found: Default::default(),
            github: vec![],
            update: Update::default(),
            wallpaper: None,
            wallpapers: vec![],
            recent: vec![],
            used: vec![],
            phone: None,
            timer: None,
            tab: Tab::Notes,
            day: Date::of(now),
            front: Front::Notes,
            month: false,
            drafts: Default::default(),
            field: None,
            results: vec![],
            clips: vec![],
            sort: Sort::All,
            selected: 0,
            screen_day: 0,
            wifi_ask: None,
            switch: vec![],
            monitor: 0,
            main: 0,
            displays: vec![],
            display: 0,
            claude_ready: false,
            arke: Default::default(),
            arke_comes: Stage::Rest,
            finds: None,
            autostart: false,
        }
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    pub fn h24(&self) -> bool {
        use smooth_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    pub fn clock(&self, minutes: i64) -> String {
        smooth_core::date::clock(minutes, self.h24())
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    /// Which of the listed clips to begin with: the one copied last. Those kept for good stand above
    /// it. In a search the best is always the first.
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        let found = self.icons.borrow().get(key).cloned().flatten();
        if found.is_none() {
            self.lacking.borrow_mut().insert(key.to_string());
            self.ask(key);
        }
        found
    }
    /// Have a picture loaded, unless it is there or on its way.
    pub fn ask(&self, key: &str) {
        if !self.icons.borrow().contains_key(key) {
            self.wanted.borrow_mut().insert(key.to_string());
        }
    }
    /// Has any of these arrived?
    pub fn arrived(&self, keys: &HashSet<String>) -> bool {
        let icons = self.icons.borrow();
        keys.iter().any(|k| icons.get(k).is_some_and(|i| i.is_some()))
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        let (id, name) = (&n.aumid, &n.app);
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).clone()
    }
    pub fn app_name(&self, id: &str) -> String {
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        let found = self.places.get(id).and_then(|i| self.apps.get(*i)).filter(|a| a.id == id);
        // With hundreds of apps on one page, looking through all of them for each takes too long.
        found.or_else(|| if self.places.len() == self.apps.len() { None } else { self.apps.iter().find(|a| a.id == id) })
    }
    /// Put the apps in order again, after they or the language have changed.
    pub fn sort_apps(&mut self) {
        self.places = self.apps.iter().enumerate().map(|(i, a)| (a.id.clone(), i)).collect();
        self.listed = smooth_core::start::list(self.apps.iter().map(|a| (a.id.as_str(), a.name.as_str(), &a.shelf)), tr("Games"), tr("Windows tools"));
    }
    /// A folder of Start: one of the user's, or one among all apps.
    pub fn start_folder(&self, id: &str) -> Option<&smooth_core::start::Folder> {
        smooth_core::start::folder(&self.cfg.bar.start_folders, id).or_else(|| smooth_core::start::folder(&self.listed.folders, id))
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    /// The name of a screen in the settings of the bar; `None` for the main one, which the others follow.
    pub fn display_key(&self, monitor: isize) -> Option<&str> {
        self.displays.iter().find(|d| d.monitor == monitor && monitor != self.main).map(|d| d.key.as_str())
    }
    /// The islands of a screen in their order.
    pub fn order_on(&self, monitor: isize) -> &[Island] {
        self.cfg.bar.islands(self.display_key(monitor)).0
    }
    /// The notification icons of a screen.
    pub fn tray_on(&self, monitor: isize) -> smooth_core::config::Tray {
        self.cfg.bar.tray(self.display_key(monitor))
    }
    /// A change of them, for that screen only.
    pub fn tray_change(&self, monitor: isize, f: impl Fn(&mut smooth_core::config::Tray) + 'static) -> Change {
        let screen = self.display_key(monitor).map(str::to_string);
        let others = self.others(monitor);
        Rc::new(move |c| c.bar.arrange_tray(screen.as_deref(), &others, &f))
    }
    /// A text about Lens, with the name of the official Arke if only that is here.
    pub fn manager(&self, text: &str) -> String {
        if self.arke.installed && !self.arke.lens {
            text.replace("Lens", "Arke")
        } else {
            text.into()
        }
    }
    /// When the bar of a screen hides.
    pub fn hide_on(&self, monitor: isize) -> Hide {
        self.cfg.bar.hide_on(self.display_key(monitor))
    }
    /// A change of that, for that screen only.
    pub fn hide_change(&self, monitor: isize, to: Hide) -> Change {
        let screen = self.display_key(monitor).map(str::to_string);
        let others = self.others(monitor);
        Rc::new(move |c| c.bar.hide_there(screen.as_deref(), &others, to))
    }
    /// The names of all other screens, without the main one.
    fn others(&self, monitor: isize) -> Vec<String> {
        self.displays.iter().filter(|d| d.monitor != monitor).filter_map(|d| self.display_key(d.monitor)).map(str::to_string).collect()
    }
    /// The notification icon being dragged on that screen.
    pub fn tray_drag_on(&self, monitor: isize) -> Option<&TrayDrag> {
        self.tray_drag.as_ref().filter(|d| d.monitor == monitor)
    }
    /// Whether two screens show the same arrangement, so that both change with one of them.
    pub fn alike(&self, a: isize, b: isize) -> bool {
        let own = |m| self.display_key(m).filter(|k| self.cfg.bar.screens.contains_key(*k));
        own(a) == own(b)
    }
    /// Whether the bar of a screen leaves out what is on the others.
    fn own_only(&self, monitor: isize) -> bool {
        let b = &self.cfg.bar;
        b.all_screens && (b.apps_on == AppsOn::Own || b.apps_on == AppsOn::MainAndOwn && monitor != self.main)
    }
    /// The app buttons of one screen.
    pub fn tasks_on(&self, monitor: isize) -> Vec<Task> {
        if !self.own_only(monitor) {
            return self.tasks.clone();
        }
        smooth_core::tasks::only(&self.tasks, monitor == self.main, |h| self.wins.iter().any(|w| w.hwnd == h && w.monitor == monitor))
    }
    /// The same with folders in the place of the apps that are in one.
    pub fn row_on(&self, monitor: isize) -> Vec<Cell> {
        smooth_core::groups::cells(self.tasks_on(monitor), &self.cfg.bar.app_folders)
    }
    /// The same where the bar has room for so many: what is on it, and what is behind the button for more.
    pub fn split_on(&self, monitor: isize, room: usize) -> Split {
        smooth_core::groups::split(self.tasks_on(monitor), &self.cfg.bar.app_folders, room, &self.used)
    }
    /// What is in a folder of the bar, on one screen.
    pub fn in_folder(&self, id: &str, monitor: isize) -> Vec<Task> {
        self.row_on(monitor).iter().find(|c| c.id() == id).map_or(vec![], |c| c.tasks().to_vec())
    }
    /// The windows an app button of that screen stands for, front to back. If they are all elsewhere, those.
    pub fn windows_on(&self, id: &str, monitor: isize) -> Vec<&os::wins::Win> {
        let all: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect();
        let own: Vec<_> = all.iter().copied().filter(|w| w.monitor == monitor).collect();
        if own.is_empty() || !self.own_only(monitor) {
            all
        } else {
            own
        }
    }
    /// Something else is playing, or nothing. What has just been paused stays at hand for a moment.
    pub fn plays(&mut self, new: Option<os::media::Track>) {
        let was = self.track.as_ref().is_some_and(|t| t.playing);
        if new.as_ref().is_some_and(|t| t.playing) {
            self.music_until = None;
        } else if was {
            self.music_until = Some(Instant::now() + PAUSED);
        }
        self.track = new;
    }
    /// Is there something to play, and is the player wanted?
    pub fn player(&self) -> bool {
        self.cfg.home.media && self.track.is_some()
    }
    /// Is the forecast open in the panel?
    pub fn sky(&self) -> bool {
        self.weather.is_some() && self.front == Front::Weather
    }
    /// What the bar shows of it: a song that plays, or has just been paused.
    pub fn music(&self) -> Option<&os::media::Track> {
        self.track.as_ref().filter(|t| t.playing || self.music_until.is_some_and(|t| t > Instant::now()))
    }
    /// The volume has just been changed, and the bar says how loud it is.
    pub fn loud(&self) -> bool {
        self.volume_until.is_some_and(|t| t > Instant::now())
    }
    /// Is that worth coming out for? Not to the very end, or the pill would change on its way out.
    pub fn speaks(&self) -> bool {
        self.volume_until.is_some_and(|t| t > Instant::now() + LEAVES)
    }
    pub fn pill(&self) -> Pill {
        let now = Instant::now();
        let toast = self.toast.as_ref().map(|t| t.until).filter(|t| *t > now);
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        if shot.is_some() && shot > toast {
            // Of these two whichever came last.
            Pill::Shot
        } else if toast.is_some() {
            Pill::Toast
        } else if self.code.as_ref().is_some_and(|c| c.until > now) {
            Pill::Code
        } else if self.timer.is_some() {
            Pill::Timer
        } else if let Some((start, title)) = self.next_event() {
            Pill::Next(start, title.into())
        } else if !self.busy_agents().is_empty() {
            Pill::Agents
        } else {
            Pill::Idle
        }
    }
    /// T3 Code, if it is installed.
    pub fn t3(&self) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.name.starts_with("T3 Code"))
    }
    /// The agents that wait for the user, or else those at work, if that is of interest.
    pub fn busy_agents(&self) -> Vec<&Agent> {
        let all = || self.agents.iter().flatten();
        let waiting: Vec<_> = all().filter(|a| a.phase.waits()).collect();
        if waiting.is_empty() && self.cfg.alerts.agents == Agents::All {
            all().filter(|a| a.phase == Phase::Working).collect()
        } else {
            waiting
        }
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        t.windows.iter().any(|w| self.attention.contains(w)) || !t.windows.is_empty() && self.t3().is_some_and(|a| a.id == t.id) && self.agents.iter().flatten().any(|a| a.phase.waits())
    }
    /// The first event starting within the hour, own ones included.
    fn next_event(&self) -> Option<(i64, &str)> {
        let events = self.events.iter().filter(|e| !e.all_day).map(|e| (e.start, e.title.as_str()));
        // Without a time they are kept at midnight.
        let own = self.own.iter().filter(|e| minutes(e.start) != 0).map(|e| (e.start, e.title.as_str()));
        events.chain(own).filter(|e| (self.now - 300..=self.now + 3600).contains(&e.0)).min_by_key(|e| e.0)
    }
    /// Events of one day, own ones included, in order: start, end, title, place, index of an own event.
    pub fn agenda(&self, day: Date) -> Vec<(i64, i64, String, String, Option<usize>)> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<_> = self
            .events
            .iter()
            .filter(|e| e.start < b && e.end.max(e.start + 1) > a)
            .map(|e| (if e.all_day { a } else { e.start }, if e.all_day { b } else { e.end }, e.title.clone(), e.place.clone(), None))
            .collect();
        v.extend(self.own.iter().enumerate().filter(|(_, e)| e.start >= a && e.start < b).map(|(i, e)| (e.start, e.start, e.title.clone(), String::new(), Some(i))));
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
        v
    }
    /// The switch is that of Windows, and Windows says how it stands.
    pub fn hushed_by_windows(&self) -> Option<bool> {
        self.hushed.filter(|_| self.cfg.alerts.with_windows)
    }
    /// Our banners are held back. That is up to our own switch, unless there is to be only one for both.
    pub fn do_not_disturb(&self) -> bool {
        self.hushed_by_windows().unwrap_or(self.cfg.alerts.do_not_disturb)
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn do_not_disturb_is_ours_unless_it_goes_with_windows() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let mut on = |windows, ours, together| {
            (st.hushed, st.cfg.alerts.do_not_disturb, st.cfg.alerts.with_windows) = (windows, ours, together);
            st.do_not_disturb()
        };
        assert!(!on(Some(true), false, false), "Windows is quiet, and ours are shown all the same");
        assert!(on(Some(false), true, false) && on(None, true, false));
        assert!(on(Some(true), false, true) && !on(Some(false), true, true), "together, Windows decides");
        assert!(on(None, true, true) && !on(None, false, true), "it does not say, so ours is all there is");
    }
    #[test]
    fn a_second_screen_shows_what_is_on_it() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.main = 1;
        for (hwnd, id, monitor) in [(10, "a", 1), (11, "a", 2), (12, "b", 1)] {
            st.wins.push(os::wins::Win { hwnd, title: "x".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: false, monitor });
            st.owner.insert(hwnd, id.into());
        }
        let task = |id: &str, windows: &[isize], pinned| Task { id: id.into(), windows: windows.to_vec(), pinned };
        st.tasks = vec![task("pin", &[], true), task("a", &[10, 11], false), task("b", &[12], false)];
        let shown = |st: &State, m| st.tasks_on(m).iter().map(|t| format!("{}{}", t.id, t.windows.len())).collect::<Vec<_>>().join(" ");
        let windows = |st: &State, id, m| st.windows_on(id, m).iter().map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "pin0 a2 b1".into()));
        st.cfg.bar.apps_on = AppsOn::MainAndOwn;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "a1".into()));
        assert_eq!((windows(&st, "a", 1), windows(&st, "a", 2)), (vec![10, 11], vec![11]));
        assert_eq!(windows(&st, "b", 2), [12], "better the one elsewhere than a second one");
        st.cfg.bar.apps_on = AppsOn::Own;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a1 b1".into(), "a1".into()));
        // With a single bar nothing may go missing.
        st.cfg.bar.all_screens = false;
        assert_eq!(shown(&st, 1), "pin0 a2 b1");
    }
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].0, v[0].1), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
    }
    #[test]
    fn the_pill_shows_events_of_your_own() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        let own = |title: &str, start| OwnEvent { title: title.into(), start };
        st.now = d.at(14 * 60 + 30);
        st.own = vec![own("Later", d.at(16 * 60)), own("Dentist", d.at(15 * 60))];
        assert_eq!(st.pill(), Pill::Next(d.at(15 * 60), "Dentist".into()));
        st.events = vec![Event { title: "Call".into(), place: String::new(), start: d.at(14 * 60 + 45), end: d.at(15 * 60), all_day: false }];
        assert_eq!(st.pill(), Pill::Next(d.at(14 * 60 + 45), "Call".into()));
        // One without a time is kept at midnight, and does not start then.
        st.now = d.at(23 * 60 + 30);
        st.own = vec![own("Birthday", d.add(1).at(0))];
        assert_eq!(st.next_event(), None);
    }
}
