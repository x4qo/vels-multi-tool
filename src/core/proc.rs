use super::util::*;
use std::collections::HashMap;
use std::ffi::c_void;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicI32, AtomicU64, Ordering::Relaxed};
use windows::Win32::Foundation::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::*;
use windows::core::PWSTR;

pub const ROBLOX: &str = "RobloxPlayerBeta.exe";

pub struct Owned(pub HANDLE);
impl Drop for Owned {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

pub static ALIVE: AtomicI32 = AtomicI32::new(0);
pub static CPU: AtomicI32 = AtomicI32::new(0);
static LAST: Mutex<(u64, Vec<(u32, u32)>)> = Mutex::new((0, Vec::new()));

pub fn list(name: &str) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let snap = Owned(snap);
        let mut pe = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let want: Vec<u16> = name.encode_utf16().collect();
        let mut more = Process32FirstW(snap.0, &mut pe).is_ok();
        while more {
            let same = pe.szExeFile[want.len()] == 0
                && want.iter().zip(&pe.szExeFile).all(|(a, b)| a == b || (*a < 128 && *b < 128 && (*a as u8).eq_ignore_ascii_case(&(*b as u8))));
            if same {
                out.push((pe.th32ProcessID, pe.th32ParentProcessID));
            }
            more = Process32NextW(snap.0, &mut pe).is_ok();
        }
    }
    out
}

pub fn roblox_now() -> Vec<(u32, u32)> {
    let v = list(ROBLOX);
    *LAST.lock().unwrap() = (unsafe { GetTickCount64() }, v.clone());
    if ALIVE.swap(v.len() as i32, Relaxed) != v.len() as i32 {
        touch();
    }
    v
}

pub fn roblox() -> Vec<(u32, u32)> {
    {
        let l = LAST.lock().unwrap();
        if l.0 != 0 && unsafe { GetTickCount64() } - l.0 < 900 {
            return l.1.clone();
        }
    }
    roblox_now()
}

pub fn roblox_pids() -> Vec<u32> {
    roblox_now().into_iter().map(|p| p.0).collect()
}

pub fn refresh() {
    roblox_now();
    static PREV: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];
    unsafe {
        let (mut i, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
        if GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u)).is_err() {
            return;
        }
        let n = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
        let (idle, total) = (n(i), n(k) + n(u));
        let (di, dt) = (idle.wrapping_sub(PREV[0].swap(idle, Relaxed)), total.wrapping_sub(PREV[1].swap(total, Relaxed)));
        if dt > 0 && dt < 1 << 40 {
            let v = ((dt.saturating_sub(di)) as f64 * 100.0 / dt as f64).round() as i32;
            if CPU.swap(v, Relaxed) != v {
                touch();
            }
        }
    }
}

#[link(name = "ntdll", kind = "raw-dylib")]
unsafe extern "system" {
    fn NtQueryInformationProcess(h: HANDLE, class: u32, info: *mut c_void, len: u32, ret: *mut u32) -> i32;
    fn NtQueryObject(h: HANDLE, class: u32, info: *mut c_void, len: u32, ret: *mut u32) -> i32;
}

#[repr(C)]
struct UnicodeString {
    len: u16,
    max: u16,
    buf: *const u16,
}

unsafe fn unicode(buf: &[u64]) -> &[u16] {
    unsafe {
        let s = &*(buf.as_ptr() as *const UnicodeString);
        if s.buf.is_null() { &[] } else { std::slice::from_raw_parts(s.buf, s.len as usize / 2) }
    }
}

pub fn command_line(pid: u32) -> String {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let h = Owned(h);
        let mut need = 0u32;
        NtQueryInformationProcess(h.0, 60, std::ptr::null_mut(), 0, &mut need);
        if need == 0 || need > 1 << 20 {
            return String::new();
        }
        let mut buf = vec![0u64; need as usize / 8 + 1];
        if NtQueryInformationProcess(h.0, 60, buf.as_mut_ptr() as *mut c_void, need, &mut need) < 0 {
            return String::new();
        }
        String::from_utf16_lossy(unicode(&buf))
    }
}

pub fn image(pid: u32) -> Option<std::path::PathBuf> {
    unsafe {
        let h = Owned(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?);
        let mut b = [0u16; 1024];
        let mut n = b.len() as u32;
        QueryFullProcessImageNameW(h.0, PROCESS_NAME_WIN32, windows::core::PWSTR(b.as_mut_ptr()), &mut n).ok()?;
        Some(super::util::from_wide(&b).into())
    }
}

pub fn started_at(pid: u32) -> i64 {
    static CACHE: Mutex<Option<HashMap<u32, i64>>> = Mutex::new(None);
    let mut c = CACHE.lock().unwrap();
    let c = c.get_or_insert_with(HashMap::new);
    if let Some(v) = c.get(&pid) {
        return *v;
    }
    let v = unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return 0 };
        let h = Owned(h);
        let mut t = [FILETIME::default(); 4];
        let [a, b, k, u] = &mut t;
        if GetProcessTimes(h.0, a, b, k, u).is_err() {
            return 0;
        }
        (((a.dwHighDateTime as u64) << 32 | a.dwLowDateTime as u64) / 10_000_000) as i64 - 11_644_473_600
    };
    if c.len() > 256 {
        c.clear();
    }
    c.insert(pid, v);
    v
}

pub fn alive(pid: u32) -> bool {
    unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid).is_ok_and(|h| WaitForSingleObject(Owned(h).0, 0) == WAIT_TIMEOUT) }
}

fn debug_privilege() {
    use windows::Win32::Security::*;
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| unsafe {
        let mut t = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut t).is_err() {
            return;
        }
        let t = Owned(t);
        let mut tp = TOKEN_PRIVILEGES { PrivilegeCount: 1, ..Default::default() };
        tp.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
        if LookupPrivilegeValueW(None, windows::core::w!("SeDebugPrivilege"), &mut tp.Privileges[0].Luid).is_ok() {
            let _ = AdjustTokenPrivileges(t.0, false, Some(&tp), 0, None, None);
        }
    });
}

pub fn close_named_events(pid: u32, suffix: &str) -> Option<usize> {
    debug_privilege();
    unsafe {
        let proc = Owned(OpenProcess(PROCESS_DUP_HANDLE | PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, false, pid).ok()?);
        let want: Vec<u16> = suffix.encode_utf16().collect();
        let event: Vec<u16> = "Event".encode_utf16().collect();
        let mut total = 0u32;
        if GetProcessHandleCount(proc.0, &mut total).is_err() {
            total = 4096;
        }
        let (mut closed, mut seen) = (0, 0u32);
        let mut buf = vec![0u64; 256];
        let mut value = 4usize;
        while value <= 0x40000 && seen < total {
            if WaitForSingleObject(proc.0, 0) != WAIT_TIMEOUT {
                break;
            }
            let remote = HANDLE(value as *mut c_void);
            value += 4;
            let mut dup = HANDLE::default();
            if DuplicateHandle(proc.0, remote, GetCurrentProcess(), &mut dup, 0, false, DUPLICATE_SAME_ACCESS).is_err() {
                continue;
            }
            let dup = Owned(dup);
            seen += 1;
            let mut got = 0u32;
            let size = (buf.len() * 8) as u32;
            if NtQueryObject(dup.0, 2, buf.as_mut_ptr() as *mut c_void, size, &mut got) < 0 || unicode(&buf) != event {
                continue;
            }
            if NtQueryObject(dup.0, 1, buf.as_mut_ptr() as *mut c_void, size, &mut got) < 0 || !unicode(&buf).ends_with(&want) {
                continue;
            }
            drop(dup);
            if DuplicateHandle(proc.0, remote, HANDLE::default(), std::ptr::null_mut(), 0, false, DUPLICATE_CLOSE_SOURCE).is_ok() {
                closed += 1;
            }
        }
        Some(closed)
    }
}

pub fn kill(pids: &[u32]) -> usize {
    unsafe {
        let mut dying = Vec::new();
        for pid in pids {
            if let Ok(h) = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, *pid) {
                let h = Owned(h);
                if TerminateProcess(h.0, 0).is_ok() {
                    dying.push(h);
                }
            }
        }
        for part in dying.chunks(64) {
            let v: Vec<HANDLE> = part.iter().map(|h| h.0).collect();
            WaitForMultipleObjects(&v, true, 6000);
        }
        dying.len()
    }
}

pub fn spawn(cmd: &str, dir: Option<&Path>, hidden: bool) -> Result<Owned, String> {
    unsafe {
        let mut line = wide(cmd);
        let dir = dir.map(wide);
        let mut si = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() };
        if hidden {
            si.dwFlags = STARTF_USESHOWWINDOW;
        }
        let mut pi = PROCESS_INFORMATION::default();
        let flags = if hidden { CREATE_NO_WINDOW } else { PROCESS_CREATION_FLAGS(0) };
        let d = dir.as_ref().map(|d| pcw(d)).unwrap_or(windows::core::PCWSTR::null());
        CreateProcessW(None, Some(PWSTR(line.as_mut_ptr())), None, None, false, flags, None, d, &si, &mut pi).map_err(|e| e.message().trim().to_string())?;
        drop(Owned(pi.hThread));
        Ok(Owned(pi.hProcess))
    }
}

pub fn run_hidden(cmd: &str, timeout_ms: u32) -> Option<u32> {
    let h = spawn(cmd, None, true).ok()?;
    unsafe {
        if WaitForSingleObject(h.0, timeout_ms) == WAIT_TIMEOUT {
            let _ = TerminateProcess(h.0, 1);
            return None;
        }
        let mut code = 1;
        let _ = GetExitCodeProcess(h.0, &mut code);
        Some(code)
    }
}

pub fn is_elevated() -> bool {
    use windows::Win32::Security::*;
    static V: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| unsafe {
        let mut t = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t).is_err() {
            return false;
        }
        let t = Owned(t);
        let mut e = TOKEN_ELEVATION::default();
        let mut n = 0;
        GetTokenInformation(t.0, TokenElevation, Some(&mut e as *mut _ as *mut c_void), size_of::<TOKEN_ELEVATION>() as u32, &mut n).is_ok() && e.TokenIsElevated != 0
    });
    *V
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_own_process() {
        let me = std::process::id();
        let name = file_name(&self_exe());
        assert!(list(&name.to_uppercase()).iter().any(|p| p.0 == me));
        assert!(command_line(me).contains("vels") || command_line(me).contains("Vels"));
        assert!((now() - started_at(me)).abs() < 600);
        assert!(alive(me) && !alive(0xFFFFFFF0));
    }

    #[test]
    fn closes_only_the_named_event_in_another_process() {
        let ps = "powershell -NoProfile -Command \"$a=New-Object Threading.EventWaitHandle($false,0,'velstest_singletonEvent');$b=New-Object Threading.EventWaitHandle($false,0,'velstest_keepEvent');Start-Sleep 30\"";
        let h = spawn(ps, None, true).unwrap();
        let pid = unsafe { GetProcessId(h.0) };
        let exists = |n: &str| unsafe { OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, false, pcw(&wide(n))).map(|h| drop(Owned(h))).is_ok() };
        for _ in 0..100 {
            if exists("velstest_keepEvent") {
                break;
            }
            sleep_ms(100);
        }
        assert!(exists("velstest_singletonEvent"));
        assert_eq!(close_named_events(pid, "velstest_singletonEvent"), Some(1));
        assert!(!exists("velstest_singletonEvent") && exists("velstest_keepEvent") && alive(pid));
        assert_eq!(kill(&[pid]), 1);
    }
}
