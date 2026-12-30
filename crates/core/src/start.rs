//! What is pinned in Start: apps, and folders of apps. A folder has its place among the pins as `folder:<number>`.
use crate::tasks::{self, Shortcut};
use serde::{Deserialize, Serialize};

const MARK: &str = "folder:";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Folder {
    pub id: String,
    pub name: String,
    pub apps: Vec<String>,
}

/// Where something is let go over a tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drop {
    Before,
    Onto,
    After,
}

pub fn is_folder(pin: &str) -> bool {
    pin.starts_with(MARK)
}
pub fn folder<'a>(folders: &'a [Folder], id: &str) -> Option<&'a Folder> {
    folders.iter().find(|f| f.id == id)
}
/// The folder an app is in.
pub fn home<'a>(folders: &'a [Folder], app: &str) -> Option<&'a Folder> {
    folders.iter().find(|f| f.apps.iter().any(|a| a == app))
}

/// Unpin an app, wherever it is. A folder goes with its last app.
pub fn remove(pins: &mut Vec<String>, folders: &mut Vec<Folder>, app: &str) {
    pins.retain(|p| p != app);
    for f in folders.iter_mut() {
        f.apps.retain(|a| a != app);
    }
    tidy(pins, folders);
}
/// No empty folders, none without a place, and no place without a folder.
pub fn tidy(pins: &mut Vec<String>, folders: &mut Vec<Folder>) {
    let mut seen = std::collections::HashSet::new();
    folders.retain(|f| is_folder(&f.id) && !f.apps.is_empty() && seen.insert(f.id.clone()));
    pins.retain(|p| !is_folder(p) || folder(folders, p).is_some());
    for f in folders.iter() {
        if !pins.contains(&f.id) {
            pins.push(f.id.clone());
        }
    }
}
pub(crate) fn free(folders: &[Folder]) -> String {
    (1..).map(|n| format!("{MARK}{n}")).find(|id| folder(folders, id).is_none()).unwrap_or_default()
}

/// A new folder with these apps, where the first of them was. Returns its id.
pub fn gather(pins: &mut Vec<String>, folders: &mut Vec<Folder>, name: &str, apps: &[String]) -> String {
    let id = free(folders);
    let at = apps.first().and_then(|a| pins.iter().position(|p| p == a)).unwrap_or(pins.len());
    pins.insert(at, id.clone());
    pins.retain(|p| !apps.contains(p));
    for f in folders.iter_mut() {
        f.apps.retain(|a| !apps.contains(a));
    }
    folders.push(Folder { id: id.clone(), name: name.into(), apps: apps.to_vec() });
    tidy(pins, folders);
    id
}
/// Put an app into a folder.
pub fn put(pins: &mut Vec<String>, folders: &mut Vec<Folder>, app: &str, id: &str) {
    if folder(folders, id).is_none_or(|f| f.apps.iter().any(|a| a == app)) {
        return;
    }
    pins.retain(|p| p != app);
    for f in folders.iter_mut() {
        f.apps.retain(|a| a != app);
        if f.id == id {
            f.apps.push(app.into());
        }
    }
    tidy(pins, folders);
}
/// Take an app out of its folder, to right behind it.
pub fn take_out(pins: &mut Vec<String>, folders: &mut Vec<Folder>, app: &str) {
    let Some(id) = home(folders, app).map(|f| f.id.clone()) else { return };
    let at = pins.iter().position(|p| *p == id).map_or(pins.len(), |i| i + 1);
    pins.insert(at, app.into());
    for f in folders.iter_mut() {
        f.apps.retain(|a| a != app);
    }
    tidy(pins, folders);
}
/// Give up a folder; its apps take its place.
pub fn spill(pins: &mut Vec<String>, folders: &mut Vec<Folder>, id: &str) {
    let Some(i) = folders.iter().position(|f| f.id == id) else { return };
    let f = folders.remove(i);
    match pins.iter().position(|p| p == id) {
        Some(at) => drop(pins.splice(at..=at, f.apps)),
        None => pins.extend(f.apps),
    }
}
/// Put `what` next to `on` in the same list.
pub fn move_to(list: &mut Vec<String>, what: &str, on: &str, after: bool) {
    if what == on || !list.iter().any(|p| p == what) || !list.iter().any(|p| p == on) {
        return;
    }
    list.retain(|p| p != what);
    let at = list.iter().position(|p| p == on).map_or(list.len(), |i| i + after as usize);
    list.insert(at, what.into());
}
/// `what` was dragged to a tile. Within one list it moves; onto an app both go into a new folder, onto a folder it goes in.
/// Returns whether anything has changed.
pub fn dropped(pins: &mut Vec<String>, folders: &mut Vec<Folder>, what: &str, on: &str, how: Drop, name: &str) -> bool {
    if what == on {
        return false;
    }
    let inside = home(folders, on).map(|f| f.id.clone());
    if how == Drop::Onto && inside.is_none() && !is_folder(what) {
        if is_folder(on) {
            put(pins, folders, what, on);
        } else {
            gather(pins, folders, name, &[on.into(), what.into()]);
        }
        return true;
    }
    let list = match &inside {
        Some(id) => folders.iter_mut().find(|f| f.id == *id).map(|f| &mut f.apps),
        None => Some(pins),
    };
    let Some(list) = list else { return false };
    let Some(from) = list.iter().position(|p| p == what) else { return false };
    let was = list.clone();
    let item = list.remove(from);
    let Some(to) = list.iter().position(|p| p == on) else {
        *list = was;
        return false;
    };
    // Between two folders, or within one, the middle of a tile means its far side.
    let after = how == Drop::After || how == Drop::Onto && from <= to;
    list.insert(to + after as usize, item);
    *list != was
}

/// Something `Export-StartLayout` lists: an app by its id, or a shortcut by its file.
#[derive(Clone, Debug, PartialEq)]
pub enum Exported {
    App(String),
    Link(String),
    /// Something this does not understand. It still takes a place.
    Other,
}
/// What is pinned in the Start of Windows, in its order. It leaves out folders, and lists what is in them in their place.
pub fn exported(json: &str) -> Vec<Exported> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json.trim_start_matches('\u{feff}')) else { return vec![] };
    let text = |p: &serde_json::Value, k: &str| p.get(k).and_then(|x| x.as_str()).map(String::from);
    let one = |p: &serde_json::Value| {
        let app = text(p, "packagedAppId").or_else(|| text(p, "desktopAppId")).map(Exported::App);
        app.or_else(|| text(p, "desktopAppLink").map(Exported::Link)).unwrap_or(Exported::Other)
    };
    v.get("pinnedList").and_then(|l| l.as_array()).into_iter().flatten().map(one).collect()
}
/// The apps those stand for, each in its place; empty where nobody knows. `apps`: id, program and name of everything that
/// is installed.
pub fn known(found: &[Shortcut], apps: &[(&str, &str, &str)]) -> Vec<String> {
    let pairs: Vec<(&str, &str)> = apps.iter().map(|a| (a.0, a.1)).collect();
    let one = |s: &Shortcut| {
        if s.id.is_empty() {
            return String::new();
        }
        let stem = s.file.rsplit(['\\', '/']).next().and_then(|n| n.rsplit_once('.')).map_or("", |n| n.0);
        let named = || apps.iter().find(|a| !stem.is_empty() && a.2.eq_ignore_ascii_case(stem)).map(|a| a.0.to_string());
        match apps.iter().find(|a| a.0.eq_ignore_ascii_case(&s.id)) {
            Some(a) => a.0.to_string(),
            None => named().or_else(|| tasks::mend(std::slice::from_ref(&s.id), std::slice::from_ref(s), &pairs, &[]).pop()).unwrap_or_default(),
        }
    };
    found.iter().map(one).collect()
}

/// A name and what is in it.
pub type Named = (String, Vec<String>);
/// The folders, from two halves: the export has every app in order but no folders, and the tiles in Start have the folders in
/// the same order, but only say how much is in them ("Browsers, Folder with 5 items"). The apps between the folders show
/// whether both are about the same thing; if not, there is no answer rather than a wrong one.
/// `apps`: id and name; `tiles`: what is written on them and their id, which folders do not have.
pub fn sort(apps: &[(String, String)], tiles: &[(String, String)]) -> Option<Vec<Named>> {
    let mut out = vec![];
    let mut at = 0;
    for (label, id) in tiles {
        // `tile-P~` or `tile-W~`, for packages and programs.
        if let Some((_, id)) = id.split_once('~') {
            let (known, name) = apps.get(at)?;
            if !known.is_empty() && !known.eq_ignore_ascii_case(id) && name != label {
                return None;
            }
            at += 1;
            continue;
        }
        let (name, rest) = label.rsplit_once(", ").unwrap_or(("", label));
        // "Folder with one item" is the only one in words.
        let digits: String = rest.chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit()).collect();
        let n = if digits.is_empty() { 1 } else { digits.parse::<usize>().ok()? };
        let some = apps.get(at..at.checked_add(n)?)?;
        out.push((name.to_string(), some.iter().map(|a| a.0.clone()).filter(|a| !a.is_empty()).collect()));
        at += n;
    }
    (at == apps.len()).then_some(out)
}
/// Pins and folders from Windows take the place of the loose pins. Folders made here stay where they are, with what is in
/// them; one of the same name as in Windows also gets what is in that one.
pub fn adopt(pins: &mut Vec<String>, folders: &mut Vec<Folder>, new: Vec<String>, sorted: Vec<Named>) {
    let (same, kept): (Vec<_>, Vec<_>) = std::mem::take(folders).into_iter().partition(|f| sorted.iter().any(|s| s.0 == f.name));
    *folders = kept;
    let mut all: Vec<String> = vec![];
    for a in new {
        if !a.is_empty() && !all.contains(&a) && home(folders, &a).is_none() {
            all.push(a);
        }
    }
    for (at, id) in pins.iter().enumerate().filter(|p| folder(folders, p.1).is_some()) {
        all.insert(at.min(all.len()), id.clone());
    }
    *pins = all;
    for (name, mut apps) in sorted {
        apps.retain(|a| pins.contains(a));
        for a in same.iter().filter(|f| f.name == name).flat_map(|f| &f.apps) {
            if !apps.contains(a) {
                apps.push(a.clone());
            }
        }
        if !apps.is_empty() {
            gather(pins, folders, &name, &apps);
        }
    }
    tidy(pins, folders);
}

/// Where Start keeps an app that is not pinned.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Shelf {
    #[default]
    Loose,
    Games,
    /// What comes with Windows for looking after it.
    Tools,
    /// The folder its installer made.
    Folder(String),
    /// Only found by searching: what removes a program is in the menu of that program.
    Away,
}
/// These folders of the Start menu belong to Windows. That is what they are called on the disk, in every language.
const TOOLS: [&str; 8] = ["Accessibility", "Accessories", "Administrative Tools", "Maintenance", "System Tools", "Windows PowerShell", "Windows System", "Windows Tools"];
impl Shelf {
    /// `folder`: the outermost one a shortcut is in, as it is called on the disk.
    pub fn of(folder: &str) -> Shelf {
        match folder {
            // What starts with Windows is no group.
            "" | "Startup" | "StartUp" => Shelf::Loose,
            f if TOOLS.contains(&f) => Shelf::Tools,
            f => Shelf::Folder(f.into()),
        }
    }
}
/// Does this only remove a program?
pub fn removes(name: &str, target: &str, args: &str) -> bool {
    let (name, target, args) = (name.to_lowercase(), target.to_lowercase(), args.to_lowercase());
    let file = target.rsplit(['\\', '/']).next().unwrap_or("");
    let stem = file.rsplit_once('.').map_or(file, |f| f.0);
    name.split(' ').next() == Some("uninstall") || stem.starts_with("unins0") || matches!(stem, "uninst" | "uninstall") || stem == "msiexec" && args.contains("/x")
}

const SHELF: &str = "shelf:";
/// All apps, put in order: folders first, and what is in none by its first letter.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Listed {
    pub folders: Vec<Folder>,
    pub loose: Vec<(char, Vec<String>)>,
}
fn plain(name: &str) -> String {
    name.chars().flat_map(|c| crate::search::fold(c).to_lowercase()).collect()
}
/// `apps`: id, name and place, sorted by name. `games` and `tools`: what those two folders are called.
pub fn list<'a>(apps: impl Iterator<Item = (&'a str, &'a str, &'a Shelf)>, games: &str, tools: &str) -> Listed {
    let apps: Vec<_> = apps.filter(|a| *a.2 != Shelf::Away).collect();
    let mut shelves = std::collections::BTreeMap::<&Shelf, Vec<String>>::new();
    for (id, _, shelf) in apps.iter().filter(|a| *a.2 != Shelf::Loose) {
        shelves.entry(shelf).or_default().push(id.to_string());
    }
    // A folder with a single app only hides it.
    shelves.retain(|_, v| v.len() > 1);
    let mut out = Listed::default();
    for (id, name, _) in apps.iter().filter(|a| !shelves.contains_key(a.2)) {
        let first = plain(name).chars().next().filter(|c| c.is_alphabetic()).and_then(|c| c.to_uppercase().next()).unwrap_or('#');
        match out.loose.iter_mut().find(|l| l.0 == first) {
            Some(l) => l.1.push(id.to_string()),
            None => out.loose.push((first, vec![id.to_string()])),
        }
    }
    out.loose.sort_by_key(|l| (l.0 != '#', l.0));
    for (shelf, apps) in shelves {
        let name = match shelf {
            Shelf::Games => games,
            Shelf::Tools => tools,
            Shelf::Folder(f) => f,
            Shelf::Loose | Shelf::Away => continue,
        };
        out.folders.push(Folder { id: format!("{SHELF}{name}"), name: name.into(), apps });
    }
    out.folders.sort_by_key(|f| plain(&f.name));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn v(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }
    fn start() -> (Vec<String>, Vec<Folder>) {
        (v("a folder:1 b c"), vec![Folder { id: "folder:1".into(), name: "Web".into(), apps: v("x y") }])
    }
    #[test]
    fn a_pin_goes_next_to_another() {
        let go = |what, on, after| {
            let mut l = v("a b c d");
            move_to(&mut l, what, on, after);
            l.concat()
        };
        assert_eq!((go("a", "c", true), go("a", "c", false), go("d", "a", false), go("b", "a", true)), ("bcad".into(), "bacd".into(), "dabc".into(), "abcd".into()));
        assert_eq!((go("a", "a", true), go("x", "a", true), go("a", "x", true)), ("abcd".into(), "abcd".into(), "abcd".into()));
    }
    #[test]
    fn all_apps_are_in_order() {
        let dir = |n: &str| Shelf::of(n);
        let apps = [
            ("4", "4K Video", dir("")),
            ("kit", "Battery", dir("Native Instruments")),
            ("calc", "Calculator", dir("")),
            ("ch", "Čeština", dir("")),
            ("cs", "Counter-Strike", Shelf::Games),
            ("ev", "Event Viewer", dir("Administrative Tools")),
            ("fm", "FM8", dir("Native Instruments")),
            ("mag", "Magnifier", dir("Accessibility")),
            ("ob", "OBS", dir("OBS Studio")),
            ("po", "Portal", Shelf::Games),
            ("un", "Uninstall OBS", Shelf::Away),
        ];
        let l = list(apps.iter().map(|a| (a.0, a.1, &a.2)), "Games", "Tools");
        assert_eq!(l.folders.iter().map(|f| (f.name.as_str(), f.apps.join(" "))).collect::<Vec<_>>(), [("Games", "cs po".into()), ("Native Instruments", "kit fm".into()), ("Tools", "ev mag".into())]);
        // One app in a folder is as good as none, and accents do not count.
        assert_eq!(l.loose, [('#', v("4")), ('C', v("calc ch")), ('O', v("ob"))]);
        assert!(l.folders.iter().all(|f| !is_folder(&f.id)));
        assert_eq!(dir("Startup"), Shelf::Loose);
    }
    #[test]
    fn what_only_removes_a_program() {
        for (name, target, args) in [
            ("Uninstall", "", ""),
            ("Uninstall Node.js", r"C:\Windows\System32\msiexec.exe", "/x{1}"),
            ("Node.js entfernen", r"C:\Windows\System32\msiexec.exe", "/X{1}"),
            ("Installation Manager Uninstaller", r"C:\Programs\Manager\unins000.exe", ""),
        ] {
            assert!(removes(name, target, args), "{name}");
        }
        for (name, target) in [("Revo Uninstaller", r"C:\Revo\RevoUnin.exe"), ("Display Driver Uninstaller", r"C:\DDU\Display Driver Uninstaller.exe"), ("Notes", "")] {
            assert!(!removes(name, target, ""), "{name}");
        }
    }
    #[test]
    fn a_folder_takes_the_place_of_its_first_app() {
        let (mut p, mut f) = start();
        assert_eq!(gather(&mut p, &mut f, "New", &v("b x")), "folder:2");
        assert_eq!((p, &f[0].apps, &f[1].apps), (v("a folder:1 folder:2 c"), &v("y"), &v("b x")));
    }
    #[test]
    fn apps_go_in_and_come_out() {
        let (mut p, mut f) = start();
        put(&mut p, &mut f, "c", "folder:1");
        put(&mut p, &mut f, "c", "folder:1");
        put(&mut p, &mut f, "a", "folder:9");
        assert_eq!((&p, &f[0].apps), (&v("a folder:1 b"), &v("x y c")));
        take_out(&mut p, &mut f, "x");
        assert_eq!((&p, &f[0].apps), (&v("a folder:1 x b"), &v("y c")));
        remove(&mut p, &mut f, "y");
        remove(&mut p, &mut f, "c");
        assert_eq!((p, f), (v("a x b"), vec![]));
    }
    #[test]
    fn a_folder_that_is_given_up_leaves_its_apps() {
        let (mut p, mut f) = start();
        spill(&mut p, &mut f, "folder:1");
        assert_eq!((p, f), (v("a x y b c"), vec![]));
    }
    #[test]
    fn dragging() {
        let go = |what: &str, on: &str, how| {
            let (mut p, mut f) = start();
            let changed = dropped(&mut p, &mut f, what, on, how, "New");
            assert_eq!(changed, (&p, &f) != (&start().0, &start().1));
            (p, f)
        };
        assert_eq!(go("c", "a", Drop::Before).0, v("c a folder:1 b"));
        assert_eq!(go("a", "b", Drop::After).0, v("folder:1 b a c"));
        assert_eq!(go("a", "folder:1", Drop::Before).0, v("a folder:1 b c"));
        assert_eq!(go("a", "folder:1", Drop::Onto).1[0].apps, v("x y a"));
        assert_eq!(go("c", "b", Drop::Onto).1[1].apps, v("b c"));
        assert_eq!(go("folder:1", "c", Drop::Onto).0, v("a b c folder:1"));
        // Within an open folder there is only moving.
        assert_eq!(go("x", "y", Drop::Onto).1[0].apps, v("y x"));
        assert_eq!(go("a", "a", Drop::Onto), start());
        assert_eq!(go("nothing", "a", Drop::Before), start());
    }
    #[test]
    fn a_file_changed_by_hand_is_put_right() {
        let f = |id: &str, a: &str| Folder { id: id.into(), name: String::new(), apps: v(a) };
        let (mut p, mut all) = (v("a folder:7"), vec![f("folder:1", "x"), f("folder:2", ""), f("odd", "y"), f("folder:1", "z")]);
        tidy(&mut p, &mut all);
        assert_eq!((p, all), (v("a folder:1"), vec![f("folder:1", "x")]));
    }
    #[test]
    fn the_pins_of_windows() {
        let j = "\u{feff}{\"pinnedList\":[{\"packagedAppId\":\"P!App\"},{\"desktopAppLink\":\"%APPDATA%\\\\Tool.lnk\"},{\"desktopAppId\":\"D\"},{\"other\":1}]}";
        assert_eq!(exported(j), [Exported::App("P!App".into()), Exported::Link("%APPDATA%\\Tool.lnk".into()), Exported::App("D".into()), Exported::Other]);
        assert!(exported("nonsense").is_empty() && exported("{\"pinnedList\":3}").is_empty());
        let s = |id: &str, program: &str, file: &str| Shortcut { id: id.into(), program: program.into(), file: file.into() };
        let apps = [("P!App", "", "Player"), ("{G}\\tool.exe", "C:\\t\\tool.exe", "Tool"), ("odd", "", "By Name")];
        let found = [s("p!app", "", ""), s("C:\\t\\tool.exe", "C:\\t\\tool.exe", "C:\\Tool of mine.lnk"), s("C:\\z.exe", "", "C:\\by name.lnk"), s("", "", "")];
        assert_eq!(known(&found, &apps), ["P!App", "{G}\\tool.exe", "odd", ""]);
    }
    fn pairs(s: &[(&str, &str)]) -> Vec<(String, String)> {
        s.iter().map(|p| (p.0.into(), p.1.into())).collect()
    }
    #[test]
    fn folders_come_from_counting() {
        let apps = pairs(&[("a", "A"), ("b", "B"), ("c", "C"), ("D", "Dee"), ("", ""), ("e", "E")]);
        let tiles = pairs(&[("A", "tile-W~a"), ("One, two, Folder with 2 items", ""), ("Dee", "tile-P~d"), ("What", "tile-W~what"), ("Last, Folder with one item", "")]);
        assert_eq!(sort(&apps, &tiles), Some(vec![("One, two".into(), v("b c")), ("Last".into(), v("e"))]));
        // Another language only has to give the number.
        assert_eq!(sort(&apps[1..3], &pairs(&[("Spiele, Ordner mit 2 Elementen", "")])), Some(vec![("Spiele".into(), v("b c"))]));
        // Pins that do not fit the tiles are not guessed at.
        for wrong in [&[("B", "tile-W~b")][..], &[("A", "tile-W~a")], &[("X, Folder with 7 items", "")], &[("X, Folder with 99999999999999999999 items", "")]] {
            assert_eq!(sort(&apps, &pairs(wrong)), None);
        }
        assert_eq!(sort(&[], &[]), Some(vec![]));
    }
    #[test]
    fn folders_of_windows_take_their_place() {
        let (mut p, mut f) = (vec![], vec![]);
        let web = || vec![("Web".to_string(), v("b c"))];
        adopt(&mut p, &mut f, v("a b c d"), web());
        assert_eq!((&p, &f[0].name, &f[0].apps), (&v("a folder:1 d"), &"Web".to_string(), &v("b c")));
        // Copied once more: what was added here stays in, and so does a folder made here.
        put(&mut p, &mut f, "d", "folder:1");
        gather(&mut p, &mut f, "Mine", &v("a"));
        adopt(&mut p, &mut f, v("a b c d"), web());
        let named = |n: &str| f.iter().find(|f| f.name == n).unwrap().apps.clone();
        assert_eq!((named("Web"), named("Mine"), f.len(), p.len()), (v("b c d"), v("a"), 2, 2));
    }
    #[test]
    fn folders_outlast_a_new_copy_of_the_pins() {
        let (mut p, mut f) = start();
        adopt(&mut p, &mut f, v("n x m"), vec![]);
        assert_eq!((p, &f[0].apps), (v("n folder:1 m"), &v("x y")));
    }
}
