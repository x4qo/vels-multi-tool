use super::http;
use super::util::*;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use windows::Win32::Security::Cryptography::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stage {
    Idle,
    Checking,
    Current,
    Available,
    Downloading,
    Ready,
    Error,
}

#[derive(Clone)]
pub struct State {
    pub stage: Stage,
    pub text: String,
    pub progress: f32,
    pub prompt: bool,
    sha: String,
    file: &'static str,
}

pub static STATE: Mutex<State> = Mutex::new(State { stage: Stage::Idle, text: String::new(), progress: 0.0, prompt: false, sha: String::new(), file: EXE });
pub static NOTIFY: AtomicBool = AtomicBool::new(true);
pub static AUTO: AtomicBool = AtomicBool::new(false);
const EXE: &str = "Velstrap.exe";
const OLD_EXE: &str = "VelsMultiTool.exe";
static MARK: &[u8] = b"VelsMultiTool native build";
const ACCEPT: [(&str, &str); 1] = [("Accept", "application/vnd.github+json")];

pub fn load() {
    let v: Vec<i32> = read_text("update.dat").unwrap_or_default().split_whitespace().map_while(|w| w.parse().ok()).collect();
    if let [n, a, ..] = v.as_slice() {
        NOTIFY.store(*n != 0, Relaxed);
        AUTO.store(*a != 0, Relaxed);
    }
}

pub fn set(notify: bool, auto: bool) {
    NOTIFY.store(notify, Relaxed);
    AUTO.store(auto, Relaxed);
    save("update.dat", format!("{} {}", notify as u8, auto as u8));
    touch();
}

fn put(stage: Stage, text: impl Into<String>, progress: f32) {
    let mut s = STATE.lock().unwrap();
    (s.stage, s.text, s.progress) = (stage, text.into(), progress);
    drop(s);
    touch();
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn blob_sha(data: &[u8]) -> String {
    let mut all = format!("blob {}\0", data.len()).into_bytes();
    all.extend_from_slice(data);
    let mut out = [0u8; 20];
    unsafe {
        let _ = BCryptHash(BCRYPT_SHA1_ALG_HANDLE, None, &all, &mut out);
    }
    hex(&out)
}

fn has_mark(data: &[u8]) -> bool {
    let mark = std::hint::black_box(MARK);
    data.windows(mark.len()).any(|w| w == mark)
}

pub fn iso_time(s: &str) -> Option<i64> {
    let n = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let (y, m, d) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    let (h, mi, se) = (n(11, 13)?, n(14, 16)?, n(17, 19)?);
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let days = era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468;
    Some(days * 86400 + h * 3600 + mi * 60 + se)
}

fn published_exe(v: &serde_json::Value) -> Option<(&'static str, String)> {
    let list = v.as_array()?;
    [EXE, OLD_EXE].into_iter().find_map(|n| {
        let sha = list.iter().find(|f| f["name"] == n)?["sha"].as_str().filter(|s| s.len() == 40)?;
        Some((n, sha.to_string()))
    })
}

pub fn check() {
    {
        let mut s = STATE.lock().unwrap();
        if matches!(s.stage, Stage::Checking | Stage::Downloading | Stage::Ready) {
            return;
        }
        (s.stage, s.text) = (Stage::Checking, String::new());
    }
    touch();
    let r = http::request("GET", "api.github.com", "/repos/x4qo/vels-multi-tool/contents?ref=main", "", &ACCEPT, "");
    let Some(v) = r.json() else {
        let why = match r.status {
            403 | 429 => "GitHub is rate-limiting this network. Try again in a few minutes.".to_string(),
            0 => "Could not reach GitHub.".into(),
            n => format!("Could not reach GitHub (status {n})."),
        };
        return put(Stage::Error, why, 0.0);
    };
    let Some((file, remote)) = published_exe(&v) else {
        return put(Stage::Error, "GitHub did not list a prebuilt Velstrap.exe.", 0.0);
    };
    let Ok(me) = std::fs::read(self_exe()) else { return put(Stage::Error, "Could not read this exe to compare it.", 0.0) };
    let mine = blob_sha(&me);
    drop(me);
    {
        let mut s = STATE.lock().unwrap();
        (s.sha, s.file) = (remote.clone(), file);
    }
    if remote == mine {
        return put(Stage::Current, format!("You're on the latest build ({}).", &mine[..7]), 0.0);
    }
    let published = http::request("GET", "api.github.com", &format!("/repos/x4qo/vels-multi-tool/commits?path={file}&per_page=1"), "", &ACCEPT, "")
        .json()
        .and_then(|v| v[0]["commit"]["committer"]["date"].as_str().and_then(iso_time))
        .unwrap_or(0);
    let built: i64 = env!("VELS_BUILD_TIME").parse().unwrap_or(0);
    if published > 0 && built > published {
        put(Stage::Current, format!("This build is newer than the one on GitHub ({}).", &remote[..7]), 0.0);
    } else {
        put(Stage::Available, format!("A different build is on GitHub ({}). You have {}.", &remote[..7], &mine[..7]), 0.0);
    }
}

pub fn install() -> bool {
    let (want, file) = {
        let mut s = STATE.lock().unwrap();
        if s.stage != Stage::Available || s.sha.is_empty() {
            return false;
        }
        (s.stage, s.text, s.progress, s.prompt) = (Stage::Downloading, String::new(), 0.0, false);
        (s.sha.clone(), s.file)
    };
    touch();
    let me = self_exe();
    let (fresh, old) = (with_suffix(&me, ".update"), with_suffix(&me, ".old"));
    let got = http::download_file(&format!("https://raw.githubusercontent.com/x4qo/vels-multi-tool/main/{file}"), &fresh, |p| {
        let mut s = STATE.lock().unwrap();
        let step = (s.progress * 100.0) as i32 != (p * 100.0) as i32;
        s.progress = p;
        drop(s);
        if step {
            touch();
        }
    });
    match if got { swap(&me, &fresh, &old, &want) } else { Err("The download failed. Check your connection and try again.") } {
        Ok(()) => {
            put(Stage::Ready, "Update installed. Restarting…", 1.0);
            log(format!("[v] Update {} installed.", &want[..7]));
            true
        }
        Err(e) => {
            let _ = std::fs::remove_file(&fresh);
            put(Stage::Error, e, 0.0);
            false
        }
    }
}

fn swap(me: &Path, fresh: &Path, old: &Path, want: &str) -> Result<(), &'static str> {
    let bytes = std::fs::read(fresh).map_err(|_| "The download could not be read. Try again.")?;
    if blob_sha(&bytes) != want {
        return Err("The download did not match the build on GitHub, so it was discarded. Check again.");
    }
    if !has_mark(&bytes) {
        return Err("The build on GitHub is the older version of this tool, so it was not installed.");
    }
    std::fs::rename(me, old).map_err(|_| "Could not replace the exe (is its folder write-protected?).")?;
    if std::fs::rename(fresh, me).is_err() {
        let _ = std::fs::rename(old, me);
        return Err("Could not put the new exe in place. Nothing was changed.");
    }
    Ok(())
}

pub fn startup_check() {
    if !NOTIFY.load(Relaxed) && !AUTO.load(Relaxed) {
        return;
    }
    check();
    let mut s = STATE.lock().unwrap();
    match s.stage {
        Stage::Available => s.prompt = true,
        Stage::Error => (s.stage, s.text) = (Stage::Idle, String::new()),
        _ => {}
    }
    drop(s);
    touch();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_like_git() {
        assert_eq!(blob_sha(b"hello\n"), "ce013625030ba8dba906f756967f9e9ca394464a");
        assert_eq!(iso_time("2026-12-25T01:02:03Z"), Some(1798160523));
        assert_eq!(iso_time("1970-01-01T00:00:00Z"), Some(0));
        assert!(iso_time("nope").is_none());
    }

    #[test]
    fn prefers_the_new_name() {
        let (a, b) = ("a".repeat(40), "b".repeat(40));
        let old = serde_json::json!([{ "name": OLD_EXE, "sha": a }]);
        let both = serde_json::json!([{ "name": OLD_EXE, "sha": a }, { "name": EXE, "sha": b }]);
        assert_eq!(published_exe(&old), Some((OLD_EXE, a)));
        assert_eq!(published_exe(&both), Some((EXE, b)));
        assert_eq!(published_exe(&serde_json::json!([])), None);
    }

    #[test]
    fn old_copies_accept_this_build() {
        assert_eq!(MARK, b"VelsMultiTool native build");
    }

    #[test]
    fn swaps_only_the_right_file() {
        let d = std::env::temp_dir().join(format!("velstest_upd_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (me, fresh, old) = (d.join("a.exe"), d.join("a.exe.update"), d.join("a.exe.old"));
        std::fs::write(&me, "old").unwrap();
        std::fs::write(&fresh, "plain").unwrap();
        assert!(swap(&me, &fresh, &old, "bad").is_err() && swap(&me, &fresh, &old, &blob_sha(b"plain")).is_err());
        assert_eq!(std::fs::read(&me).unwrap(), b"old");
        std::fs::write(&fresh, MARK).unwrap();
        assert!(swap(&me, &fresh, &old, &blob_sha(MARK)).is_ok());
        assert_eq!(std::fs::read(&me).unwrap(), MARK);
        std::fs::remove_dir_all(d).unwrap();
    }
}
