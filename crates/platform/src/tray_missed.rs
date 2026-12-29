//! Icons that Explorer has and we do not. A program that was there first sent its icon to Explorer, and some never send it again. Windows writes down
//! every program that ever had one (`NotifyIconSettings`), and says of a window whether it has an icon now (`Shell_NotifyIconGetRect`). Both
//! together find what is missing. Nobody says what the program wants to be told on a click; that is known only from an earlier time.
use crate::image::{self, Pixels};
use crate::util::{hwnd, id, reg_bytes, reg_keys, reg_text, reg_u32};
use std::collections::HashMap;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub struct Found {
    /// The window of the icon. One that goes by a GUID does not tell, so there it is any of the program.
    pub hwnd: isize,
    /// All windows of the program.
    pub windows: Vec<isize>,
    /// The name of the program's file, in small letters.
    pub file: String,
    pub uid: u32,
    pub guid: u128,
    pub tip: String,
    pub image: Option<Pixels>,
}

/// A GUID as text, in the order of bytes in which it is sent.
pub fn guid(s: &str) -> Option<u128> {
    let hex: String = s.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    let n = u128::from_str_radix(&hex, 16).ok().filter(|_| hex.len() == 32)?;
    let g = GUID::from_u128(n);
    let mut b = [0u8; 16];
    b[..4].copy_from_slice(&g.data1.to_le_bytes());
    b[4..6].copy_from_slice(&g.data2.to_le_bytes());
    b[6..8].copy_from_slice(&g.data3.to_le_bytes());
    b[8..].copy_from_slice(&g.data4);
    Some(u128::from_le_bytes(b))
}
fn sent(g: u128) -> GUID {
    let b = g.to_le_bytes();
    let n = |a: usize| u16::from_le_bytes([b[a], b[a + 1]]);
    GUID { data1: u32::from_le_bytes([b[0], b[1], b[2], b[3]]), data2: n(4), data3: n(6), data4: b[8..].try_into().unwrap() }
}
fn has_icon(w: isize, uid: u32, g: u128) -> bool {
    let i = NOTIFYICONIDENTIFIER { cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32, hWnd: hwnd(w), uID: uid, guidItem: sent(g) };
    unsafe { Shell_NotifyIconGetRect(&i) }.is_ok()
}
/// The windows of each program, those that only hear messages included.
fn windows() -> HashMap<u32, Vec<isize>> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        unsafe { (*(l.0 as *mut Vec<isize>)).push(id(h)) };
        BOOL(1)
    }
    let mut all: Vec<isize> = vec![];
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut all as *mut _ as isize));
        let mut last = None;
        while let Ok(h) = FindWindowExW(Some(HWND_MESSAGE), last, None, None) {
            all.push(id(h));
            last = Some(h);
        }
    }
    let mut out = HashMap::<u32, Vec<isize>>::new();
    for w in all {
        out.entry(crate::wins::pid(hwnd(w))).or_default().push(w);
    }
    out
}
/// The programs that run, by the name of their file. It is known of all of them, also of those that let nobody look at them.
fn programs() -> HashMap<String, Vec<u32>> {
    let mut out = HashMap::<String, Vec<u32>>::new();
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(s, &mut e).is_ok();
        while more {
            out.entry(crate::util::text(&e.szExeFile).to_lowercase()).or_default().push(e.th32ProcessID);
            more = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
    }
    out
}

const LIST: &str = r"Control Panel\NotifyIconSettings";
/// Everything that has an icon at Explorer. Asks about each window of the programs in question, a thousand times in a fifth of a second, so
/// not on a thread that somebody waits for.
pub fn search() -> Vec<Found> {
    let (windows, programs) = (windows(), programs());
    let mut out: Vec<Found> = vec![];
    for k in reg_keys(HKEY_CURRENT_USER, LIST) {
        let at = format!("{LIST}\\{k}");
        let path = reg_text(HKEY_CURRENT_USER, &at, "ExecutablePath").unwrap_or_default().to_lowercase();
        let file = path.rsplit('\\').next().unwrap_or("");
        // The icons of Windows itself have their own place.
        if file.is_empty() || file == "explorer.exe" {
            continue;
        }
        let uid = reg_u32(HKEY_CURRENT_USER, &at, "UID").unwrap_or(0);
        let g = reg_text(HKEY_CURRENT_USER, &at, "IconGuid").and_then(|g| guid(&g)).unwrap_or(0);
        for pid in programs.get(file).into_iter().flatten() {
            let Some(own) = windows.get(pid) else { continue };
            // With a GUID the window does not matter: one answers for all.
            let some = if g != 0 { &own[..1] } else { &own[..] };
            for w in some.iter().filter(|w| has_icon(**w, uid, g)) {
                if out.iter().any(|f| if g != 0 { f.guid == g } else { (f.hwnd, f.uid) == (*w, uid) }) {
                    continue;
                }
                let image = reg_bytes(HKEY_CURRENT_USER, &at, "IconSnapshot").and_then(|b| image::decode(&b, 64).ok());
                out.push(Found { hwnd: *w, windows: own.clone(), file: file.to_string(), uid, guid: g, tip: reg_text(HKEY_CURRENT_USER, &at, "InitialTooltip").unwrap_or_default(), image });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_guid_is_the_same_as_text_and_as_sent() {
        let g = guid("{7820AE74-23E3-4229-82C1-E41CB67D5B9C}").unwrap();
        // As Windows' own icons are told apart, by the first four bytes.
        assert_eq!(g as u32, 0x7820_AE74);
        assert_eq!(sent(g), GUID::from_u128(0x7820AE74_23E3_4229_82C1_E41CB67D5B9C));
        assert_eq!((guid(""), guid("{7820AE74}")), (None, None));
    }
}
