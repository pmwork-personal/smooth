//! The tiles in the Start of Windows, read the way a screen reader does. There is no other public way to its folders, and
//! it only works while Start is open: it is opened, read and closed again, which takes about a second.
use crate::util::process_path;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const PATIENCE: Duration = Duration::from_secs(5);

fn pid_of(h: HWND) -> u32 {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    pid
}
fn is(pid: u32, names: &[&str]) -> bool {
    let path = process_path(pid).unwrap_or_default().to_lowercase();
    names.iter().any(|n| path.ends_with(n))
}
const START: &str = "\\startmenuexperiencehost.exe";
/// Start is in front. Its search box belongs to another program and has the keyboard at first.
fn is_open() -> bool {
    is(pid_of(unsafe { GetForegroundWindow() }), &[START, "\\searchhost.exe"])
}
fn toggle(bar: HWND) -> bool {
    unsafe { PostMessageW(Some(bar), WM_SYSCOMMAND, WPARAM(SC_TASKLIST as usize), LPARAM(0)) }.is_ok()
}
/// Closes Start again, whatever happens in between.
struct Opened(HWND);
impl Drop for Opened {
    fn drop(&mut self) {
        if is_open() {
            toggle(self.0);
        }
    }
}
fn tab() {
    let key = |flags| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_TAB, dwFlags: flags, ..Default::default() } } };
    unsafe { SendInput(&[key(KEYBD_EVENT_FLAGS(0)), key(KEYEVENTF_KEYUP)], size_of::<INPUT>() as i32) };
}

/// Name and automation id of everything directly inside the element with this id.
pub fn inside(ui: &IUIAutomation, root: &IUIAutomationElement, id: &str) -> Result<Vec<(String, String)>> {
    unsafe {
        let want = ui.CreateCacheRequest()?;
        want.AddProperty(UIA_NamePropertyId)?;
        want.AddProperty(UIA_AutomationIdPropertyId)?;
        let all = ui.RawViewCondition()?;
        want.SetTreeFilter(&all)?;
        let named = ui.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(BSTR::from(id)))?;
        let list = root.FindFirstBuildCache(TreeScope_Subtree, &named, &want)?;
        let found = list.FindAllBuildCache(TreeScope_Children, &all, &want)?;
        // One item that does not answer must not spoil the rest.
        Ok((0..found.Length()?).filter_map(|i| found.GetElement(i).ok()).map(|e| (e.CachedName().unwrap_or_default().to_string(), e.CachedAutomationId().unwrap_or_default().to_string())).collect())
    }
}
pub fn reader() -> Result<IUIAutomation> {
    unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }
}

/// Name and id of each tile, in order. Folders have no id. Otherwise what went wrong, for the log.
pub fn tiles() -> std::result::Result<Vec<(String, String)>, String> {
    let no = |why: &str| Err(why.to_string());
    let Some(bar) = crate::taskbar::explorer_bars().into_iter().next() else { return no("Explorer has no taskbar") };
    // Somebody is using it.
    if is_open() {
        return no("Start or search was open already");
    }
    let ui = reader().map_err(|e| format!("no reader: {}", e.message()))?;
    let since = Instant::now();
    let wait = |ms| std::thread::sleep(Duration::from_millis(ms));
    if !toggle(bar) {
        return no("the taskbar does not take the request");
    }
    let _close = Opened(bar);
    while !is_open() {
        if since.elapsed() > PATIENCE / 2 {
            return no("Start did not open");
        }
        wait(40);
    }
    wait(250);
    // Only what has the keyboard can be found, so take it from the search box to the panel.
    let mut root = None;
    let mut last = vec![];
    for turn in 0.. {
        if !is_open() {
            return no("Start was closed while it was read");
        }
        if since.elapsed() > PATIENCE {
            return Err(format!("no answer in time; panel found: {}, tiles: {}", root.is_some(), last.len()));
        }
        if root.is_none() {
            root = panel(&ui);
            if root.is_none() && turn % 2 == 0 {
                tab();
            }
        }
        if let Some(r) = &root {
            // Complete once it no longer grows.
            let now = inside(&ui, r, "PinnedList").unwrap_or_default();
            if !now.is_empty() && now == last {
                return Ok(now);
            }
            last = now;
        }
        wait(120);
    }
    no("")
}
/// The window of Start, if something in it has the keyboard.
fn panel(ui: &IUIAutomation) -> Option<IUIAutomationElement> {
    unsafe {
        let mut e = ui.GetFocusedElement().ok()?;
        let pid = e.CurrentProcessId().ok()?;
        if !is(pid as u32, &[START]) {
            return None;
        }
        let up = ui.RawViewWalker().ok()?;
        while let Some(parent) = up.GetParentElement(&e).ok().filter(|p| p.CurrentProcessId().is_ok_and(|x| x == pid)) {
            e = parent;
        }
        Some(e)
    }
}
