//! Which windows are behind a part of the screen, and word as soon as that changes. Costs nothing while nobody looks.
use crate::util::{hwnd, id};
use crate::Post;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::Mutex;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

type Sides = (i32, i32, i32, i32);
/// A window and its visible frame on the desktop.
pub type Place = (isize, Sides);

/// The windows that reach into `area` (`left, top, right, bottom`), the lowest first. What lies under one that hides
/// everything there is left out.
pub fn list(area: Sides) -> Vec<Place> {
    look(area, None)
}
/// The same, but only of what lies under this window.
pub fn below(top: HWND, area: Sides) -> Vec<Place> {
    look(area, Some(top))
}
/// The visible frame of a window on the desktop, if anybody can see it.
pub fn shown(h: HWND) -> Option<Sides> {
    unsafe {
        if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
            return None;
        }
        let mut r = RECT::default();
        DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32).ok()?;
        (!unseen(h) && r.right > r.left && r.bottom > r.top).then_some((r.left, r.top, r.right, r.bottom))
    }
}
/// To Windows it is shown, but nobody sees it: it is on another desktop, or entirely see-through, as the taskbar is
/// when Explorer shows it for a moment while ours is there.
/// A live picture of such a window shows it all the same.
fn unseen(h: HWND) -> bool {
    let mut cloaked = 0u32;
    let _ = unsafe { DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4) };
    cloaked != 0 || crate::taskbar::is_clear(h)
}
fn look(area: Sides, under: Option<HWND>) -> Vec<Place> {
    struct Look {
        area: Sides,
        /// What is above this does not count.
        under: Option<HWND>,
        found: Vec<Place>,
    }
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        unsafe {
            let look = &mut *(l.0 as *mut Look);
            if let Some(u) = look.under {
                if u == h {
                    look.under = None;
                }
                return true.into();
            }
            if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
                return true.into();
            }
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if pid == GetCurrentProcessId() {
                return true.into();
            }
            let mut r = RECT::default();
            if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32).is_err() {
                return true.into();
            }
            // The desktop spans every monitor, but its picture only the first.
            let at = if h == GetShellWindow() { (0, 0, GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) } else { (r.left, r.top, r.right, r.bottom) };
            if !meets(at, look.area) {
                return true.into();
            }
            if unseen(h) {
                return true.into();
            }
            look.found.push((id(h), at));
            let ex = WINDOW_EX_STYLE(GetWindowLongW(h, GWL_EXSTYLE) as u32);
            // Such a window can be large and show next to nothing.
            let thin = [WS_EX_LAYERED, WS_EX_TRANSPARENT, WS_EX_NOREDIRECTIONBITMAP, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW].into_iter().any(|x| ex.contains(x));
            BOOL::from(thin || !hides(at, look.area))
        }
    }
    let mut look = Look { area, under, found: vec![] };
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut look as *mut _ as isize));
    }
    look.found.reverse();
    look.found
}
/// Two such lists as one. Both are in the order of the windows, so what they share tells where the rest belongs.
pub fn merged(a: Vec<Place>, b: Vec<Place>) -> Vec<Place> {
    let mut out = Vec::with_capacity(a.len() + b.len());
    let mut a = a.into_iter().peekable();
    for p in b.iter() {
        if a.clone().any(|q| q.0 == p.0) {
            while let Some(q) = a.next_if(|q| q.0 != p.0) {
                out.push(q);
            }
            a.next();
        }
        out.push(*p);
    }
    out.extend(a);
    out
}
fn meets(a: Sides, b: Sides) -> bool {
    a.0 < b.2 && a.2 > b.0 && a.1 < b.3 && a.3 > b.1
}
fn hides(a: Sides, b: Sides) -> bool {
    a.0 <= b.0 && a.1 <= b.1 && a.2 >= b.2 && a.3 >= b.3
}

/// Threads whose windows are followed; `None` while nobody looks.
static WANTED: Mutex<Option<Vec<u32>>> = Mutex::new(None);
static THREAD: AtomicU32 = AtomicU32::new(0);
/// Word is on its way, and nobody has looked since.
static TOLD: AtomicBool = AtomicBool::new(false);
const CHANGED: u32 = WM_APP + 1;

thread_local! {
    static POST: RefCell<Option<Post<()>>> = const { RefCell::new(None) };
}

/// Call this before looking: whatever changes from now on is told again.
pub fn heard() {
    TOLD.store(false, Relaxed);
}
/// Follow these windows, or nothing any more. The first call starts a thread.
pub fn follow(windows: Option<&[isize]>, post: impl FnOnce() -> Post<()>) {
    let wanted = windows.map(|w| {
        let mut v: Vec<u32> = w.iter().map(|h| unsafe { GetWindowThreadProcessId(hwnd(*h), None) }).filter(|t| *t != 0).collect();
        v.sort_unstable();
        v.dedup();
        v
    });
    {
        let mut now = WANTED.lock().unwrap();
        if *now == wanted {
            return;
        }
        *now = wanted;
    }
    match THREAD.load(Relaxed) {
        0 => start(post()),
        t => unsafe {
            let _ = PostThreadMessageW(t, CHANGED, WPARAM(0), LPARAM(0));
        },
    }
}

fn start(post: Post<()>) {
    unsafe extern "system" fn hook(_: HWINEVENTHOOK, what: u32, h: HWND, obj: i32, child: i32, thread: u32, _: u32) {
        // The order of the windows is told of the desktop.
        if obj != OBJID_WINDOW.0 && obj != OBJID_CLIENT.0 || child != 0 || h.is_invalid() {
            return;
        }
        if obj == OBJID_CLIENT.0 && h != unsafe { GetDesktopWindow() } {
            return;
        }
        let top = unsafe { GetAncestor(h, GA_ROOT) };
        if what == EVENT_OBJECT_DESTROY && top.is_invalid() && !WANTED.lock().unwrap().as_ref().is_some_and(|w| w.contains(&thread)) {
            // Of what is gone nobody can tell any more whether it was a window or a button in one. Under the glass there are only some programs.
            return;
        }
        if obj == OBJID_WINDOW.0 && !top.is_invalid() && top != h {
            return;
        }
        if !TOLD.swap(true, Relaxed) {
            POST.with_borrow(|p| {
                if let Some(p) = p {
                    p(())
                }
            });
        }
    }
    let (tx, rx) = std::sync::mpsc::channel();
    crate::util::thread("behind", move || unsafe {
        POST.set(Some(post));
        let mut m = MSG::default();
        // Makes the queue, so that nothing sent to it gets lost.
        let _ = PeekMessageW(&mut m, None, WM_USER, WM_USER, PM_NOREMOVE);
        THREAD.store(GetCurrentThreadId(), Relaxed);
        let _ = tx.send(());
        let mut hooks: Vec<HWINEVENTHOOK> = vec![];
        let mut threads: Vec<u32> = vec![];
        let how = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
        let mut general: Vec<HWINEVENTHOOK> = vec![];
        loop {
            let wanted = WANTED.lock().unwrap().clone();
            if wanted.is_none() != general.is_empty() {
                for h in general.drain(..) {
                    let _ = UnhookWinEvent(h);
                }
                if wanted.is_some() {
                    let kinds = [
                        (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
                        (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
                        (EVENT_OBJECT_DESTROY, EVENT_OBJECT_REORDER),
                        (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
                    ];
                    general.extend(kinds.map(|(a, b)| SetWinEventHook(a, b, None, Some(hook), 0, 0, how)));
                }
            }
            let now = wanted.unwrap_or_default();
            if now != threads {
                for h in hooks.drain(..) {
                    let _ = UnhookWinEvent(h);
                }
                let e = EVENT_OBJECT_LOCATIONCHANGE;
                hooks.extend(now.iter().map(|t| SetWinEventHook(e, e, None, Some(hook), 0, *t, how)));
                threads = now;
            }
            loop {
                if !GetMessageW(&mut m, None, 0, 0).as_bool() {
                    return;
                }
                if m.message == CHANGED {
                    break;
                }
                DispatchMessageW(&m);
            }
        }
    });
    let _ = rx.recv_timeout(std::time::Duration::from_secs(2));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_window_that_is_entirely_see_through_is_not_behind_the_glass() {
        unsafe {
            // Off every screen, so nobody sees it come and go.
            let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_NOACTIVATE, w!("STATIC"), None, WS_POPUP, -32000, -32000, 40, 20, None, None, None, None).unwrap();
            let clear = |a| SetLayeredWindowAttributes(h, COLORREF(0), a, LWA_ALPHA).unwrap();
            clear(255);
            let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
            assert!(shown(h).is_some());
            clear(0);
            assert!(IsWindowVisible(h).as_bool() && shown(h).is_none());
            clear(1);
            assert!(shown(h).is_some());
            DestroyWindow(h).unwrap();
        }
    }
    #[test]
    fn what_is_behind_a_place() {
        let bar = (100, 900, 900, 1000);
        assert!(meets((0, 0, 101, 901), bar) && !meets((0, 0, 100, 1000), bar) && !meets((0, 0, 900, 900), bar));
        let at = |v: &[isize]| v.iter().map(|h| (*h, bar)).collect::<Vec<_>>();
        assert_eq!(merged(at(&[1, 2, 4]), at(&[2, 3, 4, 5])), at(&[1, 2, 3, 4, 5]));
        assert_eq!(merged(at(&[1, 2]), at(&[3])), at(&[3, 1, 2]));
        assert_eq!(merged(vec![], at(&[1, 2])), at(&[1, 2]));
        assert!(hides((0, 0, 900, 1000), bar) && !hides((0, 0, 899, 1000), bar));
    }
}
