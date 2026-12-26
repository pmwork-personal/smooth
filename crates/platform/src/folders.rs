//! Opening folders: in Arke, if it is there and answers, and in Explorer whatever happens.
//!
//! Arke can make itself the program Windows opens folders with. Then a plain start of Explorer may lead to Arke as well, and if
//! Arke is deleted, folders open nowhere. So Explorer has a way of its own here, and `mend` undoes what is left behind.
use crate::util;
use smooth_core::folders::{self as say, CLASS_ID, MARK};
use std::cell::RefCell;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// The settings of this account about what opens what.
const CLASSES: &str = r"Software\Classes";
/// Where Arke may stand in them: folders, and Win+E with the button of Explorer.
const COMMANDS: [&str; 4] =
    [r"Folder\shell\open\command", r"Folder\shell\explore\command", r"Folder\shell\opennewwindow\command", r"CLSID\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}\shell\opennewwindow\command"];
const DIRECT: &str = "DelegateExecute";
const THIS_PC: &str = "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}";
/// The entry of its installer.
const ENTRY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{3593FF9D-559F-4CAF-98F5-21A310C846D4}_is1";

/// How long somebody waits for a folder before Explorer shows it.
const ANSWER: u32 = 2000;
/// The same if Arke has to start first.
const START: u32 = 8000;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Arke {
    pub installed: bool,
    /// Windows opens folders with it.
    pub chosen: bool,
}
pub fn arke() -> Arke {
    Arke { installed: program().is_some(), chosen: registered(CLASSES).is_some() }
}

/// A folder, by its full path. Anything else is for `util::open`.
pub fn is(path: &str) -> bool {
    (path.contains(":\\") || path.starts_with(r"\\")) && Path::new(path).is_dir()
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
    util::run("explorer.exe", &format!("/select,\"{path}\""), false);
    mended
}
/// The Explorer of Windows, whoever else opens folders.
pub fn windows_explorer() {
    if !explorer(THIS_PC) {
        util::run("explorer.exe", "", false);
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
    match unsafe { FindWindowW(&HSTRING::from(say::WINDOW), None) } {
        Ok(h) => {
            let done = ask(h, &request).is_some_and(|r| say::accepted(&r));
            if done {
                crate::wins::activate(util::id(h));
            }
            done
        }
        // Not running, or without a window. It does the rest by itself.
        Err(_) => program().is_some_and(|exe| run(&exe, &["--api", &request], START)),
    }
}

/// Run it out of sight. `true` if it ended well, and in time.
fn run(exe: &Path, args: &[&str], time: u32) -> bool {
    let c = Command::new(exe).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).spawn();
    let Ok(mut c) = c else { return false };
    if unsafe { WaitForSingleObject(HANDLE(c.as_raw_handle()), time) } != WAIT_OBJECT_0 {
        // Or it would open the folder after all, next to Explorer.
        let _ = c.kill();
        return false;
    }
    c.wait().is_ok_and(|s| s.success())
}

thread_local!(static REPLY: RefCell<Option<Vec<u8>>> = const { RefCell::new(None) });

/// Send a request to a window. The answer comes as a message of its own, before the sending is over.
fn ask(to: HWND, request: &str) -> Option<Vec<u8>> {
    unsafe extern "system" fn hear(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        unsafe {
            if m == WM_COPYDATA && l.0 != 0 {
                let c = &*(l.0 as *const COPYDATASTRUCT);
                if c.dwData == MARK && !c.lpData.is_null() {
                    let b = std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize).to_vec();
                    REPLY.with(|r| r.replace(Some(b)));
                    return LRESULT(1);
                }
            }
            DefWindowProcW(h, m, w, l)
        }
    }
    unsafe {
        let class = w!("SmoothAsks");
        // From the second time on it is there already.
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(hear), lpszClassName: class, ..Default::default() });
        let me = CreateWindowExW(Default::default(), class, None, Default::default(), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None).ok()?;
        REPLY.with(|r| r.take());
        let c = COPYDATASTRUCT { dwData: MARK, cbData: request.len() as u32, lpData: request.as_ptr() as _ };
        SendMessageTimeoutW(to, WM_COPYDATA, WPARAM(me.0 as usize), LPARAM(&c as *const _ as isize), SMTO_ABORTIFHUNG, ANSWER, None);
        let _ = DestroyWindow(me);
        REPLY.with(|r| r.take())
    }
}

/// Where Arke is.
fn program() -> Option<PathBuf> {
    let installed = |root| util::reg_text(root, ENTRY, "InstallLocation").filter(|p| !p.is_empty()).map(|p| Path::new(&p).join("arke.exe"));
    [registered(CLASSES).map(PathBuf::from), installed(HKEY_CURRENT_USER), installed(HKEY_LOCAL_MACHINE)].into_iter().flatten().find(|p| p.is_file())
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
        run(&exe, &["--quit"], 15_000);
        run(&exe, &["--restore-explorer"], 15_000);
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
        if util::reg_text(HKEY_CURRENT_USER, &key, DIRECT).is_some_and(|v| v.is_empty() || v.eq_ignore_ascii_case(CLASS_ID)) {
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
        let o = Own::new("clear");
        let arke = r#""C:\nowhere\arke.exe""#;
        for (k, args) in COMMANDS.iter().zip([r#""%1""#, r#""%1""#, r#"--new-window "%1""#, "--home"]) {
            o.put(k, "", &format!("{arke} {args}"));
            o.put(k, DIRECT, if k.starts_with("CLSID") { "" } else { CLASS_ID });
        }
        o.put(r"Folder\shell\Other\command", "", r#""C:\other.exe" "%1""#);
        assert_eq!(registered(&o.0).as_deref(), Some(r"C:\nowhere\arke.exe"));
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

    /// A window that answers as Arke does.
    fn stand_in(answer: &'static str) -> (isize, std::thread::JoinHandle<()>) {
        static ANSWERS: std::sync::Mutex<Vec<(isize, &str)>> = std::sync::Mutex::new(vec![]);
        unsafe extern "system" fn hear(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            unsafe {
                if m == WM_COPYDATA {
                    let c = &*(l.0 as *const COPYDATASTRUCT);
                    let asked = std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize);
                    assert!(c.dwData == MARK && std::str::from_utf8(asked).unwrap().contains(r#""cmd":"open""#));
                    let a = ANSWERS.lock().unwrap().iter().find(|a| a.0 == util::id(h)).unwrap().1;
                    if !a.is_empty() {
                        let r = COPYDATASTRUCT { dwData: MARK, cbData: a.len() as u32, lpData: a.as_ptr() as _ };
                        SendMessageW(HWND(w.0 as _), WM_COPYDATA, Some(WPARAM(h.0 as usize)), Some(LPARAM(&r as *const _ as isize)));
                    }
                    return LRESULT(1);
                }
                if m == WM_CLOSE {
                    PostQuitMessage(0);
                }
                DefWindowProcW(h, m, w, l)
            }
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let t = std::thread::spawn(move || unsafe {
            let class = w!("SmoothTestArke");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(hear), lpszClassName: class, ..Default::default() });
            let h = CreateWindowExW(Default::default(), class, None, Default::default(), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None).unwrap();
            ANSWERS.lock().unwrap().push((util::id(h), answer));
            tx.send(util::id(h)).unwrap();
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).as_bool() {
                DispatchMessageW(&m);
            }
        });
        (rx.recv().unwrap(), t)
    }
    #[test]
    fn a_window_is_asked_and_answers() {
        for (answer, yes) in [(r#"{"v":1,"ok":true}"#, true), (r#"{"v":1,"error":{"code":"not_found","message":""}}"#, false), ("", false)] {
            let (h, t) = stand_in(answer);
            let r = ask(util::hwnd(h), &say::request(r"C:\a", Some("b")));
            assert_eq!(r.is_some_and(|r| say::accepted(&r)), yes, "{answer}");
            unsafe { PostMessageW(Some(util::hwnd(h)), WM_CLOSE, WPARAM(0), LPARAM(0)).unwrap() };
            t.join().unwrap();
        }
    }
    #[test]
    fn a_program_that_takes_too_long_is_not_waited_for() {
        let cmd = Path::new(r"C:\Windows\System32\cmd.exe");
        assert!(run(cmd, &["/c", "exit 0"], 10_000));
        assert!(!run(cmd, &["/c", "exit 1"], 10_000));
        let t = std::time::Instant::now();
        assert!(!run(Path::new(r"C:\Windows\System32\ping.exe"), &["-n", "20", "127.0.0.1"], 200));
        assert!(t.elapsed() < Duration::from_secs(5));
        assert!(!run(Path::new(r"C:\nowhere\arke.exe"), &[], 200));
    }
}
