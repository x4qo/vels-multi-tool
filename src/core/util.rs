use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicIsize, AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};
use windows::core::PCWSTR;

pub const MSG_CHANGED: u32 = WM_APP + 3;

static LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());
static VERSION: AtomicU64 = AtomicU64::new(1);
static WINDOW: AtomicIsize = AtomicIsize::new(0);
static POSTED: AtomicU64 = AtomicU64::new(0);

pub fn set_window(h: HWND) {
    WINDOW.store(h.0 as isize, Ordering::Release);
}

pub fn window() -> HWND {
    HWND(WINDOW.load(Ordering::Acquire) as *mut _)
}

pub fn post(msg: u32, w: usize) {
    let h = window();
    if !h.is_invalid() {
        unsafe {
            let _ = PostMessageW(Some(h), msg, WPARAM(w), LPARAM(0));
        }
    }
}

pub fn touch() {
    VERSION.fetch_add(1, Ordering::AcqRel);
    if POSTED.swap(1, Ordering::AcqRel) == 0 {
        post(MSG_CHANGED, 0);
    }
}

pub fn touch_seen() {
    POSTED.store(0, Ordering::Release);
}

pub fn log(msg: impl Into<String>) {
    let msg = msg.into();
    if std::env::var_os("VELS_LOG").is_some() {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(data("vels.log")) {
            let _ = writeln!(f, "{msg}");
        }
    }
    let mut l = LOG.lock().unwrap();
    l.push(msg);
    if l.len() > 200 {
        l.drain(..100);
    }
    drop(l);
    touch();
}

pub fn take_log() -> Vec<String> {
    std::mem::take(&mut *LOG.lock().unwrap())
}

pub fn dry() -> bool {
    static DRY: LazyLock<bool> = LazyLock::new(|| std::env::var_os("VELS_DRY").is_some());
    *DRY
}

pub fn bg(f: impl FnOnce() + Send + 'static) {
    let _ = std::thread::Builder::new().stack_size(512 * 1024).spawn(f);
}

pub fn sleep_ms(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

pub fn self_exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}

pub fn exe_dir() -> &'static Path {
    static DIR: LazyLock<PathBuf> = LazyLock::new(|| self_exe().parent().map(Path::to_path_buf).unwrap_or_default());
    &DIR
}

pub fn data(name: &str) -> PathBuf {
    exe_dir().join(name)
}

pub fn read_text(name: &str) -> Option<String> {
    std::fs::read(data(name)).ok().map(|b| String::from_utf8_lossy(&b).into_owned())
}

pub fn write_safe(path: &Path, bytes: &[u8]) -> bool {
    let tmp = with_suffix(path, ".tmp");
    if std::fs::write(&tmp, bytes).is_err() {
        return std::fs::write(path, bytes).is_ok();
    }
    if std::fs::rename(&tmp, path).is_err() {
        let ok = std::fs::write(path, bytes).is_ok();
        let _ = std::fs::remove_file(&tmp);
        return ok;
    }
    true
}

pub fn save(name: &str, text: impl AsRef<[u8]>) {
    write_safe(&data(name), text.as_ref());
}

pub fn with_suffix(p: &Path, suffix: &str) -> PathBuf {
    let mut s: OsString = p.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

pub fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from)
}

pub fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain(std::iter::once(0)).collect()
}

pub fn pcw(v: &[u16]) -> PCWSTR {
    PCWSTR(v.as_ptr())
}

pub fn from_wide(v: &[u16]) -> String {
    let n = v.iter().position(|c| *c == 0).unwrap_or(v.len());
    OsString::from_wide(&v[..n]).to_string_lossy().into_owned()
}

pub fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

pub fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub fn random(buf: &mut [u8]) {
    use windows::Win32::Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom};
    unsafe {
        let _ = BCryptGenRandom(None, buf, BCRYPT_USE_SYSTEM_PREFERRED_RNG);
    }
}

pub fn random_range(lo: u32, hi: u32) -> u32 {
    let mut b = [0u8; 4];
    random(&mut b);
    lo + u32::from_le_bytes(b) % (hi - lo + 1)
}

pub fn one_line(s: &str) -> String {
    s.chars().map(|c| if matches!(c, '\t' | '\n' | '\r') { ' ' } else { c }).collect()
}

pub fn plural(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

pub fn same_file(a: &Path, b: &Path) -> bool {
    match (std::fs::metadata(a), std::fs::metadata(b)) {
        (Ok(x), Ok(y)) => x.len() == y.len() && x.modified().ok() == y.modified().ok(),
        _ => false,
    }
}

pub fn same_path(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

pub fn copy(a: &Path, b: &Path) -> bool {
    std::fs::copy(a, b).is_ok()
}

pub fn subdirs(root: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(root)
        .map(|d| d.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect())
        .unwrap_or_default()
}
