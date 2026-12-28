//! Bringing Lens, our own version of Arke, onto this computer, and giving either the accent colour of ours. Both only when the user has asked for it.
use crate::{ask, folders, util, web};
use minisign_verify::{PublicKey, Signature};
use smooth_core::arke::{self as say, Setup};
use smooth_core::folders::{Edition, EDITIONS};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// How long its installer may take.
const INSTALLS: Duration = Duration::from_secs(180);
/// How long it may take to finish what it does with files, and end.
const ENDS: Duration = Duration::from_secs(15);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wrong {
    /// Nobody answered, or what came was not whole.
    Silence,
    /// It is not what was signed.
    Unsigned,
    /// Its installer did not do it.
    Refused,
}

/// Fetch the newest installer, make sure it is signed, and let it install Lens for this account. `part` hears from 0 to 1 how much
/// of it is here.
pub fn install(mut part: impl FnMut(f32)) -> std::result::Result<(), Wrong> {
    if say::KEY.is_empty() {
        return Err(Wrong::Silence);
    }
    let setup = web::get(say::NEWEST).ok().and_then(|t| say::newest(&t)).ok_or(Wrong::Silence)?;
    let signature = web::get(&setup.signature).map_err(|_| Wrong::Silence)?;
    let bytes = web::fetch(&setup.url, say::LARGEST as usize, |n| part((n as f32 / setup.size as f32).min(1.0))).map_err(|_| Wrong::Silence)?;
    if bytes.len() as u64 != setup.size {
        return Err(Wrong::Silence);
    }
    if !signed(&bytes, &signature, &setup, say::KEY) {
        return Err(Wrong::Unsigned);
    }
    // In a folder that nobody but this account may write to, under a name nobody knows before.
    let dir = util::data_dir().join(format!("lens-{:x}", util::started(std::process::id()) ^ util::now() as u64));
    let file = dir.join(&setup.file);
    let ready = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&file, &bytes));
    // What will run is what was checked.
    let same = ready.is_ok() && std::fs::read(&file).is_ok_and(|b| b == bytes);
    let done = same && ask::program(&file, &["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/CURRENTUSER"], INSTALLS).is_some();
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_dir(&dir);
    if done && folders::arke().lens {
        Ok(())
    } else {
        Err(Wrong::Refused)
    }
}
fn signed(bytes: &[u8], signature: &str, setup: &Setup, key: &str) -> bool {
    let (Ok(key), Ok(s)) = (PublicKey::from_base64(key), Signature::decode(signature)) else { return false };
    // The words beside it are only worth something once the signature is.
    key.verify(bytes, &s, false).is_ok() && say::meant(s.trusted_comment(), setup)
}

/// The settings of Arke for this account.
fn settings() -> Option<PathBuf> {
    let which = folders::program().and_then(|p| Edition::of(&p.to_string_lossy())).unwrap_or(&EDITIONS[1]);
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join(which.data).join("settings.json"))
}
/// What came of giving it a colour.
#[derive(Clone, Debug, PartialEq)]
pub enum Colour {
    /// It has it already, or there is no Arke that has ever run.
    Nothing,
    /// One of its windows is open. Nobody closes that.
    Later,
    /// Done. This was its own before.
    Changed(String),
}
/// Give Arke this accent colour. It reads its settings only when it starts, so without a window it ends for a moment and comes back.
pub fn colour(accent: &str) -> Colour {
    let (Some(exe), Some(file)) = (folders::program(), settings()) else { return Colour::Nothing };
    let read = || std::fs::read_to_string(&file).ok().and_then(|t| say::with_accent(&t, accent));
    if read().is_none() {
        return Colour::Nothing;
    }
    if ask::window(smooth_core::folders::WINDOW).is_some() {
        return Colour::Later;
    }
    let ran = runs(&exe);
    if ran {
        // It writes down what is still to be written, and finishes what it does with files.
        ask::program(&exe, &["--quit"], ENDS);
        let since = Instant::now();
        while runs(&exe) {
            if since.elapsed() > Duration::from_secs(4) {
                return Colour::Later;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    // Only now, or what it has just written would be lost.
    let was = read().and_then(|(text, was)| write(&file, &text).ok().map(|_| was));
    if ran {
        let _ = std::process::Command::new(&exe).arg("--background").spawn();
    }
    was.map_or(Colour::Nothing, Colour::Changed)
}
/// What is behind the surfaces of Arke.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// The material of Windows it has chosen.
    pub backdrop: i32,
    pub dark: bool,
}
/// `None` if its windows let nothing through.
pub fn look() -> Option<Look> {
    let text = std::fs::read_to_string(settings()?).ok()?;
    say::look(&text, util::system_look().dark).map(|(backdrop, dark)| Look { backdrop, dark })
}
/// The same for one of its windows. Our own version of Arke has written it there; for any other it is `all`.
pub fn look_of(h: HWND, all: Option<Look>) -> Option<Look> {
    match say::told(unsafe { GetPropW(h, SEES) }.0 as usize) {
        Some(own) => own.map(|(backdrop, dark)| Look { backdrop, dark }),
        None => all,
    }
}
/// It is one of our own version of Arke, which listens to `say_to`.
pub fn ours(h: HWND) -> bool {
    say::told(unsafe { GetPropW(h, SEES) }.0 as usize).is_some()
}
const SEES: PCWSTR = w!("ArkeSeeThrough");
const GLASS: PCWSTR = w!("SmoothGlass");
const ACCENT: PCWSTR = w!("SmoothAccent");
/// Tell our own version of Arke whether our glass is behind this window, and the accent colour it is to have (`0xRRGGBB`) instead of its own.
pub fn say_to(h: HWND, glass: bool, accent: Option<u32>) {
    let write = |name: PCWSTR, v: Option<usize>| unsafe {
        match v {
            Some(v) => drop(SetPropW(h, name, Some(HANDLE(v as _)))),
            None => drop(RemovePropW(h, name)),
        }
    };
    write(GLASS, glass.then_some(1));
    write(ACCENT, accent.map(|c| 0x100_0000 | c as usize));
    // With this Windows says that there is another accent colour, and Arke paints itself anew.
    let what: Vec<u16> = "ImmersiveColorSet\0".encode_utf16().collect();
    unsafe {
        SendMessageTimeoutW(h, WM_SETTINGCHANGE, WPARAM(0), LPARAM(what.as_ptr() as isize), SMTO_ABORTIFHUNG, 250, None);
    }
}
/// Every window of Arke there is.
fn windows() -> Vec<HWND> {
    let (mut all, mut h) = (vec![], HWND::default());
    while let Ok(next) = unsafe { FindWindowExW(None, Some(h).filter(|h| !h.is_invalid()), &HSTRING::from(smooth_core::folders::WINDOW), None) } {
        h = next;
        all.push(h);
    }
    all
}
/// Something shines through its windows, or would if one were open.
pub fn shines() -> bool {
    let all = look();
    all.is_some() || windows().into_iter().any(|h| look_of(h, None).is_some())
}
/// No material at all.
pub const NOTHING: i32 = DWMSBT_NONE.0;
pub fn backdrop(h: HWND) -> Option<i32> {
    let mut v = 0;
    unsafe { DwmGetWindowAttribute(h, DWMWA_SYSTEMBACKDROP_TYPE, &mut v as *mut _ as _, 4).ok().map(|_| v) }
}
pub fn set_backdrop(h: HWND, kind: i32) {
    unsafe {
        let _ = DwmSetWindowAttribute(h, DWMWA_SYSTEMBACKDROP_TYPE, &kind as *const _ as _, 4);
    }
}
/// Give its windows back what we have taken from behind them.
pub fn own_backdrop() {
    let all = look();
    for h in windows() {
        if let (Some(NOTHING), Some(l)) = (backdrop(h), look_of(h, all)) {
            set_backdrop(h, l.backdrop);
        }
        if !unsafe { GetPropW(h, GLASS) }.is_invalid() {
            say_to(h, false, None);
        }
    }
}
/// Windows has put it into a part of the screen.
pub fn snapped(h: HWND) -> bool {
    type Ask = unsafe extern "system" fn(HWND) -> BOOL;
    static ASK: std::sync::OnceLock<Option<Ask>> = std::sync::OnceLock::new();
    // Not in the libraries of older kits.
    let ask = ASK.get_or_init(|| unsafe { GetProcAddress(GetModuleHandleW(w!("user32.dll")).ok()?, s!("IsWindowArranged")).map(|f| std::mem::transmute(f)) });
    ask.is_some_and(|f| unsafe { f(h).as_bool() })
}
/// All of it or nothing: whoever reads it meanwhile gets the old one.
fn write(file: &Path, text: &str) -> std::io::Result<()> {
    let new = file.with_extension("json.smooth");
    std::fs::write(&new, text)?;
    std::fs::rename(&new, file).inspect_err(|_| drop(std::fs::remove_file(&new)))
}
/// Is this program running?
fn runs(exe: &Path) -> bool {
    let path = exe.to_string_lossy().to_lowercase();
    let name = Path::new(&path).file_name().unwrap_or_default().to_string_lossy().into_owned();
    util::processes().into_iter().any(|p| p.2 == name && util::process_path(p.0).is_some_and(|x| x.to_lowercase() == path))
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The example of minisign-verify: a key, and what it has signed.
    const KEY: &str = "RWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3";
    const SIGNATURE: &str = "untrusted comment: signature from minisign secret key\nRUQf6LRCGA9i559r3g7V1qNyJDApGip8MfqcadIgT9CuhV3EMhHoN1mGTkUidF/z7SrlQgXdy8ofjb7bNJJylDOocrCo8KLzZwo=\ntrusted comment: timestamp:1633700835\tfile:test\tprehashed\nwLMDjy9FLAuxZ3q4NlEvkgtyhrr0gtTu6KC4KBJdITbbOeAi1zBIYo0v4iTgt8jJpIidRJnp94ABQkJAgAooBQ==";
    #[test]
    fn only_what_is_signed_is_taken() {
        let key = PublicKey::from_base64(KEY).unwrap();
        let s = Signature::decode(SIGNATURE).unwrap();
        assert!(key.verify(b"test", &s, false).is_ok() && key.verify(b"tesT", &s, false).is_err());
        let setup = |file: &str| Setup { version: "1".into(), file: file.into(), url: String::new(), signature: String::new(), size: 4 };
        // Signed, but it does not say for which version.
        assert!(!signed(b"test", SIGNATURE, &setup("test"), KEY));
        // By somebody else, or not at all.
        assert!(!signed(b"test", SIGNATURE, &setup("test"), say::KEY) && !signed(b"test", "", &setup("test"), KEY));
        assert!(say::KEY.is_empty() || PublicKey::from_base64(say::KEY).is_ok());
    }
    #[test]
    fn settings_are_written_whole() {
        let f = std::env::temp_dir().join(format!("smooth-arke-{}.json", std::process::id()));
        std::fs::write(&f, "{\"accent\":\"arke\"}").unwrap();
        write(&f, "{}").unwrap();
        assert_eq!((std::fs::read_to_string(&f).unwrap().as_str(), f.with_extension("json.smooth").exists()), ("{}", false));
        std::fs::remove_file(&f).unwrap();
        // This one runs, and that one does not.
        assert!(runs(&std::env::current_exe().unwrap()) && !runs(Path::new(r"C:\nowhere\arke.exe")));
    }
    /// What its page says now, without fetching the installer.
    #[test]
    #[ignore = "asks GitHub"]
    fn what_is_published_is_understood() {
        let setup = say::newest(&web::get(say::NEWEST).unwrap()).unwrap();
        let s = Signature::decode(&web::get(&setup.signature).unwrap()).unwrap();
        println!("{} {} {}: {}", setup.version, setup.file, setup.size, s.trusted_comment());
        assert!(say::meant(s.trusted_comment(), &setup));
    }
    #[test]
    #[ignore = "fetches the installer, 21 MB, and keeps nothing of it"]
    fn the_published_installer_is_signed() {
        let setup = say::newest(&web::get(say::NEWEST).unwrap()).unwrap();
        let bytes = web::fetch(&setup.url, say::LARGEST as usize, |_| {}).unwrap();
        assert!(bytes.len() as u64 == setup.size && signed(&bytes, &web::get(&setup.signature).unwrap(), &setup, say::KEY));
    }
    /// In memory only.
    #[test]
    #[ignore = "reads the settings of an Arke on this computer"]
    fn one_line_of_real_settings_changes() {
        let was = std::fs::read_to_string(settings().unwrap()).unwrap();
        let (now, _) = say::with_accent(&was, "#010203").unwrap();
        let (a, b): (Vec<&str>, Vec<&str>) = (was.trim_end().lines().collect(), now.trim_end().lines().collect());
        let other = a.iter().zip(&b).filter(|(a, b)| a != b).count();
        println!("{} lines and {}, {other} of them different", a.len(), b.len());
        assert!(a.len() == b.len() && other == 1);
    }
}
