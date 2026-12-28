use super::{App, Dialog};
use crate::engine::util::{self, MSG_CHANGED, pcw, wide};
use crate::engine::*;
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::*;
use windows::Win32::UI::Controls::Dialogs::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::Ime::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

pub const MSG_ELEVATED: u32 = WM_APP + 1;
pub const MSG_UPDATED: u32 = WM_APP + 2;
const MSG_TRAY: u32 = WM_APP + 4;
const MSG_SHOW: u32 = WM_APP + 5;
const CLASS: windows::core::PCWSTR = w!("VelstrapClass");
const T_TRAY: usize = 6;
const T_TIP: usize = 1;
const T_HAND: usize = 2;
const T_RETIRE: usize = 3;
const T_SECOND: usize = 4;
const T_BLINK: usize = 5;

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn with<X>(f: impl FnOnce(&mut App) -> X) -> Option<X> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f)))
}

pub fn copy(s: &str) -> bool {
    let w = wide(s);
    unsafe {
        if OpenClipboard(Some(util::window())).is_err() {
            return false;
        }
        let _ = EmptyClipboard();
        let mut ok = false;
        if let Ok(h) = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2) {
            let p = GlobalLock(h) as *mut u16;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(w.as_ptr(), p, w.len());
                let _ = GlobalUnlock(h);
                ok = SetClipboardData(13, Some(HANDLE(h.0))).is_ok();
            }
        }
        let _ = CloseClipboard();
        ok
    }
}

pub fn paste() -> Option<String> {
    unsafe {
        OpenClipboard(Some(util::window())).ok()?;
        let mut out = None;
        if let Ok(h) = GetClipboardData(13) {
            let g = HGLOBAL(h.0);
            let p = GlobalLock(g) as *const u16;
            if !p.is_null() {
                let n = GlobalSize(g) / 2;
                let v = std::slice::from_raw_parts(p, n);
                out = Some(String::from_utf16_lossy(&v[..v.iter().position(|c| *c == 0).unwrap_or(n)]));
                let _ = GlobalUnlock(g);
            }
        }
        let _ = CloseClipboard();
        out
    }
}

pub fn open_url(url: &str) {
    if util::dry() {
        util::log(format!("[i] Would open {url}"));
        return;
    }
    let u = wide(url);
    unsafe {
        ShellExecuteW(None, w!("open"), pcw(&u), None, None, SW_SHOWNORMAL);
    }
}

fn pick(owner: HWND, title: &str, filter: &str, save: Option<&str>) -> Option<PathBuf> {
    let mut file = vec![0u16; 2048];
    if let Some(s) = save {
        for (i, c) in s.encode_utf16().enumerate() {
            file[i] = c;
        }
    }
    let f: Vec<u16> = filter.replace('|', "\0").encode_utf16().chain([0, 0]).collect();
    let ti = wide(title);
    let mut o = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: pcw(&f),
        lpstrFile: windows::core::PWSTR(file.as_mut_ptr()),
        nMaxFile: 2048,
        lpstrTitle: pcw(&ti),
        lpstrDefExt: if save.is_some() { w!("json") } else { windows::core::PCWSTR::null() },
        Flags: OFN_HIDEREADONLY | OFN_EXPLORER | OFN_NOCHANGEDIR | if save.is_some() { OFN_OVERWRITEPROMPT } else { OFN_FILEMUSTEXIST },
        ..Default::default()
    };
    let ok = unsafe { if save.is_some() { GetSaveFileNameW(&mut o) } else { GetOpenFileNameW(&mut o) } };
    ok.as_bool().then(|| PathBuf::from(util::from_wide(&file)))
}

fn run_dialog(h: HWND, d: Dialog) {
    match d {
        Dialog::Cookies => {
            if let Some(p) = pick(h, "Choose a cookie file", "Cookie / text files|*.txt;*.dat;*.csv;*.log|All files|*.*", None) {
                util::bg(move || match std::fs::read(&p) {
                    Ok(b) => {
                        accounts::import_lines(&String::from_utf8_lossy(&b), &util::file_name(&p));
                        accounts::fetch_details();
                    }
                    Err(_) => util::log("[!] Could not open cookie file."),
                });
            }
        }
        Dialog::Font => {
            if let Some(p) = pick(h, "Choose a font for Roblox", "Fonts (*.ttf, *.otf, *.ttc)|*.ttf;*.otf;*.ttc|All files|*.*", None) {
                util::bg(move || fonts::choose(p));
            }
        }
        Dialog::Mod(i) => {
            let sound = i == 2;
            let f = if sound { "Ogg sound (*.ogg)|*.ogg|All files|*.*" } else { "PNG image (*.png)|*.png|All files|*.*" };
            if let Some(p) = pick(h, if sound { "Choose a sound" } else { "Choose an image" }, f, None) {
                util::bg(move || extras::set_mod(i, p));
            }
        }
        Dialog::FlagsIn => {
            if let Some(p) = pick(h, "Import fast flags", "JSON (*.json)|*.json|All files|*.*", None) {
                match std::fs::read_to_string(&p) {
                    Ok(t) => extras::import_flags(&t),
                    Err(_) => util::log("[!] Could not open that file."),
                }
            }
        }
        Dialog::FlagsOut => {
            if let Some(p) = pick(h, "Export fast flags", "JSON (*.json)|*.json|All files|*.*", Some("ClientAppSettings.json")) {
                let ok = std::fs::write(&p, extras::export_flags()).is_ok();
                util::log(if ok { "[v] Fast flags exported." } else { "[!] Could not write that file." });
            }
        }
    }
}

pub fn command(h: HWND, i: usize) {
    unsafe {
        let _ = match i {
            0 => PostMessageW(Some(h), WM_SYSCOMMAND, WPARAM(SC_MINIMIZE as usize), LPARAM(0)),
            1 => PostMessageW(Some(h), WM_SYSCOMMAND, WPARAM(if IsZoomed(h).as_bool() { SC_RESTORE } else { SC_MAXIMIZE } as usize), LPARAM(0)),
            _ => PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)),
        };
    }
}

fn dpi(h: HWND) -> f32 {
    unsafe { GetDpiForWindow(h).max(48) as f32 / 96.0 }
}

fn px(l: LPARAM) -> (i32, i32) {
    ((l.0 & 0xffff) as i16 as i32, ((l.0 >> 16) & 0xffff) as i16 as i32)
}

fn tray_icon(h: HWND, on: bool) -> bool {
    let mut d = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: h, uID: 1, ..Default::default() };
    unsafe {
        if !on {
            return Shell_NotifyIconW(NIM_DELETE, &d).as_bool();
        }
        d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        d.uCallbackMessage = MSG_TRAY;
        d.hIcon = HICON(GetClassLongPtrW(h, GCLP_HICONSM) as *mut _);
        for (a, b) in d.szTip.iter_mut().zip("Velstrap".encode_utf16()) {
            *a = b;
        }
        Shell_NotifyIconW(NIM_ADD, &d).as_bool() || Shell_NotifyIconW(NIM_MODIFY, &d).as_bool()
    }
}

fn hide(h: HWND) -> bool {
    if !tray_icon(h, true) {
        return false;
    }
    unsafe {
        let _ = ShowWindow(h, SW_HIDE);
    }
    true
}

fn show(h: HWND) {
    unsafe {
        let _ = KillTimer(Some(h), T_TRAY);
        let _ = ShowWindow(h, if IsIconic(h).as_bool() { SW_RESTORE } else { SW_SHOW });
        let _ = SetForegroundWindow(h);
    }
    tray_icon(h, false);
    with(|a| a.refresh());
    redraw(h);
}

fn tray_menu(h: HWND) {
    unsafe {
        let Ok(m) = CreatePopupMenu() else { return };
        let _ = AppendMenuW(m, MF_STRING, 1, w!("Open"));
        let _ = AppendMenuW(m, MF_STRING, 2, w!("Quit"));
        let _ = SetMenuDefaultItem(m, 1, 0);
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let _ = SetForegroundWindow(h);
        let i = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, None, h, None);
        let _ = DestroyMenu(m);
        match i.0 {
            1 => show(h),
            2 => {
                let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
            _ => {}
        }
    }
}

fn taskbar_made() -> u32 {
    static M: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) });
    *M
}

fn running() -> Option<HWND> {
    let me = util::self_exe();
    let mut at = None;
    unsafe {
        while let Ok(h) = FindWindowExW(None, at, CLASS, None) {
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if proc::image(pid).is_some_and(|p| util::same_path(&p, &me)) {
                return Some(h);
            }
            at = Some(h);
        }
    }
    None
}

fn redraw(h: HWND) {
    unsafe {
        let _ = InvalidateRect(Some(h), None, false);
    }
}

fn held(vk: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(vk.0 as i32) < 0 }
}

fn after(h: HWND) {
    let Some((tip, blink, second, cap)) = with(|a| (a.tip_wait(), a.focus != 0 && a.active, a.wants_second(), a.captured())) else { return };
    unsafe {
        if tip {
            SetTimer(Some(h), T_TIP, 380, None);
        }
        if blink {
            SetTimer(Some(h), T_BLINK, 530, None);
        } else {
            let _ = KillTimer(Some(h), T_BLINK);
        }
        if second {
            SetTimer(Some(h), T_SECOND, 1000, None);
        } else {
            let _ = KillTimer(Some(h), T_SECOND);
        }
        if cap && GetCapture() != h {
            SetCapture(h);
        } else if !cap && GetCapture() == h {
            let _ = ReleaseCapture();
        }
    }
    let Some(d) = with(|a| std::mem::take(&mut a.dialogs)) else { return };
    for d in d {
        run_dialog(h, d);
        with(|a| a.refresh());
        redraw(h);
    }
}

extern "system" fn wndproc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let pass = || DefWindowProcW(h, m, wp, lp);
        let mut used = true;
        match m {
            WM_NCCALCSIZE if wp.0 != 0 => {
                let p = &mut *(lp.0 as *mut NCCALCSIZE_PARAMS);
                let top = p.rgrc[0].top;
                pass();
                p.rgrc[0].top = top;
                if IsZoomed(h).as_bool() {
                    p.rgrc[0].top += GetSystemMetrics(SM_CYSIZEFRAME) + GetSystemMetrics(SM_CXPADDEDBORDER);
                }
                return LRESULT(0);
            }
            WM_NCHITTEST => {
                let hit = pass();
                if hit.0 != HTCLIENT as isize {
                    return hit;
                }
                let (x, y) = px(lp);
                let mut p = POINT { x, y };
                let _ = ScreenToClient(h, &mut p);
                let mut rc = RECT::default();
                let _ = GetClientRect(h, &mut rc);
                let k = dpi(h);
                if !IsZoomed(h).as_bool() && (p.y as f32) < 4.0 * k {
                    let c = (14.0 * k) as i32;
                    return LRESULT(if p.x < c { HTTOPLEFT } else if p.x >= rc.right - c { HTTOPRIGHT } else { HTTOP } as isize);
                }
                let drag = with(|a| a.is_caption(p.x as f32 / k, p.y as f32 / k)).unwrap_or(false);
                return LRESULT(if drag { HTCAPTION } else { HTCLIENT } as isize);
            }
            WM_SYSCOMMAND if wp.0 as u32 & 0xfff0 == SC_MINIMIZE && startup::TRAY.load(Ordering::Relaxed) && hide(h) => return LRESULT(0),
            MSG_TRAY => {
                match lp.0 as u32 {
                    WM_LBUTTONUP => show(h),
                    WM_RBUTTONUP => tray_menu(h),
                    _ => {}
                }
                return LRESULT(0);
            }
            MSG_SHOW => {
                show(h);
                return LRESULT(0);
            }
            _ if m == taskbar_made() => {
                if !IsWindowVisible(h).as_bool() && tray_icon(h, true) {
                    let _ = KillTimer(Some(h), T_TRAY);
                }
                return LRESULT(0);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_GETMINMAXINFO => {
                let i = &mut *(lp.0 as *mut MINMAXINFO);
                let k = dpi(h);
                i.ptMinTrackSize = POINT { x: (980.0 * k) as i32, y: (640.0 * k) as i32 };
                return LRESULT(0);
            }
            WM_DPICHANGED => {
                let q = &*(lp.0 as *const RECT);
                let _ = SetWindowPos(h, None, q.left, q.top, q.right - q.left, q.bottom - q.top, SWP_NOZORDER | SWP_NOACTIVATE);
                redraw(h);
                return LRESULT(0);
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                BeginPaint(h, &mut ps);
                let mut rc = RECT::default();
                let _ = GetClientRect(h, &mut rc);
                if rc.right > 0 && !IsIconic(h).as_bool() {
                    let z = IsZoomed(h).as_bool();
                    with(|a| {
                        a.maxed = z;
                        a.g.resize(rc.right as u32, rc.bottom as u32, dpi(h));
                        a.render(None);
                    });
                }
                let _ = EndPaint(h, &ps);
                return LRESULT(0);
            }
            WM_SIZE => {
                if wp.0 as u32 != SIZE_MINIMIZED {
                    with(|a| a.resized());
                    redraw(h);
                }
                return LRESULT(0);
            }
            WM_ACTIVATE => {
                let on = (wp.0 & 0xffff) != 0;
                with(|a| {
                    a.active = on;
                    a.blink = a.now;
                    if !on {
                        a.lost_focus();
                    }
                });
                redraw(h);
                used = false;
            }
            WM_SETCURSOR if (lp.0 & 0xffff) as u32 == HTCLIENT => {
                let c = with(|a| a.cursor()).unwrap_or(super::Cur::Arrow);
                let n = match c {
                    super::Cur::Arrow => IDC_ARROW,
                    super::Cur::Hand => IDC_HAND,
                    super::Cur::Beam => IDC_IBEAM,
                    super::Cur::No => IDC_NO,
                    super::Cur::Grab => IDC_SIZEALL,
                };
                if let Ok(c) = LoadCursorW(None, n) {
                    SetCursor(Some(c));
                }
                return LRESULT(1);
            }
            WM_MOUSEMOVE => {
                let (x, y) = px(lp);
                let k = dpi(h);
                let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                if !with(|a| a.captured()).unwrap_or(false) {
                    let _ = TrackMouseEvent(&mut t);
                }
                if with(|a| a.mouse(x as f32 / k, y as f32 / k)).unwrap_or(false) {
                    redraw(h);
                }
            }
            WM_MOUSELEAVE => {
                if with(|a| !a.captured() && a.mouse(-999.0, -999.0)).unwrap_or(false) {
                    redraw(h);
                }
            }
            WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONUP => {
                let (x, y) = px(lp);
                let k = dpi(h);
                let shift = held(VK_SHIFT);
                let ctrl = held(VK_CONTROL);
                with(|a| {
                    a.mouse(x as f32 / k, y as f32 / k);
                    match m {
                        WM_LBUTTONDOWN => a.mouse_down(shift, ctrl),
                        WM_LBUTTONUP => a.mouse_up(shift),
                        _ => a.mouse_right(),
                    }
                });
                redraw(h);
            }
            WM_CAPTURECHANGED => {
                with(|a| a.lost_focus());
                return LRESULT(0);
            }
            WM_MOUSEWHEEL => {
                let d = ((wp.0 >> 16) & 0xffff) as i16 as f32 / 120.0;
                if with(|a| a.wheel(d)).unwrap_or(false) {
                    redraw(h);
                }
            }
            WM_KEYDOWN => {
                let (c, s) = (held(VK_CONTROL), held(VK_SHIFT));
                used = with(|a| a.key(wp.0 as u16, c && !held(VK_MENU), s)).unwrap_or(false);
                redraw(h);
            }
            WM_CHAR => {
                let c = wp.0 as u32;
                if c >= 32 && c != 127 {
                    with(|a| a.char(c as u16));
                    redraw(h);
                }
            }
            WM_IME_STARTCOMPOSITION => {
                if let Some(Some((x, y, _))) = with(|a| a.caret) {
                    let c = ImmGetContext(h);
                    if !c.is_invalid() {
                        let k = dpi(h);
                        let f = COMPOSITIONFORM { dwStyle: CFS_POINT, ptCurrentPos: POINT { x: (x * k) as i32, y: (y * k) as i32 }, ..Default::default() };
                        let _ = ImmSetCompositionWindow(c, &f);
                        let _ = ImmReleaseContext(h, c);
                    }
                }
                used = false;
            }
            WM_TIMER => match wp.0 {
                T_TIP => {
                    let _ = KillTimer(Some(h), T_TIP);
                    if with(|a| a.tip_show()).unwrap_or(false) {
                        redraw(h);
                    }
                }
                T_BLINK => {
                    if !IsIconic(h).as_bool() {
                        with(|a| {
                            let q = a.fields.get(&a.focus).map(|f| f.rect.inset(-4.0));
                            if q.is_some() && a.quiet() {
                                a.render(q);
                            }
                        });
                    }
                }
                T_SECOND => {
                    if !IsIconic(h).as_bool() {
                        redraw(h);
                    }
                }
                T_HAND => {
                    let _ = KillTimer(Some(h), T_HAND);
                    if IsWindowVisible(h).as_bool() {
                        let _ = SetForegroundWindow(h);
                    }
                    let old = with(|a| std::mem::take(&mut a.old_window)).unwrap_or(0);
                    if old != 0 && IsWindow(Some(HWND(old as *mut _))).as_bool() {
                        let _ = PostMessageW(Some(HWND(old as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0));
                    }
                }
                T_TRAY => {
                    static TRIES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
                    if tray_icon(h, true) {
                        let _ = KillTimer(Some(h), T_TRAY);
                    } else if TRIES.fetch_add(1, Ordering::Relaxed) >= 30 {
                        let _ = KillTimer(Some(h), T_TRAY);
                        let _ = ShowWindow(h, SW_SHOWMINNOACTIVE);
                    }
                }
                T_RETIRE => {
                    let _ = DestroyWindow(h);
                }
                _ => {}
            },
            MSG_CHANGED => {
                util::touch_seen();
                if !IsIconic(h).as_bool() || with(|a| a.has_log()).unwrap_or(false) {
                    with(|a| a.refresh());
                    redraw(h);
                }
            }
            MSG_ELEVATED => {
                if wp.0 != 0 {
                    with(|a| a.handoff("Switching to administrator mode", "Your session carries over, one moment…", true));
                    shutdown();
                    SetTimer(Some(h), T_RETIRE, 20000, None);
                } else {
                    with(|a| {
                        a.hand = None;
                        a.elevating = false;
                        a.toast('!', "Administrator access was declined.");
                    });
                }
                redraw(h);
            }
            MSG_UPDATED => {
                if with(|a| std::mem::replace(&mut a.elevating, true)).unwrap_or(true) {
                    return LRESULT(0);
                }
                with(|a| a.handoff("Installing update", "Restarting with the new build, one moment…", true));
                redraw(h);
                let args = wide(format!("--handoff={}{}", h.0 as isize, if launch::WATCHING.load(Ordering::Relaxed) { " --multi" } else { "" }));
                shutdown();
                let exe = wide(util::self_exe());
                let res = ShellExecuteW(Some(h), w!("open"), pcw(&exe), pcw(&args), None, SW_SHOWNOACTIVATE);
                if res.0 as isize <= 32 {
                    MessageBoxW(Some(h), w!("The update is installed. Start Velstrap again to use it."), w!("Velstrap"), MB_OK | MB_ICONINFORMATION);
                    let _ = DestroyWindow(h);
                } else {
                    SetTimer(Some(h), T_RETIRE, 20000, None);
                }
            }
            WM_DESTROY => {
                tray_icon(h, false);
                PostQuitMessage(0);
                return LRESULT(0);
            }
            _ => return pass(),
        }
        after(h);
        if used { LRESULT(0) } else { pass() }
    }
}

pub fn frame_colours(h: HWND, bg: u32, line: u32, text: u32, light: bool) {
    let bgr = |c: u32| ((c & 255) << 16) | (c & 0xff00) | (c >> 16);
    let dark = windows::core::BOOL(!light as i32);
    unsafe {
        let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const _ as *const _, 4);
        for (k, v) in [(DWMWA_CAPTION_COLOR, bg), (DWMWA_BORDER_COLOR, line), (DWMWA_TEXT_COLOR, text)] {
            let v = bgr(v);
            let _ = DwmSetWindowAttribute(h, k, &v as *const _ as *const _, 4);
        }
    }
}

pub fn run() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let args: Vec<String> = std::env::args().skip(1).collect();
        let old = args.iter().find_map(|a| a.strip_prefix("--handoff=")).and_then(|v| v.parse::<isize>().ok()).unwrap_or(0);
        let multi = args.iter().any(|a| a == "--multi");
        let boot = args.iter().any(|a| a == startup::ARG);
        if old != 0 {
            util::sleep_ms(500);
        } else if let Some(h) = running() {
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            let _ = AllowSetForegroundWindow(pid);
            if boot || PostMessageW(Some(h), MSG_SHOW, WPARAM(0), LPARAM(0)).is_ok() {
                return;
            }
        }
        init();
        let inst: HINSTANCE = GetModuleHandleW(None).map(Into::into).unwrap_or_default();
        let icon = LoadIconW(Some(inst), windows::core::PCWSTR(1 as *const u16)).unwrap_or_default();
        let small = LoadImageW(Some(inst), windows::core::PCWSTR(1 as *const u16), IMAGE_ICON, GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON), LR_DEFAULTCOLOR)
            .map(|i| HICON(i.0))
            .unwrap_or_default();
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: inst,
            lpszClassName: CLASS,
            hIcon: icon,
            hIconSm: small,
            hbrBackground: CreateSolidBrush(COLORREF(0x0e0c0b)),
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let k = GetDpiForSystem() as f32 / 96.0;
        let mut wa = RECT::default();
        let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut wa as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        let (ww, wh) = (wa.right - wa.left, wa.bottom - wa.top);
        let (cw, ch) = (((1280.0 * k) as i32).min(ww - 40), ((820.0 * k) as i32).min(wh - 40));
        let Ok(h) = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            CLASS,
            w!("Velstrap"),
            WS_OVERLAPPEDWINDOW,
            wa.left + (ww - cw) / 2,
            wa.top + (wh - ch) / 2,
            cw,
            ch,
            None,
            None,
            Some(inst),
            None,
        ) else {
            return;
        };
        let nc = WTA_OPTIONS { dwFlags: WTNCA_NODRAWCAPTION | WTNCA_NODRAWICON, dwMask: WTNCA_NODRAWCAPTION | WTNCA_NODRAWICON };
        let _ = SetWindowThemeAttribute(h, WTA_NONCLIENT, &nc as *const _ as *const _, size_of::<WTA_OPTIONS>() as u32);
        for m in [MSG_SHOW, taskbar_made()] {
            let _ = ChangeWindowMessageFilterEx(h, m, MSGFLT_ALLOW, None);
        }
        let app = match App::new(h, old) {
            Ok(a) => a,
            Err(e) => {
                let s = wide(format!("The window could not be drawn on this PC.\n\n{e}"));
                MessageBoxW(None, pcw(&s), w!("Velstrap"), MB_OK | MB_ICONERROR);
                shutdown();
                return;
            }
        };
        APP.with(|a| *a.borrow_mut() = Some(app));
        with(|a| a.sync_frame());
        util::set_window(h);
        util::touch_seen();
        util::touch();
        let prev = HWND(old as *mut _);
        let mut wp = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        if old != 0 && IsWindow(Some(prev)).as_bool() && GetWindowPlacement(prev, &mut wp).is_ok() {
            let hidden = !IsWindowVisible(prev).as_bool();
            wp.showCmd = if hidden { SW_HIDE.0 } else if wp.showCmd == SW_SHOWMAXIMIZED.0 as u32 { SW_SHOWMAXIMIZED.0 } else { SW_SHOWNOACTIVATE.0 } as u32;
            let _ = SetWindowPlacement(h, &wp);
            if hidden && !tray_icon(h, true) {
                SetTimer(Some(h), T_TRAY, 2000, None);
            }
            let _ = SetWindowPos(h, Some(prev), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            SetTimer(Some(h), T_HAND, 350, None);
        } else {
            with(|a| a.old_window = 0);
            let quiet = std::env::var_os("VELS_QUIET").is_some();
            if boot && startup::TRAY.load(Ordering::Relaxed) {
                if !tray_icon(h, true) {
                    SetTimer(Some(h), T_TRAY, 2000, None);
                }
            } else {
                let _ = ShowWindow(h, if boot { SW_SHOWMINNOACTIVE } else if quiet { SW_SHOWNOACTIVATE } else { SW_SHOWDEFAULT });
            }
        }
        let _ = UpdateWindow(h);
        if multi {
            launch::start_watching();
        }
        util::bg(builds::fetch_versions);
        util::bg(network::refresh);
        util::bg(accounts::fetch_details);
        let place = places::CURRENT.load(Ordering::Relaxed);
        if place > 0 {
            util::bg(move || roblox::fetch_place(place));
        }
        let mut msg = MSG::default();
        let mut last = std::time::Instant::now();
        'main: loop {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    break 'main;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let step = with(|a| if a.moving { 10 } else if a.slow { 32 } else if a.snowing() { 33 } else { 0 }).unwrap_or(0);
            if step == 0 || IsIconic(h).as_bool() || !IsWindowVisible(h).as_bool() {
                let left = with(|a| a.wake - a.time()).unwrap_or(f64::MAX);
                if left > 1e6 || IsIconic(h).as_bool() || !IsWindowVisible(h).as_bool() {
                    let _ = WaitMessage();
                } else if left > 0.0 {
                    MsgWaitForMultipleObjects(None, false, (left * 1000.0) as u32 + 1, QS_ALLINPUT);
                } else {
                    redraw(h);
                    let _ = UpdateWindow(h);
                    with(|a| if a.wake <= a.now { a.wake = f64::MAX });
                }
                continue;
            }
            let gone = last.elapsed().as_millis() as u64;
            if gone < step {
                MsgWaitForMultipleObjects(None, false, (step - gone) as u32, QS_ALLINPUT);
                if last.elapsed().as_millis() as u64 + 1 < step {
                    continue;
                }
            }
            if step == 10 {
                let _ = DwmFlush();
            }
            last = std::time::Instant::now();
            if step == 33 && with(|a| a.wake > a.time()).unwrap_or(true) {
                with(|a| a.snow_frame());
                continue;
            }
            redraw(h);
            let _ = UpdateWindow(h);
        }
        if std::env::var_os("VELS_LOG").is_some() {
            util::log(format!("frames {}", with(|a| a.frames).unwrap_or(0)));
        }
        shutdown();
        APP.with(|a| *a.borrow_mut() = None);
    }
}
