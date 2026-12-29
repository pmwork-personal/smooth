//! The icons of the tray, kept from one run to the next. Programs are asked to send theirs again when the shell starts, but some never do:
//! they do not listen, or run as administrator and are not reached. Those come back from here, if it is still the same program. And if it is
//! another run of it, this still tells how it wants to be called.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub hwnd: i64,
    pub uid: u32,
    /// In hex, because numbers this long do not survive every reader.
    pub guid: String,
    pub key: String,
    /// The class of its window.
    pub class: String,
    /// It was in the tray when this was written; otherwise only some time before.
    pub there: bool,
    pub tip: String,
    pub plain_tip: bool,
    pub hidden: bool,
    pub callback: u32,
    pub version: u32,
    /// Its program and when that was started, or zero if nobody may know. Windows gives numbers of programs and windows out again.
    pub pid: u32,
    pub born: u64,
    pub w: u32,
    pub h: u32,
    /// Blue, green, red, opacity, in hex.
    pub pixels: String,
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}
pub fn bytes(s: &str) -> Option<Vec<u8>> {
    let one = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
    let (pairs, rest) = s.as_bytes().as_chunks::<2>();
    rest.is_empty().then_some(())?;
    pairs.iter().map(|p| Some(one(p[0])? << 4 | one(p[1])?)).collect()
}
impl Kept {
    pub fn picture(&self) -> Option<Vec<u8>> {
        bytes(&self.pixels).filter(|b| !b.is_empty() && b.len() == self.w as usize * self.h as usize * 4)
    }
}
/// More than anybody has; the ones that were not seen for longest go.
const MOST: usize = 150;
/// What is there now, and behind it what was there before and is not any more.
pub fn merge(now: Vec<Kept>, before: &[Kept]) -> Vec<Kept> {
    let gone = before.iter().filter(|b| !now.iter().any(|n| n.key == b.key)).map(|b| Kept { there: false, ..b.clone() }).collect::<Vec<_>>();
    let mut all = now;
    all.extend(gone);
    all.truncate(MOST);
    all
}
/// The same kind of window? Some programs end the names of theirs with something that is new in every run.
pub fn alike(a: &str, b: &str) -> bool {
    let stem = |s: &str| s.split(['[', ';']).next().unwrap_or("").split(".app.").next().unwrap_or("").trim_end_matches(|c: char| c.is_ascii_digit() || "-_{}".contains(c)).to_lowercase();
    !a.is_empty() && (a == b || !stem(a).is_empty() && stem(a) == stem(b))
}
/// What the icon of a program wants to be told, for those that run as a service, were there first and never send it again: the message, and the
/// version of its kind. Only what was seen from the program itself belongs here.
pub fn by_heart(file: &str, class: &str, uid: u32) -> Option<(u32, u32)> {
    // The NVIDIA settings. Which of its two services has the icon depends on the driver; Windows lists it for both
    // under the same number, but the message was seen from the first only.
    let nvidia = ["nvcontainer.exe", "nvdisplay.container.exe"].contains(&file) && class == "NotificationIconWindowClass" && uid == 1051;
    nvidia.then_some((0xB00, 3))
}
pub fn all(text: &str) -> Vec<Kept> {
    serde_json::from_str(text).unwrap_or_default()
}
pub fn write(all: &[Kept]) -> String {
    serde_json::to_string(all).unwrap_or_default()
}
/// Those that were there and whose program still runs. `now`: what the window with this number belongs to, and when that was started; `None` if there is none.
pub fn still(all: &[Kept], now: impl Fn(i64) -> Option<(u32, u64)>) -> Vec<Kept> {
    all.iter().filter(|k| k.there && k.pid != 0 && now(k.hwnd) == Some((k.pid, k.born))).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_what_is_still_the_same_comes_back() {
        let one = |hwnd, pid, born| Kept { hwnd, pid, born, there: true, tip: "Zażółć".into(), w: 1, h: 1, pixels: "01fe8000".into(), ..Default::default() };
        let all = [one(-256, 7, 100), one(20, 8, 100), one(30, 9, 0), one(40, 0, 0), one(50, 10, 5)];
        let now = |h| match h {
            -256 => Some((7, 100)),
            // The same numbers, but another program by now; one nobody may ask about; one that nobody knew.
            20 => Some((8, 999)),
            30 => Some((9, 0)),
            40 => Some((0, 0)),
            _ => None,
        };
        let back = still(&super::all(&write(&all)), now);
        assert_eq!(back, [all[0].clone(), all[2].clone()]);
        assert_eq!(back[0].picture(), Some(vec![1, 254, 128, 0]));
        // It had taken its icon back itself.
        assert!(still(&[Kept { there: false, ..all[0].clone() }], now).is_empty());
    }
    #[test]
    fn who_was_here_is_remembered() {
        let k = |key: &str, callback| Kept { key: key.into(), callback, there: true, ..Default::default() };
        let all = merge(vec![k("b", 2), k("c", 3)], &[k("a", 1), k("b", 9)]);
        assert_eq!(all.iter().map(|k| (k.key.as_str(), k.callback, k.there)).collect::<Vec<_>>(), [("b", 2, true), ("c", 3, true), ("a", 1, false)]);
        let many: Vec<Kept> = (0..400).map(|i| k(&i.to_string(), 1)).collect();
        assert_eq!((merge(vec![k("new", 1)], &many).len(), merge(vec![k("new", 1)], &many)[0].key.as_str()), (MOST, "new"));
    }
    #[test]
    fn windows_that_are_named_anew_in_every_run() {
        assert!(alike("Tray", "Tray") && alike("HwndWrapper[A;;1f-2]", "HwndWrapper[A;;9c-7]"));
        assert!(alike("WindowsForms10.Window.8.app.0.141b42a_r6_ad1", "WindowsForms10.Window.8.app.0.2bf8098_r7_ad1") && alike("Chrome_WidgetWin_0", "Chrome_WidgetWin_1"));
        assert!(!alike("Tray", "Main") && !alike("", "") && !alike("123", "456"));
    }
    #[test]
    fn only_the_icon_of_nvidia_is_known_by_heart() {
        let class = "NotificationIconWindowClass";
        assert_eq!(by_heart("nvcontainer.exe", class, 1051), Some((0xB00, 3)));
        assert_eq!(by_heart("nvdisplay.container.exe", class, 1051), Some((0xB00, 3)));
        assert!(by_heart("other.exe", class, 1051).is_none() && by_heart("nvcontainer.exe", "Tray", 1051).is_none() && by_heart("nvcontainer.exe", class, 1).is_none());
    }
    #[test]
    fn a_spoilt_file_is_no_icons() {
        assert!(all("").is_empty() && all("[{\"hwnd\":").is_empty() && all("{}").is_empty());
        let odd = Kept { w: 2, h: 2, pixels: "0102".into(), ..Default::default() };
        assert_eq!((odd.picture(), bytes("0g"), bytes("012"), bytes("0aFF")), (None, None, None, Some(vec![10, 255])));
    }
}
