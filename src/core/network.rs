use super::util::*;
use super::proc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::System::Registry::*;
use windows::core::PCWSTR;

const CLASS: &str = "SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e972-e325-11ce-bfc1-08002be10318}";
const NET: &str = "SYSTEM\\CurrentControlSet\\Control\\Network\\{4D36E972-E325-11CE-BFC1-08002BE10318}";

#[derive(Clone, Default)]
pub struct Adapter {
    pub id: String,
    pub desc: String,
    pub name: String,
    pub mac: String,
    pub active: bool,
}

pub static ADAPTERS: Mutex<Vec<Adapter>> = Mutex::new(Vec::new());
pub static BUSY: AtomicBool = AtomicBool::new(false);

pub fn reg_text(root: HKEY, path: &str, value: &str) -> Option<String> {
    unsafe {
        let (p, v) = (wide(path), wide(value));
        let vp = if value.is_empty() { PCWSTR::null() } else { pcw(&v) };
        let mut buf = [0u16; 512];
        let mut n = size_of_val(&buf) as u32;
        (RegGetValueW(root, pcw(&p), vp, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut n)) == ERROR_SUCCESS)
            .then(|| from_wide(&buf))
            .filter(|s| !s.is_empty())
    }
}

fn live() -> Vec<(String, String, u32)> {
    let mut out = Vec::new();
    unsafe {
        let mut n = 0u32;
        GetAdaptersInfo(None, &mut n);
        if n == 0 {
            return out;
        }
        let mut b = vec![0u64; n as usize / 8 + 1];
        let mut p = b.as_mut_ptr() as *mut IP_ADAPTER_INFO;
        if GetAdaptersInfo(Some(p), &mut n) != 0 {
            return out;
        }
        while !p.is_null() {
            let a = &*p;
            let guid: String = a.AdapterName.iter().take_while(|c| **c != 0).map(|c| *c as u8 as char).collect();
            let mac = a.Address[..6].iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(":");
            out.push((guid.trim_matches(['{', '}']).to_uppercase(), mac, a.Index));
            p = a.Next;
        }
    }
    out
}

fn read() -> Vec<Adapter> {
    let live = live();
    let mut best = 0u32;
    unsafe {
        GetBestInterface(0x0808_0808, &mut best);
    }
    let mut out = Vec::new();
    for i in 0.. {
        let id = format!("{i:04}");
        let path = format!("{CLASS}\\{id}");
        let Some(desc) = reg_text(HKEY_LOCAL_MACHINE, &path, "DriverDesc") else {
            if i > 200 || !exists(&path) {
                break;
            }
            continue;
        };
        let Some(cfg) = reg_text(HKEY_LOCAL_MACHINE, &path, "NetCfgInstanceID") else { continue };
        let low = desc.to_lowercase();
        if ["virtual", "loopback", "bluetooth", "wan miniport", "tap-windows", "pseudo"].iter().any(|k| low.contains(k)) {
            continue;
        }
        let name = reg_text(HKEY_LOCAL_MACHINE, &format!("{NET}\\{cfg}\\Connection"), "Name").unwrap_or_else(|| desc.clone());
        let on = live.iter().find(|l| l.0 == cfg.trim_matches(['{', '}']).to_uppercase());
        out.push(Adapter { id, desc, name, mac: on.map(|l| l.1.clone()).unwrap_or("(could not read)".into()), active: on.is_some_and(|l| l.2 == best && best != 0) });
    }
    out
}

fn exists(path: &str) -> bool {
    unsafe {
        let mut k = HKEY::default();
        let p = wide(path);
        let ok = RegOpenKeyExW(HKEY_LOCAL_MACHINE, pcw(&p), None, KEY_READ, &mut k) == ERROR_SUCCESS;
        if ok {
            let _ = RegCloseKey(k);
        }
        ok
    }
}

pub fn refresh() {
    let v = read();
    let none = v.is_empty();
    *ADAPTERS.lock().unwrap() = v;
    if none {
        log("[!] No usable network adapters found.");
    }
    touch();
}

fn set_override(id: &str, mac: Option<&str>) -> Result<(), &'static str> {
    unsafe {
        let mut k = HKEY::default();
        let p = wide(format!("{CLASS}\\{id}"));
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, pcw(&p), None, KEY_WRITE, &mut k) != ERROR_SUCCESS {
            return Err("Failed to open registry key for writing.");
        }
        let ok = match mac {
            Some(m) => {
                let v: Vec<u8> = wide(m).iter().flat_map(|c| c.to_le_bytes()).collect();
                RegSetValueExW(k, windows::core::w!("NetworkAddress"), None, REG_SZ, Some(&v)) == ERROR_SUCCESS
            }
            None => {
                let _ = RegDeleteValueW(k, windows::core::w!("NetworkAddress"));
                true
            }
        };
        let _ = RegCloseKey(k);
        if ok { Ok(()) } else { Err("Failed to write NetworkAddress to registry.") }
    }
}

fn restart(name: &str) -> Result<(), &'static str> {
    let run = |state: &str| proc::run_hidden(&format!("netsh interface set interface \"{name}\" admin={state}"), 60_000) == Some(0);
    if !run("disable") {
        return Err("Failed to disable network adapter.");
    }
    sleep_ms(2000);
    if !run("enable") {
        return Err("Failed to enable network adapter.");
    }
    Ok(())
}

fn change(i: usize, spoof: bool) {
    let Some(a) = ADAPTERS.lock().unwrap().get(i).cloned() else {
        log("[!] Select an adapter from the list first.");
        return;
    };
    if dry() || BUSY.swap(true, Relaxed) {
        return;
    }
    touch();
    bg(move || {
        let mut b = [0u8; 5];
        random(&mut b);
        let mac = format!("02{}", b.iter().map(|x| format!("{x:02X}")).collect::<String>());
        let r = set_override(&a.id, spoof.then_some(mac.as_str())).and_then(|()| {
            log(format!("[i] Restarting adapter \"{}\"...", a.name));
            restart(&a.name)
        });
        refresh();
        let new = ADAPTERS.lock().unwrap().iter().find(|x| x.id == a.id).map(|x| x.mac.clone()).unwrap_or_default();
        BUSY.store(false, Relaxed);
        log(match (r, spoof) {
            (Ok(()), true) => format!("[v] MAC spoofed: {} -> {new}", a.mac),
            (Ok(()), false) => format!("[v] MAC restored to hardware default: {new}"),
            (Err(e), true) => format!("[!] Error spoofing MAC: {e}"),
            (Err(e), false) => format!("[!] Error restoring MAC: {e}"),
        });
    });
}

pub fn spoof(i: usize) {
    change(i, true);
}

pub fn revert(i: usize) {
    change(i, false);
}
