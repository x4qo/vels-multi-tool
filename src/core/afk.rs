use super::arrange;
use super::proc;
use super::util::*;
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering::Relaxed};
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub static ON: AtomicBool = AtomicBool::new(false);
pub static NEXT: AtomicI64 = AtomicI64::new(0);
pub static LAST: AtomicI64 = AtomicI64::new(0);
pub static CLICKED: AtomicUsize = AtomicUsize::new(0);
pub static TOTAL: AtomicUsize = AtomicUsize::new(0);
pub static CLOSE_TRAY: AtomicBool = AtomicBool::new(false);
static RUNNING: Mutex<bool> = Mutex::new(false);
static PASS: Mutex<u32> = Mutex::new(0);
const PERIOD: i64 = 18 * 60;

pub fn load() {
    let on = |f: &str| read_text(f).is_some_and(|t| t.trim() == "1");
    CLOSE_TRAY.store(on("closetray.dat"), Relaxed);
    if on("antiafk.dat") {
        ON.store(true, Relaxed);
        begin();
    }
}

pub fn set_close_tray(on: bool) {
    CLOSE_TRAY.store(on, Relaxed);
    save("closetray.dat", if on { "1" } else { "0" });
    touch();
}

pub fn set_on(on: bool) {
    let was = ON.swap(on, Relaxed);
    save("antiafk.dat", if on { "1" } else { "0" });
    if on && !was {
        begin();
    }
    touch();
}

fn begin() {
    NEXT.store(now() + 60, Relaxed);
    let mut r = RUNNING.lock().unwrap();
    if *r {
        return;
    }
    *r = true;
    bg(|| {
        loop {
            sleep_ms(1000);
            {
                let mut r = RUNNING.lock().unwrap();
                if !ON.load(Relaxed) {
                    *r = false;
                    return;
                }
            }
            if now() < NEXT.load(Relaxed) {
                continue;
            }
            for _ in 0..45 {
                if idle_ms() >= 2000 || !ON.load(Relaxed) {
                    break;
                }
                sleep_ms(1000);
            }
            if ON.load(Relaxed) {
                pass(false);
            }
        }
    });
}

pub fn run_now() {
    bg(|| pass(true));
}

fn idle_ms() -> u32 {
    let mut l = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    unsafe { if GetLastInputInfo(&mut l).as_bool() { GetTickCount().wrapping_sub(l.dwTime) } else { 60000 } }
}

fn in_front(h: HWND) -> bool {
    for _ in 0..20 {
        if unsafe { GetForegroundWindow() } == h {
            return true;
        }
        sleep_ms(15);
    }
    false
}

fn bring(h: HWND, ours: &[HWND]) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg == h {
            return true;
        }
        let me = GetCurrentThreadId();
        let other = if fg.is_invalid() { 0 } else { GetWindowThreadProcessId(fg, None) };
        let joined = other != 0 && other != me && AttachThreadInput(me, other, true).as_bool();
        let _ = SetForegroundWindow(h);
        let _ = BringWindowToTop(h);
        if joined {
            let _ = AttachThreadInput(me, other, false);
        }
        if in_front(h) {
            return true;
        }
        SwitchToThisWindow(h, true);
        if in_front(h) {
            return true;
        }
        if !ours.contains(&GetForegroundWindow()) {
            return false;
        }
        let key = |up: bool| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VK_MENU, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, ..Default::default() } },
        };
        SendInput(&[key(false), key(true)], size_of::<INPUT>() as i32);
        let _ = SetForegroundWindow(h);
        in_front(h)
    }
}

fn click(h: HWND, ours: &[HWND]) -> bool {
    unsafe {
        let was_min = IsIconic(h).as_bool();
        if was_min {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        let mut done = 0;
        if bring(h, ours) {
            sleep_ms(if was_min { 350 } else { 120 });
            let mut r = RECT::default();
            if GetClientRect(h, &mut r).is_ok() && r.right > 0 && r.bottom > 0 {
                let (x, y) = (r.right / 2, (r.bottom * 12 / 100).max(60).min(r.bottom - 1));
                let at = LPARAM(((y as u32) << 16 | (x as u32 & 0xFFFF)) as isize);
                let _ = PostMessageW(Some(h), WM_MOUSEMOVE, WPARAM(0), at);
                for _ in 0..2 {
                    if GetForegroundWindow() != h {
                        break;
                    }
                    let _ = PostMessageW(Some(h), WM_LBUTTONDOWN, WPARAM(1), at);
                    sleep_ms(45);
                    let _ = PostMessageW(Some(h), WM_LBUTTONUP, WPARAM(0), at);
                    sleep_ms(110);
                    done += 1;
                }
            }
        }
        if was_min {
            let _ = ShowWindow(h, SW_SHOWMINNOACTIVE);
        }
        done == 2
    }
}

fn pass(manual: bool) {
    let mut retries = PASS.lock().unwrap();
    let wins = arrange::handles();
    let (mut total, mut clicked) = (wins.len(), 0);
    if total > 0 {
        unsafe {
            let prev = GetForegroundWindow();
            for h in &wins {
                if !IsWindow(Some(*h)).as_bool() {
                    total -= 1;
                    continue;
                }
                clicked += click(*h, &wins) as usize;
                sleep_ms(60);
            }
            if !prev.is_invalid() && IsWindow(Some(prev)).as_bool() && !IsIconic(prev).as_bool() && GetForegroundWindow() != prev {
                bring(prev, &wins);
            }
        }
    }
    LAST.store(now(), Relaxed);
    CLICKED.store(clicked, Relaxed);
    TOTAL.store(total, Relaxed);
    let missed = clicked < total;
    *retries = if missed && *retries < 2 && !manual { *retries + 1 } else { 0 };
    NEXT.store(now() + if *retries > 0 { 30 } else { PERIOD }, Relaxed);
    touch();
    if missed && *retries == 0 {
        log(format!("[!] Anti-AFK reached {clicked} of {total} Roblox windows. Keep the PC unlocked."));
    } else if manual {
        log(if total > 0 { format!("[v] Anti-AFK clicked {}.", plural(clicked, "Roblox window")) } else { "[i] Anti-AFK: no Roblox windows are open.".into() });
    }
}

#[derive(Default)]
pub struct AutoClose {
    tray: HashMap<u32, u32>,
}

impl AutoClose {
    pub fn tick(&mut self) {
        if !CLOSE_TRAY.load(Relaxed) {
            self.tray.clear();
            return;
        }
        let pids: Vec<u32> = proc::roblox().into_iter().map(|p| p.0).collect();
        let shown = arrange::with_window(&pids);
        let mut next = HashMap::new();
        for p in pids {
            if !in_background(shown.contains(&p), &proc::command_line(p)) {
                continue;
            }
            let n = self.tray.get(&p).copied().unwrap_or(0) + 1;
            if n < 4 {
                next.insert(p, n);
            } else if proc::kill(&[p]) > 0 {
                log("[v] Closed Roblox, it was only running in the tray.");
            }
        }
        self.tray = next;
    }
}

fn in_background(has_window: bool, line: &str) -> bool {
    !has_window && line.split_whitespace().any(|a| a == "--launch-to-tray")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_tray_copy_is_closed() {
        let tray = "\"C:\\Roblox\\RobloxPlayerBeta.exe\" --launch-to-tray";
        assert!(in_background(false, tray));
        assert!(!in_background(true, tray));
        assert!(!in_background(false, "\"C:\\Roblox\\RobloxPlayerBeta.exe\" roblox-player:1+launchmode:play"));
        assert!(!in_background(false, ""));
    }
}
