use super::util::*;
use super::{accounts, builds, client, discord, extras, places, playtime, proc, roblox};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicIsize, AtomicU32, Ordering::*};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{PCWSTR, w};

const EVENT: &str = "ROBLOX_singletonEvent";

#[derive(Default)]
pub struct Tracked {
    pub pids: HashMap<i64, u32>,
    trackers: HashMap<i64, String>,
    at: HashMap<i64, Instant>,
    lines: HashMap<u32, String>,
}

pub static TRACK: LazyLock<Mutex<Tracked>> = LazyLock::new(Default::default);
pub static WATCHING: AtomicBool = AtomicBool::new(false);
pub static ALWAYS: AtomicBool = AtomicBool::new(false);
static WATCH_GEN: AtomicU32 = AtomicU32::new(0);
static WORK: Mutex<()> = Mutex::new(());
static QUIET_UNTIL: AtomicI64 = AtomicI64::new(0);
static COOKIE_FILE: Mutex<isize> = Mutex::new(0);
static MUTEX: AtomicIsize = AtomicIsize::new(0);
static OWNS_MUTEX: AtomicBool = AtomicBool::new(false);

fn mono() -> i64 {
    static T: LazyLock<Instant> = LazyLock::new(Instant::now);
    T.elapsed().as_millis() as i64 + 1
}

pub fn roblox_local() -> Option<PathBuf> {
    env_path("LOCALAPPDATA").map(|p| p.join("Roblox"))
}

pub fn scrub_cookie_file(why: &str, loud: bool) {
    if dry() {
        return;
    }
    let Some(dir) = roblox_local().map(|p| p.join("LocalStorage")) else { return };
    let _ = std::fs::create_dir_all(&dir);
    let mut held = COOKIE_FILE.lock().unwrap();
    unsafe {
        if *held == 0 {
            let path = wide(dir.join("RobloxCookies.dat"));
            match CreateFileW(pcw(&path), (GENERIC_READ | GENERIC_WRITE).0, FILE_SHARE_NONE, None, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, None) {
                Ok(h) => *held = h.0 as isize,
                Err(e) => {
                    if loud {
                        log(format!("[!] Could not lock RobloxCookies.dat ({why}): {}", e.message().trim()));
                    }
                    return;
                }
            }
        }
        let h = HANDLE(*held as *mut _);
        let _ = SetFilePointerEx(h, 0, None, FILE_BEGIN);
        let _ = SetEndOfFile(h);
        let _ = FlushFileBuffers(h);
    }
}

pub fn release_cookie_lock() {
    let mut held = COOKIE_FILE.lock().unwrap();
    if *held != 0 {
        drop(proc::Owned(HANDLE(*held as *mut _)));
        *held = 0;
    }
}

fn find_files(root: &std::path::Path, name: &str, depth: u32, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(root).into_iter().flatten().flatten() {
        let Ok(t) = e.file_type() else { continue };
        if t.is_dir() && depth > 0 {
            find_files(&e.path(), name, depth - 1, out);
        } else if t.is_file() && e.file_name() == name {
            out.push(e.path());
        }
    }
}

pub fn clear_login_files() {
    scrub_cookie_file("manual cleanup", true);
    for strap in ["Bloxstrap", "Fishstrap"] {
        let Some(root) = env_path("LOCALAPPDATA").map(|p| p.join(strap)).filter(|p| p.is_dir()) else { continue };
        let mut found = Vec::new();
        find_files(&root, "RobloxCookies.dat", 12, &mut found);
        for f in found {
            let _ = std::fs::write(f, b"");
        }
    }
    log("[v] Roblox cookies cleared.");
}

pub fn hold_mutex() {
    unsafe {
        let Ok(h) = CreateMutexW(None, false, w!("ROBLOX_singletonMutex")) else {
            log("[!] Could not get Multi Instance ready. Close Roblox and restart the tool.");
            return;
        };
        MUTEX.store(h.0 as isize, Release);
        bg(|| {
            let h = HANDLE(MUTEX.load(Acquire) as *mut _);
            let r = WaitForSingleObject(h, INFINITE);
            if r == WAIT_OBJECT_0 || r == WAIT_ABANDONED {
                OWNS_MUTEX.store(true, Release);
                loop {
                    std::thread::park();
                }
            }
        });
    }
}

pub fn release_mutex() {
    let h = MUTEX.swap(0, AcqRel);
    if h != 0 {
        drop(proc::Owned(HANDLE(h as *mut _)));
    }
}

fn handle_exe() -> Option<PathBuf> {
    ["handle64.exe", "handle.exe"].iter().map(|n| data(n)).find(|p| p.exists())
}

fn close_with_handle_exe(exe: &std::path::Path, pid: u32) -> usize {
    use std::os::windows::process::CommandExt;
    let run = |args: &[&str]| {
        std::process::Command::new(exe).args(args).creation_flags(0x0800_0000).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
    };
    if !proc::alive(pid) {
        return 0;
    }
    let p = pid.to_string();
    let listing = run(&["-accepteula", "-p", &p, "-a", "-nobanner"]);
    let mut closed = 0;
    for id in parse_handles(&listing) {
        let out = run(&["-c", &id, "-p", &p, "-y", "-nobanner"]).to_lowercase();
        closed += !["error", "access is denied", "could not"].iter().any(|b| out.contains(b)) as usize;
    }
    closed
}

fn parse_handles(listing: &str) -> Vec<String> {
    listing
        .lines()
        .filter(|l| l.contains(EVENT))
        .filter_map(|l| {
            let (id, rest) = l.trim_start().split_once(':')?;
            (rest.trim_start().starts_with("Event") && !id.is_empty() && id.bytes().all(|b| b.is_ascii_hexdigit())).then(|| id.to_string())
        })
        .collect()
}

fn release_singletons(pids: &[u32]) -> usize {
    let _work = WORK.lock().unwrap();
    if mono() < QUIET_UNTIL.load(Relaxed) {
        return 0;
    }
    let mut total = 0;
    for pid in pids {
        total += match proc::close_named_events(*pid, EVENT) {
            Some(n) => n,
            None => handle_exe().map(|e| close_with_handle_exe(&e, *pid)).unwrap_or(0),
        };
    }
    total
}

pub fn start_watching() {
    if WATCHING.swap(true, AcqRel) {
        return;
    }
    let me = WATCH_GEN.fetch_add(1, AcqRel) + 1;
    touch();
    bg(move || {
        let mut last: HashSet<u32> = proc::roblox_pids().into_iter().collect();
        let mut pending: HashMap<u32, u32> = HashMap::new();
        while WATCHING.load(Acquire) && WATCH_GEN.load(Acquire) == me {
            sleep_ms(1000);
            let now: HashSet<u32> = proc::roblox().into_iter().map(|p| p.0).collect();
            for pid in now.difference(&last) {
                pending.insert(*pid, 20);
            }
            pending.retain(|pid, tries| {
                if !now.contains(pid) || release_singletons(&[*pid]) > 0 {
                    return false;
                }
                *tries -= 1;
                *tries > 0
            });
            last = now;
        }
    });
}

pub fn load_always() {
    if super::util::read_text("multi.dat").is_some_and(|t| t.trim() == "1") {
        ALWAYS.store(true, Release);
        start_watching();
    }
}

pub fn set_always(on: bool) {
    ALWAYS.store(on, Release);
    super::util::save("multi.dat", if on { "1" } else { "0" });
    if on {
        start_watching();
    }
    touch();
}

pub fn stop_watching() {
    WATCHING.store(false, Release);
    touch();
}

pub fn kill_all() {
    if dry() {
        log("[v] (test) Kill All");
        return;
    }
    close_all();
}

pub fn close_all() {
    let _work = WORK.lock().unwrap();
    QUIET_UNTIL.store(mono() + 4000, Relaxed);
    let pids = proc::roblox_pids();
    if pids.is_empty() {
        log("[i] No Roblox instances running.");
        return;
    }
    let n = proc::kill(&pids);
    QUIET_UNTIL.store(mono() + 2500, Relaxed);
    proc::roblox_now();
    log(format!("[v] Closed {n} of {} Roblox instance(s).", pids.len()));
}

pub fn prune() {
    let procs = proc::roblox();
    let mut t = TRACK.lock().unwrap();
    let before = t.pids.clone();
    t.lines.retain(|p, _| procs.iter().any(|x| x.0 == *p));
    if procs.is_empty() {
        t.pids.clear();
    } else if !t.trackers.is_empty() || !t.pids.is_empty() {
        let Tracked { pids, trackers, at, lines } = &mut *t;
        settle(pids, trackers, at, lines, &procs, proc::command_line);
    }
    let changed = t.pids != before;
    drop(t);
    if changed {
        touch();
    }
}

fn settle(
    pids: &mut HashMap<i64, u32>,
    trackers: &HashMap<i64, String>,
    at: &HashMap<i64, Instant>,
    lines: &mut HashMap<u32, String>,
    procs: &[(u32, u32)],
    read: impl Fn(u32) -> String,
) {
    let parent: HashMap<u32, u32> = procs.iter().copied().collect();
    let mut taken: HashSet<u32> = pids.values().copied().filter(|p| parent.contains_key(p)).collect();
    pids.retain(|_, pid| {
        if parent.contains_key(pid) {
            return true;
        }
        for (p, _) in procs {
            if taken.contains(p) {
                continue;
            }
            let mut up = parent[p];
            for _ in 0..3 {
                if up == 0 {
                    break;
                }
                if up == *pid {
                    taken.insert(*p);
                    *pid = *p;
                    return true;
                }
                up = parent.get(&up).copied().unwrap_or(0);
            }
        }
        false
    });
    let missing: Vec<i64> = trackers.keys().copied().filter(|u| !pids.contains_key(u)).collect();
    if missing.is_empty() {
        return;
    }
    let mut free: Vec<(u32, String)> = Vec::new();
    for (p, _) in procs.iter().filter(|p| !taken.contains(&p.0)) {
        if !lines.contains_key(p) {
            let l = read(*p);
            if !l.is_empty() {
                lines.insert(*p, l);
            }
        }
        free.push((*p, lines.get(p).cloned().unwrap_or_default()));
    }
    for u in &missing {
        if let Some(i) = free.iter().position(|(_, l)| !trackers[u].is_empty() && l.contains(&trackers[u])) {
            pids.insert(*u, free.swap_remove(i).0);
        }
    }
    let recent: Vec<i64> = at.iter().filter(|(u, t)| !pids.contains_key(u) && t.elapsed() < Duration::from_secs(180)).map(|(u, _)| *u).collect();
    free.retain(|(_, l)| !l.contains("--launch-to-tray"));
    if let ([u], [(p, _)]) = (recent.as_slice(), free.as_slice()) {
        pids.insert(*u, *p);
    }
}

fn assign(user: i64, before: HashSet<u32>) {
    for _ in 0..24 {
        let now = proc::roblox_pids();
        let (tracker, owned): (String, HashSet<u32>) = {
            let t = TRACK.lock().unwrap();
            (t.trackers.get(&user).cloned().unwrap_or_default(), t.pids.iter().filter(|(u, _)| **u != user).map(|(_, p)| *p).collect())
        };
        for p in now {
            if before.contains(&p) || owned.contains(&p) {
                continue;
            }
            let line = if tracker.is_empty() { String::new() } else { proc::command_line(p) };
            if !line.is_empty() && !line.contains(&tracker) {
                continue;
            }
            TRACK.lock().unwrap().pids.entry(user).or_insert(p);
            touch();
            return;
        }
        sleep_ms(250);
    }
}

pub fn player_exe() -> Option<PathBuf> {
    extras::prepare_installs();
    if let Some(e) = builds::active_exe() {
        return Some(e);
    }
    let mut roots: Vec<PathBuf> = roblox_local().map(|p| p.join("Versions")).into_iter().collect();
    for v in ["ProgramFiles(x86)", "ProgramFiles"] {
        roots.extend(env_path(v).map(|p| p.join("Roblox\\Versions")));
    }
    roots
        .iter()
        .flat_map(|r| subdirs(r))
        .map(|d| d.join(proc::ROBLOX))
        .filter_map(|e| Some((std::fs::metadata(&e).ok()?.modified().ok()?, e)))
        .max_by_key(|x| x.0)
        .map(|x| x.1)
}

fn open_uri(uri: &str) -> bool {
    let u = wide(uri);
    unsafe { ShellExecuteW(None, w!("open"), pcw(&u), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL).0 as isize > 32 }
}

fn wait_for_more_than(count: usize, ms: u64) -> bool {
    let end = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < end {
        if proc::roblox_pids().len() > count {
            return true;
        }
        sleep_ms(250);
    }
    false
}

fn scrub_after(name: &str) {
    let name = name.to_string();
    bg(move || {
        for wait in [0, 3, 12] {
            std::thread::sleep(Duration::from_secs(wait));
            scrub_cookie_file(&format!("after launching {name}"), false);
        }
    });
}

#[derive(Clone, Default, Debug)]
pub struct Target {
    pub place: i64,
    pub game: String,
    pub code: String,
}

pub fn launcher_url(t: &Target, tracker: &str) -> String {
    let base = "https://assetgame.roblox.com/game/PlaceLauncher.ashx?request=";
    let place = t.place;
    if !t.code.is_empty() {
        format!("{base}RequestPrivateGame&browserTrackerId={tracker}&placeId={place}&linkCode={}&accessCode=&isPlayTogetherGame=false", url_encode(&t.code))
    } else if !t.game.is_empty() {
        format!("{base}RequestGameJob&browserTrackerId={tracker}&placeId={place}&gameId={}&isPlayTogetherGame=false", url_encode(&t.game))
    } else {
        format!("{base}RequestGame&browserTrackerId={tracker}&placeId={place}&isPlayTogetherGame=false")
    }
}

pub fn launch_uri(ticket: &str, time: i64, url: Option<&str>, tracker: &str) -> String {
    let mode = if url.is_some() { "play" } else { "app" };
    let l = client::locale();
    let place = url.map(|u| format!("+placelauncherurl:{}", url_encode(u))).unwrap_or_default();
    format!("roblox-player:1+launchmode:{mode}+gameinfo:{ticket}+launchtime:{time}{place}+browsertrackerid:{tracker}+robloxLocale:{l}+gameLocale:{l}+channel:{}+LaunchExp:InApp", client::uri_channel())
}

fn new_tracker() -> String {
    format!("{}{}", random_range(100000, 999999), random_range(100000, 999999))
}

fn direct(ticket: &str, url: Option<&str>) -> bool {
    let Some(exe) = player_exe() else {
        log("[!] Could not find a Roblox client. Install Roblox or download a build first.");
        return false;
    };
    let tail = url.map(|u| format!(" -j \"{u}\"")).unwrap_or_default();
    match proc::spawn(&format!("\"{}\" --app -t {ticket}{tail}{}", exe.display(), client::direct_args()), exe.parent(), false) {
        Ok(_) => true,
        Err(e) => {
            log(format!("[!] Direct Roblox launch failed: {e}"));
            false
        }
    }
}

fn start(ticket: &str, url: Option<&str>, tracker: &str, count: usize) -> bool {
    if builds::active_exe().is_some() {
        return direct(ticket, url);
    }
    extras::prepare_installs();
    (open_uri(&launch_uri(ticket, now_ms(), url, tracker)) && wait_for_more_than(count, 5000)) || direct(ticket, url)
}

fn launch_one(user: i64, t: &Target) {
    let Some(a) = accounts::get(user) else { return };
    if t.place <= 0 {
        log("[!] Enter a valid Place ID to launch into.");
        return;
    }
    if dry() {
        log(format!("[v] (test) {} -> {t:?}", a.username));
        return;
    }
    if client::swapping() {
        return;
    }
    scrub_cookie_file("before launch", false);
    extras::apply_fps(user);
    client::before_launch(user, &a.cookie);
    let Some(ticket) = roblox::auth_ticket(&a.cookie) else {
        log("[!] Failed to get an auth ticket - the saved cookie may have expired. Re-add the account.");
        scrub_cookie_file("after failed launch", false);
        return;
    };
    let tracker = new_tracker();
    let url = launcher_url(t, &tracker);
    let open = proc::roblox_pids();
    if WATCHING.load(Acquire) && !open.is_empty() {
        release_singletons(&open);
    }
    {
        let mut k = TRACK.lock().unwrap();
        k.trackers.insert(user, tracker.clone());
        k.at.insert(user, Instant::now());
        k.pids.remove(&user);
    }
    if !start(&ticket, Some(&url), &tracker, open.len()) {
        scrub_cookie_file("after failed launch", false);
        return;
    }
    let before: HashSet<u32> = open.into_iter().collect();
    bg(move || assign(user, before));
    if !t.game.is_empty() {
        places::set_last(t.place, &t.game);
    }
    discord::set_game(t.place);
    playtime::on_launched(user, t.clone());
    let how = if !t.code.is_empty() { " (private server)." } else if !t.game.is_empty() { " (chosen server)." } else { "." };
    log(format!("[v] Launched {} into {}{how}", a.username, t.place));
    scrub_after(&a.username);
}

pub fn launch_all(ids: Vec<i64>, t: Target) {
    bg(move || {
        for (i, id) in ids.iter().enumerate() {
            if i > 0 {
                sleep_ms(300);
            }
            launch_one(*id, &t);
        }
    });
}

pub fn launch_selected(ids: &[i64]) {
    let ids = accounts::ordered(ids);
    let private = places::ACTIVE.lock().unwrap().clone();
    let place = private.as_ref().map(|p| p.place).unwrap_or_else(|| places::CURRENT.load(Relaxed));
    if place <= 0 {
        log("[!] Set a Place ID first, then launch.");
    } else if ids.is_empty() {
        log("[!] Select at least one account to launch.");
    } else {
        bg(move || {
            let mut t = Target { place, ..Default::default() };
            match private {
                Some(p) => t.code = p.code,
                None if places::BEST.load(Relaxed) => t.game = roblox::best_server(place),
                None => {}
            }
            launch_all(ids, t);
        });
    }
}

pub fn valid_game(id: &str) -> bool {
    id.len() == 36 && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
}

pub fn join_server(ids: &[i64], place: i64, game: &str) {
    let ids = accounts::ordered_or_first(ids);
    if place <= 0 || !valid_game(game) {
        log("[!] Join Server needs a Place ID and a valid server ID.");
    } else if ids.is_empty() {
        log("[!] Select at least one account to join with.");
    } else {
        log(format!("[+] Joining server {}... in place {place} with {}.", &game[..8], plural(ids.len(), "account")));
        launch_all(ids, Target { place, game: game.into(), code: String::new() });
    }
}

pub fn rejoin_last(ids: &[i64]) {
    let last = places::LAST.lock().unwrap().clone();
    let ids = accounts::ordered_or_first(ids);
    match last {
        Some((place, game)) if place > 0 && !game.is_empty() => {
            if ids.is_empty() {
                log("[!] Select at least one account to rejoin.");
            } else {
                launch_all(ids, Target { place, game, code: String::new() });
            }
        }
        _ => log("[!] No last server to rejoin yet - launch into a chosen server first."),
    }
}

pub fn open_client(ids: &[i64]) {
    let ids = accounts::ordered_or_first(ids);
    if dry() {
        log(format!("[v] (test) client for {ids:?}"));
        return;
    }
    bg(move || {
        if client::swapping() {
            return;
        }
        if ids.is_empty() {
            let ok = player_exe().is_some_and(|e| proc::spawn(&format!("\"{}\" --app", e.display()), e.parent(), false).is_ok());
            if ok || open_uri("roblox-player:1+launchmode:app") {
                log("[v] Opened the Roblox client.");
            } else {
                log("[!] Could not find a Roblox client. Install Roblox or download a build first.");
            }
        }
        for (i, id) in ids.iter().enumerate() {
            if i > 0 {
                sleep_ms(300);
            }
            let Some(a) = accounts::get(*id) else { continue };
            scrub_cookie_file("before client launch", false);
            extras::apply_fps(*id);
            client::before_launch(*id, &a.cookie);
            let Some(ticket) = roblox::auth_ticket(&a.cookie) else {
                log(format!("[!] Could not sign {} in - the saved cookie may have expired. Re-add the account.", a.username));
                continue;
            };
            let open = proc::roblox_pids();
            if WATCHING.load(Acquire) && !open.is_empty() {
                release_singletons(&open);
            }
            if start(&ticket, None, &new_tracker(), open.len()) {
                log(format!("[v] Opened the Roblox client signed in as {}.", a.username));
                scrub_after(&a.username);
            } else {
                log(format!("[!] Could not open the Roblox client for {}.", a.username));
                scrub_cookie_file("after failed client launch", false);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(pids: &[(i64, u32)], trackers: &[(i64, &str)], procs: &[(u32, u32)], lines: &[(u32, &str)]) -> HashMap<i64, u32> {
        let mut p: HashMap<i64, u32> = pids.iter().copied().collect();
        let t = trackers.iter().map(|(u, s)| (*u, s.to_string())).collect::<HashMap<_, _>>();
        let at = trackers.iter().map(|(u, _)| (*u, Instant::now())).collect();
        let l: HashMap<u32, String> = lines.iter().map(|(p, s)| (*p, s.to_string())).collect();
        settle(&mut p, &t, &at, &mut HashMap::new(), procs, |pid| l.get(&pid).cloned().unwrap_or_default());
        p
    }

    #[test]
    fn tracks_clients() {
        assert_eq!(run(&[], &[(1, "111"), (2, "222")], &[(10, 0), (20, 0)], &[(10, "x 222"), (20, "x 111")]), HashMap::from([(1, 20), (2, 10)]));
        assert_eq!(run(&[(1, 10)], &[(1, "111")], &[(30, 20), (20, 10)], &[])[&1] / 10 >= 2, true);
        assert_eq!(run(&[], &[(1, "111")], &[(10, 0)], &[(10, "plain")]), HashMap::from([(1, 10)]));
        assert!(run(&[], &[(1, "111")], &[(10, 0)], &[(10, "--launch-to-tray")]).is_empty());
        assert!(run(&[], &[(1, "111")], &[(10, 0), (11, 0)], &[(10, "a"), (11, "b")]).is_empty());
    }

    #[test]
    fn links_match_the_old_tool() {
        let t = Target { place: 5, game: "g-1".into(), code: String::new() };
        assert_eq!(launcher_url(&t, "77"), "https://assetgame.roblox.com/game/PlaceLauncher.ashx?request=RequestGameJob&browserTrackerId=77&placeId=5&gameId=g-1&isPlayTogetherGame=false");
        let t = Target { place: 5, game: "g".into(), code: "a/b".into() };
        assert_eq!(launcher_url(&t, "77"), "https://assetgame.roblox.com/game/PlaceLauncher.ashx?request=RequestPrivateGame&browserTrackerId=77&placeId=5&linkCode=a%2Fb&accessCode=&isPlayTogetherGame=false");
        assert_eq!(launch_uri("T", 9, Some("https://a/b"), "77"), "roblox-player:1+launchmode:play+gameinfo:T+launchtime:9+placelauncherurl:https%3A%2F%2Fa%2Fb+browsertrackerid:77+robloxLocale:en_us+gameLocale:en_us+channel:+LaunchExp:InApp");
        assert_eq!(launch_uri("T", 9, None, "77"), "roblox-player:1+launchmode:app+gameinfo:T+launchtime:9+browsertrackerid:77+robloxLocale:en_us+gameLocale:en_us+channel:+LaunchExp:InApp");
        assert!(valid_game("01234567-89ab-cdef-0123-456789abcdef") && !valid_game("01234567-89ab-cdef-0123-456789abcdeg"));
        assert_eq!(parse_handles("  1A4: Event  \\Sessions\\1\\BaseNamedObjects\\ROBLOX_singletonEvent\n 2: Mutant ROBLOX_singletonEvent"), ["1A4"]);
    }
}
