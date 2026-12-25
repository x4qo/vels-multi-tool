use super::util::*;
use super::{accounts, http, roblox};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering::Relaxed};

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub id: i64,
    pub name: String,
    pub fav: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Private {
    pub place: i64,
    pub code: String,
    pub name: String,
}

pub static CURRENT: AtomicI64 = AtomicI64::new(0);
pub static SAVED: Mutex<Vec<Place>> = Mutex::new(Vec::new());
pub static ACTIVE: Mutex<Option<Private>> = Mutex::new(None);
pub static PRIVATE: Mutex<Vec<Private>> = Mutex::new(Vec::new());
pub static RESOLVING: AtomicBool = AtomicBool::new(false);
pub static BEST: AtomicBool = AtomicBool::new(false);
pub static LAST: Mutex<Option<(i64, String)>> = Mutex::new(None);

pub fn parse_places(text: &str) -> Vec<Place> {
    text.lines()
        .filter_map(|l| {
            let l = l.trim_start();
            let cut = l.find(|c: char| !c.is_ascii_digit()).unwrap_or(l.len());
            let id: i64 = l[..cut].parse().ok().filter(|v| *v > 0)?;
            let rest = l[cut..].trim();
            let (fav, name) = match rest.strip_prefix("+fav") {
                Some(r) if r.is_empty() || r.starts_with(' ') => (true, r.trim_start()),
                _ => (false, rest),
            };
            Some(Place { id, name: name.to_string(), fav })
        })
        .collect()
}

pub fn format_places(list: &[Place]) -> String {
    list.iter().map(|p| format!("{} {}{}\n", p.id, if p.fav { "+fav " } else { "" }, one_line(&p.name))).collect()
}

pub fn parse_private(line: &str) -> Option<Private> {
    let mut it = line.trim().splitn(3, char::is_whitespace);
    let place = it.next()?.parse().ok()?;
    let code = it.next()?.to_string();
    (!code.is_empty()).then(|| Private { place, code, name: it.next().unwrap_or("").trim().to_string() })
}

fn format_private(p: &Private) -> String {
    format!("{} {} {}\n", p.place, p.code, one_line(&p.name))
}

pub fn load() {
    CURRENT.store(read_text("placeid.dat").and_then(|t| t.trim().parse().ok()).unwrap_or(0), Relaxed);
    let mut list = read_text("places.dat").map(|t| parse_places(&t)).unwrap_or_default();
    if list.is_empty() {
        list = [
            (10561483644, "Mystic Falls"),
            (10561482233, "New Orleans"),
            (10561484691, "Salvatore School"),
            (123974602339071, "Baseplate"),
            (4924922222, "Brookhaven"),
        ]
        .map(|(id, n)| Place { id, name: n.into(), fav: false })
        .to_vec();
        save("places.dat", format_places(&list));
    }
    *SAVED.lock().unwrap() = list;
    *PRIVATE.lock().unwrap() = read_text("privateservers.dat").map(|t| t.lines().filter_map(parse_private).collect()).unwrap_or_default();
    *ACTIVE.lock().unwrap() = read_text("privateserver.dat").and_then(|t| t.lines().next().and_then(parse_private));
    BEST.store(read_text("joinbest.dat").is_some_and(|t| t.trim() == "1"), Relaxed);
    *LAST.lock().unwrap() = read_text("lastserver.dat").and_then(|t| {
        let mut it = t.split_whitespace();
        Some((it.next()?.parse().ok()?, it.next()?.to_string()))
    });
}

pub fn set_current(id: i64) {
    let id = id.max(0);
    CURRENT.store(id, Relaxed);
    save("placeid.dat", id.to_string());
    touch();
    roblox::fetch_place(id);
}

fn store_places(list: &[Place]) {
    save("places.dat", format_places(list));
    touch();
}

pub fn save_place(id: i64, name: &str) {
    if id <= 0 {
        log("[!] Set a Place ID before saving it.");
        return;
    }
    let name = if name.is_empty() { format!("Place {id}") } else { name.to_string() };
    let mut l = SAVED.lock().unwrap();
    match l.iter_mut().find(|p| p.id == id) {
        Some(p) => p.name = name.clone(),
        None => l.push(Place { id, name: name.clone(), fav: false }),
    }
    store_places(&l);
    drop(l);
    log(format!("[v] Saved place \"{name}\"."));
}

pub fn favourite(id: i64, on: bool, name: &str) {
    if id <= 0 {
        log("[!] Set a Place ID before favouriting it.");
        return;
    }
    let mut l = SAVED.lock().unwrap();
    match l.iter_mut().find(|p| p.id == id) {
        Some(p) => p.fav = on,
        None if on => l.push(Place { id, name: if name.is_empty() { format!("Place {id}") } else { name.into() }, fav: true }),
        None => return,
    }
    store_places(&l);
}

pub fn remove_place(id: i64) {
    let mut l = SAVED.lock().unwrap();
    l.retain(|p| p.id != id);
    store_places(&l);
}

pub fn set_best(on: bool) {
    BEST.store(on, Relaxed);
    save("joinbest.dat", if on { "1" } else { "0" });
    touch();
}

pub fn set_last(place: i64, game: &str) {
    *LAST.lock().unwrap() = Some((place, game.to_string()));
    save("lastserver.dat", format!("{place} {game}"));
    touch();
}

fn set_active(p: Private) {
    save("privateserver.dat", format_private(&p));
    log(format!("[v] Private server set (place {}).", p.place));
    let place = p.place;
    *ACTIVE.lock().unwrap() = Some(p);
    set_current(place);
}

pub fn clear_active() {
    *ACTIVE.lock().unwrap() = None;
    let _ = std::fs::remove_file(data("privateserver.dat"));
    log("[i] Private server cleared - launches will join the public game.");
}

pub fn select_private(code: &str) {
    let pick = PRIVATE.lock().unwrap().iter().find(|p| p.code == code).cloned();
    if let Some(p) = pick {
        set_active(p);
    }
}

pub fn save_private(name: &str) {
    let Some(mut p) = ACTIVE.lock().unwrap().clone() else {
        log("[!] Use a private server link before saving it.");
        return;
    };
    p.name = if name.is_empty() { format!("Private {}", p.place) } else { name.to_string() };
    let mut l = PRIVATE.lock().unwrap();
    match l.iter_mut().find(|q| q.code == p.code) {
        Some(q) => *q = p,
        None => l.push(p),
    }
    save("privateservers.dat", l.iter().map(format_private).collect::<String>());
    touch();
}

pub fn remove_private(code: &str) {
    let mut l = PRIVATE.lock().unwrap();
    l.retain(|p| p.code != code);
    save("privateservers.dat", l.iter().map(format_private).collect::<String>());
    touch();
}

pub fn query_param<'a>(url: &'a str, key: &str) -> Option<&'a str> {
    let at = url.find(['?', '&'])? + 1;
    url[at..].split(['&', '#', '?']).find_map(|kv| kv.split_once('=').filter(|(k, v)| *k == key && !v.is_empty()).map(|(_, v)| v))
}

pub fn use_private_link(link: &str) {
    let link = link.trim().to_string();
    if link.is_empty() {
        log("[!] Paste a private server link first.");
        return;
    }
    bg(move || {
        if let Some(p) = resolve(&link, &accounts::first_cookie()) {
            set_active(p);
        }
    });
}

fn resolve(s: &str, cookie: &str) -> Option<Private> {
    if let Some(code) = query_param(s, "privateServerLinkCode") {
        let place = s
            .split_once("/games/")
            .and_then(|(_, r)| r[..r.find(|c: char| !c.is_ascii_digit()).unwrap_or(r.len())].parse().ok())
            .unwrap_or_else(|| CURRENT.load(Relaxed));
        if place <= 0 {
            log("[!] Could not tell which place that private server link is for - set a Place ID first.");
            return None;
        }
        return Some(Private { place, code: code.into(), name: String::new() });
    }
    let code = match query_param(s, "code") {
        Some(c) => c,
        None if s.contains(['/', '?', '&', '=', ' ']) => {
            log("[!] That does not look like a private server link.");
            return None;
        }
        None => s,
    };
    if code.len() < 8 {
        log("[!] That share code looks too short.");
        return None;
    }
    if cookie.is_empty() {
        log("[!] Add an account first - share links can only be resolved while signed in.");
        return None;
    }
    RESOLVING.store(true, Relaxed);
    touch();
    let body = serde_json::json!({ "linkId": code, "linkType": "Server" }).to_string();
    let r = http::post_json("apis.roblox.com", "/sharelinks/v1/resolve-link", cookie, &[("Referer", "https://www.roblox.com/")], &body);
    RESOLVING.store(false, Relaxed);
    touch();
    let Some(v) = r.json() else {
        log(format!("[!] Share link resolve failed (status {}).", r.status));
        return None;
    };
    let find = |k: &str| deep(&v, k);
    let (code, place) = (find("linkCode").and_then(|v| v.as_str()).unwrap_or(""), find("placeId").and_then(|v| v.as_i64()).unwrap_or(0));
    if code.is_empty() || place <= 0 {
        log("[!] The share link did not resolve to a private server (it may be expired or revoked).");
        return None;
    }
    if let Some(st) = find("status").and_then(|v| v.as_str()).filter(|s| !s.is_empty() && *s != "Valid") {
        log(format!("[!] Private server link status: {st}."));
        return None;
    }
    Some(Private { place, code: code.into(), name: String::new() })
}

pub fn deep<'a>(v: &'a serde_json::Value, key: &str) -> Option<&'a serde_json::Value> {
    match v {
        serde_json::Value::Object(m) => m.get(key).filter(|x| !x.is_null()).or_else(|| m.values().find_map(|x| deep(x, key))),
        serde_json::Value::Array(a) => a.iter().find_map(|x| deep(x, key)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_round_trip() {
        let t = "10 Mystic Falls\n20 +fav New Orleans\r\n30 +fav\n40\nbad\n0 zero\n50 +favour\n";
        let l = parse_places(t);
        assert_eq!(l.len(), 5);
        assert!(l[1].fav && l[1].name == "New Orleans" && l[2].fav && l[2].name.is_empty() && !l[4].fav && l[4].name == "+favour");
        assert_eq!(parse_places(&format_places(&l)), l);
    }

    #[test]
    fn links() {
        let u = "https://www.roblox.com/games/123/Name?privateServerLinkCode=abc123&x=1#t";
        assert_eq!(query_param(u, "privateServerLinkCode"), Some("abc123"));
        assert_eq!(resolve(u, ""), Some(Private { place: 123, code: "abc123".into(), name: String::new() }));
        assert_eq!(query_param("https://www.roblox.com/share?code=zz&type=Server", "code"), Some("zz"));
        assert_eq!(query_param("https://x/?mycode=zz", "code"), None);
        assert_eq!(parse_private("5 code My server name").unwrap().name, "My server name");
        assert!(parse_private("5").is_none());
    }
}
