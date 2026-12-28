use super::client::{reg_get, reg_set};
use super::util::*;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use windows::Win32::Foundation::{ERROR_SUCCESS, WIN32_ERROR};
use windows::Win32::System::Registry::*;

pub const ARG: &str = "--startup";
const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const APPROVED: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";
const NAME: &str = "Velstrap";

pub static TRAY: AtomicBool = AtomicBool::new(false);
pub static ON: AtomicBool = AtomicBool::new(false);

pub fn load() {
    TRAY.store(read_text("tray.dat").is_some_and(|t| t.trim() == "1"), Relaxed);
    refresh();
}

pub fn set_tray(on: bool) {
    TRAY.store(on, Relaxed);
    save("tray.dat", if on { "1" } else { "0" });
    touch();
}

fn command(exe: &Path) -> String {
    format!("\"{}\" {ARG}", exe.display())
}

fn target(line: &str) -> Option<&str> {
    line.strip_prefix('"')?.split('"').next()
}

pub fn refresh() {
    let on = reg_get(RUN, NAME).is_some_and(|line| {
        let Some(old) = target(&line) else { return false };
        if !Path::new(old).exists() {
            return !dry() && !blocked() && reg_set(RUN, NAME, &command(&self_exe()));
        }
        same_path(Path::new(old), &self_exe()) && !blocked()
    });
    ON.store(on, Relaxed);
}

fn blocked() -> bool {
    let (k, n) = (wide(APPROVED), wide(NAME));
    let mut b = [0u8; 16];
    let mut size = b.len() as u32;
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, pcw(&k), pcw(&n), RRF_RT_REG_BINARY, None, Some(b.as_mut_ptr() as *mut _), Some(&mut size)) };
    r == ERROR_SUCCESS && b[0] & 1 == 1
}

fn remove(key: &str) -> WIN32_ERROR {
    let (k, n) = (wide(key), wide(NAME));
    unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, pcw(&k), pcw(&n)) }
}

pub fn set_on(on: bool) {
    let ok = if on {
        let _ = remove(APPROVED);
        reg_set(RUN, NAME, &command(&self_exe()))
    } else {
        remove(RUN) == ERROR_SUCCESS
    };
    if !ok {
        log("[!] Windows did not save the startup setting.");
    }
    refresh();
    touch();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_line_round_trips() {
        let p = Path::new("C:\\My Tools\\Velstrap.exe");
        assert_eq!(command(p), "\"C:\\My Tools\\Velstrap.exe\" --startup");
        assert_eq!(target(&command(p)), p.to_str());
        assert_eq!(target("nonsense"), None);
    }
}
