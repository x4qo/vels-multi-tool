use super::util::*;
use super::{proc, roblox};
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering::Relaxed};
use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Pipes::PeekNamedPipe;

pub static ON: AtomicBool = AtomicBool::new(false);
pub static CONNECTED: AtomicBool = AtomicBool::new(false);
pub static MODE: AtomicI32 = AtomicI32::new(0);
pub static OFFSET: AtomicI32 = AtomicI32::new(0);
static GAME: Mutex<(i64, i64)> = Mutex::new((0, 0));
static RUNNING: Mutex<bool> = Mutex::new(false);
const APP: &str = "1005469189907173486";

pub fn load() {
    let t = read_text("discord.dat").unwrap_or_default();
    let v: Vec<i32> = t.split_whitespace().map_while(|w| w.parse().ok()).collect();
    ON.store(v.first().is_some_and(|x| *x != 0), Relaxed);
    if let (Some(m), Some(o)) = (v.get(1), v.get(2)) {
        MODE.store(if (0..=2).contains(m) { *m } else { 0 }, Relaxed);
        OFFSET.store((*o).max(0), Relaxed);
    }
}

fn store() {
    save("discord.dat", format!("{} {} {}", ON.load(Relaxed) as u8, MODE.load(Relaxed), OFFSET.load(Relaxed)));
    touch();
}

pub fn set_on(on: bool) {
    ON.store(on, Relaxed);
    store();
    wake();
}

pub fn set_time(mode: i32, offset: i32) {
    MODE.store(if (0..=2).contains(&mode) { mode } else { 0 }, Relaxed);
    OFFSET.store(offset.clamp(0, 9999 * 3600), Relaxed);
    store();
}

pub fn set_game(place: i64) {
    let mut g = GAME.lock().unwrap();
    if g.0 != place {
        *g = (place, now());
    }
    drop(g);
    wake();
}

fn wanted() -> Option<(i64, i64)> {
    let mut g = GAME.lock().unwrap();
    if g.0 != 0 && now() - g.1 > 30 && proc::roblox().is_empty() {
        g.0 = 0;
    }
    (ON.load(Relaxed) && g.0 != 0).then_some(*g)
}

fn wake() {
    if dry() || wanted().is_none() {
        return;
    }
    let mut r = RUNNING.lock().unwrap();
    if !*r {
        *r = true;
        bg(run);
    }
}

struct Pipe {
    h: proc::Owned,
    nonce: u32,
}

impl Pipe {
    fn connect() -> Option<Pipe> {
        (0..10).find_map(|i| unsafe {
            let n = wide(format!("\\\\.\\pipe\\discord-ipc-{i}"));
            let h = CreateFileW(pcw(&n), (GENERIC_READ | GENERIC_WRITE).0, FILE_SHARE_NONE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None).ok()?;
            let mut p = Pipe { h: proc::Owned(h), nonce: 0 };
            p.write(0, &format!("{{\"v\":1,\"client_id\":\"{APP}\"}}"))?;
            for _ in 0..20 {
                sleep_ms(100);
                let r = p.drain()?;
                if !r.is_empty() {
                    return r.contains("\"READY\"").then_some(p);
                }
            }
            None
        })
    }

    fn write(&mut self, op: u32, text: &str) -> Option<()> {
        let mut b = op.to_le_bytes().to_vec();
        b.extend((text.len() as u32).to_le_bytes());
        b.extend(text.as_bytes());
        let mut n = 0;
        unsafe { WriteFile(self.h.0, Some(&b), Some(&mut n), None).ok()? };
        (n as usize == b.len()).then_some(())
    }

    fn read(&self, buf: &mut [u8]) -> Option<()> {
        let mut at = 0;
        while at < buf.len() {
            let mut n = 0;
            unsafe { ReadFile(self.h.0, Some(&mut buf[at..]), Some(&mut n), None).ok()? };
            if n == 0 {
                return None;
            }
            at += n as usize;
        }
        Some(())
    }

    fn drain(&mut self) -> Option<String> {
        let mut last = String::new();
        loop {
            let mut avail = 0u32;
            unsafe { PeekNamedPipe(self.h.0, None::<*mut c_void>, 0, None, Some(&mut avail), None).ok()? };
            if avail < 8 {
                return Some(last);
            }
            let mut head = [0u8; 8];
            self.read(&mut head)?;
            let (op, len) = (u32::from_le_bytes(head[..4].try_into().unwrap()), u32::from_le_bytes(head[4..].try_into().unwrap()));
            if len > 1 << 20 || op == 2 {
                return None;
            }
            let mut body = vec![0u8; len as usize];
            self.read(&mut body)?;
            last = String::from_utf8_lossy(&body).into_owned();
            if op == 3 {
                self.write(4, &last)?;
            }
        }
    }

    fn show(&mut self, activity: &serde_json::Value) -> Option<()> {
        self.nonce += 1;
        let m = serde_json::json!({ "cmd": "SET_ACTIVITY", "args": { "pid": std::process::id(), "activity": activity }, "nonce": self.nonce.to_string() });
        self.write(1, &m.to_string())
    }
}

pub fn activity(place: i64, since: i64, g: &roblox::Game, mode: i32, offset: i32) -> serde_json::Value {
    let name = if g.name.is_empty() { "Roblox" } else { &g.name };
    let page = if g.root > 0 { g.root } else { place };
    let mut a = serde_json::json!({
        "type": 0,
        "details": name,
        "assets": { "small_image": "roblox", "small_text": "Roblox" },
        "buttons": [{ "label": "See game page", "url": format!("https://www.roblox.com/games/{page}") }],
    });
    if !g.creator.is_empty() {
        a["state"] = format!("by {}{}", g.creator, if g.verified { " \u{2611}\u{fe0f}" } else { "" }).into();
    }
    if mode != 2 {
        a["timestamps"] = serde_json::json!({ "start": if mode == 1 { since - offset as i64 } else { since } });
    }
    if !g.icon.is_empty() {
        a["assets"]["large_image"] = g.icon.clone().into();
        a["assets"]["large_text"] = name.into();
    }
    a
}

fn run() {
    let mut pipe: Option<Pipe> = None;
    let mut shown = String::new();
    let mut games: HashMap<i64, (i64, Option<roblox::Game>)> = HashMap::new();
    let mut warned = false;
    loop {
        let Some((place, since)) = wanted() else {
            if let Some(p) = pipe.as_mut().filter(|_| !shown.is_empty()) {
                let _ = p.show(&serde_json::Value::Null);
                sleep_ms(100);
            }
            drop(pipe.take());
            CONNECTED.store(false, Relaxed);
            touch();
            let mut r = RUNNING.lock().unwrap();
            if wanted().is_none() {
                *r = false;
                return;
            }
            shown.clear();
            continue;
        };
        if pipe.is_none() {
            pipe = Pipe::connect();
            shown.clear();
            CONNECTED.store(pipe.is_some(), Relaxed);
            touch();
            if pipe.is_none() {
                sleep_ms(12000);
                continue;
            }
        }
        let stale = games.get(&place).is_none_or(|g| g.1.is_none() && now() - g.0 >= 30);
        if stale {
            games.insert(place, (now(), roblox::lookup(place)));
        }
        let g = games[&place].1.clone().unwrap_or_default();
        let a = activity(place, since, &g, MODE.load(Relaxed), OFFSET.load(Relaxed));
        let text = a.to_string();
        let p = pipe.as_mut().unwrap();
        let alive = (|| {
            if text != shown {
                p.show(&a)?;
            }
            p.drain()
        })();
        match alive {
            Some(r) => {
                shown = text;
                if r.contains("\"evt\":\"ERROR\"") && !warned {
                    warned = true;
                    log("[!] Discord did not accept the game status.");
                }
            }
            None => {
                pipe = None;
                CONNECTED.store(false, Relaxed);
                touch();
            }
        }
        sleep_ms(2000);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_shape() {
        let g = roblox::Game { name: "G".into(), root: 9, creator: "C".into(), verified: true, icon: "https://i".into(), ..Default::default() };
        let a = activity(5, 1000, &g, 1, 60);
        assert_eq!(a["timestamps"]["start"], 940);
        assert_eq!(a["buttons"][0]["url"], "https://www.roblox.com/games/9");
        assert!(a["state"].as_str().unwrap().starts_with("by C"));
        let b = activity(5, 1000, &Default::default(), 2, 60);
        assert!(b.get("timestamps").is_none() && b.get("state").is_none() && b["details"] == "Roblox");
    }
}
