//! Asking another program something, by a message to its window or by starting it.
use std::cell::RefCell;
use std::io::Read;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub fn window(class: &str) -> Option<HWND> {
    unsafe { FindWindowW(&HSTRING::from(class), None).ok() }
}

/// What the answer is marked with, and the answer.
type Reply = (usize, Option<Vec<u8>>);
thread_local!(static REPLY: RefCell<Reply> = const { RefCell::new((0, None)) });

unsafe extern "system" fn hear(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if m == WM_COPYDATA && l.0 != 0 {
            let c = &*(l.0 as *const COPYDATASTRUCT);
            return LRESULT(REPLY.with_borrow_mut(|r| {
                let ours = c.dwData == r.0 && !c.lpData.is_null();
                if ours {
                    r.1 = Some(std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize).to_vec());
                }
                ours as isize
            }));
        }
        DefWindowProcW(h, m, w, l)
    }
}

/// Send a window what `question` makes of the window for the answer. That comes as a message of its own, before the sending is over
/// or some time after. `None` if there is none within `time`.
pub fn message(to: HWND, mark: usize, answer: usize, time: Duration, question: impl FnOnce(HWND) -> Vec<u8>) -> Option<Vec<u8>> {
    unsafe {
        let class = w!("SmoothAsks");
        // From the second time on it is there already.
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(hear), lpszClassName: class, ..Default::default() });
        let me = CreateWindowExW(Default::default(), class, None, Default::default(), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None).ok()?;
        REPLY.set((answer, None));
        let (since, b) = (Instant::now(), question(me));
        let c = COPYDATASTRUCT { dwData: mark, cbData: b.len() as u32, lpData: b.as_ptr() as _ };
        let mut taken = 0;
        SendMessageTimeoutW(to, WM_COPYDATA, WPARAM(me.0 as usize), LPARAM(&c as *const _ as isize), SMTO_ABORTIFHUNG, time.as_millis() as u32, Some(&mut taken));
        while taken != 0 && REPLY.with_borrow(|r| r.1.is_none()) && since.elapsed() < time {
            // Lets the answer in, which is delivered while this looks for messages.
            let mut m = MSG::default();
            let _ = PeekMessageW(&mut m, None, 0, 0, PM_REMOVE);
            let left = time.saturating_sub(since.elapsed()).as_millis() as u32;
            if REPLY.with_borrow(|r| r.1.is_none()) {
                MsgWaitForMultipleObjects(None, false, left, QS_ALLINPUT);
            }
        }
        let _ = DestroyWindow(me);
        REPLY.take().1
    }
}

/// Run a program out of sight and take what it writes. `None` if it did not end well, or not in time.
pub fn program(exe: &Path, args: &[&str], time: Duration) -> Option<Vec<u8>> {
    let mut c = Command::new(exe).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).spawn().ok()?;
    let mut out = c.stdout.take()?;
    // It could not end if nobody read a long answer.
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut b = vec![];
        let _ = out.read_to_end(&mut b);
        let _ = tx.send(b);
    });
    if unsafe { WaitForSingleObject(HANDLE(c.as_raw_handle()), time.as_millis() as u32) } != WAIT_OBJECT_0 {
        // Or it would go on with it after all.
        let _ = c.kill();
        let _ = c.wait();
        return None;
    }
    // What it started may still hold on to the pipe.
    let b = rx.recv_timeout(Duration::from_millis(500)).unwrap_or_default();
    c.wait().is_ok_and(|s| s.success()).then_some(b)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::util;

    /// A window that gives this answer to everything, at once or a little later.
    pub fn stand_in(mark: usize, answer: &'static str, late: bool) -> (HWND, impl FnOnce()) {
        type Known = (isize, usize, &'static str, bool);
        static KNOWN: std::sync::Mutex<Vec<Known>> = std::sync::Mutex::new(vec![]);
        fn reply(to: usize, from: isize, mark: usize, a: &str) {
            let r = COPYDATASTRUCT { dwData: mark, cbData: a.len() as u32, lpData: a.as_ptr() as _ };
            unsafe { SendMessageW(HWND(to as _), WM_COPYDATA, Some(WPARAM(from as usize)), Some(LPARAM(&r as *const _ as isize))) };
        }
        unsafe extern "system" fn hear(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            unsafe {
                if m == WM_COPYDATA {
                    let (from, mark, a, late) = *KNOWN.lock().unwrap().iter().find(|a| a.0 == util::id(h)).unwrap();
                    let to = w.0;
                    if late {
                        std::thread::spawn(move || {
                            std::thread::sleep(Duration::from_millis(60));
                            reply(to, from, mark, a);
                        });
                    } else if !a.is_empty() {
                        reply(to, from, mark, a);
                    }
                    return LRESULT(!a.is_empty() as isize);
                }
                if m == WM_CLOSE {
                    PostQuitMessage(0);
                }
                DefWindowProcW(h, m, w, l)
            }
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let t = std::thread::spawn(move || unsafe {
            let class = w!("SmoothTestAnswers");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(hear), lpszClassName: class, ..Default::default() });
            let h = CreateWindowExW(Default::default(), class, None, Default::default(), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None).unwrap();
            KNOWN.lock().unwrap().push((util::id(h), mark, answer, late));
            tx.send(util::id(h)).unwrap();
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).as_bool() {
                DispatchMessageW(&m);
            }
        });
        let h = rx.recv().unwrap();
        (util::hwnd(h), move || {
            unsafe { PostMessageW(Some(util::hwnd(h)), WM_CLOSE, WPARAM(0), LPARAM(0)).unwrap() };
            t.join().unwrap();
        })
    }
    #[test]
    fn a_window_answers_at_once_or_later_or_not() {
        let ask = |h, mark| message(h, 1, mark, Duration::from_millis(1500), |_| b"?".to_vec());
        for late in [false, true] {
            let (h, end) = stand_in(5, "yes", late);
            assert_eq!(ask(h, 5).as_deref(), Some(&b"yes"[..]));
            end();
        }
        // Refused, and so not waited for.
        let (h, end) = stand_in(5, "", false);
        let t = Instant::now();
        assert_eq!(ask(h, 5), None);
        assert!(t.elapsed() < Duration::from_millis(1000));
        end();
        // An answer to something else.
        let (h, end) = stand_in(6, "yes", false);
        assert_eq!(message(h, 1, 5, Duration::from_millis(150), |_| vec![]), None);
        end();
    }
    #[test]
    fn a_program_is_not_waited_for_too_long() {
        let cmd = Path::new(r"C:\Windows\System32\cmd.exe");
        let long = Duration::from_secs(10);
        assert_eq!(program(cmd, &["/c", "echo", "yes"], long).as_deref(), Some(&b"yes\r\n"[..]));
        assert_eq!(program(cmd, &["/c", "exit 1"], long), None);
        let t = Instant::now();
        assert_eq!(program(Path::new(r"C:\Windows\System32\ping.exe"), &["-n", "20", "127.0.0.1"], Duration::from_millis(200)), None);
        assert!(t.elapsed() < Duration::from_secs(5));
        assert_eq!(program(Path::new(r"C:\nowhere\arke.exe"), &[], long), None);
    }
}
