use super::http;
use super::util::*;
use std::sync::{Arc, Mutex};
use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Cryptography::*;
use windows::core::w;

#[derive(Clone, Default)]
pub struct Account {
    pub username: String,
    pub id: i64,
    pub cookie: String,
    pub password: String,
    pub alias: String,
    pub group: String,
    pub priority: bool,
    pub avatar: Option<Arc<Vec<u8>>>,
    pub asked: bool,
    pub moderated: bool,
}

impl Account {
    pub fn label(&self) -> &str {
        if self.alias.is_empty() { &self.username } else { &self.alias }
    }
}

pub static LIST: Mutex<Vec<Account>> = Mutex::new(Vec::new());

fn protect(plain: &[u8]) -> Option<Vec<u8>> {
    unsafe {
        let input = CRYPT_INTEGER_BLOB { cbData: plain.len() as u32, pbData: plain.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB::default();
        CryptProtectData(&input, w!("Velstrap accounts"), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out).ok()?;
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(out.pbData as *mut _)));
        Some(v)
    }
}

fn unprotect(sealed: &[u8]) -> Option<Vec<u8>> {
    unsafe {
        let input = CRYPT_INTEGER_BLOB { cbData: sealed.len() as u32, pbData: sealed.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB::default();
        CryptUnprotectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out).ok()?;
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(out.pbData as *mut _)));
        Some(v)
    }
}

pub fn encode(list: &[Account]) -> Vec<u8> {
    let mut b = b"VMTACCT5".to_vec();
    let text = |b: &mut Vec<u8>, s: &str| {
        b.extend_from_slice(&(s.len() as u32).to_le_bytes());
        b.extend_from_slice(s.as_bytes());
    };
    b.extend_from_slice(&(list.len() as u32).to_le_bytes());
    for a in list {
        text(&mut b, &a.username);
        b.extend_from_slice(&a.id.to_le_bytes());
        text(&mut b, &a.cookie);
        text(&mut b, &a.password);
        text(&mut b, &a.alias);
        b.push(a.priority as u8);
        text(&mut b, &a.group);
    }
    b
}

pub fn decode(buf: &[u8]) -> (Vec<Account>, u8, bool) {
    let version = match buf.get(..8) {
        Some(m) if &m[..7] == b"VMTACCT" && (b'2'..=b'5').contains(&m[7]) => m[7] - b'0',
        _ => 1,
    };
    let mut at = if version > 1 { 8 } else { 0 };
    fn take<'a>(buf: &'a [u8], at: &mut usize, n: usize) -> Option<&'a [u8]> {
        let s = buf.get(*at..at.checked_add(n)?)?;
        *at += n;
        Some(s)
    }
    fn num(buf: &[u8], at: &mut usize) -> Option<u32> {
        take(buf, at, 4).map(|s| u32::from_le_bytes(s.try_into().unwrap()))
    }
    fn text(buf: &[u8], at: &mut usize) -> Option<String> {
        let n = num(buf, at)? as usize;
        take(buf, at, n).map(|s| String::from_utf8_lossy(s).into_owned())
    }
    let mut out = Vec::new();
    let Some(count) = num(buf, &mut at) else { return (out, version, false) };
    for _ in 0..count {
        let one = (|| {
            let mut a = Account { username: text(buf, &mut at)?, ..Default::default() };
            a.id = i64::from_le_bytes(take(buf, &mut at, 8)?.try_into().unwrap());
            a.cookie = text(buf, &mut at)?;
            if version >= 2 {
                a.password = text(buf, &mut at)?;
            }
            if version >= 3 {
                a.alias = text(buf, &mut at)?;
            }
            if version >= 4 {
                a.priority = take(buf, &mut at, 1)?[0] != 0;
            }
            if version >= 5 {
                a.group = text(buf, &mut at)?;
            }
            Some(a)
        })();
        match one {
            Some(a) => out.push(a),
            None => return (out, version, false),
        }
    }
    (out, version, true)
}

fn keep_copy(suffix: &str) {
    let (from, to) = (data("accounts.dat"), data(&format!("accounts.dat{suffix}")));
    if !to.exists() {
        copy(&from, &to);
    }
}

pub fn load() {
    let Ok(sealed) = std::fs::read(data("accounts.dat")) else { return };
    if sealed.is_empty() {
        return;
    }
    let Some(plain) = unprotect(&sealed) else {
        keep_copy(".locked.bak");
        log("[!] Failed to decrypt accounts.dat - it may belong to a different Windows user.");
        return;
    };
    let (list, version, whole) = decode(&plain);
    if version < 4 {
        keep_copy(".v3.bak");
    }
    if !whole {
        keep_copy(".damaged.bak");
        log("[!] accounts.dat is damaged. The accounts that could be read are here, and a copy of the file was kept.");
    }
    *LIST.lock().unwrap() = list;
}

fn save_locked(list: &[Account]) {
    match protect(&encode(list)) {
        Some(v) => {
            if !write_safe(&data("accounts.dat"), &v) {
                log("[!] Could not save accounts.dat (is its folder write-protected?).");
            }
        }
        None => log("[!] Failed to encrypt accounts.dat."),
    }
    touch();
}

pub fn add_from_cookie(cookie: &str) -> bool {
    let r = http::get_as("users.roblox.com", "/v1/users/authenticated", cookie);
    if r.status == 403 && r.moderated() {
        log("[!] That account is banned by Roblox, so it can't be added.");
        return false;
    }
    let Some(v) = r.json() else {
        log("[!] That cookie doesn't look valid (Roblox rejected it).");
        return false;
    };
    let name = v["name"].as_str().unwrap_or("").to_string();
    let id = v["id"].as_i64().unwrap_or(0);
    if name.is_empty() {
        log("[!] Could not read account info from Roblox's response.");
        return false;
    }
    let mut list = LIST.lock().unwrap();
    let known = list.iter_mut().find(|a| (id != 0 && a.id == id) || a.username == name);
    let updated = known.is_some();
    match known {
        Some(a) => {
            a.id = id;
            a.cookie = cookie.to_string();
            a.asked = false;
            a.moderated = false;
        }
        None => list.push(Account { username: name.clone(), id, cookie: cookie.to_string(), ..Default::default() }),
    }
    save_locked(&list);
    drop(list);
    log(if updated { format!("[i] Refreshed saved account: {name}") } else { format!("[v] Added account: {name}") });
    true
}

pub fn import_lines(text: &str, source: &str) {
    let (mut added, mut tried) = (0, 0);
    for line in text.lines() {
        let line = line.trim();
        let line = line.strip_prefix(".ROBLOSECURITY=").unwrap_or(line);
        if line.len() < 40 {
            continue;
        }
        tried += 1;
        added += add_from_cookie(line) as i32;
    }
    if tried == 0 {
        log(format!("[!] {source}: no .ROBLOSECURITY cookies found."));
    } else {
        log(format!("[i] {source}: added {added} of {tried}."));
    }
}

pub fn index_of(id: i64) -> Option<usize> {
    LIST.lock().unwrap().iter().position(|a| a.id == id)
}

pub fn get(id: i64) -> Option<Account> {
    LIST.lock().unwrap().iter().find(|a| a.id == id).cloned()
}

pub fn cookies() -> Vec<String> {
    LIST.lock().unwrap().iter().map(|a| a.cookie.clone()).collect()
}

pub fn first_cookie() -> String {
    LIST.lock().unwrap().first().map(|a| a.cookie.clone()).unwrap_or_default()
}

pub fn ordered(ids: &[i64]) -> Vec<i64> {
    LIST.lock().unwrap().iter().filter(|a| ids.contains(&a.id)).map(|a| a.id).collect()
}

pub fn ordered_or_first(ids: &[i64]) -> Vec<i64> {
    let v = ordered(ids);
    if v.is_empty() { LIST.lock().unwrap().first().map(|a| vec![a.id]).unwrap_or_default() } else { v }
}

pub fn remove(ids: &[i64]) {
    let mut list = LIST.lock().unwrap();
    let gone: Vec<String> = list.iter().filter(|a| ids.contains(&a.id)).map(|a| a.username.clone()).collect();
    if gone.is_empty() {
        return;
    }
    list.retain(|a| !ids.contains(&a.id));
    save_locked(&list);
    drop(list);
    log(match gone.as_slice() {
        [one] => format!("[i] Removed account: {one}"),
        many => format!("[i] Removed {} accounts.", many.len()),
    });
}

pub fn edit(id: i64, alias: Option<&str>, password: Option<&str>) {
    let mut list = LIST.lock().unwrap();
    let Some(a) = list.iter_mut().find(|a| a.id == id) else { return };
    let name = a.username.clone();
    if let Some(v) = alias {
        a.alias = v.to_string();
    }
    if let Some(v) = password {
        a.password = v.to_string();
    }
    save_locked(&list);
    drop(list);
    if alias.is_some() {
        log(format!("[v] Saved alias for {name}"));
    }
    if password.is_some() {
        log(format!("[v] Saved password for {name}"));
    }
}

pub fn set_group(ids: &[i64], group: &str) {
    let mut list = LIST.lock().unwrap();
    let mut names = Vec::new();
    for a in list.iter_mut().filter(|a| ids.contains(&a.id)) {
        a.group = group.to_string();
        names.push(a.username.clone());
    }
    if names.is_empty() {
        return;
    }
    save_locked(&list);
    drop(list);
    let who = if names.len() == 1 { names.remove(0) } else { plural(names.len(), "account") };
    log(if group.is_empty() { format!("[i] Removed {who} from its group.") } else { format!("[v] Added {who} to \"{group}\".") });
}

pub fn move_to(from: usize, to: usize) {
    let mut list = LIST.lock().unwrap();
    if move_in(&mut list, from, to) {
        save_locked(&list);
    }
}

pub fn move_in(list: &mut Vec<Account>, from: usize, to: usize) -> bool {
    let n = list.len();
    if from >= n || to >= n || from == to {
        return false;
    }
    let a = list.remove(from);
    list.insert(to, a);
    let above = to > 0 && list[to - 1].priority;
    let below = to + 1 < n && list[to + 1].priority;
    if below {
        list[to].priority = true;
    } else if to > 0 && !above {
        list[to].priority = false;
    }
    true
}

pub fn set_priority(ids: &[i64], on: bool) {
    let mut list = LIST.lock().unwrap();
    let mut names = Vec::new();
    for a in list.iter_mut().filter(|a| ids.contains(&a.id) && a.priority != on) {
        a.priority = on;
        names.push(a.username.clone());
    }
    if names.is_empty() {
        return;
    }
    list.sort_by_key(|a| !a.priority);
    save_locked(&list);
    drop(list);
    let who = if names.len() == 1 { names.remove(0) } else { plural(names.len(), "account") };
    log(if on { format!("[v] Prioritised {who}.") } else { format!("[i] Removed priority from {who}.") });
}

pub fn fetch_details() {
    let ids: Vec<(i64, String)> = {
        let mut list = LIST.lock().unwrap();
        list.iter_mut()
            .filter(|a| !a.asked && a.id > 0)
            .map(|a| {
                a.asked = true;
                (a.id, a.cookie.clone())
            })
            .collect()
    };
    if ids.is_empty() {
        return;
    }
    bg(move || {
        for part in ids.chunks(50) {
            let list: Vec<String> = part.iter().map(|p| p.0.to_string()).collect();
            let path = format!("/v1/users/avatar-headshot?userIds={}&size=150x150&format=png&isCircular=false", list.join(","));
            let Some(v) = http::get("thumbnails.roblox.com", &path).json() else { continue };
            for t in v["data"].as_array().into_iter().flatten() {
                let (Some(id), Some(url)) = (t["targetId"].as_i64(), t["imageUrl"].as_str()) else { continue };
                let png = http::download(url);
                if png.is_empty() {
                    continue;
                }
                if let Some(a) = LIST.lock().unwrap().iter_mut().find(|a| a.id == id) {
                    a.avatar = Some(Arc::new(png));
                }
                touch();
            }
        }
        for (id, cookie) in ids {
            if cookie.is_empty() {
                continue;
            }
            let r = http::get_as("users.roblox.com", "/v1/users/authenticated", &cookie);
            let banned = r.status == 403 && r.moderated();
            if let Some(a) = LIST.lock().unwrap().iter_mut().find(|a| a.id == id && a.moderated != banned) {
                a.moderated = banned;
                touch();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn acc(name: &str, id: i64, priority: bool) -> Account {
        Account { username: name.into(), id, priority, cookie: "c".repeat(200), password: "p\u{e9}".into(), alias: "Al \u{1F98A}".into(), group: "g".into(), ..Default::default() }
    }

    #[test]
    fn round_trip() {
        let list = vec![acc("a", 1, true), acc("b", -2, false)];
        let bytes = encode(&list);
        let (back, v, whole) = decode(&unprotect(&protect(&bytes).unwrap()).unwrap());
        assert!(whole && v == 5 && encode(&back) == bytes);
    }

    #[test]
    fn older_versions_and_damage() {
        let mut v1 = 1u32.to_le_bytes().to_vec();
        v1.extend(3u32.to_le_bytes());
        v1.extend(b"bob");
        v1.extend(7i64.to_le_bytes());
        v1.extend(2u32.to_le_bytes());
        v1.extend(b"ck");
        let (l, v, whole) = decode(&v1);
        assert!(whole && v == 1 && l[0].username == "bob" && l[0].id == 7 && l[0].cookie == "ck");
        let b = encode(&[acc("a", 1, true), acc("b", 2, false)]);
        let (l, _, whole) = decode(&b[..b.len() - 3]);
        assert!(!whole && l.len() == 1);
        let (l, _, whole) = decode(&b[..9]);
        assert!(!whole && l.is_empty());
    }

    #[test]
    fn moving_follows_priority() {
        let mut l = vec![acc("a", 1, true), acc("b", 2, true), acc("c", 3, false), acc("d", 4, false)];
        assert!(move_in(&mut l, 3, 0) && l[0].id == 4 && l[0].priority);
        assert!(move_in(&mut l, 0, 3) && l[3].id == 4 && !l[3].priority);
        assert!(!move_in(&mut l, 1, 9));
    }

    #[test]
    #[ignore]
    fn make_demo() {
        let dir = std::env::var("VELS_DEMO_DIR").unwrap();
        let names = ["NovaBlaze", "PixelWarden", "QuietHarbor", "duskrunner_x", "MapleFrost", "ironkelp", "SolarFinch", "cobaltmoth", "RiverStatic", "lanternfox", "Hollowpine", "GlassOtter", "tundra_kid", "VelvetComet"];
        let list: Vec<Account> = names
            .iter()
            .enumerate()
            .map(|(i, n)| Account {
                username: n.to_string(),
                id: 1000 + i as i64 * 137,
                alias: if i == 3 { "Main alt".into() } else { String::new() },
                group: if i < 4 { "Mains".into() } else if i < 9 { "Farm alts".into() } else { String::new() },
                priority: i < 2,
                password: if i % 3 == 0 { "demo".into() } else { String::new() },
                ..Default::default()
            })
            .collect();
        std::fs::write(std::path::Path::new(&dir).join("accounts.dat"), protect(&encode(&list)).unwrap()).unwrap();
    }
}
