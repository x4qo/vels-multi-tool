use super::launch::{TRACK, Target};
use super::util::*;
use super::{accounts, discord, launch, proc, roblox};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Visit {
    pub time: i64,
    pub place: i64,
    pub root: i64,
    pub game: String,
    pub user: i64,
    pub code: String,
    pub name: String,
}

pub static HISTORY: Mutex<Vec<Visit>> = Mutex::new(Vec::new());
const KEEP: usize = 60;

pub fn parse_history(t: &str) -> Vec<Visit> {
    t.lines()
        .filter_map(|l| {
            let p: Vec<&str> = l.splitn(7, '\t').collect();
            let [time, place, root, game, user, code, name] = p.as_slice() else { return None };
            let v = Visit {
                time: time.parse().ok()?,
                place: place.parse().ok()?,
                root: root.parse().ok()?,
                game: game.to_string(),
                user: user.parse().ok()?,
                code: if *code == "-" { String::new() } else { code.to_string() },
                name: name.to_string(),
            };
            (v.place > 0 && !v.game.is_empty()).then_some(v)
        })
        .take(KEEP)
        .collect()
}

pub fn format_history(l: &[Visit]) -> String {
    l.iter()
        .map(|v| {
            let code = if v.code.is_empty() { "-" } else { &v.code };
            format!("{}\t{}\t{}\t{}\t{}\t{code}\t{}\n", v.time, v.place, v.root, v.game, v.user, one_line(&v.name))
        })
        .collect()
}

fn add_visit(v: Visit) {
    let mut h = HISTORY.lock().unwrap();
    h.retain(|o| o.game != v.game);
    h.insert(0, v);
    h.truncate(KEEP);
    save("history.dat", format_history(&h));
    touch();
}

pub fn clear_history() {
    HISTORY.lock().unwrap().clear();
    save("history.dat", "");
    touch();
}

pub fn remove_visit(game: &str) {
    let mut h = HISTORY.lock().unwrap();
    h.retain(|o| o.game != game);
    save("history.dat", format_history(&h));
    touch();
}

pub fn join_visit(game: &str, ids: &[i64]) {
    let Some(v) = HISTORY.lock().unwrap().iter().find(|v| v.game == game).cloned() else {
        log("[!] That server is no longer in the history.");
        return;
    };
    let mut ids = accounts::ordered(ids);
    if ids.is_empty() {
        ids = accounts::ordered(&[v.user]);
    }
    if ids.is_empty() {
        ids = accounts::ordered_or_first(&[]);
    }
    if ids.is_empty() {
        log("[!] Add an account first.");
        return;
    }
    let game = if v.code.is_empty() { v.game } else { String::new() };
    launch::launch_all(ids, Target { place: v.place, game, code: v.code });
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct GameInfo {
    pub root: i64,
    pub icon: String,
    pub name: String,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Entry {
    pub user: i64,
    pub universe: i64,
    pub secs: i64,
    pub last: i64,
}

struct Session {
    universe: i64,
    root: i64,
    seen: bool,
    started: Instant,
    check: Instant,
    carry: f64,
}

#[derive(Default)]
pub struct Book {
    pub games: BTreeMap<i64, GameInfo>,
    pub entries: Vec<Entry>,
    sessions: HashMap<i64, Session>,
    dirty: bool,
    saved: Option<Instant>,
    looked: Option<Instant>,
}

impl Book {
    pub fn playing(&self, who: i64) -> Vec<i64> {
        self.sessions.iter().filter(|(u, _)| who == 0 || **u == who).map(|(_, s)| s.universe).collect()
    }
}

pub static BOOK: LazyLock<Mutex<Book>> = LazyLock::new(Default::default);

fn file() -> &'static PathBuf {
    static P: LazyLock<PathBuf> = LazyLock::new(|| {
        let beside = data("playtime.dat");
        if dry() {
            return beside;
        }
        let Some(root) = env_path("APPDATA") else { return beside };
        let dir = root.join("Velstrap");
        if std::fs::create_dir_all(&dir).is_err() {
            return beside;
        }
        let p = dir.join("playtime.dat");
        let before = root.join("VelsMultiTool").join("playtime.dat");
        if !p.exists()
            && let Some(from) = [before, beside].iter().find(|f| f.exists())
        {
            copy(from, &p);
        }
        p
    });
    &P
}

pub fn parse_book(t: &str) -> Book {
    let mut b = Book::default();
    for l in t.lines() {
        let p: Vec<&str> = l.splitn(5, '\t').collect();
        let n = |i: usize| p[i].parse::<i64>().ok();
        match p.as_slice() {
            ["G", _, _, icon, name] => {
                if let (Some(u), Some(root)) = (n(1), n(2)) {
                    b.games.insert(u, GameInfo { root, icon: if *icon == "-" { String::new() } else { icon.to_string() }, name: name.to_string() });
                }
            }
            ["T", ..] if p.len() == 5 => {
                if let (Some(user), Some(universe), Some(secs), Some(last)) = (n(1), n(2), n(3), n(4)) {
                    b.entries.push(Entry { user, universe, secs, last });
                }
            }
            _ => {}
        }
    }
    b
}

pub fn format_book(b: &Book) -> String {
    let mut o = String::new();
    for (u, g) in &b.games {
        o.push_str(&format!("G\t{u}\t{}\t{}\t{}\n", g.root, if g.icon.is_empty() { "-" } else { &g.icon }, one_line(&g.name)));
    }
    for e in &b.entries {
        o.push_str(&format!("T\t{}\t{}\t{}\t{}\n", e.user, e.universe, e.secs, e.last));
    }
    o
}

fn store(b: &mut Book) {
    write_safe(file(), format_book(b).as_bytes());
    b.dirty = false;
    b.saved = Some(Instant::now());
}

pub fn load() {
    *HISTORY.lock().unwrap() = read_text("history.dat").map(|t| parse_history(&t)).unwrap_or_default();
    if let Ok(t) = std::fs::read(file()) {
        *BOOK.lock().unwrap() = parse_book(&String::from_utf8_lossy(&t));
    }
}

pub fn flush() {
    let mut b = BOOK.lock().unwrap();
    if b.dirty {
        store(&mut b);
    }
}

pub fn clear() {
    let mut b = BOOK.lock().unwrap();
    b.entries.clear();
    b.games.clear();
    store(&mut b);
    touch();
}

fn begin(user: i64, g: &roblox::Game) {
    let mut b = BOOK.lock().unwrap();
    let e = b.games.entry(g.universe).or_default();
    if g.root > 0 {
        e.root = g.root;
    }
    if !g.name.is_empty() {
        e.name = g.name.clone();
    }
    if !g.icon.is_empty() {
        e.icon = g.icon.clone();
    }
    let root = e.root;
    let now = Instant::now();
    match b.sessions.get_mut(&user).filter(|s| s.seen) {
        Some(s) => (s.universe, s.root) = (g.universe, root),
        None => {
            b.sessions.insert(user, Session { universe: g.universe, root, seen: false, started: now, check: now, carry: 0.0 });
        }
    }
    b.dirty = true;
    drop(b);
    touch();
}

pub fn tick() {
    let mut b = BOOK.lock().unwrap();
    if b.sessions.is_empty() {
        if b.dirty {
            store(&mut b);
        }
        return;
    }
    let alive: Vec<i64> = TRACK.lock().unwrap().pids.keys().copied().collect();
    let now = Instant::now();
    let look = now - *b.looked.get_or_insert(now) > Duration::from_secs(240);
    let Book { sessions, entries, dirty, .. } = &mut *b;
    let (mut ask, mut ended) = (Vec::new(), false);
    sessions.retain(|user, s| {
        let dt = (now - s.check).as_secs_f64();
        s.check = now;
        if !alive.contains(user) {
            let keep = !s.seen && now - s.started <= Duration::from_secs(120);
            ended |= !keep;
            return keep;
        }
        s.seen = true;
        s.carry += dt.min(30.0);
        let whole = s.carry as i64;
        if whole > 0 {
            s.carry -= whole as f64;
            let last = super::util::now();
            match entries.iter_mut().find(|e| e.user == *user && e.universe == s.universe) {
                Some(e) => (e.secs, e.last) = (e.secs + whole, last),
                None => entries.push(Entry { user: *user, universe: s.universe, secs: whole, last }),
            }
            *dirty = true;
        }
        if look {
            ask.push((*user, s.root));
        }
        true
    });
    if look {
        b.looked = Some(now);
    }
    if b.dirty && (ended || b.saved.is_none_or(|t| now - t > Duration::from_secs(30))) {
        store(&mut b);
        touch();
    }
    drop(b);
    if !ask.is_empty() {
        bg(move || {
            for (user, root) in ask {
                let Some(a) = accounts::get(user) else { continue };
                let Some((place, now_root, _)) = roblox::presence(user, &a.cookie) else { continue };
                if now_root > 0 && now_root != root {
                    if let Some(g) = roblox::lookup(if place > 0 { place } else { now_root }) {
                        begin(user, &g);
                    }
                }
            }
        });
    }
}

pub fn on_launched(user: i64, t: Target) {
    bg(move || {
        let mut v = Visit { time: now(), place: t.place, game: t.game, user, code: t.code, ..Default::default() };
        if let Some(g) = roblox::lookup(t.place).or_else(|| roblox::lookup(t.place)) {
            v.name = g.name.clone();
            v.root = g.root;
            begin(user, &g);
        }
        if v.name.is_empty() {
            v.name = format!("Place {}", t.place);
        }
        if !v.game.is_empty() {
            add_visit(v);
            return;
        }
        let Some(a) = accounts::get(user) else { return };
        for i in 0..10 {
            std::thread::sleep(Duration::from_secs(if i == 0 { 15 } else { 10 }));
            if proc::roblox_pids().is_empty() {
                return;
            }
            let Some((place, root, game)) = roblox::presence(user, &a.cookie).filter(|p| !p.2.is_empty()) else { continue };
            v.game = game;
            if place > 0 {
                v.place = place;
            }
            if root > 0 {
                v.root = root;
            }
            add_visit(v);
            if place > 0 && place != t.place {
                discord::set_game(place);
            }
            return;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_round_trip() {
        let h = "9\t5\t4\tgid\t7\t-\tName with\ttab\n8\t5\t4\tg2\t7\tcode\tB\nbad\n";
        let l = parse_history(h);
        assert_eq!(l.len(), 2);
        assert!(l[0].code.is_empty() && l[1].code == "code");
        assert_eq!(parse_history(&format_history(&l))[1], l[1]);
        let t = "G\t11\t22\t-\tGame\nT\t1\t11\t3600\t99\n";
        assert_eq!(format_book(&parse_book(t)), t);
    }
}
