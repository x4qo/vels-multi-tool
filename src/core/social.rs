use super::util::*;
use super::{accounts, http};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
pub struct Server {
    pub id: String,
    pub playing: i64,
    pub max: i64,
    pub ping: i64,
    pub fps: i64,
    pub region: String,
    pub tried: bool,
}

#[derive(Clone, Default)]
pub struct Servers {
    pub place: i64,
    pub loading: bool,
    pub error: String,
    pub rows: Vec<Server>,
}

pub static SERVERS: Mutex<Servers> = Mutex::new(Servers { place: 0, loading: false, error: String::new(), rows: Vec::new() });
static GEN: AtomicU32 = AtomicU32::new(0);

fn s(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

fn town(city: &str, country: &str) -> String {
    match (city.is_empty(), country.is_empty()) {
        (true, _) => country.into(),
        (_, true) => city.into(),
        _ => format!("{city}, {country}"),
    }
}

fn centre_name(dc: i64) -> Option<String> {
    static NAMES: Mutex<Option<HashMap<i64, String>>> = Mutex::new(None);
    let mut n = NAMES.lock().unwrap();
    if n.is_none() {
        let v = http::get("apis.rovalra.com", "/v1/datacenters/list").json()?;
        let mut m = HashMap::new();
        for loc in v.as_array()? {
            let label = town(loc["location"]["city"].as_str().unwrap_or(""), loc["location"]["country"].as_str().unwrap_or(""));
            if label.is_empty() {
                continue;
            }
            for id in loc["dataCenterIds"].as_array().into_iter().flatten().filter_map(Value::as_i64) {
                m.insert(id, label.clone());
            }
        }
        *n = Some(m);
    }
    n.as_ref()?.get(&dc).cloned()
}

fn region(place: i64, game: &str, cookie: &str) -> String {
    let body = serde_json::json!({ "placeId": place, "gameId": game, "isTeleport": false, "gameJoinAttemptId": game }).to_string();
    let h = [("User-Agent", "Roblox/WinInet"), ("Referer", "https://www.roblox.com/")];
    let Some(v) = http::post_json("gamejoin.roblox.com", "/v1/join-game-instance", cookie, &h, &body).json() else { return String::new() };
    let js = &v["joinScript"];
    let dc = js["DataCenterId"].as_i64().unwrap_or(0);
    if dc > 0 {
        if let Some(n) = centre_name(dc) {
            return n;
        }
    }
    let ip = js["UdpJoinEndpoints"][0]["Address"].as_str().or(js["MachineAddress"].as_str()).unwrap_or("");
    if ip.parse::<std::net::IpAddr>().is_err() {
        return String::new();
    }
    http::get("ipinfo.io", &format!("/{ip}/json")).json().map(|v| town(v["city"].as_str().unwrap_or(""), v["country"].as_str().unwrap_or(""))).unwrap_or_default()
}

pub fn stop_servers() {
    GEN.fetch_add(1, SeqCst);
}

pub fn load_servers(place: i64, smallest: bool, who: i64) {
    let gen_id = GEN.fetch_add(1, SeqCst) + 1;
    *SERVERS.lock().unwrap() = Servers { place, loading: true, ..Default::default() };
    touch();
    bg(move || {
        let (mut rows, mut cursor, mut error) = (Vec::new(), String::new(), String::new());
        for _ in 0..2 {
            let order = if smallest { "Asc" } else { "Desc" };
            let more = if cursor.is_empty() { String::new() } else { format!("&cursor={}", url_encode(&cursor)) };
            let r = http::get("games.roblox.com", &format!("/v1/games/{place}/servers/Public?sortOrder={order}&limit=100&excludeFullGames=false{more}"));
            let Some(v) = r.json() else {
                if rows.is_empty() {
                    error = if r.status == 429 {
                        "Roblox is rate-limiting the server list. Try again in a moment.".into()
                    } else {
                        format!("Could not load the server list (status {}).", r.status)
                    };
                }
                break;
            };
            for sv in v["data"].as_array().into_iter().flatten() {
                let id = s(&sv["id"]);
                if id.is_empty() {
                    continue;
                }
                rows.push(Server {
                    id,
                    playing: sv["playing"].as_i64().unwrap_or(0),
                    max: sv["maxPlayers"].as_i64().unwrap_or(0),
                    ping: sv["ping"].as_f64().unwrap_or(0.0) as i64,
                    fps: sv["fps"].as_f64().unwrap_or(0.0).round() as i64,
                    ..Default::default()
                });
            }
            cursor = s(&v["nextPageCursor"]);
            if cursor.is_empty() {
                break;
            }
        }
        if GEN.load(SeqCst) != gen_id {
            return;
        }
        if error.is_empty() && rows.is_empty() {
            error = "No public servers are running for this place.".into();
        }
        let ids: Vec<String> = rows.iter().take(60).map(|r| r.id.clone()).collect();
        *SERVERS.lock().unwrap() = Servers { place, loading: false, error, rows };
        touch();
        let cookie = accounts::get(who).map(|a| a.cookie).filter(|c| !c.is_empty()).unwrap_or_else(accounts::first_cookie);
        if cookie.is_empty() {
            return;
        }
        for (i, id) in ids.iter().enumerate() {
            if GEN.load(SeqCst) != gen_id {
                return;
            }
            let found = region(place, id, &cookie);
            if GEN.load(SeqCst) != gen_id {
                return;
            }
            if let Some(r) = SERVERS.lock().unwrap().rows.get_mut(i).filter(|r| r.id == *id) {
                r.region = found;
                r.tried = true;
            }
            touch();
            sleep_ms(220);
        }
    });
}

#[derive(Clone, Default)]
pub struct Friend {
    pub id: i64,
    pub name: String,
    pub display: String,
    pub game: String,
    pub game_id: String,
    pub place: i64,
    pub avatar: Option<Arc<Vec<u8>>>,
}

#[derive(Clone, Default)]
pub struct Friends {
    pub user: i64,
    pub loading: bool,
    pub error: String,
    pub total: usize,
    pub online: usize,
    pub rows: Vec<Friend>,
}

pub static FRIENDS: Mutex<Friends> = Mutex::new(Friends { user: 0, loading: false, error: String::new(), total: 0, online: 0, rows: Vec::new() });

pub fn load_friends(user: i64) {
    *FRIENDS.lock().unwrap() = Friends { user, loading: true, ..Default::default() };
    touch();
    bg(move || {
        let mut f = fetch_friends(user);
        f.user = user;
        let faces: Vec<i64> = f.rows.iter().map(|r| r.id).collect();
        {
            let mut cur = FRIENDS.lock().unwrap();
            if cur.user != user {
                return;
            }
            *cur = f;
        }
        touch();
        for part in faces.chunks(50) {
            let ids: Vec<String> = part.iter().map(i64::to_string).collect();
            let path = format!("/v1/users/avatar-headshot?userIds={}&size=48x48&format=Png&isCircular=false", ids.join(","));
            let Some(v) = http::get("thumbnails.roblox.com", &path).json() else { continue };
            for t in v["data"].as_array().into_iter().flatten() {
                let (Some(id), Some(url)) = (t["targetId"].as_i64(), t["imageUrl"].as_str()) else { continue };
                let png = http::download(url);
                let mut cur = FRIENDS.lock().unwrap();
                if cur.user != user {
                    return;
                }
                if let Some(r) = cur.rows.iter_mut().find(|r| r.id == id && !png.is_empty()) {
                    r.avatar = Some(Arc::new(png));
                }
                drop(cur);
                touch();
            }
        }
    });
}

fn fetch_friends(user: i64) -> Friends {
    let mut out = Friends::default();
    let cookie = accounts::get(user).map(|a| a.cookie).unwrap_or_default();
    if cookie.is_empty() {
        out.error = "Pick an account first.".into();
        return out;
    }
    let r = http::get_as("friends.roblox.com", &format!("/v1/users/{user}/friends"), &cookie);
    let Some(v) = r.json() else {
        out.error = format!("Could not load this account's friends (status {}).", r.status);
        return out;
    };
    let ids: Vec<i64> = v["data"].as_array().into_iter().flatten().filter_map(|f| f["id"].as_i64()).filter(|i| *i > 0).collect();
    out.total = ids.len();
    for part in ids.chunks(50) {
        let body = serde_json::json!({ "userIds": part }).to_string();
        let Some(v) = http::post_json("presence.roblox.com", "/v1/presence/users", &cookie, &[], &body).json() else { continue };
        for p in v["userPresences"].as_array().into_iter().flatten() {
            let kind = p["userPresenceType"].as_i64().unwrap_or(0);
            out.online += (kind != 0) as usize;
            if kind == 2 {
                out.rows.push(Friend {
                    id: p["userId"].as_i64().unwrap_or(0),
                    game: s(&p["lastLocation"]),
                    game_id: s(&p["gameId"]),
                    place: p["placeId"].as_i64().unwrap_or(0),
                    ..Default::default()
                });
            }
        }
    }
    for at in (0..out.rows.len()).step_by(100) {
        let part: Vec<i64> = out.rows[at..].iter().take(100).map(|r| r.id).collect();
        let body = serde_json::json!({ "userIds": part, "excludeBannedUsers": false }).to_string();
        let Some(v) = http::post_json("users.roblox.com", "/v1/users", &cookie, &[], &body).json() else { continue };
        for u in v["data"].as_array().into_iter().flatten() {
            if let Some(r) = out.rows.iter_mut().find(|r| Some(r.id) == u["id"].as_i64()) {
                r.name = s(&u["name"]);
                r.display = s(&u["displayName"]);
            }
        }
    }
    for r in out.rows.iter_mut().filter(|r| r.name.is_empty()) {
        r.name = format!("User {}", r.id);
    }
    out.rows.sort_by(|a, b| a.game_id.is_empty().cmp(&b.game_id.is_empty()).then_with(|| a.game.cmp(&b.game)));
    out
}

#[derive(Clone, Default)]
pub struct Setting {
    pub key: String,
    pub value: String,
    pub options: Vec<String>,
}

#[derive(Clone, Default)]
pub struct Privacy {
    pub user: i64,
    pub loading: bool,
    pub saving: i32,
    pub error: String,
    pub source: String,
    pub note: String,
    pub settings: Vec<Setting>,
}

pub static PRIVACY: Mutex<Privacy> =
    Mutex::new(Privacy { user: 0, loading: false, saving: 0, error: String::new(), source: String::new(), note: String::new(), settings: Vec::new() });

pub fn load_privacy(ids: Vec<i64>) {
    let key = ids.first().copied().unwrap_or(0);
    *PRIVACY.lock().unwrap() = Privacy { user: key, loading: true, ..Default::default() };
    touch();
    bg(move || {
        let mut out = Privacy { user: key, ..Default::default() };
        let mut skipped: Vec<(String, bool)> = Vec::new();
        for id in &ids {
            let Some(a) = accounts::get(*id).filter(|a| !a.cookie.is_empty()) else { continue };
            let r = http::get_as("apis.roblox.com", "/user-settings-api/v1/user-settings/settings-and-options", &a.cookie);
            let Some(Value::Object(v)) = r.json() else {
                let banned = r.moderated();
                skipped.push((format!("{} ({})", a.username, if banned { "banned".into() } else { format!("status {}", r.status) }), banned));
                continue;
            };
            if !out.source.is_empty() {
                for st in out.settings.iter_mut() {
                    if !st.value.is_empty() && v.get(&st.key).and_then(|x| x["currentValue"].as_str()) != Some(&st.value) {
                        st.value.clear();
                    }
                }
                continue;
            }
            out.source = a.username;
            for (k, x) in &v {
                let Some(cur) = x["currentValue"].as_str() else { continue };
                let options = x["options"].as_array().into_iter().flatten().filter_map(|o| o["option"]["optionValue"].as_str()).filter(|o| !o.is_empty()).map(String::from).collect();
                out.settings.push(Setting { key: k.clone(), value: cur.into(), options });
            }
        }
        out.note = skipped.iter().map(|x| x.0.as_str()).collect::<Vec<_>>().join(", ");
        if ids.is_empty() {
            out.error = "Pick an account first.".into();
        } else if out.source.is_empty() {
            out.error = if skipped.len() == 1 && skipped[0].1 {
                "Roblox has moderated this account, so its privacy settings can't be read or changed.".into()
            } else {
                format!("Could not load privacy settings: {}.", out.note)
            };
        }
        let mut cur = PRIVACY.lock().unwrap();
        if cur.user == key {
            out.saving = cur.saving;
            *cur = out;
        }
        drop(cur);
        touch();
    });
}

pub fn set_privacy(ids: Vec<i64>, key: String, value: String) {
    let safe = |t: &str| !t.is_empty() && t.len() <= 64 && t.bytes().all(|b| b.is_ascii_alphanumeric());
    if ids.is_empty() || !safe(&key) || !safe(&value) {
        return;
    }
    PRIVACY.lock().unwrap().saving += 1;
    touch();
    bg(move || {
        let body = serde_json::json!({ key.as_str(): value }).to_string();
        let mut done = 0;
        for id in ids {
            let Some(a) = accounts::get(id).filter(|a| !a.cookie.is_empty()) else { continue };
            let cookie = format!("{}; RBXEventTrackerV2=CreateDate=1/1/2026 12:00:00 PM&rbxid=&browserid=1729000000001", a.cookie);
            let r = http::post_json("apis.roblox.com", "/user-settings-api/v1/user-settings", &cookie, &[("Referer", "https://www.roblox.com/")], &body);
            if r.good() {
                done += 1;
                if let Some(st) = PRIVACY.lock().unwrap().settings.iter_mut().find(|st| st.key == key) {
                    st.value = value.clone();
                }
            } else {
                let why = if r.moderated() { "account is banned".into() } else { format!("status {}", r.status) };
                log(format!("[!] {}: could not change privacy setting ({why}).", a.username));
            }
        }
        PRIVACY.lock().unwrap().saving -= 1;
        touch();
        if done > 0 {
            log(format!("[v] Privacy setting updated on {}.", plural(done, "account")));
        }
    });
}
