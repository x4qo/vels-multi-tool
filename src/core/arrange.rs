use super::launch::TRACK;
use super::util::*;
use super::{accounts, proc};
use std::collections::{BTreeSet, HashMap};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BOOL;

pub const PRESETS: [&str; 6] = ["grid", "columns", "rows", "focus", "cascade", "mini"];

#[derive(Clone)]
pub struct Settings {
    pub preset: usize,
    pub gap: i32,
    pub auto: bool,
    pub monitor: usize,
}

pub static SETTINGS: Mutex<Settings> = Mutex::new(Settings { preset: 0, gap: 6, auto: false, monitor: 0 });
static RUN: Mutex<(i32, i32)> = Mutex::new((0, 0));

pub fn load() {
    let t = read_text("arrange.dat").unwrap_or_default();
    let v: Vec<&str> = t.split_whitespace().collect();
    if let [p, gap, auto, mon, ..] = v.as_slice() {
        if let (Ok(gap), Ok(auto), Ok(mon)) = (gap.parse::<i32>(), auto.parse::<i32>(), mon.parse::<i32>()) {
            *SETTINGS.lock().unwrap() =
                Settings { preset: PRESETS.iter().position(|x| x == p).unwrap_or(0), gap: gap.clamp(0, 40), auto: auto != 0, monitor: mon.max(0) as usize };
        }
    }
}

pub fn change(f: impl FnOnce(&mut Settings)) {
    let mut s = SETTINGS.lock().unwrap();
    f(&mut s);
    s.gap = s.gap.clamp(0, 40);
    save("arrange.dat", format!("{} {} {} {}", PRESETS[s.preset], s.gap, s.auto as u8, s.monitor));
    touch();
}

fn monitors() -> Vec<(RECT, bool)> {
    unsafe extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        unsafe {
            let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            if GetMonitorInfoW(m, &mut i).as_bool() {
                (*(l.0 as *mut Vec<(RECT, bool)>)).push((i.rcWork, i.dwFlags & MONITORINFOF_PRIMARY != 0));
            }
        }
        true.into()
    }
    let mut v: Vec<(RECT, bool)> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&mut v as *mut _ as isize));
    }
    v.sort_by_key(|m| (!m.1, m.0.left));
    v
}

pub fn monitor_labels() -> Vec<String> {
    monitors()
        .iter()
        .enumerate()
        .map(|(i, (r, main))| format!("Display {} · {}×{}{}", i + 1, r.right - r.left, r.bottom - r.top, if *main { " (main)" } else { "" }))
        .collect()
}

fn windows_of(with_min: bool) -> Vec<(HWND, u32)> {
    static OTHER: LazyLock<Option<String>> = LazyLock::new(|| std::env::var("VELS_ARRANGE_EXE").ok().filter(|v| !v.is_empty()));
    let pids: Vec<u32> = match &*OTHER {
        Some(n) => proc::list(n),
        None => proc::roblox(),
    }
    .into_iter()
    .map(|p| p.0)
    .collect();
    if pids.is_empty() {
        return Vec::new();
    }
    struct Ctx {
        pids: Vec<u32>,
        out: Vec<(HWND, u32)>,
        min: bool,
    }
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        unsafe {
            let c = &mut *(l.0 as *mut Ctx);
            if !IsWindowVisible(h).as_bool() || GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid()) {
                return true.into();
            }
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if !c.pids.contains(&pid) || c.out.iter().any(|w| w.1 == pid) {
                return true.into();
            }
            if IsIconic(h).as_bool() {
                if !c.min {
                    return true.into();
                }
            } else {
                let mut r = RECT::default();
                if GetWindowRect(h, &mut r).is_err() || r.right - r.left < 120 || r.bottom - r.top < 80 {
                    return true.into();
                }
            }
            c.out.push((h, pid));
        }
        true.into()
    }
    let mut c = Ctx { pids, out: Vec::new(), min: with_min };
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut c as *mut _ as isize));
    }
    let order: Vec<i64> = accounts::LIST.lock().unwrap().iter().map(|a| a.id).collect();
    let rank: HashMap<u32, usize> = TRACK.lock().unwrap().pids.iter().filter_map(|(u, p)| Some((*p, order.iter().position(|o| o == u)?))).collect();
    c.out.sort_by_key(|w| (rank.get(&w.1).copied().unwrap_or(usize::MAX), w.1));
    c.out
}

pub fn with_window(pids: &[u32]) -> Vec<u32> {
    struct Ctx<'a>(&'a [u32], Vec<u32>);
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
        unsafe {
            let c = &mut *(l.0 as *mut Ctx);
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if c.0.contains(&pid) && IsWindowVisible(h).as_bool() {
                c.1.push(pid);
            }
        }
        true.into()
    }
    let mut c = Ctx(pids, Vec::new());
    if !pids.is_empty() && unsafe { EnumWindows(Some(each), LPARAM(&mut c as *mut _ as isize)) }.is_err() {
        return pids.to_vec();
    }
    c.1
}

pub fn handles() -> Vec<HWND> {
    windows_of(true).into_iter().map(|w| w.0).collect()
}

fn slot(lo: i32, hi: i32, size: i32, count: i32, i: i32) -> i32 {
    if count <= 1 { lo + (hi - lo - size) / 2 } else { lo + ((hi - lo - size) as f64 * i as f64 / (count - 1) as f64).round() as i32 }
}

fn rect(l: i32, t: i32, r: i32, b: i32) -> RECT {
    RECT { left: l, top: t, right: r, bottom: b }
}

fn grid(w: RECT, n: i32, cols: i32, gap: i32, min: (i32, i32)) -> Vec<RECT> {
    let mut out = Vec::new();
    if n <= 0 {
        return out;
    }
    let cols = cols.clamp(1, n);
    let rows = (n + cols - 1) / cols;
    let (l, r, t, b) = (w.left + gap, w.right - gap, w.top + gap, w.bottom - gap);
    let (aw, ah) = ((r - l).max(1), (b - t).max(1));
    let th = ah.min(((ah - gap * (rows - 1)) / rows).max(min.1));
    for row in 0..rows {
        let here = n / rows + (row < n % rows) as i32;
        let tw = aw.min(((aw - gap * (here - 1)) / here).max(min.0));
        let y = slot(t, b, th, rows, row);
        let y2 = if row == rows - 1 && rows > 1 { b } else { y + th };
        for c in 0..here {
            let x = slot(l, r, tw, here, c);
            let x2 = if c == here - 1 && here > 1 { r } else { x + tw };
            out.push(rect(x, y, x2, y2));
        }
    }
    out
}

pub fn layout(preset: usize, wa: RECT, n: i32, gap: i32, min: (i32, i32)) -> Vec<RECT> {
    let (w, h) = (wa.right - wa.left, wa.bottom - wa.top);
    if n <= 0 {
        return Vec::new();
    }
    match PRESETS[preset] {
        "columns" => grid(wa, n, n, gap, min),
        "rows" => grid(wa, n, 1, gap, min),
        "focus" => {
            if n == 1 {
                return grid(wa, 1, 1, gap, min);
            }
            let side = ((w - gap * 3) / 3).max(min.0);
            let main = (w - gap * 3 - side).max(min.0.min(w - gap * 2));
            let mut out = vec![rect(wa.left + gap, wa.top + gap, wa.left + gap + main, wa.bottom - gap)];
            out.extend(grid(rect(wa.right - gap - side - gap, wa.top, wa.right, wa.bottom), n - 1, 1, gap, min));
            out
        }
        "cascade" => {
            let step = 34;
            let (cw, ch) = ((w * 62 / 100).max(min.0.min(w - gap * 2)), (h * 62 / 100).max(min.1.min(h - gap * 2)));
            let fit = (((w - gap * 2 - cw) / step).min((h - gap * 2 - ch) / step) + 1).max(1);
            (0..n)
                .map(|i| {
                    let k = i % fit;
                    let x = (wa.left + gap + k * step + (i / fit) * (step / 2)).min(wa.right - gap - cw);
                    let y = wa.top + gap + k * step;
                    rect(x, y, x + cw, y + ch)
                })
                .collect()
        }
        "mini" => {
            let floor = min.0.max(200);
            let mut tw = floor.max(520);
            while tw > floor {
                let th = (tw * 9 / 16).max(min.1);
                if ((w - gap) / (tw + gap)).max(1) * ((h - gap) / (th + gap)).max(1) >= n {
                    break;
                }
                tw -= 20;
            }
            tw = tw.max(floor);
            let th = (tw * 9 / 16).max(min.1);
            let cols = ((w - gap) / (tw + gap)).max(1);
            let rows = (n + cols - 1) / cols;
            let over = gap + rows * (th + gap) > h;
            (0..n)
                .map(|i| {
                    let x = wa.left + gap + (i % cols) * (tw + gap);
                    let y = if over { slot(wa.top + gap, wa.bottom - gap, th.min(h - gap * 2), rows, i / cols) } else { wa.top + gap + (i / cols) * (th + gap) };
                    rect(x, y, x + tw, y + th)
                })
                .collect()
        }
        _ => {
            let (mut best, mut pick) = (f64::MIN, 1);
            for cols in 1..=n {
                let rows = (n + cols - 1) / cols;
                let (tw, th) = ((w - gap * (cols + 1)) as f64 / cols as f64, (h - gap * (rows + 1)) as f64 / rows as f64);
                if tw <= 0.0 || th <= 0.0 {
                    continue;
                }
                let mut score = tw.min(th * 16.0 / 9.0) * th.min(tw * 9.0 / 16.0);
                let short = (min.0 as f64 - tw).max(0.0) / min.0.max(1) as f64 + (min.1 as f64 - th).max(0.0) / min.1.max(1) as f64;
                if short > 0.0 {
                    score -= short * 1e9;
                }
                if score > best {
                    (best, pick) = (score, cols);
                }
            }
            grid(wa, n, pick, gap, min)
        }
    }
}

fn frame(h: HWND) -> Option<RECT> {
    let mut r = RECT::default();
    unsafe {
        if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as *mut _, size_of::<RECT>() as u32).is_ok() || GetWindowRect(h, &mut r).is_ok() {
            Some(r)
        } else {
            None
        }
    }
}

fn place(h: HWND, t: &RECT) {
    unsafe {
        let mut o = RECT::default();
        let mut e = RECT::default();
        if GetWindowRect(h, &mut o).is_ok() {
            if let Some(f) = frame(h) {
                e = rect(f.left - o.left, f.top - o.top, o.right - f.right, o.bottom - f.bottom);
            }
        }
        let flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS | SWP_NOOWNERZORDER;
        let _ = SetWindowPos(h, None, t.left - e.left, t.top - e.top, t.right - t.left + e.left + e.right, t.bottom - t.top + e.top + e.bottom, flags);
    }
}

fn near(h: HWND, t: &RECT, tol: i32) -> bool {
    frame(h).is_none_or(|f| [f.left - t.left, f.top - t.top, f.right - t.right, f.bottom - t.bottom].iter().all(|d| d.abs() <= tol))
}

fn small(h: HWND) -> bool {
    unsafe { IsIconic(h).as_bool() || IsZoomed(h).as_bool() }
}

pub fn run(preset: Option<usize>, quiet: bool, with_min: bool) {
    let mut min = RUN.lock().unwrap();
    let s = SETTINGS.lock().unwrap().clone();
    let preset = preset.unwrap_or(s.preset);
    let wins: Vec<HWND> = windows_of(with_min).into_iter().map(|w| w.0).collect();
    if wins.is_empty() {
        if !quiet {
            log("[i] No Roblox windows to arrange.");
        }
        return;
    }
    let mons = monitors();
    if mons.is_empty() {
        return;
    }
    let area = mons[s.monitor.min(mons.len() - 1)].0;
    let n = wins.len() as i32;
    if wins.iter().any(|h| small(*h)) {
        for h in wins.iter().filter(|h| small(**h)) {
            unsafe {
                let _ = ShowWindowAsync(*h, SW_SHOWNOACTIVATE);
            }
        }
        for _ in 0..20 {
            sleep_ms(50);
            if !wins.iter().any(|h| small(*h)) {
                break;
            }
        }
    }
    let mut rects = layout(preset, area, n, s.gap, *min);
    'passes: for _ in 0..5 {
        for (h, r) in wins.iter().zip(&rects) {
            if !near(*h, r, 0) {
                place(*h, r);
            }
        }
        for _ in 0..8 {
            sleep_ms(40);
            if wins.iter().zip(&rects).all(|(h, r)| near(*h, r, 1)) {
                break 'passes;
            }
        }
        let (mut lw, mut lh) = (i32::MAX, i32::MAX);
        for (h, r) in wins.iter().zip(&rects) {
            let Some(f) = frame(*h) else { continue };
            let (fw, fh) = (f.right - f.left, f.bottom - f.top);
            if fw > r.right - r.left + 1 {
                lw = lw.min(fw);
            }
            if fh > r.bottom - r.top + 1 {
                lh = lh.min(fh);
            }
        }
        let learnt = (if lw == i32::MAX { min.0 } else { min.0.max(lw) }, if lh == i32::MAX { min.1 } else { min.1.max(lh) });
        if learnt != *min {
            *min = learnt;
            rects = layout(preset, area, n, s.gap, *min);
        }
    }
    let hit = |a: &RECT, b: &RECT| a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom;
    if PRESETS[preset] == "cascade" || rects.iter().enumerate().any(|(i, a)| rects[i + 1..].iter().any(|b| hit(a, b))) {
        for h in wins.iter().rev() {
            unsafe {
                let _ = SetWindowPos(*h, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
            }
        }
    }
    if !quiet {
        log(format!("[v] Arranged {} ({}).", plural(wins.len(), "Roblox window"), PRESETS[preset]));
    }
}

pub static OPEN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

pub fn count() {
    use std::sync::atomic::Ordering::Relaxed;
    let n = if super::proc::ALIVE.load(Relaxed) > 0 { handles().len() } else { 0 };
    if OPEN.swap(n, Relaxed) != n {
        super::util::touch();
    }
}

#[derive(Default)]
pub struct Watcher {
    last: BTreeSet<isize>,
    due: Option<Instant>,
    announced: bool,
    again: u32,
}

impl Watcher {
    pub fn tick(&mut self) {
        if !SETTINGS.lock().unwrap().auto {
            *self = Watcher::default();
            return;
        }
        let cur: BTreeSet<isize> = windows_of(false).into_iter().map(|w| w.0.0 as isize).collect();
        if cur != self.last {
            let grew = cur.len() > self.last.len();
            if !cur.is_empty() {
                self.announced = false;
                self.again = if grew { 2 } else { 0 };
                self.due = Some(Instant::now() + Duration::from_millis(if grew { 2500 } else { 600 }));
            }
            self.last = cur;
        }
        if self.due.is_some_and(|d| Instant::now() >= d) {
            run(None, self.announced, false);
            self.announced = true;
            self.due = (self.again > 0).then(|| Instant::now() + Duration::from_secs(4));
            self.again = self.again.saturating_sub(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_fit_the_screen() {
        let wa = rect(-100, 0, 1820, 1040);
        for p in 0..6 {
            for n in 1..=16 {
                let l = layout(p, wa, n, 6, (0, 0));
                assert_eq!(l.len(), n as usize);
                for r in &l {
                    assert!(r.left >= wa.left && r.right <= wa.right && r.top >= wa.top && r.bottom <= wa.bottom && r.right > r.left && r.bottom > r.top, "{} {n} {r:?}", PRESETS[p]);
                }
                if p < 4 {
                    for (i, a) in l.iter().enumerate() {
                        for b in &l[i + 1..] {
                            assert!(!(a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom), "{} {n}", PRESETS[p]);
                        }
                    }
                }
            }
        }
        assert_eq!(layout(0, wa, 4, 6, (0, 0))[3], rect(863, 523, 1814, 1034));
    }
}
