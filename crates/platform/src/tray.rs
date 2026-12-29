//! Notification-area icons. Programs send them to whatever window is called `Shell_TrayWnd`;
//! this one stands in front of Explorer's, keeps a copy, and passes every message on.
use crate::image::{self, Pixels};
use crate::tray_missed::Found;
use crate::util::{hwnd, id, text};
use crate::Post;
use smooth_core::tray_kept::{self, Kept};
use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicIsize, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromRect, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Icon {
    pub hwnd: isize,
    pub uid: u32,
    guid: u128,
    /// Window handles, list positions and tooltips can all change during a session.
    pub pin_key: String,
    pub tip: String,
    pub image: Option<std::sync::Arc<Pixels>>,
    pub hidden: bool,
    callback: u32,
    version: u32,
    /// It wants the ordinary label, although it could show something of its own.
    plain_tip: bool,
    /// Nobody knows what it wants to be told, so a click opens this program instead.
    opens: String,
}

impl Icon {
    /// Does it get to show something of its own when it is pointed at? Whether it does is up to its program.
    pub fn own_popup(&self) -> bool {
        self.version >= 4 && !self.plain_tip && self.callback != 0
    }
    pub fn available(&self) -> bool {
        !self.hidden && !self.of_windows() && self.image.is_some()
    }

    /// Volume, network, battery and notifications, which Windows itself puts there.
    pub fn of_windows(&self) -> bool {
        (0x7820_AE73..=0x7820_AE76).contains(&(self.guid as u32))
    }

    fn matches(&self, guid: u128, hwnd: isize, uid: u32) -> bool {
        if guid != 0 {
            self.guid == guid
        } else {
            self.hwnd == hwnd && self.uid == uid
        }
    }
}

fn pin_key(r: &Request, by_guid: bool) -> String {
    key_of(if by_guid { r.guid } else { 0 }, r.hwnd, r.uid)
}
fn key_of(guid: u128, w: isize, uid: u32) -> String {
    if guid != 0 {
        return format!("guid:{guid:032x}");
    }
    if let Some(path) = crate::util::process_path(window_pid(w)) {
        return format!("app:{}:{uid}", crate::util::file_stem(&path).to_lowercase());
    }
    // A higher-integrity process may not allow a query for its executable.
    format!("class:{}:{uid}", class(w))
}
fn class(w: isize) -> String {
    let mut name = [0u16; 256];
    let len = unsafe { GetClassNameW(hwnd(w), &mut name) };
    String::from_utf16_lossy(&name[..len as usize])
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Icons(Vec<Icon>),
    /// An old-style balloon: icon owner, title, text.
    Balloon {
        hwnd: isize,
        title: String,
        body: String,
    },
}

/// One request to add, change or remove an icon, as it travels between processes.
#[derive(Debug, PartialEq)]
struct Request {
    what: u32,
    hwnd: isize,
    uid: u32,
    flags: u32,
    callback: u32,
    hicon: isize,
    tip: String,
    state: u32,
    mask: u32,
    info: String,
    version: u32,
    title: String,
    guid: u128,
}
fn parse(b: &[u8]) -> Option<Request> {
    let u = |at: usize| b.get(at..at + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()));
    let s = |at: usize, n: usize| b.get(at..at + n * 2).map(|x| text(&x.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect::<Vec<_>>())).unwrap_or_default();
    if u(0)? != 0x3475_3423 {
        return None;
    }
    const N: usize = 8;
    Some(Request {
        what: u(4)?,
        // Handles travel as 32 bits and are sign-extended.
        hwnd: u(N + 4)? as i32 as isize,
        uid: u(N + 8)?,
        flags: u(N + 12)?,
        callback: u(N + 16)?,
        hicon: u(N + 20)? as i32 as isize,
        tip: s(N + 24, 128),
        state: u(N + 280).unwrap_or(0),
        mask: u(N + 284).unwrap_or(0),
        info: s(N + 288, 256),
        version: u(N + 800).unwrap_or(0),
        title: s(N + 804, 64),
        guid: b.get(N + 936..N + 952).map_or(0, |x| u128::from_le_bytes(x.try_into().unwrap())),
    })
}

/// The icon clicked last and its place on screen.
struct Clicked {
    hwnd: isize,
    uid: u32,
    guid: u128,
    place: RECT,
}
static CLICKED: Mutex<Option<Clicked>> = Mutex::new(None);

/// A program asks where its icon is (`Shell_NotifyIconGetRect`), often to put a menu there. It asks
/// twice, for the corner and for the size. Explorer would name a place on its hidden taskbar.
/// Only the icon clicked last is known. Questions about others still go to Explorer.
fn whereabouts(b: &[u8], clicked: &Clicked) -> Option<isize> {
    let u = |at: usize| b.get(at..at + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()));
    if u(0)? != 0x3475_3423 {
        return None;
    }
    let guid = u128::from_le_bytes(b.get(24..40)?.try_into().unwrap());
    let same = if guid != 0 { guid == clicked.guid } else { (u(16)? as i32 as isize, u(20)?) == (clicked.hwnd, clicked.uid) };
    let (x, y) = match u(4)? {
        1 => (clicked.place.left, clicked.place.top),
        2 => (clicked.place.right - clicked.place.left, clicked.place.bottom - clicked.place.top),
        _ => return None,
    };
    same.then_some(((y as i16 as i32) << 16 | x as u16 as i32) as isize)
}

const ADD: u32 = 0;
const MODIFY: u32 = 1;
const DELETE: u32 = 2;
const SETVERSION: u32 = 4;

/// Apply a request. Returns whether the list changed, or `None` if there was no such icon.
fn apply(list: &mut Vec<Icon>, r: &Request, image: impl Fn(isize) -> Option<Pixels>, removed: impl FnOnce(Icon)) -> Option<bool> {
    let by_guid = r.flags & NIF_GUID.0 != 0 && r.guid != 0;
    let guid = if by_guid { r.guid } else { 0 };
    let at = list.iter().position(|i| i.matches(guid, r.hwnd, r.uid));
    match r.what {
        DELETE => at.map(|i| {
            removed(list.remove(i));
            true
        }),
        SETVERSION => at.map(|i| {
            list[i].version = r.version;
            false
        }),
        ADD | MODIFY => {
            // Told that it is gone, a program may send all of it again. If this is all of it, that is not needed.
            let whole = r.flags & (NIF_MESSAGE | NIF_ICON).0 == (NIF_MESSAGE | NIF_ICON).0;
            if r.what == MODIFY && at.is_none() && !whole {
                return None;
            }
            let i = at.unwrap_or_else(|| {
                list.push(Icon { hwnd: r.hwnd, uid: r.uid, guid, pin_key: pin_key(r, by_guid), ..Default::default() });
                list.len() - 1
            });
            let before = list[i].clone();
            let o = &mut list[i];
            // A program that names its icon by GUID may leave its window out of later requests.
            // Keep the one we know, or the icon is taken for dead and removed.
            if r.hwnd != 0 {
                (o.hwnd, o.uid) = (r.hwnd, r.uid);
            }
            if r.flags & NIF_MESSAGE.0 != 0 {
                o.callback = r.callback;
                o.opens.clear();
            }
            if r.flags & NIF_TIP.0 != 0 {
                o.tip = r.tip.clone();
                o.plain_tip = r.flags & NIF_SHOWTIP.0 != 0;
            }
            if r.flags & NIF_ICON.0 != 0 {
                if let Some(p) = image(r.hicon) {
                    if o.image.as_deref() != Some(&p) {
                        o.image = Some(p.into());
                    }
                }
            }
            if r.flags & NIF_STATE.0 != 0 && r.mask & NIS_HIDDEN.0 != 0 {
                o.hidden = r.state & NIS_HIDDEN.0 != 0;
            }
            Some(before != list[i] || at.is_none())
        }
        _ => Some(false),
    }
}

/// On TaskbarCreated some programs (e.g. Proton VPN) delete their icon before adding it
/// again. The delete can come to us and the add go to Explorer's new window.
#[derive(Default)]
struct Restart {
    bar: isize,
    wait: u8,
    removed: Vec<Removed>,
}
struct Removed {
    guid: u128,
    hwnd: isize,
    uid: u32,
    pid: u32,
}
impl Restart {
    fn remember(&mut self, i: &Icon, owner: impl Fn(isize) -> u32) {
        // A delete can precede the first tick of a restart. Ignore ordinary deletes
        // while the taskbar from the last tick is still alive.
        if !i.available() || (self.wait == 0 && owner(self.bar) != 0) {
            return;
        }
        let pid = owner(i.hwnd);
        if pid != 0 && pid != std::process::id() {
            self.removed.push(Removed { guid: i.guid, hwnd: i.hwnd, uid: i.uid, pid });
        }
    }

    /// Once the new taskbar has settled, ask only owners whose icons never came back.
    fn tick(&mut self, bar: isize, in_front: bool, icons: &[Icon], pid: impl Fn(isize) -> u32) -> Vec<isize> {
        if bar != self.bar {
            self.bar = bar;
            self.wait = 2;
            return vec![];
        }
        if self.wait == 0 {
            self.removed.clear();
            return vec![];
        }
        self.wait -= 1;
        if self.wait > 0 {
            return vec![];
        }
        let mut ask = vec![];
        for r in self.removed.drain(..) {
            if bar == 0 || !in_front || icons.iter().any(|i| i.matches(r.guid, r.hwnd, r.uid)) {
                continue;
            }
            if !ask.contains(&r.hwnd) && pid(r.hwnd) == r.pid {
                ask.push(r.hwnd);
            }
        }
        ask
    }
}

/// While Explorer's window is in front, icons go there and never reach us. Afterwards the programs without an
/// icon here are asked again. Those that have one are left alone: they would take it away and add it again.
fn without_icon(windows: impl IntoIterator<Item = isize>, icons: &[Icon], pid: impl Fn(isize) -> u32) -> Vec<isize> {
    let known: Vec<u32> = icons.iter().map(|i| pid(i.hwnd)).chain([std::process::id()]).collect();
    windows.into_iter().filter(|w| !known.contains(&pid(*w))).collect()
}

struct Host {
    icons: Vec<Icon>,
    post: Post<Event>,
    restart: Restart,
    /// What was last written down, without pictures and labels: those change all the time.
    kept: Vec<(isize, u32, u128, u32, u32, bool)>,
    /// Every icon there was, now or before.
    known: Vec<Kept>,
    /// How often the clock has ticked, and which icons were asked for by themselves.
    ticks: u32,
    asked: Vec<String>,
}
impl Host {
    fn marks(&self) -> Vec<(isize, u32, u128, u32, u32, bool)> {
        self.icons.iter().map(|i| (i.hwnd, i.uid, i.guid, i.callback, i.version, i.hidden)).collect()
    }
    /// Write them down for the next run. `last`: this one ends, so the pictures as they are now as well.
    fn keep(&mut self, last: bool) {
        let marks = self.marks();
        if last || marks != self.kept {
            self.kept = marks;
            let now: Vec<Kept> = self.icons.iter().filter(|i| i.image.is_some() && i.callback != 0).map(kept).collect();
            self.known = tray_kept::merge(now, &self.known);
            // Next to the old one and then in its place, so there is always a whole one.
            let (file, new) = (kept_file(), kept_file().with_extension("new"));
            let _ = std::fs::write(&new, tray_kept::write(&self.known)).and_then(|_| std::fs::rename(&new, &file));
        }
    }
}
/// Explorer has icons that never came to us. Their programs are asked once more, this time each window by itself, as those that only hear
/// messages do not hear what is said to all. Whoever still says nothing by the next time gets the icon back from what is known.
/// Returns the windows to ask, and whether there is a new icon.
fn take_in(host: &mut Host, found: Vec<Found>) -> (Vec<isize>, bool) {
    let (mut ask, before) = (vec![], host.icons.len());
    for f in found {
        if host.icons.iter().any(|i| i.matches(f.guid, f.hwnd, f.uid)) {
            continue;
        }
        // Not by its window: one with a GUID is found by another one every time.
        let key = key_of(f.guid, f.hwnd, f.uid);
        if !host.asked.contains(&key) {
            host.asked.push(key);
            ask.extend(if f.guid != 0 { f.windows } else { vec![f.hwnd] });
            continue;
        }
        let known = host.known.iter().find(|k| k.key == key);
        // By its GUID an icon is found, but not the window that wants to hear of clicks.
        let of_kind = |k: &Kept| f.windows.iter().copied().find(|w| tray_kept::alike(&class(*w), &k.class));
        let window = if f.guid != 0 { known.and_then(of_kind) } else { Some(f.hwnd) };
        let icon = Icon { hwnd: f.hwnd, uid: f.uid, guid: f.guid, pin_key: key, tip: f.tip, image: f.image.map(|p| p.into()), ..Default::default() };
        host.icons.push(match known.zip(window) {
            Some((k, w)) => Icon { hwnd: w, callback: k.callback, version: k.version, plain_tip: k.plain_tip, tip: k.tip.clone(), image: picture(k).or(icon.image.clone()), ..icon },
            None if f.guid == 0
                && let Some((callback, version)) = tray_kept::by_heart(&f.file, &class(f.hwnd), f.uid) =>
            {
                Icon { callback, version, ..icon }
            }
            None => Icon { opens: crate::util::process_path(window_pid(f.hwnd)).unwrap_or_default(), ..icon },
        });
    }
    (ask, host.icons.len() != before)
}
fn picture(k: &Kept) -> Option<std::sync::Arc<Pixels>> {
    k.picture().map(|bgra| Pixels { w: k.w, h: k.h, bgra }.into())
}
fn kept_file() -> std::path::PathBuf {
    crate::util::data_dir().join("tray.json")
}
/// The program of a window, and when it was started.
fn whose(w: isize) -> Option<(u32, u64)> {
    let pid = unsafe { IsWindow(Some(hwnd(w))).as_bool() }.then(|| window_pid(w))?;
    Some((pid, crate::util::started(pid)))
}
fn kept(i: &Icon) -> Kept {
    let (pid, born) = whose(i.hwnd).unwrap_or_default();
    let (w, h, pixels) = i.image.as_ref().map_or_else(Default::default, |p| (p.w, p.h, tray_kept::hex(&p.bgra)));
    Kept {
        hwnd: i.hwnd as i64,
        uid: i.uid,
        guid: format!("{:x}", i.guid),
        key: i.pin_key.clone(),
        class: class(i.hwnd),
        there: true,
        tip: i.tip.clone(),
        plain_tip: i.plain_tip,
        hidden: i.hidden,
        callback: i.callback,
        version: i.version,
        pid,
        born,
        w,
        h,
        pixels,
    }
}
/// The icons of the last run whose programs are still there.
fn from_last_run(known: &[Kept]) -> Vec<Icon> {
    let back = tray_kept::still(known, |w| whose(w as isize));
    back.into_iter()
        .map(|k| Icon {
            hwnd: k.hwnd as isize,
            uid: k.uid,
            guid: u128::from_str_radix(&k.guid, 16).unwrap_or(0),
            image: picture(&k),
            pin_key: k.key,
            tip: k.tip,
            hidden: k.hidden,
            callback: k.callback,
            version: k.version,
            plain_tip: k.plain_tip,
            opens: String::new(),
        })
        .collect()
}
thread_local!(static HOST: RefCell<Option<Host>> = const { RefCell::new(None) });
static WINDOW: AtomicIsize = AtomicIsize::new(0);

fn explorer() -> Option<HWND> {
    crate::taskbar::explorer_bars().into_iter().next()
}
/// Explorer sends this to whichever window is called `Shell_TrayWnd` while it starts its taskbar.
/// Forwarded with `SendMessage`, Explorer runs the startup inside our synchronous send and
/// aborts; posted, Explorer handles it in its own loop, as it expects.
const START_TASKBAR: u32 = 0x574;
fn forward(m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let Some(h) = explorer() else { return LRESULT(0) };
    if m == START_TASKBAR {
        let _ = unsafe { PostMessageW(Some(h), m, w, l) };
        return LRESULT(0);
    }
    let mut out = 0usize;
    unsafe {
        SendMessageTimeoutW(h, m, w, l, SMTO_ABORTIFHUNG | SMTO_NOTIMEOUTIFNOTHUNG, 1500, Some(&mut out));
    }
    LRESULT(out as isize)
}

#[repr(C)]
#[derive(Clone, Copy)]
struct AppBarDataV2 {
    size: u32,
    hwnd: u32,
    callback: u32,
    edge: u32,
    rect: RECT,
    param: i64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct AppBarMsg {
    data: AppBarDataV2,
    message: u32,
    _pad0: u32,
    shared: i64,
    source_pid: u32,
    _pad1: u32,
}

type FarProc = unsafe extern "system" fn() -> isize;
type ShAllocSharedFn = unsafe extern "system" fn(*const c_void, u32, u32) -> *mut c_void;
type ShLockSharedFn = unsafe extern "system" fn(*mut c_void, u32) -> *mut c_void;
type ShUnlockSharedFn = unsafe extern "system" fn(*mut c_void) -> BOOL;
type ShFreeSharedFn = unsafe extern "system" fn(*mut c_void, u32) -> BOOL;

struct ShShared {
    alloc: ShAllocSharedFn,
    lock: ShLockSharedFn,
    unlock: ShUnlockSharedFn,
    free: ShFreeSharedFn,
}

fn sh_shared() -> Option<&'static ShShared> {
    static API: OnceLock<Option<ShShared>> = OnceLock::new();
    API.get_or_init(|| unsafe {
        let m = LoadLibraryExW(w!("shlwapi.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let alloc = std::mem::transmute::<FarProc, ShAllocSharedFn>(GetProcAddress(m, s!("SHAllocShared"))?);
        let lock = std::mem::transmute::<FarProc, ShLockSharedFn>(GetProcAddress(m, s!("SHLockShared"))?);
        let unlock = std::mem::transmute::<FarProc, ShUnlockSharedFn>(GetProcAddress(m, s!("SHUnlockShared"))?);
        let free = std::mem::transmute::<FarProc, ShFreeSharedFn>(GetProcAddress(m, s!("SHFreeShared"))?);
        Some(ShShared { alloc, lock, unlock, free })
    })
    .as_ref()
}

fn appbar_needs_remarshal(cb_data: u32, msg: &AppBarMsg) -> bool {
    cb_data as usize == size_of::<AppBarMsg>() && msg.data.size as usize == size_of::<AppBarDataV2>() && msg.shared != 0 && msg.source_pid != 0
}

/// `SHAppBarMessage` allocates its shared `APPBARDATA` block for whichever process owns the
/// topmost `Shell_TrayWnd` (us). Re-allocate it for Explorer's process before forwarding so
/// in-process, elevated, and third-party AppBar calls (`ABM_QUERYPOS`, `ABM_SETPOS`, etc.) all
/// succeed and receive Explorer's updated rectangle back.
unsafe fn forward_appbar(w: WPARAM, c: &COPYDATASTRUCT) -> LRESULT {
    let raw = || forward(WM_COPYDATA, w, LPARAM(c as *const _ as isize));
    if c.lpData.is_null() || c.cbData as usize != size_of::<AppBarMsg>() {
        return raw();
    }
    let mut msg = unsafe { std::ptr::read_unaligned(c.lpData as *const AppBarMsg) };
    if !appbar_needs_remarshal(c.cbData, &msg) {
        return raw();
    }
    let (Some(eh), Some(sh)) = (explorer(), sh_shared()) else {
        return raw();
    };
    let mut explorer_pid = 0u32;
    unsafe { GetWindowThreadProcessId(eh, Some(&mut explorer_pid)) };
    if explorer_pid == 0 {
        return raw();
    }
    let old = unsafe { (sh.lock)(msg.shared as *mut c_void, msg.source_pid) };
    if old.is_null() {
        return raw();
    }
    let new_h = unsafe { (sh.alloc)(old, size_of::<AppBarDataV2>() as u32, explorer_pid) };
    if new_h.is_null() {
        unsafe {
            let _ = (sh.unlock)(old);
        }
        return raw();
    }
    msg.shared = new_h as isize as i64;
    msg.source_pid = explorer_pid;
    let fwd = COPYDATASTRUCT { dwData: c.dwData, cbData: size_of::<AppBarMsg>() as u32, lpData: &mut msg as *mut _ as *mut c_void };
    let mut out = 0usize;
    let sent = unsafe { SendMessageTimeoutW(eh, WM_COPYDATA, w, LPARAM(&fwd as *const _ as isize), SMTO_ABORTIFHUNG | SMTO_NOTIMEOUTIFNOTHUNG, 1500, Some(&mut out)) };
    if sent.0 != 0 {
        let back = unsafe { (sh.lock)(new_h, explorer_pid) };
        if !back.is_null() {
            unsafe {
                std::ptr::copy_nonoverlapping(back as *const u8, old as *mut u8, size_of::<AppBarDataV2>());
                let _ = (sh.unlock)(back);
            }
        }
    }
    unsafe {
        let _ = (sh.free)(new_h, explorer_pid);
        let _ = (sh.unlock)(old);
    }
    LRESULT(out as isize)
}

/// Programs look on the first taskbar for the window that keeps the list of tasks. Without it `ITaskbarList` refuses to
/// work at all, which some programs do not survive. Explorer still has one, and a new one whenever it starts again.
unsafe fn lend_tasks(h: HWND) -> isize {
    const NAME: PCWSTR = w!("TaskbandHWND");
    unsafe {
        let bar = explorer();
        let real = bar.map(|e| GetPropW(e, NAME)).unwrap_or_default();
        if real != GetPropW(h, NAME) {
            let _ = if real.is_invalid() { RemovePropW(h, NAME).map(|_| ()) } else { SetPropW(h, NAME, Some(real)) };
        }
        bar.map_or(0, id)
    }
}

const RAISE: usize = 1;
/// In ticks of two seconds, how long after the start we look for icons that we missed. Later ones come to us anyway.
const LOOKS: [u32; 5] = [2, 4, 8, 16, 45];
/// What was found, on its way from the thread that looked.
static FOUND: Mutex<Vec<Found>> = Mutex::new(vec![]);
fn found() -> u32 {
    static M: OnceLock<u32> = OnceLock::new();
    *M.get_or_init(|| unsafe { RegisterWindowMessageW(w!("SmoothShellTrayFound")) })
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_COPYDATA => {
                let c = &*(l.0 as *const COPYDATASTRUCT);
                if c.dwData == 3 && !c.lpData.is_null() {
                    let bytes = std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize);
                    if let Some(at) = CLICKED.lock().unwrap().as_ref().and_then(|i| whereabouts(bytes, i)) {
                        return LRESULT(at);
                    }
                }
                let through = if c.dwData == 0 { forward_appbar(w, c) } else { forward(m, w, l) };
                if c.dwData != 1 || c.lpData.is_null() {
                    return through;
                }
                let bytes = std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize);
                let Some(r) = parse(bytes) else { return through };
                let mut ok = through;
                let mut events = vec![];
                HOST.with_borrow_mut(|host| {
                    let Some(host) = host else { return };
                    match apply(&mut host.icons, &r, |i| image::from_hicon(HICON(i as _)), |i| host.restart.remember(&i, window_pid)) {
                        Some(changed) => {
                            ok = LRESULT(1);
                            if changed {
                                events.push((host.post.clone(), Event::Icons(host.icons.clone())));
                            }
                        }
                        None => ok = LRESULT(0),
                    }
                    if r.what <= MODIFY && r.flags & NIF_INFO.0 != 0 && !r.info.is_empty() {
                        events.push((host.post.clone(), Event::Balloon { hwnd: r.hwnd, title: r.title.clone(), body: r.info.clone() }));
                    }
                });
                for (p, e) in events {
                    p(e);
                }
                ok
            }
            WM_TIMER => {
                let bar = lend_tasks(h);
                // Explorer raises its own window now and then; whoever is in front gets the icons.
                let mut first = FindWindowW(w!("Shell_TrayWnd"), None).ok();
                let mut back = false;
                if first.is_some_and(|f| f != h) {
                    let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                    first = FindWindowW(w!("Shell_TrayWnd"), None).ok();
                    back = first == Some(h);
                }
                let mut ask = vec![];
                let dead = HOST.with_borrow_mut(|host| {
                    let host = host.as_mut()?;
                    let n = host.icons.len();
                    host.icons.retain(|i| IsWindow(Some(hwnd(i.hwnd))).as_bool());
                    host.ticks += 1;
                    if LOOKS.contains(&host.ticks) {
                        let to = id(h);
                        crate::util::background("missed icons", move || {
                            *FOUND.lock().unwrap() = crate::tray_missed::search();
                            let _ = PostMessageW(Some(hwnd(to)), found(), WPARAM(0), LPARAM(0));
                        });
                    }
                    ask = host.restart.tick(bar, first == Some(h), &host.icons, window_pid);
                    host.keep(false);
                    if back {
                        let more = without_icon(crate::wins::all().into_iter().map(id), &host.icons, window_pid);
                        ask.extend(more.into_iter().filter(|w| !ask.contains(w)).collect::<Vec<_>>());
                    }
                    (n != host.icons.len()).then(|| (host.post.clone(), host.icons.clone()))
                });
                if let Some((p, i)) = dead {
                    p(Event::Icons(i));
                }
                for owner in ask {
                    let _ = PostMessageW(Some(hwnd(owner)), RegisterWindowMessageW(w!("TaskbarCreated")), WPARAM(0), LPARAM(0));
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                HOST.with_borrow_mut(|host| {
                    if let Some(host) = host {
                        host.keep(true);
                    }
                });
                let _ = DestroyWindow(h);
                LRESULT(0)
            }
            WM_DESTROY => {
                let _ = RemovePropW(h, w!("TaskbandHWND"));
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ if m == found() => {
                let list = std::mem::take(&mut *FOUND.lock().unwrap());
                let mut ask = vec![];
                let new = HOST.with_borrow_mut(|host| {
                    let host = host.as_mut()?;
                    let new;
                    (ask, new) = take_in(host, list);
                    new.then(|| (host.post.clone(), host.icons.clone()))
                });
                if let Some((p, i)) = new {
                    p(Event::Icons(i));
                }
                for w in ask {
                    let _ = PostMessageW(Some(hwnd(w)), RegisterWindowMessageW(w!("TaskbarCreated")), WPARAM(0), LPARAM(0));
                }
                LRESULT(0)
            }
            // Everything else that programs ask of the taskbar goes to the real one.
            _ if m >= WM_USER => forward(m, w, l),
            _ => DefWindowProcW(h, m, w, l),
        }
    }
}

/// Start collecting icons. Programs are asked to send theirs again.
pub fn start(post: Post<Event>) {
    if WINDOW.load(Relaxed) != 0 {
        return;
    }
    crate::util::thread("tray", move || unsafe {
        let Ok(hi) = GetModuleHandleW(None) else { return };
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: w!("Shell_TrayWnd"), ..Default::default() };
        RegisterClassW(&wc);
        // Whoever answers below sends a newer picture for the same icon.
        let known = tray_kept::all(&std::fs::read_to_string(kept_file()).unwrap_or_default());
        let icons = from_last_run(&known);
        if !icons.is_empty() {
            post(Event::Icons(icons.clone()));
        }
        HOST.set(Some(Host { icons, post, restart: Restart::default(), kept: vec![], known, ticks: 0, asked: vec![] }));
        let Ok(h) = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("Shell_TrayWnd"), None, WS_POPUP, 0, 0, 0, 0, None, None, Some(hi.into()), None) else { return };
        // Programs look for the notification area inside.
        let _ = CreateWindowExW(Default::default(), w!("Static"), None, WS_CHILD, 0, 0, 0, 0, Some(h), None, Some(hi.into()), None);
        // Programs running as administrator are allowed to talk to us, and so are the ones below.
        let _ = ChangeWindowMessageFilterEx(h, WM_COPYDATA, MSGFLT_ALLOW, None);
        let bar = lend_tasks(h);
        HOST.with_borrow_mut(|host| {
            if let Some(host) = host {
                host.restart.bar = bar;
            }
        });
        let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        WINDOW.store(id(h), Relaxed);
        SetTimer(Some(h), RAISE, 2000, None);
        let _ = SendNotifyMessageW(HWND_BROADCAST, RegisterWindowMessageW(w!("TaskbarCreated")), WPARAM(0), LPARAM(0));
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            DispatchMessageW(&m);
        }
        WINDOW.store(0, Relaxed);
        let _ = UnregisterClassW(w!("Shell_TrayWnd"), Some(hi.into()));
    });
}
pub fn stop() {
    let h = WINDOW.load(Relaxed);
    if h != 0 {
        unsafe {
            let _ = PostMessageW(Some(hwnd(h)), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
        for _ in 0..100 {
            if WINDOW.load(Relaxed) == 0 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Click {
    Left,
    /// The second click; the first was already sent.
    Double,
    Right,
    Middle,
}

/// Say something to the owner of an icon, in the way of the version it asked for.
fn send(i: &Icon, msg: u32, x: i32, y: i32) {
    let modern = i.version >= 4;
    let (w, l) = if modern { (((y as u16 as usize) << 16) | x as u16 as usize, ((i.uid << 16) | msg) as isize) } else { (i.uid as usize, msg as isize) };
    unsafe {
        let _ = SendNotifyMessageW(hwnd(i.hwnd), i.callback, WPARAM(w), LPARAM(l));
    }
}
/// Left, top, right, bottom.
type Sides = (i32, i32, i32, i32);
/// Where the bar is, with what is open beside it, and whose icon is pointed at there.
static BESIDE: Mutex<(Sides, u32)> = Mutex::new(((0, 0, 0, 0), 0));

/// A window has appeared. If it is what a program shows for its icon, and it lies on the bar or on the panel with the icons, it goes
/// beside them. Programs only ask the taskbar where that is on a monitor without reserved space. On others they take the free
/// part of the monitor, and know nothing of the panel.
pub fn appeared(h: HWND) {
    let (bar, pid) = *BESIDE.lock().unwrap();
    if pid == 0 || crate::wins::pid(h) != pid {
        return;
    }
    unsafe {
        let (mut r, mut m) = (RECT::default(), MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() });
        // Its menus know their place.
        if GetAncestor(h, GA_ROOT) != h || crate::wins::class(h) == "#32768" || GetWindowRect(h, &mut r).is_err() {
            return;
        }
        let at = RECT { left: bar.0, top: bar.1, right: bar.2, bottom: bar.3 };
        if !GetMonitorInfoW(MonitorFromRect(&at, MONITOR_DEFAULTTONEAREST), &mut m).as_bool() {
            return;
        }
        if let Some(y) = beside((r.left, r.top, r.right, r.bottom), bar, (m.rcMonitor.top, m.rcMonitor.bottom)) {
            let _ = SetWindowPos(h, None, r.left, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        }
    }
}
/// How high a window has to be to keep clear of `bar`, on a monitor from `top` to `bottom`. `None`: it does, or there is no room.
fn beside(w: Sides, bar: Sides, (top, bottom): (i32, i32)) -> Option<i32> {
    if w.0 >= bar.2 || w.2 <= bar.0 || w.1 >= bar.3 || w.3 <= bar.1 {
        return None;
    }
    let h = w.3 - w.1;
    if bar.1 <= top {
        Some(bar.3).filter(|y| y + h <= bottom)
    } else {
        Some(bar.1 - h).filter(|y| *y >= top)
    }
}
/// Say where the bar is, as `left, top, right, bottom`. Programs ask the window of the taskbar, to put theirs beside it. It
/// stays invisible.
pub fn stand((l, t, r, b): Sides) {
    BESIDE.lock().unwrap().0 = (l, t, r, b);
    let h = WINDOW.load(Relaxed);
    if h != 0 {
        unsafe {
            let _ = SetWindowPos(hwnd(h), None, l, t, r - l, b - t, SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
        }
    }
}
/// The pointer has come to an icon. Programs may bring their labels up to date now, or open a window of their own.
pub fn point(i: &Icon, x: i32, y: i32) {
    if i.callback == 0 {
        return;
    }
    send(i, WM_MOUSEMOVE, x, y);
    if i.own_popup() {
        BESIDE.lock().unwrap().1 = owner_pid(i);
        send(i, NIN_POPUPOPEN, x, y);
    }
}
/// It has left again.
pub fn leave(i: &Icon, x: i32, y: i32) {
    BESIDE.lock().unwrap().1 = 0;
    if i.own_popup() {
        send(i, NIN_POPUPCLOSE, x, y);
    }
}
/// The windows its program has on screen.
pub fn windows(i: &Icon) -> Vec<isize> {
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        unsafe {
            let (pid, list) = &mut *(l.0 as *mut (u32, Vec<isize>));
            let mut p = 0;
            GetWindowThreadProcessId(h, Some(&mut p));
            if p == *pid && IsWindowVisible(h).as_bool() {
                list.push(id(h));
            }
            BOOL(1)
        }
    }
    let mut all = (owner_pid(i), vec![]);
    if all.0 != 0 {
        unsafe {
            let _ = EnumWindows(Some(each), LPARAM(&mut all as *mut _ as isize));
        }
    }
    all.1
}
/// Tell the icon's owner it was clicked at a point on screen. `place`: where the icon itself is.
pub fn click(i: &Icon, c: Click, x: i32, y: i32, place: RECT) {
    if !i.opens.is_empty() {
        // Most programs that are there already come to the front when they are started again.
        if matches!(c, Click::Left) {
            crate::util::run(&i.opens, "", false);
        }
        return;
    }
    unsafe {
        if i.callback == 0 || !IsWindow(Some(hwnd(i.hwnd))).as_bool() {
            return;
        }
        *CLICKED.lock().unwrap() = Some(Clicked { hwnd: i.hwnd, uid: i.uid, guid: i.guid, place });
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd(i.hwnd), Some(&mut pid));
        let _ = AllowSetForegroundWindow(pid);
        let send = |msg: u32| send(i, msg, x, y);
        send(WM_MOUSEMOVE);
        match c {
            Click::Left => {
                send(WM_LBUTTONDOWN);
                send(WM_LBUTTONUP);
                if i.version >= 3 {
                    send(NIN_SELECT);
                }
            }
            Click::Double => {
                send(WM_LBUTTONDBLCLK);
                send(WM_LBUTTONUP);
            }
            Click::Right => {
                send(WM_RBUTTONDOWN);
                send(WM_RBUTTONUP);
                if i.version >= 3 {
                    send(WM_CONTEXTMENU);
                }
            }
            Click::Middle => {
                send(WM_MBUTTONDOWN);
                send(WM_MBUTTONUP);
            }
        }
    }
}
fn window_pid(w: isize) -> u32 {
    crate::wins::pid(hwnd(w))
}
pub fn owner_pid(i: &Icon) -> u32 {
    window_pid(i.hwnd)
}
pub fn double_click_time() -> std::time::Duration {
    std::time::Duration::from_millis(unsafe { GetDoubleClickTime() } as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn wire(what: u32, uid: u32, flags: u32, tip: &str) -> Vec<u8> {
        let mut b = vec![0u8; 8 + 956];
        let mut put = |at: usize, v: u32| b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        put(0, 0x3475_3423);
        put(4, what);
        put(8 + 4, 0xFFFF_FF00);
        put(8 + 8, uid);
        put(8 + 12, flags);
        put(8 + 16, 1234);
        for (i, u) in tip.encode_utf16().enumerate() {
            b[8 + 24 + i * 2..][..2].copy_from_slice(&u.to_le_bytes());
        }
        b
    }
    #[test]
    fn an_icon_survives_being_written_down() {
        // A window of our own, so there is one with a program behind it.
        let w = unsafe { CreateWindowExW(Default::default(), w!("Static"), None, WS_POPUP, 0, 0, 0, 0, None, None, None, None) }.unwrap();
        let icon = Icon {
            hwnd: id(w),
            uid: 3,
            guid: 0x5048_7227_0000_0000_0000_0000_0000_0001,
            pin_key: "app:x:3".into(),
            tip: "Zażółć".into(),
            image: Some(Pixels { w: 1, h: 2, bgra: vec![1, 2, 3, 4, 5, 6, 7, 255] }.into()),
            hidden: false,
            callback: 0x8001,
            version: 4,
            plain_tip: true,
            opens: String::new(),
        };
        let text = tray_kept::write(&[kept(&icon)]);
        let whole = |text: &str| tray_kept::still(&tray_kept::all(text), |w| whose(w as isize));
        let (one, k) = (whole(&text), kept(&icon));
        assert!(k.pid == std::process::id() && k.born > 0);
        assert_eq!(one, [k]);
        let _ = unsafe { DestroyWindow(w) };
        assert!(whole(&text).is_empty(), "its window is gone");
    }
    #[test]
    fn a_missed_icon_is_asked_for_and_then_taken_in() {
        let w = unsafe { CreateWindowExW(Default::default(), w!("Static"), None, WS_POPUP, 0, 0, 0, 0, None, None, None, None) }.unwrap();
        let (w, dot) = (id(w), || Pixels { w: 1, h: 1, bgra: vec![9; 4] });
        let found = |uid, guid| Found { hwnd: w, windows: vec![w], file: "nvcontainer.exe".into(), uid, guid, tip: "old".into(), image: Some(dot()) };
        let mut host = Host { icons: vec![], post: std::sync::Arc::new(|_| ()), restart: Restart::default(), kept: vec![], known: vec![], ticks: 0, asked: vec![] };
        // Known from an earlier run, by its program and number, or by its GUID and the kind of its window.
        let told = |uid, guid, callback| Kept { version: 4, ..kept(&Icon { hwnd: w, uid, guid, callback, tip: "Mail".into(), pin_key: key_of(guid, w, uid), ..Default::default() }) };
        host.known = vec![told(3, 0, 0x8001), told(0, 77, 0x8002)];
        assert_eq!(take_in(&mut host, vec![found(3, 0), found(0, 77), found(5, 0)]), (vec![w; 3], false), "asked first");
        assert_eq!(take_in(&mut host, vec![found(3, 0), found(0, 77), found(5, 0)]), (vec![], true));
        let got: Vec<_> = host.icons.iter().map(|i| (i.uid, i.guid, i.callback, i.version, i.tip.as_str(), i.opens.is_empty(), i.available())).collect();
        assert_eq!(got, [(3, 0, 0x8001, 4, "Mail", true, true), (0, 77, 0x8002, 4, "Mail", true, true), (5, 0, 0, 0, "old", false, true)]);
        assert_eq!(take_in(&mut host, vec![found(3, 0), found(0, 77), found(5, 0)]), (vec![], false), "only once");
        // It sends its own after all.
        let mut r = parse(&wire(ADD, 5, NIF_MESSAGE.0, "")).unwrap();
        r.hwnd = w;
        apply(&mut host.icons, &r, |_| None, drop);
        assert!(host.icons.len() == 3 && host.icons[2].callback == 1234 && host.icons[2].opens.is_empty());
        let _ = unsafe { DestroyWindow(hwnd(w)) };
    }
    #[test]
    fn the_icon_of_nvidia_answers_from_the_start() {
        unsafe extern "system" fn plain(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            unsafe { DefWindowProcW(h, m, w, l) }
        }
        let name = w!("NotificationIconWindowClass");
        unsafe { RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(plain), lpszClassName: name, ..Default::default() }) };
        let w = id(unsafe { CreateWindowExW(Default::default(), name, None, WS_POPUP, 0, 0, 0, 0, None, None, None, None) }.unwrap());
        let mut host = Host { icons: vec![], post: std::sync::Arc::new(|_| ()), restart: Restart::default(), kept: vec![], known: vec![], ticks: 0, asked: vec![] };
        let found = |file: &str| Found { hwnd: w, windows: vec![w], file: file.into(), uid: 1051, guid: 0, tip: "NVIDIA".into(), image: None };
        let mut second = |file| {
            host.icons.clear();
            host.asked.clear();
            take_in(&mut host, vec![found(file)]);
            take_in(&mut host, vec![found(file)]);
            (host.icons[0].callback, host.icons[0].version, host.icons[0].opens.is_empty())
        };
        assert_eq!(second("nvdisplay.container.exe"), (0xB00, 3, true));
        assert_eq!(second("other.exe"), (0, 0, false));
        // What was seen on this computer counts for more.
        host.known = vec![Kept { callback: 7, version: 4, ..kept(&Icon { hwnd: w, uid: 1051, pin_key: key_of(0, w, 1051), ..Default::default() }) }];
        host.icons.clear();
        take_in(&mut host, vec![found("nvcontainer.exe")]);
        assert_eq!((host.icons[0].callback, host.icons[0].version), (7, 4));
        let _ = unsafe { DestroyWindow(hwnd(w)) };
    }
    #[test]
    fn life_of_an_icon() {
        let mut l = vec![];
        let go = |l: &mut Vec<Icon>, b: Vec<u8>| apply(l, &parse(&b).unwrap(), |_| None, drop);
        assert_eq!(go(&mut l, wire(MODIFY, 7, 5, "x")), None, "changing an unknown icon fails");
        assert_eq!(go(&mut l, wire(MODIFY, 8, 7, "x")), Some(true), "unless it is all there");
        l.clear();
        assert_eq!(go(&mut l, wire(ADD, 7, 5, "Zażółć")), Some(true));
        assert_eq!((l[0].tip.as_str(), l[0].hwnd, l[0].callback), ("Zażółć", -256, 1234));
        assert_eq!(go(&mut l, wire(MODIFY, 7, 4, "Zażółć")), Some(false), "same tip, nothing to redraw");
        assert_eq!(go(&mut l, wire(DELETE, 7, 0, "")), Some(true));
        assert!(l.is_empty());
    }
    /// As System Informer does it: its icons open a window of their own, unless that is switched off there.
    #[test]
    fn who_shows_something_of_its_own() {
        let mut l = vec![];
        let mut go = |b: Vec<u8>| {
            apply(&mut l, &parse(&b).unwrap(), |_| None, drop);
            l[0].own_popup()
        };
        let named = NIF_MESSAGE.0 | NIF_TIP.0;
        assert!(!go(wire(ADD, 7, named, "CPU")), "programs of old get the label");
        let mut v = wire(SETVERSION, 7, 0, "");
        v[8 + 800] = 4;
        assert!(go(v));
        assert!(!go(wire(MODIFY, 7, named | NIF_SHOWTIP.0, "CPU")));
        assert!(!go(wire(MODIFY, 7, NIF_ICON.0, "")), "another picture says nothing about it");
        assert!(go(wire(MODIFY, 7, named, "CPU")));
    }
    /// The window of System Informer, on a monitor with space reserved for the bar: right above that, on the open panel.
    #[test]
    fn what_a_program_shows_keeps_clear_of_the_panel() {
        // An upright monitor beside the first one, with the panel open from 1700 on.
        let (bar, screen) = ((5120, 1700, 6560, 2028), (-532, 2028));
        assert_eq!(beside((5900, 1573, 6300, 1973), bar, screen), Some(1300));
        assert_eq!(beside((5900, 1300, 6300, 1700), bar, screen), None, "it does already");
        assert_eq!(beside((4000, 1573, 4400, 1973), bar, screen), None, "on another monitor");
        assert_eq!(beside((5900, -400, 6300, 1973), bar, screen), None, "too tall to go anywhere else");
        // The bar at the top.
        assert_eq!(beside((5900, -480, 6300, -80), (5120, -532, 6560, -200), screen), Some(-200));
    }
    /// With a real window, which is never shown.
    #[test]
    fn only_the_window_of_the_icon_that_is_pointed_at_is_moved() {
        let w = unsafe { CreateWindowExW(Default::default(), w!("Static"), None, WS_POPUP, 100, 420, 200, 100, None, None, None, None) }.unwrap();
        let top = || {
            let mut r = RECT::default();
            unsafe { GetWindowRect(w, &mut r) }.unwrap();
            (r.left, r.top, r.bottom - r.top)
        };
        *BESIDE.lock().unwrap() = ((0, 480, 1000, 600), 0);
        appeared(w);
        assert_eq!(top(), (100, 420, 100), "nothing is pointed at");
        BESIDE.lock().unwrap().1 = std::process::id();
        appeared(w);
        BESIDE.lock().unwrap().1 = 0;
        assert_eq!(top(), (100, 380, 100));
        let _ = unsafe { DestroyWindow(w) };
    }
    /// As Proton VPN does it: the window comes with the icon and is left out afterwards.
    #[test]
    fn an_icon_named_by_guid_keeps_its_window() {
        let named = |what: u32, window: u32, state: u32| {
            let mut b = wire(what, 0, NIF_GUID.0 | NIF_STATE.0, "");
            let mut put = |at: usize, v: u32| b[8 + at..][..4].copy_from_slice(&v.to_le_bytes());
            put(4, window);
            put(280, state);
            put(284, NIS_HIDDEN.0);
            put(936, 0x5048_7227);
            b
        };
        let mut l = vec![];
        let go = |l: &mut Vec<Icon>, b: Vec<u8>| apply(l, &parse(&b).unwrap(), |_| None, drop);
        assert_eq!(go(&mut l, named(ADD, 67296, NIS_HIDDEN.0)), Some(true));
        let key = l[0].pin_key.clone();
        assert_eq!(go(&mut l, named(MODIFY, 0, 0)), Some(true), "it comes out of hiding");
        assert_eq!((l.len(), l[0].hwnd, l[0].hidden), (1, 67296, false));
        go(&mut l, named(DELETE, 67296, 0));
        go(&mut l, named(ADD, 72951, 0));
        assert_eq!(l[0].pin_key, key);
    }
    #[test]
    fn ask_once_for_an_icon_that_went_to_explorer() {
        let mut restart = Restart { bar: 10, ..Default::default() };
        let owner = |h| if h == 42 { 7 } else { 0 };
        let icon = Icon { hwnd: 42, guid: 123, image: Some(Pixels { w: 1, h: 1, bgra: vec![0; 4] }.into()), ..Default::default() };
        let mut list = vec![icon.clone()];
        let mut delete = parse(&wire(DELETE, 0, NIF_GUID.0, "")).unwrap();
        delete.hwnd = 0;
        delete.guid = 123;
        // The old bar is gone, but we haven't had a timer tick yet.
        assert_eq!(apply(&mut list, &delete, |_| None, |i| restart.remember(&i, owner)), Some(true));
        assert!(list.is_empty());
        assert_eq!(restart.removed.len(), 1);
        assert!(restart.tick(0, true, &list, owner).is_empty());
        assert!(restart.tick(0, true, &list, owner).is_empty());
        assert!(restart.tick(11, false, &list, owner).is_empty());
        restart.remember(&Icon { guid: 456, ..icon }, owner);
        assert!(restart.tick(12, false, &list, owner).is_empty());
        assert!(restart.tick(12, true, &list, owner).is_empty());
        assert_eq!(restart.tick(12, true, &list, owner), [42], "one message even for two icons");
        assert!(restart.tick(12, true, &list, owner).is_empty());
    }
    #[test]
    fn ask_again_only_who_has_no_icon() {
        // Two windows each of a program whose icon came and one whose icon did not, and one of our own.
        let owner = |h| match h {
            1 | 2 => 7,
            3 | 4 => 8,
            _ => std::process::id(),
        };
        let icon = Icon { hwnd: 2, ..Default::default() };
        assert_eq!(without_icon(1..=5, &[icon], owner), [3, 4]);
        assert_eq!(without_icon(1..=5, &[], owner), [1, 2, 3, 4]);
    }
    #[test]
    fn skip_normal_deletes_returned_icons_and_reused_windows() {
        let mut restart = Restart { bar: 10, ..Default::default() };
        let icon = Icon { hwnd: 42, guid: 123, image: Some(Pixels { w: 1, h: 1, bgra: vec![0; 4] }.into()), ..Default::default() };
        restart.remember(&icon, |_| 7);
        assert!(restart.removed.is_empty(), "old taskbar still alive");
        let owner = |h| if h == 10 { 0 } else { 7 };
        restart.remember(&icon, owner);
        restart.remember(&Icon { hwnd: 43, guid: 0, ..icon.clone() }, owner);
        assert_eq!(restart.removed.len(), 2);
        let list = [Icon { hwnd: 44, ..icon }];
        for _ in 0..3 {
            assert!(restart.tick(11, true, &list, |h| if h == 43 { 8 } else { 7 }).is_empty());
        }
        assert!(restart.removed.is_empty());
    }
    #[test]
    fn a_program_learns_where_its_icon_was_clicked() {
        let ask = |what: u32, window: u32, uid: u32, guid: u128| {
            let mut b: Vec<u8> = [0x3475_3423, what, 40, 0, window, uid].iter().flat_map(|v: &u32| v.to_le_bytes()).collect();
            b.extend(guid.to_le_bytes());
            b
        };
        // On a screen to the left of the main one.
        let mut i = Clicked { hwnd: -256, uid: 7, guid: 0, place: RECT { left: -300, top: 1030, right: -268, bottom: 1062 } };
        let pair = |v: Option<isize>| v.map(|v| (v as i16, (v >> 16) as i16));
        assert_eq!(pair(whereabouts(&ask(1, 0xFFFF_FF00, 7, 0), &i)), Some((-300, 1030)));
        assert_eq!(pair(whereabouts(&ask(2, 0xFFFF_FF00, 7, 0), &i)), Some((32, 32)), "the size and not the other corner");
        assert_eq!(whereabouts(&ask(1, 0xFFFF_FF00, 8, 0), &i), None, "another icon");
        assert_eq!(whereabouts(&ask(1, 0, 0, 5), &i), None);
        i.guid = 5;
        assert_eq!(pair(whereabouts(&ask(1, 0, 0, 5), &i)), Some((-300, 1030)));
        assert_eq!(whereabouts(&ask(1, 0, 0, 5)[..30], &i), None);
        assert_eq!(whereabouts(&[], &i), None);
    }
    #[test]
    fn rubbish_is_refused() {
        assert_eq!(parse(&[]), None);
        assert_eq!(parse(&[1; 40]), None);
        assert!(parse(&wire(ADD, 1, 0, "a")[..40]).is_some_and(|r| r.tip.is_empty()));
    }
    #[test]
    fn appbar_wire_layout_matches_windows() {
        assert_eq!(size_of::<AppBarDataV2>(), 40);
        assert_eq!(size_of::<AppBarMsg>(), 64);
        assert_eq!(std::mem::offset_of!(AppBarDataV2, rect), 16);
        assert_eq!(std::mem::offset_of!(AppBarMsg, message), 40);
        assert_eq!(std::mem::offset_of!(AppBarMsg, shared), 48);
        assert_eq!(std::mem::offset_of!(AppBarMsg, source_pid), 56);
        let mut msg =
            AppBarMsg { data: AppBarDataV2 { size: 40, hwnd: 1, callback: 0, edge: 3, rect: RECT::default(), param: 0 }, message: ABM_SETPOS, _pad0: 0, shared: 0x1234, source_pid: 42, _pad1: 0 };
        assert!(appbar_needs_remarshal(64, &msg));
        assert!(!appbar_needs_remarshal(32, &msg));
        msg.shared = 0;
        assert!(!appbar_needs_remarshal(64, &msg));
        msg.shared = 0x1234;
        msg.data.size = 48;
        assert!(!appbar_needs_remarshal(64, &msg));
    }
}
