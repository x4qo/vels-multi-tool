use super::theme::font_names;
use crate::engine::{http, util};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

fn dir() -> PathBuf {
    util::data("ui_fonts")
}

fn slug(n: &str) -> String {
    n.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect()
}

pub fn urls(css: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for block in css.split("@font-face").skip(1) {
        let fam = block.split("font-family:").nth(1).and_then(|s| s.split(['\'', '"']).nth(1)).unwrap_or("");
        let url = block.split("url(").nth(1).and_then(|s| s.split(')').next()).unwrap_or("").trim_matches(['\'', '"']);
        if url.starts_with("https://fonts.gstatic.com/") && !fam.is_empty() {
            out.push((fam.into(), url.into()));
        }
    }
    out
}

fn css(query: &str) -> Vec<(String, String)> {
    let r = http::request("GET", "fonts.googleapis.com", &format!("/css?{query}"), "", &[("User-Agent", "Mozilla/4.0")], "");
    urls(&String::from_utf8_lossy(&r.body))
}

fn real(d: &[u8]) -> bool {
    d.len() > 200 && (d.starts_with(&[0, 1, 0, 0]) || d.starts_with(b"OTTO") || d.starts_with(b"true"))
}

pub fn cached(name: &str) -> Vec<Vec<u8>> {
    let s = slug(name);
    (0..4).filter_map(|i| std::fs::read(dir().join(format!("{s}-{i}.ttf"))).ok()).filter(|d| real(d)).collect()
}

pub fn fetch(name: &str) -> bool {
    let list = css(&format!("family={}:400,500,600,700", util::url_encode(name)));
    let files: Vec<Vec<u8>> = list.iter().take(4).map(|(_, u)| http::download(u)).collect();
    if files.is_empty() || files.iter().any(|f| !real(f)) {
        return false;
    }
    let _ = std::fs::create_dir_all(dir());
    files.iter().enumerate().all(|(i, f)| util::write_safe(&dir().join(format!("{}-{i}.ttf", slug(name))), f))
}

pub fn preview(i: usize) -> Option<Vec<u8>> {
    let n = font_names()[i];
    std::fs::read(dir().join(format!("{}-p.ttf", slug(n)))).ok().filter(|d| real(d))
}

pub fn fetch_previews() {
    static BUSY: AtomicBool = AtomicBool::new(false);
    let names = font_names();
    if (0..names.len()).all(|i| names[i] == "Inter" || preview(i).is_some()) || BUSY.swap(true, Ordering::AcqRel) {
        return;
    }
    util::bg(move || {
        let _ = std::fs::create_dir_all(dir());
        for n in names.iter().filter(|n| **n != "Inter") {
            let p = dir().join(format!("{}-p.ttf", slug(n)));
            if p.exists() {
                continue;
            }
            let q = format!("family={}&text={}", util::url_encode(n), util::url_encode(n));
            if let Some((_, u)) = css(&q).first() {
                let d = http::download(u);
                if real(&d) {
                    util::write_safe(&p, &d);
                }
            }
        }
        BUSY.store(false, Ordering::Release);
        util::touch();
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_font_lists() {
        let c = "@font-face {\n font-family: 'DM Sans';\n src: url(https://fonts.gstatic.com/s/a.ttf) format('truetype');\n}\n@font-face { font-family: 'X'; src: url(http://evil/x.ttf); }";
        assert_eq!(super::urls(c), vec![("DM Sans".to_string(), "https://fonts.gstatic.com/s/a.ttf".to_string())]);
    }
}
