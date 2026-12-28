use super::util::*;
use super::{accounts, builds, http, launch, proc};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::*};
use std::sync::{LazyLock, Mutex};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::*;

pub const LANGUAGES: [(&str, &str); 18] = [
    ("en_us", "English"),
    ("ar_001", "العربية"),
    ("zh_cn", "中文(简体)"),
    ("zh_tw", "中文(繁體)"),
    ("nl_nl", "Nederlands"),
    ("fr_fr", "Français"),
    ("de_de", "Deutsch"),
    ("hi_in", "हिन्दी"),
    ("id_id", "Bahasa Indonesia"),
    ("it_it", "Italiano"),
    ("ja_jp", "日本語"),
    ("ko_kr", "한국어"),
    ("pl_pl", "Polski"),
    ("pt_br", "Português (Brasil)"),
    ("es_es", "Español"),
    ("th_th", "ภาษาไทย"),
    ("tr_tr", "Türkçe"),
    ("vi_vn", "Tiếng Việt"),
];

const FILE: &str = "robloxclient.dat";
const CHANNEL_KEY: &str = "Software\\ROBLOX Corporation\\Environments\\RobloxPlayer\\Channel";
const CHANNEL_VALUE: &str = "www.roblox.com";
const PROTOCOLS: [&str; 2] = ["roblox-player", "roblox"];

#[derive(Clone, Default, PartialEq, Debug)]
pub enum Channel {
    #[default]
    Auto,
    Production,
    Custom(String),
}

#[derive(Clone, Default)]
pub struct Prefs {
    pub channel: Channel,
    pub lang: String,
}

pub static PREFS: LazyLock<Mutex<Prefs>> = LazyLock::new(Default::default);
static SWAPPING: AtomicBool = AtomicBool::new(false);
static TOLD: LazyLock<Mutex<HashSet<(i64, String)>>> = LazyLock::new(Default::default);

pub fn valid_channel(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

pub fn language_name(code: &str) -> Option<&'static str> {
    LANGUAGES.iter().find(|l| l.0 == code).map(|l| l.1)
}

fn parse(text: &str) -> Prefs {
    let mut p = Prefs::default();
    for (k, v) in text.lines().filter_map(|l| l.trim().split_once('=')) {
        match k {
            "channel" if v == "production" => p.channel = Channel::Production,
            "custom" if valid_channel(v) => p.channel = Channel::Custom(v.into()),
            "language" if language_name(v).is_some() => p.lang = v.into(),
            _ => {}
        }
    }
    p
}

fn text(p: &Prefs) -> String {
    let c = match &p.channel {
        Channel::Production => "channel=production\n".into(),
        Channel::Custom(c) if !c.is_empty() => format!("custom={c}\n"),
        _ => String::new(),
    };
    format!("{c}language={}\n", p.lang)
}

pub fn load() {
    *PREFS.lock().unwrap() = parse(&read_text(FILE).unwrap_or_default());
}

fn store() {
    save(FILE, text(&PREFS.lock().unwrap()));
    touch();
}

pub fn set_channel(c: Channel) {
    let name = if let Channel::Custom(n) = &c { n.clone() } else { String::new() };
    PREFS.lock().unwrap().channel = if name.is_empty() { c } else { Channel::Custom(String::new()) };
    store();
    if name.is_empty() {
        apply_channel();
        return;
    }
    bg(move || match latest(&name) {
        Ok(hash) => {
            {
                let mut p = PREFS.lock().unwrap();
                if p.channel != Channel::Custom(String::new()) {
                    return;
                }
                p.channel = Channel::Custom(name.clone());
            }
            store();
            apply_channel();
            log(format!("[v] Roblox channel set to {name} ({hash})."));
        }
        Err(e) => log(e),
    });
}

pub fn set_language(code: &str) {
    PREFS.lock().unwrap().lang = code.into();
    store();
    let Some(name) = language_name(code) else {
        log("[i] Roblox's language is no longer changed by the tool.");
        return;
    };
    log(match apply_saved_language() {
        true => format!("[v] Roblox language set to {name}. Accounts switch over as you launch them."),
        false => format!("[i] Roblox language set to {name}. Close Roblox and launch again to see it."),
    });
}

fn forced_channel() -> Option<String> {
    match &PREFS.lock().unwrap().channel {
        Channel::Production => Some(String::new()),
        Channel::Custom(c) if valid_channel(c) => Some(c.clone()),
        _ => None,
    }
}

fn apply_channel() {
    if let Some(c) = forced_channel()
        && !dry()
        && !reg_set(CHANNEL_KEY, CHANNEL_VALUE, &c)
    {
        log("[!] Could not save the Roblox channel.");
    }
}

pub fn uri_channel() -> String {
    forced_channel().unwrap_or_default()
}

pub fn locale() -> String {
    let l = PREFS.lock().unwrap().lang.clone();
    if l.is_empty() { "en_us".into() } else { l }
}

pub fn direct_args() -> String {
    let l = PREFS.lock().unwrap().lang.clone();
    if l.is_empty() { l } else { format!(" --rloc {l} --gloc {l}") }
}

fn with_language(json: &str, code: &str) -> Option<String> {
    let mut out = json.to_string();
    for key in ["RobloxLocaleId", "GameLocaleId"] {
        let mark = format!("\"{key}\":\"");
        if let Some(at) = out.find(&mark) {
            let from = at + mark.len();
            let end = from + out[from..].find('"')?;
            out.replace_range(from..end, code);
        }
    }
    (out != json).then_some(out)
}

fn apply_saved_language() -> bool {
    let code = PREFS.lock().unwrap().lang.clone();
    if code.is_empty() || dry() {
        return false;
    }
    if !proc::roblox_pids().is_empty() {
        return false;
    }
    let Some(path) = launch::roblox_local().map(|p| p.join("LocalStorage\\appStorage.json")) else { return false };
    let Ok(old) = std::fs::read_to_string(&path) else { return true };
    with_language(&old, &code).is_none_or(|new| write_safe(&path, new.as_bytes()))
}

pub fn before_launch(user: i64, cookie: &str) {
    apply_channel();
    let code = PREFS.lock().unwrap().lang.clone();
    if code.is_empty() {
        return;
    }
    apply_saved_language();
    if TOLD.lock().unwrap().contains(&(user, code.clone())) {
        return;
    }
    let r = http::post_json("locale.roblox.com", "/v1/locales/set-user-supported-locale", cookie, &[], &format!("{{\"supportedLocaleCode\":\"{code}\"}}"));
    if r.good() {
        TOLD.lock().unwrap().insert((user, code));
    } else {
        log(format!("[!] Roblox did not accept the language change for this account (status {}).", r.status));
    }
}

pub fn swapping() -> bool {
    let v = SWAPPING.load(Acquire);
    if v {
        log("[!] Roblox is being reinstalled. Try again in a moment.");
    }
    v
}

fn latest(channel: &str) -> Result<String, String> {
    let host = "clientsettingscdn.roblox.com";
    let base = "/v2/client-version/WindowsPlayer";
    let hash = |r: &http::Response| r.json().and_then(|v| v["clientVersionUpload"].as_str().map(str::to_string)).filter(|h| builds::valid_hash(h));
    if channel.is_empty() || channel.eq_ignore_ascii_case("live") {
        return hash(&http::get(host, base)).ok_or_else(|| "[!] Could not ask Roblox for its latest version. Check your connection.".into());
    }
    let path = format!("{base}/channel/{channel}");
    hash(&http::get(host, &path))
        .or_else(|| accounts::cookies().iter().take(25).find_map(|c| hash(&http::get_as("clientsettings.roblox.com", &path, c))))
        .ok_or_else(|| format!("[!] Roblox does not let any of your accounts use the channel \"{channel}\". Nothing was changed."))
}

pub fn reinstall() {
    if !builds::claim() {
        return;
    }
    bg(|| {
        let r = run();
        builds::release();
        log(match r {
            Ok(h) => format!("[v] Roblox reinstalled ({h})."),
            Err(e) => e,
        });
    });
}

fn run() -> Result<String, String> {
    if dry() {
        return Err("[v] (test) Roblox would be reinstalled now.".into());
    }
    builds::status("Checking the latest version...", 0.02);
    let channel = forced_channel().unwrap_or_else(|| reg_get(CHANNEL_KEY, CHANNEL_VALUE).filter(|c| valid_channel(c)).unwrap_or_default());
    let hash = latest(&channel)?;
    let root = launch::roblox_local().map(|p| p.join("Versions")).ok_or("[!] Could not find your Roblox folder.")?;
    let mut bases = vec![format!("https://setup.rbxcdn.com/{hash}-"), format!("https://setup.rbxcdn.com/channel/common/{hash}-")];
    if !channel.is_empty() {
        bases.push(format!("https://setup.rbxcdn.com/channel/{}/{hash}-", channel.to_lowercase()));
    }
    let r = replace(&root, &hash, &bases, || {
        SWAPPING.store(true, Release);
        launch::close_all();
    });
    let exe = r.and_then(|exe| if register(&exe, &hash) { Ok(exe) } else { Err("[!] Roblox was reinstalled, but Windows would not link it to the Play button.".into()) });
    SWAPPING.store(false, Release);
    exe?;
    apply_channel();
    super::extras::prepare_installs();
    Ok(hash)
}

fn rename(a: &Path, b: &Path) -> bool {
    (0..20).any(|i| {
        if i > 0 {
            sleep_ms(300);
        }
        std::fs::rename(a, b).is_ok()
    })
}

fn replace(root: &Path, hash: &str, bases: &[String], close: impl FnOnce()) -> Result<PathBuf, String> {
    let (fresh, old, dir) = (root.join("vels-new"), root.join("vels-old"), root.join(hash));
    if old.exists() && !dir.exists() {
        rename(&old, &dir);
    }
    for d in [&fresh, &old] {
        if d.exists() && std::fs::remove_dir_all(d).is_err() {
            return Err("[!] Leftover files from an earlier reinstall are in use. Close Roblox and try again.".into());
        }
    }
    let made = builds::unpack(hash, bases, &fresh, true).and_then(|()| {
        let exe = fresh.join(proc::ROBLOX);
        let _ = std::fs::File::options().write(true).open(&exe).and_then(|f| f.set_modified(std::time::SystemTime::now()));
        builds::status("Replacing the old files...", 0.97);
        close();
        let had = dir.symlink_metadata().is_ok();
        if had && !rename(&dir, &old) {
            return Err("[!] The old Roblox files are in use, so nothing was replaced. Close Roblox and try again.".to_string());
        }
        if !rename(&fresh, &dir) {
            if had {
                rename(&old, &dir);
            }
            return Err("[!] Could not put the new files in place. Your old Roblox was kept.".to_string());
        }
        Ok(dir.join(proc::ROBLOX))
    });
    let _ = std::fs::remove_dir_all(&fresh);
    if dir.join(proc::ROBLOX).exists() {
        let _ = std::fs::remove_dir_all(&old);
    }
    made
}

fn register(exe: &Path, hash: &str) -> bool {
    let line = format!("\"{}\" %1", exe.display());
    PROTOCOLS.iter().all(|p| {
        let k = format!("Software\\Classes\\{p}");
        reg_set(&k, "", "URL: Roblox Protocol")
            && reg_set(&k, "URL Protocol", "")
            && reg_set(&format!("{k}\\DefaultIcon"), "", &exe.display().to_string())
            && reg_set(&format!("{k}\\shell\\open\\command"), "", &line)
            && reg_set(&format!("{k}\\shell\\open\\command"), "version", hash)
    })
}

pub fn reg_set(key: &str, name: &str, value: &str) -> bool {
    let (k, n) = (wide(key), wide(name));
    let v: Vec<u8> = wide(value).iter().flat_map(|c| c.to_le_bytes()).collect();
    unsafe {
        let mut h = HKEY::default();
        if RegCreateKeyExW(HKEY_CURRENT_USER, pcw(&k), None, None, REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, None, &mut h, None) != ERROR_SUCCESS {
            return false;
        }
        let ok = RegSetValueExW(h, pcw(&n), None, REG_SZ, Some(&v)) == ERROR_SUCCESS;
        let _ = RegCloseKey(h);
        ok
    }
}

pub fn reg_get(key: &str, name: &str) -> Option<String> {
    let (k, n) = (wide(key), wide(name));
    let mut buf = [0u16; 512];
    let mut size = size_of_val(&buf) as u32;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, pcw(&k), pcw(&n), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut size)) == ERROR_SUCCESS }.then(|| from_wide(&buf))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefs_round_trip() {
        for channel in [Channel::Auto, Channel::Production, Channel::Custom("zFlag-1".into())] {
            let p = Prefs { channel: channel.clone(), lang: "es_es".into() };
            let q = parse(&text(&p));
            assert_eq!((q.channel, q.lang.as_str()), (channel, "es_es"));
        }
        let bad = parse("custom=../x\nlanguage=xx\n");
        assert!(bad.channel == Channel::Auto && bad.lang.is_empty());
    }

    #[test]
    fn only_the_language_changes() {
        let j = r#"{"A":"es_es","RobloxLocaleId":"es_es","B":1.50,"GameLocaleId":"es_es"}"#;
        assert_eq!(with_language(j, "en_us").unwrap(), r#"{"A":"es_es","RobloxLocaleId":"en_us","B":1.50,"GameLocaleId":"en_us"}"#);
        assert!(with_language(r#"{"A":1}"#, "en_us").is_none());
    }

    #[test]
    fn failed_download_keeps_the_old_copy() {
        let root = std::env::temp_dir().join(format!("vels-keep-{}", std::process::id()));
        let dir = root.join("version-aaa");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(proc::ROBLOX), "old").unwrap();
        let mut closed = false;
        assert!(replace(&root, "version-aaa", &["https://setup.rbxcdn.com/version-aaa-".into()], || closed = true).is_err());
        assert!(!closed);
        assert_eq!(std::fs::read_to_string(dir.join(proc::ROBLOX)).unwrap(), "old");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    #[ignore]
    fn real_reinstall_into_a_spare_folder() {
        let root = PathBuf::from(std::env::var("VELS_REINSTALL_DIR").unwrap());
        let hash = latest("").unwrap();
        assert_eq!(latest("live").unwrap(), hash);
        let dir = root.join(&hash);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("broken.txt"), "x").unwrap();
        let exe = replace(&root, &hash, &[format!("https://setup.rbxcdn.com/{hash}-")], || {}).unwrap();
        assert!(exe.exists() && !dir.join("broken.txt").exists());
        assert!(dir.join("RobloxPlayerInstaller.exe").exists());
        assert!(!root.join("vels-new").exists() && !root.join("vels-old").exists());
        println!("{}", exe.display());
    }
}
