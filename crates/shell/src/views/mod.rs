//! What each piece of glass shows. Views only read the state; clicking returns an `Act`.
pub mod bar;
pub mod clips;
pub mod home;
pub mod hub;
pub mod marks;
pub mod menu;
pub mod note;
pub mod phone;
pub mod quick;
pub mod settings;
pub mod start;
pub mod switcher;
pub mod update;
pub mod weather;
pub mod welcome;
pub mod widgets;

use crate::state::*;
use crate::ui::{Ctx, Ui};
use smooth_compose::painter::Shared;

/// Parts of the state. A view is painted again only when one of its parts changed.
pub mod topic {
    pub const CLOCK: u32 = 1;
    pub const MEDIA: u32 = 1 << 1;
    pub const SOUND: u32 = 1 << 2;
    pub const NET: u32 = 1 << 3;
    pub const POWER: u32 = 1 << 4;
    pub const CPU: u32 = 1 << 5;
    pub const APPS: u32 = 1 << 6;
    pub const ICONS: u32 = 1 << 7;
    pub const NOTES: u32 = 1 << 8;
    pub const TRAY: u32 = 1 << 9;
    pub const WEATHER: u32 = 1 << 10;
    pub const AGENDA: u32 = 1 << 11;
    pub const LISTS: u32 = 1 << 12;
    pub const TIMER: u32 = 1 << 13;
    pub const SEARCH: u32 = 1 << 14;
    pub const LIMITS: u32 = 1 << 15;
    pub const GITHUB: u32 = 1 << 16;
    pub const SCREEN: u32 = 1 << 17;
    pub const WALL: u32 = 1 << 18;
    pub const EDIT: u32 = 1 << 19;
    pub const PRIVACY: u32 = 1 << 20;
    pub const PILL: u32 = 1 << 21;
    pub const VIEW: u32 = 1 << 22;
    pub const UPDATE: u32 = 1 << 23;
    pub const PLAYERS: u32 = 1 << 24;
    pub const MEMORY: u32 = 1 << 25;
    pub const DISKS: u32 = 1 << 26;
    pub const TRAFFIC: u32 = 1 << 27;
    pub const GPU: u32 = 1 << 28;
    pub const STATS: u32 = CPU | MEMORY | DISKS | TRAFFIC | GPU;
    /// Only what windows call themselves, which hardly anything shows.
    pub const TITLES: u32 = 1 << 29;
    pub const KEYBOARD: u32 = 1 << 30;
    /// Another second on the clock of the bar.
    pub const SECOND: u32 = 1 << 31;
    pub const ALL: u32 = u32::MAX;
}

/// What a surface is called, for those who cannot see it.
pub fn title(st: &State, w: &What) -> String {
    use smooth_core::i18n::tr;
    match w {
        What::Home => tr("Home").into(),
        What::Player => tr("Music").into(),
        What::Calendar => tr("Calendar").into(),
        What::Start | What::Hub => tr("Start").into(),
        What::Code => tr("Login code").into(),
        What::Clips => tr("Clipboard").into(),
        What::Shot => tr("Screenshot").into(),
        What::Update => tr("New version").into(),
        What::Quick(_) => tr("Quick settings").into(),
        What::Windows(id) => st.app_name(id),
        What::AppFolder(id) => bar::folder_name(st, id, st.monitor),
        What::StartFolder(id) => st.start_folder(id).map_or(String::new(), |f| f.name.clone()),
        What::Carried(w) => st.wins.iter().find(|x| x.hwnd == *w).map_or(String::new(), |x| x.title.clone()),
        What::Settings(_) => tr("Settings").into(),
        What::Welcome(_) => smooth_core::APP.into(),
        What::Switcher => tr("Switch windows").into(),
        What::Menu(Menu::Uninstall(id)) => menu::question(st, id),
        What::Menu(Menu::End(p)) => menu::ending(st, p),
        What::Menu(Menu::Reset(p)) => settings::reset(*p).0.into(),
        What::Menu(Menu::Keyboard) => tr("Keyboard language").into(),
        What::Menu(Menu::Desktops) => tr("Virtual desktops").into(),
        What::Menu(_) => tr("Menu").into(),
        What::Tip(t) => t.clone(),
        What::Note => tr("Notifications").into(),
        What::Island(i) | What::Widget(i) => settings::island_name(*i).into(),
    }
}

pub fn topics(w: &What) -> u32 {
    use smooth_core::config::Island as I;
    use topic::*;
    match w {
        What::Island(I::Pill) => PILL | TIMER | NOTES | ICONS | AGENDA | CLOCK | LISTS | WEATHER | KEYBOARD | SECOND,
        What::Island(I::Status) => CLOCK | MEDIA | NET | SOUND | POWER | PRIVACY | TRAY | ICONS | KEYBOARD,
        What::Island(I::Tray) => 0,
        What::Island(I::ShowDesktop) => 0,
        What::Island(I::Desktops) => APPS,
        What::Island(I::Apps) | What::Widget(I::Apps) | What::AppFolder(_) => APPS | ICONS,
        What::Island(I::Memory) => MEMORY,
        What::Island(I::Cpu) => CPU | MEMORY,
        What::Island(I::Gpu) => GPU,
        What::Island(I::Disk) => DISKS,
        What::Island(I::Network) => TRAFFIC,
        What::Widget(I::Memory | I::Cpu | I::Gpu | I::Disk | I::Network) => STATS | ICONS,
        What::Island(I::Ai) | What::Widget(I::Ai) => LIMITS | CLOCK,
        What::Island(I::Github) | What::Widget(I::Github) => GITHUB,
        What::Island(I::ScreenTime) | What::Widget(I::ScreenTime) => SCREEN | ICONS | VIEW,
        What::Island(I::Wallpaper) | What::Widget(I::Wallpaper) => WALL | ICONS,
        What::Widget(_) => VIEW,
        What::Home => TIMER | NOTES | ICONS | AGENDA | CLOCK | LISTS | EDIT | VIEW | UPDATE | WEATHER,
        What::Start | What::StartFolder(_) => SEARCH | ICONS | APPS | EDIT | VIEW,
        What::Hub => TIMER | NOTES | ICONS | AGENDA | CLOCK | LISTS | EDIT | VIEW | UPDATE | SEARCH | APPS | WEATHER,
        What::Player => MEDIA | SOUND | ICONS | VIEW,
        What::Calendar => AGENDA | CLOCK | EDIT | VIEW,
        What::Code => PILL | VIEW,
        What::Clips => LISTS | ICONS | EDIT | VIEW | CLOCK,
        What::Shot => PILL | LISTS | ICONS | VIEW,
        What::Update => UPDATE | VIEW,
        What::Switcher => VIEW | ICONS | EDIT | TITLES,
        What::Quick(_) => MEDIA | SOUND | NET | POWER | PRIVACY | TRAY | ICONS | VIEW | EDIT | TIMER,
        What::Windows(_) => APPS | ICONS | PLAYERS | MEDIA | TITLES,
        What::Carried(_) => APPS | ICONS | TITLES,
        What::Menu(Menu::Keyboard) => VIEW | KEYBOARD,
        What::Menu(Menu::Desktops) => VIEW | APPS,
        What::Menu(_) => VIEW,
        What::Tip(_) => 0,
        What::Note => NOTES | ICONS,
        What::Settings(_) | What::Welcome(_) => VIEW | EDIT | ICONS | UPDATE | PLAYERS,
    }
}

/// What a surface is, in two parts: the panel around the list, and the list in it. The month
/// in Home is in neither: it opens over the list, and the page sees to that itself.
pub struct Key {
    shell: String,
    content: String,
    /// The second list, where there are two.
    side: String,
}
impl Key {
    /// Which of the lists are others in `now`.
    pub fn lists(&self, now: &Key) -> (bool, bool) {
        (self.content != now.content, self.side != now.side)
    }
}

/// How much of a surface a change replaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// The same list: paint in place.
    InPlace,
    /// The same panel, another list in it: the chrome stays, only the list cross-fades. An island has no list: what is
    /// different on it cross-fades.
    Content,
    /// Another panel: the whole page cross-fades.
    Page,
}

pub fn change(old: &Key, new: &Key) -> Change {
    if old.shell != new.shell {
        Change::Page
    } else if old.lists(new) != (false, false) {
        Change::Content
    } else {
        Change::InPlace
    }
}

pub fn key(st: &State, w: &What, monitor: isize) -> Key {
    use smooth_core::config::Island as I;
    let (shell, content) = match w {
        What::Island(I::Pill) => (
            match st.pill(monitor) {
                Pill::Shot => format!("s{}", st.shot.map_or(0, |s| s.id)),
                Pill::Toast => st.toast.as_ref().map_or(String::new(), |t| format!("t{}{}", t.note.id, t.note.title)),
                Pill::Hint => st.hint.as_ref().map_or(String::new(), |h| format!("h{}{}", h.what, h.how)),
                p => format!("{p:?}"),
            },
            String::new(),
        ),
        What::Island(I::Status) => (
            format!("status{}", st.music().map_or("", |t| t.title.as_str())),
            match st.keys {
                _ if st.music().is_none() => String::new(),
                Some(k) if k.monitor == monitor => "keys".into(),
                _ => {
                    if bar::singing(st) {
                        "words".into()
                    } else {
                        String::new()
                    }
                }
            },
        ),
        // An open folder is the bar with less on it, and its pictures come out of the folder.
        What::Island(I::Apps) | What::AppFolder(_) => ("apps".into(), String::new()),
        What::Island(i) => (format!("{i:?}"), String::new()),
        What::Note => (st.toast.as_ref().map_or(String::new(), |t| format!("note{}{}", t.note.id, t.note.title)), String::new()),
        What::Home => ("home".into(), format!("{:?}", st.tab)),
        // Nothing of the one half may flicker when the other changes, so even the results only take the place of the list.
        What::Hub => ("hub".into(), start::searching(st).to_string()),
        What::Player => ("player".into(), st.words.to_string()),
        What::Clips => (format!("clips{}", st.peek), format!("{:?}", st.sort)),
        // The results are chrome, not a list, and the panel changes size: a page change.
        What::Start => (format!("start{}", st.draft(Field::Search).is_empty()), String::new()),
        What::Update => (format!("update{:?}", std::mem::discriminant(&st.update.stage)), String::new()),
        What::Settings(_) if settings::finding(st) => ("settings".into(), "find".into()),
        What::Settings(p) => ("settings".into(), format!("{p:?}")),
        What::Tip(_) => ("tip".into(), String::new()),
        w => (format!("{w:?}"), String::new()),
    };
    let side = if *w == What::Hub { format!("{:?}{}", st.tab, start::searching(st)) } else { String::new() };
    Key { shell, content, side }
}

/// Size in units of the interface, before scaling.
pub fn size(st: &State, sh: &Shared, ctx: Ctx, w: &What) -> (f32, f32) {
    match w {
        What::Island(i) => bar::size(st, sh, ctx, *i),
        What::AppFolder(id) => bar::folder_size(st, sh, ctx, id),
        // It takes its size from where it lies.
        What::StartFolder(_) => (0.0, 0.0),
        What::Home => home::size(st, ctx),
        What::Player => quick::player_size(st),
        What::Calendar => home::month_size(st, ctx),
        What::Start => start::size(st, ctx),
        What::Hub => hub::size(st, ctx),
        What::Code => bar::CODE_SIZE,
        What::Clips => clips::size(ctx),
        What::Shot => clips::shot_size(st),
        What::Update => update::size(st, sh, ctx),
        What::Switcher => switcher::size(st, ctx),
        What::Quick(Quick::Icons) => quick::icons_size(st, sh, ctx.monitor),
        What::Quick(q) => quick::size(st, ctx, *q),
        What::Widget(_) | What::Windows(_) => widgets::size(st, ctx, w),
        What::Carried(_) => widgets::PREVIEW,
        What::Menu(m) => menu::size(st, sh, ctx, m),
        What::Note => note::size(st, sh),
        What::Tip(t) => (sh.measure(t, 12.5, 400, None).0.min(640.0).ceil() + 22.0 + if swatch(t).is_some() { 22.0 } else { 0.0 }, 30.0),
        What::Settings(_) => (settings::W.min(ctx.w - 24.0), settings::H.min(ctx.h - 90.0)),
        What::Welcome(_) => welcome::SIZE,
    }
}

/// Whether one simply takes the place of the other, as colours under a moving pointer do.
pub fn flows(a: &What, b: &What) -> bool {
    use smooth_core::config::Island::Apps;
    match (a, b) {
        (What::Island(Apps), What::AppFolder(_)) | (What::AppFolder(_), What::Island(Apps)) => true,
        (What::Tip(a), What::Tip(b)) => swatch(a).is_some() && swatch(b).is_some(),
        _ => false,
    }
}
/// A tip that names a colour shows it too.
fn swatch(t: &str) -> Option<smooth_core::color::Color> {
    t.starts_with('#').then(|| smooth_core::color::Color::parse(t)).flatten()
}

pub use home::month_fits;
pub use quick::{icon_grid_with, on_the_bar, ROUND};

/// Corner radius of the glass.
pub fn radius(st: &State, w: &What, h: f32) -> f32 {
    let round = match w {
        What::Island(_) | What::AppFolder(_) => (h / 2.0).min(24.0),
        What::Menu(_) => 18.0,
        What::StartFolder(_) | What::Quick(Quick::Icons) => 24.0,
        What::Carried(_) => 15.0,
        What::Tip(_) => 11.0,
        What::Widget(_) | What::Calendar | What::Windows(_) | What::Note => 24.0,
        _ => 28.0,
    };
    round * st.cfg.look.corners / 100.0
}

pub fn draw(ui: &mut Ui, w: &What) {
    match w {
        What::Island(i) => bar::draw(ui, *i),
        What::AppFolder(id) => bar::folder(ui, id),
        What::StartFolder(id) => start::fold(ui, id),
        What::Home => home::draw(ui),
        What::Player => quick::player(ui),
        What::Calendar => home::month(ui),
        What::Start => start::draw(ui),
        What::Hub => hub::draw(ui),
        What::Code => bar::code(ui),
        What::Clips => clips::draw(ui),
        What::Shot => clips::shot(ui),
        What::Update => update::draw(ui),
        What::Switcher => switcher::draw(ui),
        What::Quick(q) => quick::draw(ui, *q),
        What::Widget(_) | What::Windows(_) | What::Carried(_) => widgets::draw(ui, w),
        What::Menu(m) => menu::draw(ui, m),
        What::Note => note::draw(ui),
        What::Tip(t) => {
            let mut a = ui.p.area();
            if let Some(c) = swatch(t) {
                a.cut_left(9.0);
                ui.p.fill(a.cut_left(16.0).center(16.0, 16.0), 5.0, c);
            }
            ui.center(t, a.inset(6.0, 0.0), 12.5, 400, ui.c.text)
        }
        What::Settings(p) => settings::draw(ui, *p),
        What::Welcome(n) => welcome::draw(ui, *n),
    }
}

pub use bar::{music_width, singing};
pub use home::{day, day_row};
/// The scrolled part, if `draw` declared one. The area is as wide as the window onto it. `right`: the second one.
pub fn body(ui: &mut Ui, w: &What, right: bool) {
    match w {
        What::Hub if right => home::body(ui),
        What::Hub => start::body(ui),
        What::Home => home::body(ui),
        What::Player => quick::player_body(ui),
        What::Start => start::body(ui),
        What::StartFolder(id) => start::fold_body(ui, id),
        What::Clips => clips::body(ui),
        What::Quick(q) => quick::body(ui, *q),
        What::Settings(p) => settings::body(ui, *p),
        What::Update => update::body(ui),
        What::Menu(m) => menu::body(ui, m),
        What::Widget(_) | What::Windows(_) => widgets::body(ui, w),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn between_the_card_and_the_bar_the_nearer_one_counts() {
        let bar = smooth_core::rect(100.0, 309.0, 500.0, 40.0);
        let above = smooth_core::rect(80.0, 195.0, 224.0, 104.0);
        assert!(!on_the_bar(above, bar, 200.0) && !on_the_bar(above, bar, 303.0));
        assert!(on_the_bar(above, bar, 305.0) && on_the_bar(above, bar, 400.0));
        // With the bar at the top it is the other way round.
        let (bar, below) = (smooth_core::rect(100.0, 8.0, 500.0, 40.0), smooth_core::rect(80.0, 58.0, 224.0, 104.0));
        assert!(on_the_bar(below, bar, 5.0) && on_the_bar(below, bar, 52.0));
        assert!(!on_the_bar(below, bar, 54.0) && !on_the_bar(below, bar, 150.0));
    }
    #[test]
    fn the_card_keeps_its_size_when_an_icon_is_let_go_of() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        for i in 0..12 {
            let mut icon = smooth_platform::tray::Icon::default();
            icon.pin_key = format!("app:{i}");
            icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
            st.tray.push(icon);
        }
        st.cfg.bar.tray_pins = (0..4).map(|i| format!("app:{i}")).collect();
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let eight = quick::icons_size(&st, &sh, 0);
        // One of its own is moved about in it: nothing changes.
        assert_eq!(icon_grid_with(&st, 0, "app:7"), (4, 2));
        // One from the bar is the ninth, over the card as well as after it was let go of.
        let (columns, rows) = icon_grid_with(&st, 0, "app:0");
        st.tray_drag = Some(TrayDrag { monitor: 0, key: "app:0".into(), to_bar: false, at: 0, away: false, columns, rows });
        let held = quick::icons_size(&st, &sh, 0);
        st.tray_drag = None;
        st.cfg.bar.tray_pins.remove(0);
        assert_eq!(quick::icons_size(&st, &sh, 0), held);
        assert!(held.0 > eight.0 && held.1 == eight.1);
    }
    #[test]
    fn only_the_list_changes_under_the_same_chrome() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let home = key(&st, &What::Home, 0);
        st.tab = Tab::Todo;
        let todo = key(&st, &What::Home, 0);
        assert_eq!(change(&home, &todo), Change::Content);
        st.month = true;
        assert_eq!(change(&todo, &key(&st, &What::Home, 0)), Change::InPlace);
        assert_eq!(change(&key(&st, &What::Settings(Page::General), 0), &key(&st, &What::Settings(Page::Look), 0)), Change::Content);
        let clips = key(&st, &What::Clips, 0);
        st.sort = smooth_core::stash::Sort::Pictures;
        assert_eq!(change(&clips, &key(&st, &What::Clips, 0)), Change::Content);
        assert_eq!(change(&key(&st, &What::Quick(Quick::Main), 0), &key(&st, &What::Quick(Quick::Wifi), 0)), Change::Page);
        assert_eq!(change(&key(&st, &What::Welcome(0), 0), &key(&st, &What::Welcome(1), 0)), Change::Page);
        assert_eq!(change(&home, &key(&st, &What::Settings(Page::General), 0)), Change::Page);
        let tip = |t: &str| What::Tip(t.into());
        assert_eq!(change(&key(&st, &tip("12 MB/s"), 0), &key(&st, &tip("13 MB/s"), 0)), Change::InPlace);
        assert!(flows(&tip("#ff0000"), &tip("#ff0011")) && !flows(&tip("One icon"), &tip("Another")));
        // Each half of the large panel keeps still while the other changes.
        let hub = key(&st, &What::Hub, 0);
        st.tab = Tab::Notes;
        let notes = key(&st, &What::Hub, 0);
        assert_eq!((change(&hub, &notes), hub.lists(&notes)), (Change::Content, (false, true)));
        st.drafts.insert(Field::Search, smooth_core::edit::TextBox::new("a"));
        let found = key(&st, &What::Hub, 0);
        assert_eq!((change(&notes, &found), notes.lists(&found)), (Change::Content, (true, true)));
        // The music has a place of its own beside the pill, and its keys are only on the screen where the pointer is.
        let pill = |st: &State, monitor| key(st, &What::Island(smooth_core::config::Island::Status), monitor);
        st.track = Some(crate::state::tests::track("player", true));
        let plain = pill(&st, 1);
        st.keys = Some(Keys { monitor: 1, width: 200.0, hold: false });
        assert_eq!((change(&plain, &pill(&st, 1)), change(&plain, &pill(&st, 2))), (Change::Content, Change::InPlace));
        // The words take the place of the title, and that of the next line is no news.
        let line = |at| smooth_core::lyrics::Line { at, text: "La".into() };
        st.lyrics = Some([line(0.0), line(1.0)].into());
        let words = pill(&st, 2);
        assert_eq!((change(&plain, &words), change(&words, &pill(&st, 1))), (Change::Content, Change::Content));
        st.track.as_mut().unwrap().position = 1.5;
        assert_eq!(change(&words, &pill(&st, 2)), Change::InPlace);
    }
}
