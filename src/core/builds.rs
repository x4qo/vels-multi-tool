use super::util::*;
use super::{http, proc};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

#[derive(Clone, Default)]
pub struct State {
    pub live: String,
    pub live_date: String,
    pub future: String,
    pub past: String,
    pub past_date: String,
    pub loaded: bool,
    pub active: String,
    pub preferred: String,
    pub status: String,
    pub progress: f32,
    pub busy: bool,
    pub downloaded: Vec<String>,
}

pub static STATE: LazyLock<Mutex<State>> = LazyLock::new(Default::default);

const PACKAGES: [(&str, &str); 21] = [
    ("RobloxApp.zip", ""),
    ("WebView2.zip", ""),
    ("WebView2RuntimeInstaller.zip", "WebView2RuntimeInstaller"),
    ("shaders.zip", "shaders"),
    ("ssl.zip", "ssl"),
    ("content-avatar.zip", "content/avatar"),
    ("content-configs.zip", "content/configs"),
    ("content-fonts.zip", "content/fonts"),
    ("content-sky.zip", "content/sky"),
    ("content-sounds.zip", "content/sounds"),
    ("content-textures2.zip", "content/textures"),
    ("content-models.zip", "content/models"),
    ("content-platform-fonts.zip", "PlatformContent/pc/fonts"),
    ("content-platform-dictionaries.zip", "PlatformContent/pc/shared_compression_dictionaries"),
    ("content-terrain.zip", "PlatformContent/pc/terrain"),
    ("content-textures3.zip", "PlatformContent/pc/textures"),
    ("extracontent-luapackages.zip", "ExtraContent/LuaPackages"),
    ("extracontent-translations.zip", "ExtraContent/translations"),
    ("extracontent-models.zip", "ExtraContent/models"),
    ("extracontent-textures.zip", "ExtraContent/textures"),
    ("extracontent-places.zip", "ExtraContent/places"),
];

fn root() -> PathBuf {
    data("Builds")
}

fn scan() -> Vec<String> {
    let mut v: Vec<String> = subdirs(&root()).iter().filter(|d| d.join(proc::ROBLOX).exists()).map(|d| file_name(d)).collect();
    v.sort();
    v
}

pub fn load() {
    let text = read_text("activebuild.dat").unwrap_or_default();
    let mut l = text.lines().map(str::trim);
    let active = l.next().unwrap_or("").to_string();
    let preferred = l.next().filter(|p| !p.is_empty()).unwrap_or(&active).to_string();
    let mut s = STATE.lock().unwrap();
    s.downloaded = scan();
    if s.downloaded.contains(&active) {
        s.active = active;
    }
    if s.downloaded.contains(&preferred) {
        s.preferred = preferred;
    }
}

pub fn active_exe() -> Option<PathBuf> {
    let s = STATE.lock().unwrap();
    if s.active.is_empty() {
        return None;
    }
    Some(root().join(&s.active).join(proc::ROBLOX)).filter(|p| p.exists())
}

pub fn set_active(v: &str) {
    let mut s = STATE.lock().unwrap();
    s.active = v.to_string();
    if !v.is_empty() {
        s.preferred = v.to_string();
    }
    save("activebuild.dat", format!("{}\n{}\n", if v.is_empty() { "-" } else { v }, s.preferred));
    drop(s);
    log(if v.is_empty() { "[i] Using the system-installed Roblox client again.".to_string() } else { format!("[v] Launches will now use {v}.") });
}

pub fn valid_hash(v: &str) -> bool {
    v.strip_prefix("version-").is_some_and(|r| !r.is_empty() && r.len() <= 64 && r.bytes().all(|b| b.is_ascii_alphanumeric()))
}

pub fn delete(v: String) {
    if !valid_hash(&v) || !STATE.lock().unwrap().downloaded.contains(&v) {
        return;
    }
    bg(move || {
        let ok = std::fs::remove_dir_all(root().join(&v)).is_ok();
        let was = {
            let mut s = STATE.lock().unwrap();
            s.downloaded = scan();
            s.active == v && !s.downloaded.contains(&v)
        };
        if was {
            set_active("");
        }
        log(if ok { format!("[i] Removed build {v}.") } else { format!("[!] Could not remove all of {v}. Close Roblox and try again.") });
    });
}

pub fn fetch_versions() {
    let ask = |what: &str| http::request("GET", "weao.xyz", &format!("/api/versions/{what}"), "", &[("User-Agent", "WEAO-3PService")], "");
    let cur = ask("current");
    let Some(v) = cur.json() else {
        log(format!("[!] Could not reach the WEAO version API (status {}).", cur.status));
        return;
    };
    let t = |v: &serde_json::Value, k: &str| v[k].as_str().unwrap_or("").to_string();
    let (live, live_date) = (t(&v, "Windows"), t(&v, "WindowsDate"));
    let future = ask("future").json().map(|v| t(&v, "Windows")).filter(|f| *f != live).unwrap_or_default();
    let (past, past_date) = ask("past").json().map(|v| (t(&v, "Windows"), t(&v, "WindowsDate"))).filter(|p| p.0 != live).unwrap_or_default();
    let mut s = STATE.lock().unwrap();
    s.loaded = !live.is_empty();
    (s.live, s.live_date, s.future, s.past, s.past_date) = (live, live_date, future, past, past_date);
    drop(s);
    touch();
}

pub fn status(text: &str, p: f32) {
    let mut s = STATE.lock().unwrap();
    let step = (s.progress * 200.0) as i32 != (p * 200.0) as i32 || s.status != text;
    s.status = text.to_string();
    s.progress = p;
    drop(s);
    if step {
        touch();
    }
}

#[derive(Clone, PartialEq)]
pub enum Want {
    Live,
    Previous,
    Hash(String),
}

pub fn claim() -> bool {
    let mut s = STATE.lock().unwrap();
    if s.busy {
        drop(s);
        log("[!] A Roblox download is already running.");
        return false;
    }
    s.busy = true;
    drop(s);
    touch();
    true
}

pub fn release() {
    let mut s = STATE.lock().unwrap();
    s.busy = false;
    s.status.clear();
    s.progress = 0.0;
    s.downloaded = scan();
    drop(s);
    touch();
}

pub fn download(want: Want) {
    if !claim() {
        return;
    }
    bg(move || {
        let hash = match want {
            Want::Hash(h) => h.trim().to_string(),
            w => {
                status(if w == Want::Live { "Checking live version..." } else { "Checking previous version..." }, 0.02);
                fetch_versions();
                let s = STATE.lock().unwrap();
                if w == Want::Live { s.live.clone() } else { s.past.clone() }
            }
        };
        let r = if hash.is_empty() { Err("[!] WEAO did not report that Windows version.".to_string()) } else { install(&hash) };
        release();
        match r {
            Ok(()) => set_active(&hash),
            Err(e) => log(e),
        }
    });
}

fn install(hash: &str) -> Result<(), String> {
    if !valid_hash(hash) {
        return Err("[!] That is not a Roblox version hash (they look like version-abc123...).".into());
    }
    let dir = root().join(hash);
    if dir.join(proc::ROBLOX).exists() {
        return Ok(());
    }
    let r = unpack(hash, &[format!("https://setup.rbxcdn.com/{hash}-")], &dir, false);
    if r.is_ok() {
        log(format!("[v] Installed {hash}."));
    }
    r
}

pub fn unpack(hash: &str, bases: &[String], dir: &Path, updater: bool) -> Result<(), String> {
    status("Fetching manifest...", 0.02);
    let found = bases.iter().find_map(|b| Some((b, http::download(&format!("{b}rbxPkgManifest.txt")))).filter(|m| !m.1.is_empty()));
    let Some((base, manifest)) = found else {
        return Err(format!("[!] No deployment found for {hash} - check the hash on rdd.weao.gg."));
    };
    let manifest = String::from_utf8_lossy(&manifest).into_owned();
    let packs: Vec<_> = manifest.lines().filter_map(|l| PACKAGES.iter().find(|p| p.0 == l.trim())).collect();
    if packs.is_empty() {
        return Err(format!("[!] The manifest for {hash} had no player packages (wrong binary type?)."));
    }
    let tmp = dir.join("_pkg");
    let _ = std::fs::create_dir_all(&tmp);
    let r = fetch_all(dir, &tmp, base, &packs).and_then(|()| {
        let name = "RobloxPlayerInstaller.exe";
        if updater && manifest.lines().any(|l| l.trim() == name) {
            status("Downloading the Roblox updater...", 0.95);
            if !http::download_file(&format!("{base}{name}"), &dir.join(name), |_| {}) {
                return Err("[!] Failed to download the Roblox updater - aborting.".into());
            }
        }
        let _ = std::fs::remove_dir_all(&tmp);
        let xml = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n<Settings>\r\n\t<ContentFolder>content</ContentFolder>\r\n\t<BaseUrl>http://www.roblox.com</BaseUrl>\r\n</Settings>\r\n";
        let _ = std::fs::write(dir.join("AppSettings.xml"), xml);
        if dir.join(proc::ROBLOX).exists() { Ok(()) } else { Err(format!("[!] {hash} unpacked without a player executable - removing it.")) }
    });
    if r.is_err() {
        let _ = std::fs::remove_dir_all(dir);
    }
    r
}

fn fetch_all(dir: &Path, tmp: &Path, base: &str, packs: &[&(&str, &str)]) -> Result<(), String> {
    let n = packs.len();
    let slice = 0.9 / n as f32;
    for (i, (name, to)) in packs.iter().enumerate() {
        let from = 0.05 + slice * i as f32;
        let label = format!("Downloading {name} ({}/{n})", i + 1);
        let zip = tmp.join(name);
        let ok = (1..=3).any(|try_no| {
            let text = if try_no == 1 { label.clone() } else { format!("{label}  retry {try_no}/3") };
            status(&text, from);
            let ok = http::download_file(&format!("{base}{name}"), &zip, |f| status(&text, from + slice * 0.8 * f));
            if !ok {
                sleep_ms(800);
            }
            ok
        });
        if !ok {
            return Err(format!("[!] Failed to download {name} after 3 attempts - aborting."));
        }
        status(&format!("Unpacking {name} ({}/{n})", i + 1), from + slice * 0.85);
        let out = if to.is_empty() { dir.to_path_buf() } else { dir.join(to) };
        let _ = std::fs::create_dir_all(&out);
        if proc::run_hidden(&format!("tar.exe -xf \"{}\" -C \"{}\"", zip.display(), out.display()), 600_000) != Some(0) {
            return Err(format!("[!] Failed to unpack {name} - aborting."));
        }
        let _ = std::fs::remove_file(zip);
    }
    Ok(())
}
