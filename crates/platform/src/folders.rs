//! Opening folders: in Arke, if it is there and answers, and in Explorer whatever happens.
//!
//! Arke can make itself the program Windows opens folders with. Then a plain start of Explorer may lead to Arke as well, and if
//! Arke is deleted, folders open nowhere. So Explorer has a way of its own here, and `mend` undoes what is left behind.
use crate::{ask, util};
use smooth_core::folders::{self as say, Edition, EDITIONS, MARK};
use std::path::{Path, PathBuf};
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// The settings of this account about what opens what.
const CLASSES: &str = r"Software\Classes";
/// Where Arke may stand in them: folders, and Win+E with the button of Explorer.
const COMMANDS: [&str; 4] =
    [r"Folder\shell\open\command", r"Folder\shell\explore\command", r"Folder\shell\opennewwindow\command", r"CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}\shell\opennewwindow\command"];
const DIRECT: &str = "DelegateExecute";
const THIS_PC: &str = "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}";
/// The list of apps, with the entries of installers.
const APPS: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";

/// How long somebody waits for a folder before Explorer shows it.
const ANSWER: Duration = Duration::from_secs(2);
/// The same if Arke has to start first.
const START: Duration = Duration::from_secs(8);
/// How long it may take to end, or to put things back.
const END: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Arke {
    pub installed: bool,
    /// Our own version of it is, which is called Lens.
    pub lens: bool,
    /// Windows opens folders with the one we do.
    pub chosen: bool,
    /// Its windows let nothing through.
    pub solid: bool,
}
pub fn arke() -> Arke {
    let exe = program();
    let same = |p: String| exe.as_ref().is_some_and(|e| e.as_os_str().eq_ignore_ascii_case(p));
    Arke { installed: exe.is_some(), lens: installed(&EDITIONS[0]).is_some(), chosen: registered(CLASSES).is_some_and(same), solid: !crate::arke::shines() }
}

/// A folder, by its full path. Anything else is for `util::open`.
pub fn is(path: &str) -> bool {
    (path.contains(":\\") || path.starts_with(r"\\")) && Path::new(path).is_dir()
}

/// Where the folders are that Windows has a name for, such as `shell:Downloads`. By that name only Explorer would open them.
pub fn real(path: &str) -> Option<String> {
    let id = match path {
        "shell:Personal" => &FOLDERID_Documents,
        "shell:Downloads" => &FOLDERID_Downloads,
        "shell:My Pictures" => &FOLDERID_Pictures,
        _ => return None,
    };
    Some(crate::apps::known_dir(id)?.to_string_lossy().into_owned())
}
/// Open a folder. `true` if folders had to be given back to Explorer for it.
pub fn open(path: &str, arke: bool) -> bool {
    if arke && by_arke(path, None) {
        return false;
    }
    let mended = mend();
    // Where Arke has no part in it, Windows knows best.
    if registered(CLASSES).is_some() || !util::run(path, "", false) {
        explorer(path);
    }
    mended
}
/// Show something selected in its folder. `true` as for `open`.
pub fn reveal(path: &str, arke: bool) -> bool {
    let (folder, name) = say::place(path);
    if arke && by_arke(&folder, name.as_deref()) {
        return false;
    }
    let mended = mend();
    util::run(&util::explorer(), &format!("/select,\"{path}\""), false);
    mended
}
/// The Explorer of Windows, whoever else opens folders.
pub fn windows_explorer() {
    if !explorer(THIS_PC) {
        util::run(&util::explorer(), "", false);
    }
}

/// Open a place the way Windows does it for everybody: by the settings of the computer, not those of this account, which is
/// where Arke is. It leaves alone what opens at This PC; a window at a folder it may still take.
fn explorer(place: &str) -> bool {
    let place = HSTRING::from(place);
    let go = move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let (mut id, mut class) = (std::ptr::null_mut(), HKEY::default());
        if SHParseDisplayName(&place, None, &mut id, 0, None).is_err() {
            return false;
        }
        let known = RegOpenKeyExW(HKEY_LOCAL_MACHINE, w!(r"Software\Classes\Folder"), None, KEY_READ, &mut class).is_ok();
        let mut i = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_IDLIST | SEE_MASK_CLASSKEY | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
            lpVerb: w!("open"),
            nShow: SW_SHOWNORMAL.0,
            lpIDList: id as _,
            hkeyClass: class,
            ..Default::default()
        };
        let done = known && ShellExecuteExW(&mut i).is_ok();
        if known {
            let _ = RegCloseKey(class);
        }
        CoTaskMemFree(Some(id as _));
        CoUninitialize();
        done
    };
    // The shell wants a thread of its own kind for this.
    std::thread::spawn(go).join().unwrap_or(false)
}

fn by_arke(folder: &str, select: Option<&str>) -> bool {
    let request = say::request(folder, select);
    match ask::window(say::WINDOW) {
        Some(h) => {
            let done = accepts(h, &request);
            if done {
                crate::wins::activate(util::id(h));
            }
            done
        }
        // Not running, or without a window. It does the rest by itself.
        None => program().is_some_and(|exe| ask::program(&exe, &["--api", &request], START).is_some()),
    }
}
fn accepts(h: HWND, request: &str) -> bool {
    ask::message(h, MARK, MARK, ANSWER, |_| request.as_bytes().to_vec()).is_some_and(|r| say::accepted(&r))
}

/// Where it is: ours if it is there, then the one Windows opens folders with, then the official one.
pub fn program() -> Option<PathBuf> {
    installed(&EDITIONS[0]).or_else(|| registered(CLASSES).map(PathBuf::from).filter(|p| p.is_file())).or_else(|| installed(&EDITIONS[1]))
}
/// Where its installer has put it.
fn installed(e: &Edition) -> Option<PathBuf> {
    [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().find_map(|root| {
        let dir = util::reg_text(root, &format!(r"{APPS}\{}", e.entry), "InstallLocation").filter(|p| !p.is_empty())?;
        Some(Path::new(&dir).join(e.exe)).filter(|p| p.is_file())
    })
}
/// The Arke Windows opens folders with, whether it is still there or not.
fn registered(classes: &str) -> Option<String> {
    COMMANDS.iter().find_map(|k| of_arke(&format!("{classes}\\{k}")))
}
fn of_arke(key: &str) -> Option<String> {
    say::program(&util::reg_text(HKEY_CURRENT_USER, key, "")?).map(str::to_string)
}

/// Give folders back to Explorer if Windows opens them with an Arke that is gone. `true` if that was so.
pub fn mend() -> bool {
    let gone = || registered(CLASSES).is_some_and(|p| !Path::new(&p).is_file());
    if !gone() {
        return false;
    }
    // While it updates itself the file is away for a moment.
    std::thread::sleep(Duration::from_millis(1500));
    if !gone() {
        return false;
    }
    clear(CLASSES);
    tell();
    registered(CLASSES).is_none()
}

/// Let Explorer open folders again. `None` if it does already, `Some(false)` if it did not work.
pub fn give_back() -> Option<bool> {
    let exe = PathBuf::from(registered(CLASSES)?);
    if exe.is_file() {
        // It knows what was there before. While it runs, it would put itself back; it ends once it is done with its files.
        ask::program(&exe, &["--quit"], END);
        ask::program(&exe, &["--restore-explorer"], END);
    }
    if registered(CLASSES).is_some() {
        clear(CLASSES);
    }
    tell();
    Some(registered(CLASSES).is_none())
}
/// Programs that keep these settings in mind have to look again.
fn tell() {
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

/// Take out what Arke wrote, and only that. With nothing there, Windows does what it does for everybody.
fn clear(classes: &str) {
    for k in COMMANDS {
        let key = format!("{classes}\\{k}");
        if of_arke(&key).is_none() {
            continue;
        }
        // The command goes last: it is what tells that the rest is Arke's.
        if util::reg_text(HKEY_CURRENT_USER, &key, DIRECT).is_some_and(|v| v.is_empty() || EDITIONS.iter().any(|e| v.eq_ignore_ascii_case(e.class))) {
            util::reg_delete(HKEY_CURRENT_USER, &key, DIRECT);
        }
        util::reg_delete(HKEY_CURRENT_USER, &key, "");
        // An empty key would still hide the one of the computer.
        let mut at = key.as_str();
        while at.len() > classes.len() && empty(at) {
            unsafe {
                let _ = RegDeleteKeyW(HKEY_CURRENT_USER, &HSTRING::from(at));
            }
            at = &at[..at.rfind('\\').unwrap_or(0)];
        }
    }
}
fn empty(key: &str) -> bool {
    unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(key), None, KEY_READ, &mut k).is_err() {
            return false;
        }
        let (mut keys, mut values) = (1, 1);
        let r = RegQueryInfoKeyW(k, None, None, None, Some(&mut keys), None, None, Some(&mut values), None, None, None, None);
        let _ = RegCloseKey(k);
        r.is_ok() && keys == 0 && values == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Settings nobody else reads, gone when the test is over.
    struct Own(String);
    impl Own {
        fn new(name: &str) -> Own {
            Own(format!(r"Software\SmoothTest-{name}-{}\Classes", std::process::id()))
        }
        fn put(&self, key: &str, name: &str, value: &str) {
            util::reg_set_text(HKEY_CURRENT_USER, &format!("{}\\{key}", self.0), name, value).unwrap();
        }
        fn get(&self, key: &str, name: &str) -> Option<String> {
            util::reg_text(HKEY_CURRENT_USER, &format!("{}\\{key}", self.0), name)
        }
        fn keys(&self, key: &str) -> Vec<String> {
            util::reg_keys(HKEY_CURRENT_USER, &format!("{}\\{key}", self.0))
        }
    }
    impl Drop for Own {
        fn drop(&mut self) {
            let top = self.0.trim_end_matches(r"\Classes");
            util::reg_delete_tree(HKEY_CURRENT_USER, top);
            unsafe {
                let _ = RegDeleteKeyW(HKEY_CURRENT_USER, &HSTRING::from(top));
            }
        }
    }

    #[test]
    fn arke_goes_and_the_rest_stays() {
        for e in &EDITIONS {
            goes(&format!(r"C:\nowhere\{}", e.exe), e.class);
        }
    }
    fn goes(exe: &str, class: &str) {
        let o = Own::new("clear");
        let arke = format!("\"{exe}\"");
        for (k, args) in COMMANDS.iter().zip([r#""%1""#, r#""%1""#, r#"--new-window "%1""#, "--home"]) {
            o.put(k, "", &format!("{arke} {args}"));
            o.put(k, DIRECT, if k.starts_with("CLSID") { "" } else { class });
        }
        o.put(r"Folder\shell\Other\command", "", r#""C:\other.exe" "%1""#);
        assert_eq!(registered(&o.0).as_deref(), Some(exe));
        clear(&o.0);
        assert_eq!(registered(&o.0), None);
        assert_eq!(o.keys(r"Folder\shell"), ["Other"]);
        assert_eq!(o.get(r"Folder\shell\Other\command", "").as_deref(), Some(r#""C:\other.exe" "%1""#));
        assert!(o.keys("CLSID").is_empty());
    }
    #[test]
    fn what_another_program_wrote_is_left_alone() {
        let o = Own::new("other");
        o.put(COMMANDS[0], "", r#""C:\Files\files.exe" "%1""#);
        o.put(COMMANDS[0], DIRECT, "");
        o.put(COMMANDS[1], "", r#""C:\nowhere\arke.exe" "%1""#);
        o.put(COMMANDS[1], DIRECT, "{00000000-0000-0000-0000-000000000001}");
        clear(&o.0);
        assert_eq!(o.get(COMMANDS[0], "").as_deref(), Some(r#""C:\Files\files.exe" "%1""#));
        assert!(o.get(COMMANDS[0], DIRECT).is_some());
        // Somebody has changed this after Arke, so it stays, without Arke.
        assert!(o.get(COMMANDS[1], DIRECT).is_some() && o.get(COMMANDS[1], "").is_none());
    }

    #[test]
    fn a_window_is_asked_and_answers() {
        for (answer, yes) in [(r#"{"v":1,"ok":true}"#, true), (r#"{"v":1,"error":{"code":"not_found","message":""}}"#, false), ("", false)] {
            let (h, end) = crate::ask::tests::stand_in(MARK, answer, false);
            assert_eq!(accepts(h, &say::request(r"C:\a", Some("b"))), yes, "{answer}");
            end();
        }
    }
}
