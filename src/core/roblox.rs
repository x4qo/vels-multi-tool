use super::util::*;
use super::{accounts, http, places};
use serde_json::Value;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
pub struct PlaceInfo {
    pub id: i64,
    pub root: i64,
    pub name: String,
    pub place_name: String,
    pub creator: String,
    pub visits: i64,
    pub favourites: i64,
    pub playing: i64,
    pub icon: Option<Arc<Vec<u8>>>,
    pub loaded: bool,
}

pub static PLACE: Mutex<Option<PlaceInfo>> = Mutex::new(None);

#[derive(Clone, Default)]
pub struct Game {
    pub universe: i64,
    pub root: i64,
    pub name: String,
    pub icon: String,
    pub creator: String,
    pub verified: bool,
}

fn s(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

fn universe_of(place: i64) -> i64 {
    http::get("apis.roblox.com", &format!("/universes/v1/places/{place}/universe")).json().and_then(|v| v["universeId"].as_i64()).unwrap_or(0)
}

pub fn lookup(place: i64) -> Option<Game> {
    if place <= 0 {
        return None;
    }
    let mut g = Game { universe: universe_of(place), ..Default::default() };
    if g.universe <= 0 {
        return None;
    }
    if let Some(v) = http::get("games.roblox.com", &format!("/v1/games?universeIds={}", g.universe)).json() {
        let d = &v["data"][0];
        g.root = d["rootPlaceId"].as_i64().unwrap_or(0);
        g.name = s(&d["name"]);
        g.creator = s(&d["creator"]["name"]);
        g.verified = d["creator"]["hasVerifiedBadge"].as_bool().unwrap_or(false);
    }
    g.icon = icon_url(g.universe);
    (!g.name.is_empty()).then_some(g)
}

fn icon_url(universe: i64) -> String {
    http::get("thumbnails.roblox.com", &format!("/v1/games/icons?universeIds={universe}&size=512x512&format=Png&isCircular=false"))
        .json()
        .map(|v| s(&v["data"][0]["imageUrl"]))
        .unwrap_or_default()
}

pub fn presence(user: i64, cookie: &str) -> Option<(i64, i64, String)> {
    let v = http::post_json("presence.roblox.com", "/v1/presence/users", cookie, &[], &format!("{{\"userIds\":[{user}]}}")).json()?;
    let p = &v["userPresences"][0];
    Some((p["placeId"].as_i64().unwrap_or(0), p["rootPlaceId"].as_i64().unwrap_or(0), s(&p["gameId"])))
}

pub fn fetch_place(id: i64) {
    {
        let mut p = PLACE.lock().unwrap();
        if id <= 0 {
            *p = None;
            return;
        }
        if p.as_ref().is_some_and(|p| p.id == id) {
            return;
        }
        *p = Some(PlaceInfo { id, ..Default::default() });
    }
    touch();
    bg(move || {
        let info = place_info(id, &accounts::first_cookie());
        let mut p = PLACE.lock().unwrap();
        if places::CURRENT.load(Relaxed) == id {
            *p = Some(info);
        }
        drop(p);
        touch();
    });
}

pub fn place_info(id: i64, cookie: &str) -> PlaceInfo {
    let mut p = PlaceInfo { id, visits: -1, favourites: -1, playing: -1, loaded: true, ..Default::default() };
    let mut universe = 0;
    if let Some(v) = http::get_as("games.roblox.com", &format!("/v1/games/multiget-place-details?placeIds={id}"), cookie).json() {
        let d = &v[0];
        p.place_name = s(&d["name"]);
        p.creator = s(&d["builder"]);
        universe = d["universeId"].as_i64().unwrap_or(0);
    }
    if universe <= 0 {
        universe = universe_of(id);
    }
    let mut icon = Vec::new();
    if universe > 0 {
        if let Some(v) = http::get("games.roblox.com", &format!("/v1/games?universeIds={universe}")).json() {
            let d = &v["data"][0];
            p.root = d["rootPlaceId"].as_i64().unwrap_or(0);
            p.name = s(&d["name"]);
            if p.creator.is_empty() {
                p.creator = s(&d["creator"]["name"]);
            }
            p.visits = d["visits"].as_i64().unwrap_or(-1);
            p.playing = d["playing"].as_i64().unwrap_or(-1);
        }
        if let Some(v) = http::get("games.roblox.com", &format!("/v1/games/{universe}/favorites/count")).json() {
            p.favourites = v["favoritesCount"].as_i64().unwrap_or(-1);
        }
        let url = icon_url(universe);
        if !url.is_empty() {
            icon = http::download(&url);
        }
    }
    if icon.is_empty() {
        let path = format!("/v1/places/gameicons?placeIds={id}&size=150x150&format=png&isCircular=false");
        let url = http::get("thumbnails.roblox.com", &path).json().map(|v| s(&v["data"][0]["imageUrl"])).unwrap_or_default();
        if !url.is_empty() {
            icon = http::download(&url);
        }
    }
    if p.name.is_empty() {
        p.name = if p.place_name.is_empty() { format!("Place {id}") } else { p.place_name.clone() };
    }
    if !icon.is_empty() {
        p.icon = Some(Arc::new(icon));
    }
    p
}

pub fn pick_best(v: &Value) -> Option<(String, f64)> {
    let mut best: Option<(String, f64, i64)> = None;
    for sv in v["data"].as_array()? {
        let id = s(&sv["id"]);
        let (playing, max) = (sv["playing"].as_i64().unwrap_or(0), sv["maxPlayers"].as_i64().unwrap_or(0));
        if id.is_empty() || (max > 0 && playing >= max) {
            continue;
        }
        let ping = sv["ping"].as_f64().unwrap_or(1e17);
        if best.as_ref().is_none_or(|b| ping < b.1 || (ping == b.1 && playing > b.2)) {
            best = Some((id, ping, playing));
        }
    }
    best.map(|b| (b.0, b.1))
}

pub fn best_server(place: i64) -> String {
    let r = http::get("games.roblox.com", &format!("/v1/games/{place}/servers/Public?excludeFullGames=true&limit=100"));
    let Some(v) = r.json() else {
        log(format!("[!] Could not fetch the server list (HTTP {}).", r.status));
        return String::new();
    };
    match pick_best(&v) {
        Some((id, ping)) => {
            log(format!("[i] Best server ~{ping:.0}ms ping."));
            id
        }
        None => {
            log(format!("[!] No joinable public servers found for {place}."));
            String::new()
        }
    }
}

pub fn auth_ticket(cookie: &str) -> Option<String> {
    let base = [("Referer", "https://www.roblox.com/"), ("Content-Type", "application/x-www-form-urlencoded")];
    let first = http::request("POST", "auth.roblox.com", "/v1/authentication-ticket/", cookie, &base, "");
    if first.csrf.is_empty() {
        log(format!("[!] Could not obtain a CSRF token (status {}) - the cookie may be invalid or expired.", first.status));
        return None;
    }
    let with = [base[0], base[1], ("X-CSRF-TOKEN", first.csrf.as_str())];
    let second = http::request("POST", "auth.roblox.com", "/v1/authentication-ticket/", cookie, &with, "");
    if second.ticket.is_empty() {
        log(format!("[!] Auth ticket request failed (status {}).", second.status));
        return None;
    }
    Some(second.ticket)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn best_is_lowest_ping_then_fullest() {
        let v = serde_json::json!({"data":[
            {"id":"full","playing":10,"maxPlayers":10,"ping":1},
            {"id":"a","playing":3,"maxPlayers":10,"ping":40},
            {"id":"b","playing":7,"maxPlayers":10,"ping":40},
            {"id":"c","playing":9,"maxPlayers":10}]});
        assert_eq!(pick_best(&v).unwrap().0, "b");
        assert!(pick_best(&serde_json::json!({"data":[]})).is_none());
    }
}
