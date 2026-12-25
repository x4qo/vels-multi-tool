use super::util::*;
use super::{fonts, http, proc};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Fps {
    pub caps: BTreeMap<i64, i32>,
    base: i32,
    last: i32,
}

pub static FPS: LazyLock<Mutex<Fps>> = LazyLock::new(Default::default);
pub static FPS_MAX: AtomicBool = AtomicBool::new(false);
const TOP_FPS: i32 = 9999;
static FPS_WORK: Mutex<Option<Instant>> = Mutex::new(None);

fn save_fps(f: &Fps) {
    let mut o = format!("{} {}\n", f.base, f.last);
    for (id, cap) in &f.caps {
        o.push_str(&format!("{id} {cap}\n"));
    }
    save("fps.dat", o);
}

fn parse_fps(t: &str) -> Fps {
    let mut n = t.split_whitespace().map_while(|w| w.parse::<i64>().ok());
    let mut f = Fps::default();
    if let (Some(b), Some(l)) = (n.next(), n.next()) {
        (f.base, f.last) = (b as i32, l as i32);
    }
    while let (Some(id), Some(cap)) = (n.next(), n.next()) {
        if cap > 0 {
            f.caps.insert(id, cap as i32);
        }
    }
    f
}

pub fn set_fps(ids: &[i64], cap: i32) {
    let mut f = FPS.lock().unwrap();
    for id in ids.iter().filter(|i| **i > 0) {
        if cap <= 0 {
            f.caps.remove(id);
        } else {
            f.caps.insert(*id, cap.clamp(5, 1000));
        }
    }
    save_fps(&f);
    touch();
}

pub fn set_fps_max(on: bool) {
    FPS_MAX.store(on, Relaxed);
    save("fpsmax.dat", if on { "1" } else { "0" });
    touch();
    bg(|| apply_fps(0));
}

fn wanted(cap: i32, max: bool, base: i32) -> i32 {
    match (cap > 0, max) {
        (true, _) => cap,
        (_, true) => TOP_FPS,
        _ => base,
    }
}

fn settings_file() -> Option<PathBuf> {
    let dir = env_path("LOCALAPPDATA")?.join("Roblox");
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.starts_with("GlobalBasicSettings_") && !n.contains("Studio") && n.ends_with(".xml")
        })
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .max_by_key(|x| x.0)
        .map(|x| x.1)
}

fn cap_span(xml: &str) -> Option<(usize, usize, i32)> {
    let key = "<int name=\"FramerateCap\">";
    let a = xml.find(key)? + key.len();
    let b = a + xml[a..].find("</int>")?;
    Some((a, b, xml[a..b].parse().ok()?))
}

pub fn apply_fps(user: i64) {
    if dry() {
        return;
    }
    let mut changed_at = FPS_WORK.lock().unwrap();
    let max = FPS_MAX.load(Relaxed);
    let (cap, mut base, last) = {
        let f = FPS.lock().unwrap();
        if f.caps.is_empty() && f.last == 0 && !max {
            return;
        }
        (f.caps.get(&user).copied().unwrap_or(0), f.base, f.last)
    };
    let found = settings_file().and_then(|p| {
        let xml = std::fs::read_to_string(&p).ok()?;
        let span = cap_span(&xml)?;
        Some((p, xml, span))
    });
    let Some((path, xml, (a, b, cur))) = found else {
        static WARNED: std::sync::Once = std::sync::Once::new();
        if cap > 0 || max {
            WARNED.call_once(|| log("[!] Could not find Roblox's FPS setting, so the FPS limit was not applied. Open Roblox once and try again."));
        }
        return;
    };
    if cur != last && last != TOP_FPS {
        base = cur;
    }
    let target = wanted(cap, max, base);
    if target != cur {
        if let Some(t) = *changed_at {
            std::thread::sleep(Duration::from_secs(4).saturating_sub(t.elapsed()));
        }
        if std::fs::write(&path, format!("{}{target}{}", &xml[..a], &xml[b..])).is_err() {
            log("[!] Could not write Roblox's settings file for the FPS limit.");
            return;
        }
        *changed_at = Some(Instant::now());
    }
    let mut f = FPS.lock().unwrap();
    (f.base, f.last) = (base, target);
    save_fps(&f);
}

pub struct Mod {
    pub id: &'static str,
    pub label: &'static str,
    stored: &'static str,
    magic: &'static [u8],
    targets: &'static [&'static str],
}

pub const MODS: [Mod; 3] = [
    Mod {
        id: "cursor",
        label: "Cursor",
        stored: "cursor.png",
        magic: b"\x89PNG",
        targets: &["content\\textures\\Cursors\\KeyboardMouse\\ArrowCursor.png", "content\\textures\\Cursors\\KeyboardMouse\\ArrowFarCursor.png"],
    },
    Mod { id: "shiftlock", label: "Shift-lock cursor", stored: "shiftlock.png", magic: b"\x89PNG", targets: &["content\\textures\\MouseLockedCursor.png"] },
    Mod { id: "death", label: "Death sound", stored: "death.ogg", magic: b"OggS", targets: &["content\\sounds\\ouch.ogg"] },
];

static MOD_WORK: Mutex<Option<HashSet<String>>> = Mutex::new(None);
pub static MOD_NAMES: Mutex<[Option<String>; 3]> = Mutex::new([None, None, None]);

fn mods_dir() -> PathBuf {
    data("mods")
}

impl Mod {
    fn file(&self) -> PathBuf {
        mods_dir().join(self.stored)
    }
    fn name_file(&self) -> PathBuf {
        with_suffix(&self.file(), ".name")
    }
}

fn read_mod_names() {
    let mut n = MOD_NAMES.lock().unwrap();
    for (i, m) in MODS.iter().enumerate() {
        n[i] = m.file().exists().then(|| std::fs::read_to_string(m.name_file()).ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "Custom".into()));
    }
}

fn backup_of(p: &Path) -> PathBuf {
    with_suffix(p, ".velsbak")
}

fn apply_to_install(stored: &Path, target: &Path) -> bool {
    if !target.parent().is_some_and(Path::exists) || same_file(stored, target) {
        return true;
    }
    let bak = backup_of(target);
    if !bak.exists() && target.exists() && !copy(target, &bak) {
        return false;
    }
    copy(stored, target)
}

fn restore_in_install(target: &Path) -> bool {
    let bak = backup_of(target);
    !bak.exists() || std::fs::rename(&bak, target).is_ok()
}

fn apply_to_strap(strap: &Path, stored: &Path, rel: &str) -> bool {
    let (dst, keep) = (strap.join("Modifications").join(rel), strap.join("VelsBackup").join(rel));
    let marker = with_suffix(&keep, ".applied");
    if marker.exists() && same_file(stored, &dst) {
        return true;
    }
    let _ = std::fs::create_dir_all(keep.parent().unwrap());
    if !marker.exists() && dst.exists() && !copy(&dst, &keep) {
        return false;
    }
    let _ = std::fs::create_dir_all(dst.parent().unwrap());
    copy(stored, &dst) && std::fs::write(marker, "1").is_ok()
}

fn restore_in_strap(strap: &Path, rel: &str) -> bool {
    let (dst, keep) = (strap.join("Modifications").join(rel), strap.join("VelsBackup").join(rel));
    let marker = with_suffix(&keep, ".applied");
    if !marker.exists() {
        return true;
    }
    if keep.exists() {
        if std::fs::rename(&keep, &dst).is_err() {
            return false;
        }
    } else {
        let _ = std::fs::remove_file(&dst);
    }
    let _ = std::fs::remove_file(marker);
    true
}

fn apply_mod(m: &Mod, warned: &mut HashSet<String>, verbose: bool) -> bool {
    if dry() {
        return true;
    }
    let stored = m.file();
    let mut all = true;
    let mut check = |ok: bool, place: &Path| {
        if ok {
            return;
        }
        all = false;
        if warned.insert(format!("{}|{}", place.display(), m.stored)) || verbose {
            log(format!("[!] Could not apply the custom {} to {} (close Roblox, or restart as admin if it is in Program Files).", m.label, file_name(place)));
        }
    };
    for i in fonts::installs() {
        check(m.targets.iter().fold(true, |ok, r| apply_to_install(&stored, &i.join(r)) && ok), &i);
    }
    for s in fonts::straps() {
        check(m.targets.iter().fold(true, |ok, r| apply_to_strap(&s, &stored, r) && ok), &s);
    }
    all
}

fn ensure_mods() {
    let mut w = MOD_WORK.lock().unwrap();
    for m in MODS.iter().filter(|m| m.file().exists()) {
        apply_mod(m, w.get_or_insert_default(), false);
    }
}

pub fn set_mod(i: usize, path: PathBuf) {
    bg(move || {
        let m = &MODS[i];
        let mut head = [0u8; 4];
        use std::io::Read;
        if std::fs::File::open(&path).and_then(|mut f| f.read_exact(&mut head)).is_err() || head != m.magic {
            log(format!("[!] The {}{}", m.label, if m.magic == b"OggS" { " has to be an .ogg file." } else { " has to be a .png image." }));
            return;
        }
        let mut w = MOD_WORK.lock().unwrap();
        let _ = std::fs::create_dir_all(mods_dir());
        if !same_path(&path, &m.file()) && !copy(&path, &m.file()) {
            log("[!] Could not copy that file next to the tool.");
            return;
        }
        let _ = std::fs::write(m.name_file(), file_name(&path));
        read_mod_names();
        if apply_mod(m, w.get_or_insert_default(), true) {
            log(format!("[v] Custom {} set. Restart Roblox to see it.", m.label));
        }
    });
}

pub fn clear_mod(i: usize) {
    bg(move || {
        let m = &MODS[i];
        let _w = MOD_WORK.lock().unwrap();
        let _ = std::fs::remove_file(m.file());
        let _ = std::fs::remove_file(m.name_file());
        read_mod_names();
        if dry() {
            return;
        }
        let mut ok = true;
        for r in m.targets {
            for p in fonts::installs() {
                ok &= restore_in_install(&p.join(r));
            }
            for p in fonts::straps() {
                ok &= restore_in_strap(&p, r);
            }
        }
        log(if ok {
            format!("[v] {} is back to Roblox's default. Restart Roblox to see it.", m.label)
        } else {
            format!("[!] Could not restore the default {} everywhere (close Roblox and try again).", m.label)
        });
    });
}

pub const ALLOWED: [&str; 18] = [
    "DFIntCSGLevelOfDetailSwitchingDistance",
    "DFIntCSGLevelOfDetailSwitchingDistanceL12",
    "DFIntCSGLevelOfDetailSwitchingDistanceL23",
    "DFIntCSGLevelOfDetailSwitchingDistanceL34",
    "FFlagHandleAltEnterFullscreenManually",
    "DFFlagTextureQualityOverrideEnabled",
    "DFIntTextureQualityOverride",
    "FIntDebugForceMSAASamples",
    "DFFlagDisableDPIScale",
    "FFlagDebugGraphicsPreferD3D11",
    "FFlagDebugSkyGray",
    "DFFlagDebugPauseVoxelizer",
    "DFIntDebugFRMQualityLevelOverride",
    "FIntFRMMaxGrassDistance",
    "FIntFRMMinGrassDistance",
    "FFlagDebugGraphicsPreferVulkan",
    "FFlagDebugGraphicsPreferOpenGL",
    "FIntGrassMovementReducedMotionFactor",
];

pub static FLAGS: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());
static FLAG_WORK: Mutex<()> = Mutex::new(());

pub fn valid_flag(name: &str, value: &str) -> bool {
    if !ALLOWED.contains(&name) {
        return false;
    }
    if !(name.starts_with("FInt") || name.starts_with("DFInt")) {
        return value == "true" || value == "false";
    }
    let digits = value.strip_prefix('-').unwrap_or(value);
    !digits.is_empty() && value.len() <= 9 && digits.bytes().all(|b| b.is_ascii_digit())
}

fn save_flags(f: &BTreeMap<String, String>) {
    save("fflags.dat", f.iter().map(|(k, v)| format!("{k} {v}\n")).collect::<String>());
    touch();
}

fn flags_json() -> String {
    let f = FLAGS.lock().unwrap();
    if f.is_empty() {
        return String::new();
    }
    format!("{{{}\n}}\n", f.iter().map(|(k, v)| format!("\n  \"{k}\": {v}")).collect::<Vec<_>>().join(","))
}

fn ensure_flags() {
    if dry() {
        return;
    }
    let _w = FLAG_WORK.lock().unwrap();
    let json = flags_json();
    for i in fonts::installs() {
        apply_flags(&i.join("ClientSettings"), &json);
    }
}

fn apply_flags(dir: &Path, json: &str) {
    let (file, marker) = (dir.join("ClientAppSettings.json"), dir.join("vels_fflags"));
    let bak = backup_of(&file);
    let ours = marker.exists();
    if !json.is_empty() {
        if ours && std::fs::read(&file).is_ok_and(|c| c == json.as_bytes()) {
            return;
        }
        let _ = std::fs::create_dir_all(dir);
        if !ours && file.exists() {
            copy(&file, &bak);
        }
        if std::fs::write(&file, json).is_ok() {
            let _ = std::fs::write(marker, "1");
        }
    } else if ours {
        if bak.exists() {
            let _ = std::fs::rename(&bak, &file);
        } else {
            let _ = std::fs::remove_file(&file);
        }
        let _ = std::fs::remove_file(marker);
    }
}

pub fn set_flags(changes: &[(&str, String)]) {
    {
        let mut f = FLAGS.lock().unwrap();
        for (name, value) in changes {
            if value.is_empty() {
                f.remove(*name);
            } else if valid_flag(name, value) {
                f.insert(name.to_string(), value.clone());
            } else {
                drop(f);
                log(format!("[!] That value does not fit {name}."));
                return;
            }
        }
        save_flags(&f);
    }
    bg(ensure_flags);
}

pub fn export_flags() -> String {
    let j = flags_json();
    if j.is_empty() { "{}\n".into() } else { j }
}

pub fn read_flags(text: &str) -> Option<(Vec<(String, String)>, usize)> {
    let v: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}').trim()).ok()?;
    let mut skipped = 0;
    let mut out = Vec::new();
    for (k, v) in v.as_object()? {
        let value = match v {
            serde_json::Value::Bool(b) => b.to_string(),
            serde_json::Value::Number(n) => (n.as_f64().unwrap_or(0.0) as i64).to_string(),
            serde_json::Value::String(s) => s.to_lowercase(),
            _ => String::new(),
        };
        if valid_flag(k, &value) {
            out.push((k.clone(), value));
        } else {
            skipped += 1;
        }
    }
    Some((out, skipped))
}

pub fn import_flags(text: &str) {
    let Some((taken, skipped)) = read_flags(text) else {
        log("[!] That is not a fast flag JSON (it should look like {\"FlagName\": value}).");
        return;
    };
    let n = taken.len();
    {
        let mut f = FLAGS.lock().unwrap();
        f.extend(taken);
        save_flags(&f);
    }
    bg(ensure_flags);
    let left = if skipped > 0 { format!(" {skipped} skipped (Roblox no longer allows them).") } else { String::new() };
    log(if n > 0 { format!("[v] Imported {}. Restart Roblox to see it.{left}", plural(n, "fast flag")) } else { format!("[!] No usable fast flags in that JSON.{left}") });
}

pub fn reset_flags() {
    {
        let mut f = FLAGS.lock().unwrap();
        f.clear();
        save_flags(&f);
    }
    bg(|| {
        ensure_flags();
        log("[v] Fast flags cleared. Restart Roblox to see it.");
    });
}

pub fn load() {
    FPS_MAX.store(read_text("fpsmax.dat").is_some_and(|t| t.trim() == "1"), Relaxed);
    *FPS.lock().unwrap() = read_text("fps.dat").map(|t| parse_fps(&t)).unwrap_or_default();
    if FPS_MAX.load(Relaxed) {
        bg(|| apply_fps(0));
    }
    *FLAGS.lock().unwrap() = read_text("fflags.dat")
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.trim().split_once(' '))
        .filter(|(k, v)| valid_flag(k, v))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    read_mod_names();
}

pub fn prepare_installs() {
    if dry() {
        return;
    }
    fonts::ensure();
    ensure_mods();
    ensure_flags();
}

pub fn relaunch_admin(handoff: isize, multi: bool) -> bool {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::{PCWSTR, w};
    let exe = wide(self_exe());
    let args = wide(format!("--handoff={handoff}{}", if multi { " --multi" } else { "" }));
    unsafe { ShellExecuteW(None, w!("runas"), pcw(&exe), pcw(&args), PCWSTR::null(), SW_SHOWNORMAL).0 as isize > 32 }
}

pub fn warm_icon(url: &str) -> Vec<u8> {
    http::download(url)
}

pub fn count_alive() -> i32 {
    proc::ALIVE.load(std::sync::atomic::Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("velstest_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn fps_file_and_xml() {
        let f = parse_fps("60 144\n5 30\n6 0\n7 240\n");
        assert_eq!((f.base, f.last, f.caps.len(), f.caps[&7]), (60, 144, 2, 240));
        assert_eq!([wanted(30, true, 60), wanted(0, true, 60), wanted(0, false, 60)], [30, TOP_FPS, 60]);
        let x = "<a/><int name=\"FramerateCap\">-1</int><b/>";
        let (a, b, v) = cap_span(x).unwrap();
        assert_eq!((v, &x[a..b]), (-1, "-1"));
        assert!(cap_span("<int name=\"Other\">1</int>").is_none());
    }

    #[test]
    #[ignore]
    fn cap_switch_on_a_fake_folder() {
        let dir = env_path("LOCALAPPDATA").unwrap().join("Roblox");
        assert!(dir.to_string_lossy().contains("fakelocal"));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("GlobalBasicSettings_13.xml");
        std::fs::write(&file, "<a/><int name=\"FramerateCap\">60</int><b/>").unwrap();
        let now = || cap_span(&std::fs::read_to_string(&file).unwrap()).unwrap().2;
        FPS.lock().unwrap().caps.insert(7, 30);
        FPS_MAX.store(true, Relaxed);
        apply_fps(0);
        assert_eq!(now(), 9999);
        std::fs::write(&file, "<a/><int name=\"FramerateCap\">-1</int><b/>").unwrap();
        apply_fps(0);
        assert_eq!(now(), 9999);
        apply_fps(7);
        assert_eq!(now(), 30);
        apply_fps(1);
        assert_eq!(now(), 9999);
        std::fs::write(&file, "<a/><int name=\"FramerateCap\">240</int><b/>").unwrap();
        FPS_MAX.store(false, Relaxed);
        apply_fps(0);
        assert_eq!((now(), FPS.lock().unwrap().caps[&7]), (60, 30));
    }

    #[test]
    fn flags() {
        assert!(valid_flag("FIntDebugForceMSAASamples", "4") && valid_flag("DFFlagDisableDPIScale", "true"));
        for (n, v) in [("FIntDebugForceMSAASamples", "-"), ("FIntDebugForceMSAASamples", "4x"), ("FIntDebugForceMSAASamples", "1234567890"), ("DFFlagDisableDPIScale", "1"), ("FFlagNope", "true")] {
            assert!(!valid_flag(n, v));
        }
        let (t, s) = read_flags("\u{feff}{\"DFFlagDisableDPIScale\":\"True\",\"FIntDebugForceMSAASamples\":4,\"X\":1}").unwrap();
        assert!(t.len() == 2 && s == 1 && read_flags("[1]").is_none() && read_flags("nope").is_none());
    }

    #[test]
    fn flag_files_restore() {
        let d = tmp("flags");
        let file = d.join("ClientAppSettings.json");
        std::fs::write(&file, "mine").unwrap();
        apply_flags(&d, "{1}");
        apply_flags(&d, "{2}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "{2}");
        apply_flags(&d, "");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "mine");
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn mods_apply_and_restore() {
        let d = tmp("mods");
        let (stored, target) = (d.join("new.png"), d.join("content").join("a.png"));
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(&stored, "new").unwrap();
        std::fs::write(&target, "original").unwrap();
        assert!(apply_to_install(&stored, &target) && apply_to_install(&stored, &target));
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "new");
        assert!(restore_in_install(&target));
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "original");
        let theirs = d.join("Modifications").join("x\\y.png");
        std::fs::create_dir_all(theirs.parent().unwrap()).unwrap();
        std::fs::write(&theirs, "theirs").unwrap();
        assert!(apply_to_strap(&d, &stored, "x\\y.png") && apply_to_strap(&d, &stored, "x\\y.png"));
        assert_eq!(std::fs::read_to_string(&theirs).unwrap(), "new");
        assert!(restore_in_strap(&d, "x\\y.png"));
        assert_eq!(std::fs::read_to_string(&theirs).unwrap(), "theirs");
        std::fs::remove_dir_all(d).unwrap();
    }
}
