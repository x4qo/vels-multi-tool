use super::util::*;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Clone)]
pub struct State {
    pub on: bool,
    pub has: bool,
    pub name: String,
}

pub static STATE: Mutex<State> = Mutex::new(State { on: false, has: false, name: String::new() });
static WORK: Mutex<Option<HashSet<PathBuf>>> = Mutex::new(None);
const FONT: &str = "CustomFont.ttf";
const STAMP: &str = "vels_font.stamp";
const KEPT: &str = "families.velsbak";

fn stored() -> PathBuf {
    data("customfont.ttf")
}

pub fn straps() -> Vec<PathBuf> {
    let Some(l) = env_path("LOCALAPPDATA") else { return Vec::new() };
    ["Bloxstrap", "Fishstrap"].iter().map(|n| l.join(n)).filter(|p| p.is_dir()).collect()
}

pub fn installs() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = ["LOCALAPPDATA", "ProgramFiles(x86)", "ProgramFiles"].iter().filter_map(|v| env_path(v)).map(|p| p.join("Roblox\\Versions")).collect();
    roots.push(data("Builds"));
    let mut out = Vec::new();
    for s in straps() {
        roots.push(s.join("Versions"));
        out.push(s.join("Roblox\\Player"));
    }
    out.extend(roots.iter().flat_map(|r| subdirs(r)));
    out.retain(|p| p.join("content\\fonts\\families").exists());
    out
}

fn stamp() -> Option<String> {
    let m = std::fs::metadata(stored()).ok()?;
    let t = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64;
    Some(format!("{}-{}", m.len(), (t - 6_437_664_000) * 1_000_000_000))
}

fn is_font(p: &Path) -> bool {
    use std::io::Read;
    let mut m = [0u8; 4];
    std::fs::File::open(p).and_then(|mut f| f.read_exact(&mut m)).is_ok() && matches!(&m, b"\0\x01\0\0" | b"OTTO" | b"ttcf" | b"true")
}

fn files(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir).map(|d| d.flatten().map(|e| e.path()).filter(|p| p.is_file()).collect()).unwrap_or_default()
}

pub fn repoint(json: &str) -> String {
    let mut out = String::with_capacity(json.len());
    let mut rest = json;
    while let Some(i) = rest.find("\"assetId\"") {
        let after = i + 9;
        let tail = &rest[after..];
        let value = tail.trim_start().strip_prefix(':').map(str::trim_start).filter(|v| v.starts_with('"'));
        match value.and_then(|v| v[1..].find('"').map(|e| (v, e + 2))) {
            Some((v, len)) => {
                let start = rest.len() - v.len();
                out.push_str(&rest[..start]);
                out.push_str("\"rbxasset://fonts/CustomFont.ttf\"");
                rest = &rest[start + len..];
            }
            None => {
                out.push_str(&rest[..after]);
                rest = tail;
            }
        }
    }
    out + rest
}

#[derive(PartialEq, Debug)]
enum Done {
    Applied,
    Fresh,
    Failed,
}

fn apply_install(root: &Path, font: &Path, stamp: &str) -> Done {
    let fonts = root.join("content\\fonts");
    let (families, kept, file, mark) = (fonts.join("families"), fonts.join(KEPT), fonts.join(FONT), fonts.join(STAMP));
    if std::fs::read_to_string(&mark).is_ok_and(|s| s == stamp) && file.exists() && kept.exists() {
        return Done::Fresh;
    }
    let ok = (|| {
        if !kept.exists() {
            let tmp = with_suffix(&kept, ".tmp");
            let _ = std::fs::remove_dir_all(&tmp);
            std::fs::create_dir_all(&tmp).ok()?;
            for f in files(&families) {
                if !copy(&f, &tmp.join(f.file_name()?)) {
                    let _ = std::fs::remove_dir_all(&tmp);
                    return None;
                }
            }
            std::fs::rename(&tmp, &kept).ok()?;
        }
        std::fs::copy(font, &file).ok()?;
        for f in files(&kept).iter().filter(|f| f.extension().is_some_and(|e| e == "json")) {
            let json = String::from_utf8_lossy(&std::fs::read(f).ok()?).into_owned();
            std::fs::write(families.join(f.file_name()?), repoint(&json)).ok()?;
        }
        std::fs::write(&mark, stamp).ok()
    })();
    if ok.is_some() { Done::Applied } else { Done::Failed }
}

fn restore_install(root: &Path) -> Option<bool> {
    let fonts = root.join("content\\fonts");
    let kept = fonts.join(KEPT);
    if !kept.exists() {
        return Some(false);
    }
    for f in files(&kept) {
        std::fs::copy(&f, fonts.join("families").join(f.file_name()?)).ok()?;
    }
    let _ = std::fs::remove_dir_all(kept);
    let _ = std::fs::remove_file(fonts.join(STAMP));
    let _ = std::fs::remove_file(fonts.join(FONT));
    Some(true)
}

fn apply_strap(strap: &Path, font: &Path, stamp: &str) -> Done {
    let fonts = strap.join("Modifications\\content\\fonts");
    let (file, mark) = (fonts.join(FONT), strap.join(STAMP));
    let have = std::fs::read_to_string(&mark).ok();
    let size = |p: &Path| std::fs::metadata(p).ok().map(|m| m.len());
    if have.as_deref() == Some(stamp) && size(&file).is_some() && size(&file) == size(font) {
        return Done::Fresh;
    }
    if have.is_none() && file.exists() && !copy(&file, &strap.join("CustomFont.velsbak.ttf")) {
        return Done::Failed;
    }
    let _ = std::fs::create_dir_all(&fonts);
    if copy(font, &file) && std::fs::write(mark, stamp).is_ok() { Done::Applied } else { Done::Failed }
}

fn restore_strap(strap: &Path) -> Option<bool> {
    let (file, mark, bak) = (strap.join("Modifications\\content\\fonts").join(FONT), strap.join(STAMP), strap.join("CustomFont.velsbak.ttf"));
    if !mark.exists() {
        return Some(false);
    }
    if bak.exists() {
        std::fs::rename(bak, file).ok()?;
    } else {
        let _ = std::fs::remove_file(file);
    }
    let _ = std::fs::remove_file(mark);
    Some(true)
}

fn apply_all(loud: bool) {
    if dry() {
        return;
    }
    let mut w = WORK.lock().unwrap();
    let warned = w.get_or_insert_default();
    let Some(stamp) = stamp() else {
        if loud {
            log("[!] The custom font file is missing. Choose a font again.");
        }
        return;
    };
    let font = stored();
    let mut n = [0usize; 3];
    let all = installs().into_iter().map(|p| (apply_install(&p, &font, &stamp), p));
    let more = straps().into_iter().map(|p| (apply_strap(&p, &font, &stamp), p));
    for (r, p) in all.chain(more) {
        match r {
            Done::Applied => {
                n[0] += 1;
                warned.remove(&p);
            }
            Done::Fresh => n[1] += 1,
            Done::Failed => {
                n[2] += 1;
                if warned.insert(p.clone()) || loud {
                    log(format!("[!] Could not apply the custom font to {} (close Roblox, or restart as admin if it is in Program Files).", file_name(&p)));
                }
            }
        }
    }
    let name = STATE.lock().unwrap().name.clone();
    if loud {
        if n == [0, 0, 0] {
            log("[i] Custom font saved. No Roblox install found yet - it is applied when you launch.");
        } else if n[0] + n[1] > 0 {
            log(format!("[v] Roblox font set to {name} on {}. Restart Roblox to see it.", plural(n[0] + n[1], "install")));
        }
    } else if n[0] > 0 {
        log(format!("[i] Custom font applied to {}.", plural(n[0], "new Roblox install")));
    }
}

fn restore_all() {
    if dry() {
        return;
    }
    let mut w = WORK.lock().unwrap();
    let (mut back, mut bad) = (0, 0);
    for p in installs() {
        match restore_install(&p) {
            Some(c) => back += c as usize,
            None => {
                bad += 1;
                log(format!("[!] Could not restore the original fonts in {} (close Roblox, or restart as admin if it is in Program Files).", file_name(&p)));
            }
        }
    }
    for p in straps() {
        match restore_strap(&p) {
            Some(c) => back += c as usize,
            None => {
                bad += 1;
                log(format!("[!] Could not put back the font {} had before.", file_name(&p)));
            }
        }
    }
    *w = None;
    if bad == 0 {
        log(format!("[v] Roblox fonts are back to default.{}", if back > 0 { " Restart Roblox to see it." } else { "" }));
    }
}

fn save_state() {
    let s = STATE.lock().unwrap();
    save("font.dat", format!("{}\n{}\n", s.on as u8, s.name));
    touch();
}

pub fn load() {
    let t = read_text("font.dat").unwrap_or_default();
    let mut l = t.lines();
    let on = l.next().is_some_and(|x| x.trim() == "1");
    let name = l.next().map(str::trim).filter(|n| !n.is_empty()).unwrap_or("Custom font").to_string();
    let has = stored().exists();
    *STATE.lock().unwrap() = State { on: on && has, has, name };
}

pub fn choose(path: PathBuf) {
    bg(move || {
        if !is_font(&path) {
            log("[!] That file is not a TrueType or OpenType font (.ttf, .otf, .ttc).");
            return;
        }
        {
            let _w = WORK.lock().unwrap();
            if !same_path(&path, &stored()) && !copy(&path, &stored()) {
                log("[!] Could not copy the font next to the tool.");
                return;
            }
        }
        *STATE.lock().unwrap() = State { on: true, has: true, name: path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default() };
        save_state();
        apply_all(true);
    });
}

pub fn set_on(on: bool) {
    {
        let mut s = STATE.lock().unwrap();
        s.on = on && s.has;
    }
    save_state();
    bg(move || if on { apply_all(true) } else { restore_all() });
}

pub fn ensure() {
    if STATE.lock().unwrap().on {
        apply_all(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_then_restore_leaves_no_trace() {
        let d = std::env::temp_dir().join(format!("velstest_font_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let fam = d.join("content\\fonts\\families");
        std::fs::create_dir_all(&fam).unwrap();
        let orig = "{\"faces\":[{\"assetId\" : \"rbxasset://fonts/A.ttf\",\"w\":1},{\"assetId\":\"b\"}]}";
        std::fs::write(fam.join("A.json"), orig).unwrap();
        let font = d.join("f.ttf");
        std::fs::write(&font, b"\0\x01\0\0xx").unwrap();
        assert!(is_font(&font));
        assert_eq!(apply_install(&d, &font, "s1"), Done::Applied);
        assert_eq!(apply_install(&d, &font, "s1"), Done::Fresh);
        assert_eq!(apply_install(&d, &font, "s2"), Done::Applied);
        let now = std::fs::read_to_string(fam.join("A.json")).unwrap();
        assert_eq!(now.matches("rbxasset://fonts/CustomFont.ttf").count(), 2);
        assert!(serde_json::from_str::<serde_json::Value>(&now).is_ok());
        assert_eq!(restore_install(&d), Some(true));
        assert_eq!(std::fs::read_to_string(fam.join("A.json")).unwrap(), orig);
        assert_eq!(files(&d.join("content\\fonts")).len(), 0);
        std::fs::remove_dir_all(d).unwrap();
    }
}
