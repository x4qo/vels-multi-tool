use super::http::local::{self, Socket};
use super::network::reg_text;
use super::util::*;
use super::{accounts, proc};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::*};
use std::time::{Duration, Instant};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

pub static WAITING: AtomicBool = AtomicBool::new(false);
static GEN: AtomicU32 = AtomicU32::new(0);
static ONE: Mutex<()> = Mutex::new(());

pub fn chrome() -> Option<PathBuf> {
    if std::env::var_os("VELS_NO_CHROME").is_some() {
        return None;
    }
    ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
        .iter()
        .filter_map(|v| env_path(v))
        .map(|p| p.join("Google\\Chrome\\Application\\chrome.exe"))
        .chain([HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().filter_map(|r| reg_text(r, "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths\\chrome.exe", "").map(PathBuf::from)))
        .find(|p| p.exists())
}

fn free_port() -> Option<u16> {
    std::net::TcpListener::bind("127.0.0.1:0").ok()?.local_addr().ok().map(|a| a.port())
}

pub fn page_path(json: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let url = v.as_array()?.iter().find(|p| p["type"] == "page")?["webSocketDebuggerUrl"].as_str()?;
    url.find("/devtools/").map(|i| url[i..].to_string())
}

pub fn session_cookie(reply: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(reply).ok()?;
    let c = v["result"]["cookies"].as_array()?.iter().find(|c| c["name"] == ".ROBLOSECURITY")?["value"].as_str()?;
    (c.len() > 100 && c.contains("WARNING:-DO-NOT-SHARE-THIS")).then(|| c.to_string())
}

fn attach(port: u16) -> Option<Socket> {
    for _ in 0..100 {
        if let Some(p) = page_path(&local::get(port, "/json/list")) {
            return Socket::open(port, &p);
        }
        sleep_ms(100);
    }
    None
}

fn remove_later(dir: &Path) {
    for _ in 0..20 {
        let _ = std::fs::remove_dir_all(dir);
        if !dir.exists() {
            return;
        }
        sleep_ms(100);
    }
}

pub fn cancel() {
    GEN.fetch_add(1, SeqCst);
    WAITING.store(false, SeqCst);
    touch();
}

pub fn sign_in() {
    let Some(exe) = chrome() else { return };
    let me = GEN.fetch_add(1, SeqCst) + 1;
    WAITING.store(true, SeqCst);
    touch();
    bg(move || {
        let _one = ONE.lock().unwrap();
        let found = if GEN.load(SeqCst) == me { wait_for_cookie(&exe, me) } else { None };
        if GEN.load(SeqCst) == me {
            WAITING.store(false, SeqCst);
            match &found {
                Some(c) => {
                    accounts::add_from_cookie(c);
                }
                None => log("[!] Sign-in was not finished."),
            }
            touch();
        }
    });
}

fn wait_for_cookie(exe: &Path, me: u32) -> Option<String> {
    let port = free_port()?;
    let dir = data("chrome_login_data").join(format!("login_{}_{}", std::process::id(), now_ms()));
    if std::fs::create_dir_all(&dir).is_err() {
        log("[!] Failed to create a temporary Chrome profile.");
        return None;
    }
    let cmd = format!(
        "\"{}\" --remote-debugging-port={port} --user-data-dir=\"{}\" --no-first-run --no-default-browser-check --new-window \"https://www.roblox.com/login\"",
        exe.display(),
        dir.display()
    );
    let Ok(_child) = proc::spawn(&cmd, None, false) else {
        remove_later(&dir);
        log("[!] Failed to launch Chrome.");
        return None;
    };
    let mut found = None;
    match attach(port) {
        None => log("[!] Chrome did not open its sign-in window in time."),
        Some(ws) => {
            let start = Instant::now();
            let mut id = 0;
            while start.elapsed() < Duration::from_secs(300) && GEN.load(SeqCst) == me {
                id += 1;
                if !ws.send(&format!("{{\"id\":{id},\"method\":\"Network.getAllCookies\"}}")) {
                    break;
                }
                let Some(r) = ws.receive() else { break };
                found = session_cookie(&r);
                if found.is_some() {
                    break;
                }
                sleep_ms(1500);
            }
            ws.send(&format!("{{\"id\":{},\"method\":\"Browser.close\"}}", id + 1));
            sleep_ms(750);
        }
    }
    remove_later(&dir);
    found
}

fn plain_dir(p: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir() && m.file_attributes() & 0x400 == 0)
}

fn in_use(profile: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    match std::fs::OpenOptions::new().read(true).share_mode(0).open(profile.join("lockfile")) {
        Ok(_) => false,
        Err(e) => e.kind() != std::io::ErrorKind::NotFound,
    }
}

fn folder_bytes(p: &Path) -> u64 {
    std::fs::read_dir(p)
        .map(|d| {
            d.flatten()
                .map(|e| match e.file_type() {
                    Ok(t) if t.is_dir() => folder_bytes(&e.path()),
                    Ok(t) if t.is_file() => e.metadata().map(|m| m.len()).unwrap_or(0),
                    _ => 0,
                })
                .sum()
        })
        .unwrap_or(0)
}

pub fn trim(profile: &Path, keep: u64) -> bool {
    if !plain_dir(profile) || in_use(profile) {
        return false;
    }
    for n in ["optimization_guide_model_store", "component_crx_cache", "WasmTtsEngine", "OnDeviceHeadSuggestModel", "BrowserMetrics"] {
        if plain_dir(&profile.join(n)) {
            let _ = std::fs::remove_dir_all(profile.join(n));
        }
    }
    let caches: Vec<PathBuf> = [
        "Default\\Cache",
        "Default\\Code Cache",
        "Default\\GPUCache",
        "Default\\DawnWebGPUCache",
        "Default\\DawnGraphiteCache",
        "GrShaderCache",
        "GPUPersistentCache",
        "ShaderCache",
    ]
    .iter()
    .map(|n| profile.join(n))
    .filter(|p| plain_dir(p))
    .collect();
    if caches.iter().map(|p| folder_bytes(p)).sum::<u64>() > keep {
        for c in caches {
            let _ = std::fs::remove_dir_all(c);
        }
    }
    true
}

const FLAGS: &str = " --disk-cache-size=52428800 --disable-component-update --disable-features=OptimizationGuideModelDownloading,OptimizationHintsFetching,OptimizationTargetPrediction,OptimizationHints";

pub fn open_web(ids: Vec<i64>) {
    let Some(exe) = chrome() else { return };
    for id in ids {
        let (Some(a), exe) = (accounts::get(id), exe.clone()) else { continue };
        bg(move || {
            if let Err(e) = web_session(&exe, &a) {
                log(e);
            }
        });
    }
}

fn web_session(exe: &Path, a: &accounts::Account) -> Result<(), String> {
    if a.cookie.is_empty() {
        return Err("[!] This account has no saved cookie to open the web with.".into());
    }
    let dir = data("web_profiles").join(if a.id > 0 { format!("acct_{}", a.id) } else { "acct_default".into() });
    let port = free_port().ok_or("[!] Could not reserve a local port for Chrome.")?;
    let _ = std::fs::create_dir_all(&dir);
    trim(&dir, 50 * 1024 * 1024);
    let cmd = format!(
        "\"{}\" --remote-debugging-port={port} --user-data-dir=\"{}\" --no-first-run --no-default-browser-check{FLAGS} --new-window \"about:blank\"",
        exe.display(),
        dir.display()
    );
    proc::spawn(&cmd, None, false).map_err(|_| "[!] Failed to launch Chrome.")?;
    log(format!("[i] Opened a browser window for {}.", a.username));
    let ws = attach(port).ok_or("[!] The browser is open, but it could not be signed in.")?;
    let mut id = 0;
    let mut ask = |method: &str, params: serde_json::Value| {
        id += 1;
        if !ws.send(&serde_json::json!({ "id": id, "method": method, "params": params }).to_string()) {
            return false;
        }
        for _ in 0..60 {
            let Some(r) = ws.receive() else { return false };
            if let Some(v) = serde_json::from_str::<serde_json::Value>(&r).ok().filter(|v| v["id"] == id) {
                return v.get("error").is_none();
            }
        }
        false
    };
    ask("Network.enable", serde_json::json!({}));
    let ok = ask("Network.setCookie", serde_json::json!({ "name": ".ROBLOSECURITY", "value": a.cookie, "domain": ".roblox.com", "path": "/", "secure": true, "httpOnly": true }));
    ask("Page.navigate", serde_json::json!({ "url": "https://www.roblox.com/home" }));
    if ok {
        log(format!("[v] Signed the browser into {}.", a.username));
        Ok(())
    } else {
        Err(format!("[!] Opened the browser but couldn't confirm the session cookie for {}.", a.username))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devtools_replies() {
        let l = r#"[{"type":"other","webSocketDebuggerUrl":"ws://x/devtools/a"},{"type":"page","webSocketDebuggerUrl":"ws://127.0.0.1:1/devtools/page/B"}]"#;
        assert_eq!(page_path(l).as_deref(), Some("/devtools/page/B"));
        assert!(page_path("").is_none() && page_path("[]").is_none());
        let good = format!("_|WARNING:-DO-NOT-SHARE-THIS{}", "x".repeat(100));
        let r = |v: &str| format!("{{\"id\":1,\"result\":{{\"cookies\":[{{\"name\":\"a\",\"value\":\"b\"}},{{\"name\":\".ROBLOSECURITY\",\"value\":\"{v}\"}}]}}}}");
        assert_eq!(session_cookie(&r(&good)), Some(good));
        assert!(session_cookie(&r("short")).is_none());
    }

    #[test]
    fn trims_only_caches() {
        let d = std::env::temp_dir().join(format!("velstest_web_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for p in ["Default\\Cache", "Default\\Network", "BrowserMetrics"] {
            std::fs::create_dir_all(d.join(p)).unwrap();
            std::fs::write(d.join(p).join("f"), vec![0; 1000]).unwrap();
        }
        assert!(trim(&d, 5000) && d.join("Default\\Cache").exists() && !d.join("BrowserMetrics").exists());
        assert!(trim(&d, 500) && !d.join("Default\\Cache").exists() && d.join("Default\\Network\\f").exists());
        std::fs::remove_dir_all(d).unwrap();
    }
}
