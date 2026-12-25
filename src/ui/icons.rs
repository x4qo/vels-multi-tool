pub const TABLE: &[(&str, &str)] = &[
    ("layout", r#"<rect x="3" y="3" width="18" height="18" rx="2"/><path d="M3 12h18M12 3v18"/>"#),
    ("target", r#"<circle cx="12" cy="12" r="8"/><circle cx="12" cy="12" r="3"/><path d="M12 2v4M12 18v4M2 12h4M18 12h4"/>"#),
    ("play", r#"<path d="M6 3.5v17l14-8.5z"/>"#),
    ("monitor", r#"<rect x="2" y="3" width="20" height="14" rx="2"/><path d="M8 21h8M12 17v4"/><path d="m10 7.5 4 2.5-4 2.5z"/>"#),
    ("octagon", r#"<path d="M7.86 2h8.28L22 7.86v8.28L16.14 22H7.86L2 16.14V7.86z"/><path d="m15 9-6 6M9 9l6 6"/>"#),
    ("gamepad", r#"<rect x="2" y="6" width="20" height="12" rx="3"/><path d="M6 12h4M8 10v4M15 13h.01M18 11h.01"/>"#),
    ("external", r#"<path d="M15 3h6v6M10 14 21 3"/><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/>"#),
    ("bookmark", r#"<path d="m19 21-7-4-7 4V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2z"/>"#),
    ("hash", r#"<path d="M4 9h16M4 15h16M10 3 8 21M16 3l-2 18"/>"#),
    ("shield", r#"<path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/><path d="m9 12 2 2 4-4"/>"#),
    ("link", r#"<path d="M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71"/><path d="M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71"/>"#),
    ("userPlus", r#"<path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><path d="M19 8v6M22 11h-6"/>"#),
    ("login", r#"<path d="M15 3h4a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2h-4"/><path d="m10 17 5-5-5-5M15 12H3"/>"#),
    ("clipboard", r#"<rect x="8" y="2" width="8" height="4" rx="1"/><path d="M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2"/>"#),
    ("file", r#"<path d="M14.5 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7.5z"/><path d="M14 2v6h6M8 13h8M8 17h5"/>"#),
    ("download", r#"<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><path d="m7 10 5 5 5-5M12 15V3"/>"#),
    ("history", r#"<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5M12 7v5l4 2"/>"#),
    ("refresh", r#"<path d="M21 12a9 9 0 1 1-2.64-6.36L21 8"/><path d="M21 3v5h-5"/>"#),
    ("search", r#"<circle cx="11" cy="11" r="7.5"/><path d="m21 21-4.3-4.3"/>"#),
    ("star", r#"<path d="M12 2.5l2.94 5.96 6.56.95-4.75 4.63 1.12 6.54L12 17.5l-5.87 3.08 1.12-6.54L2.5 9.41l6.56-.95z"/>"#),
    ("globe", r#"<circle cx="12" cy="12" r="10"/><path d="M2 12h20M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z"/>"#),
    ("trash", r#"<path d="M3 6h18M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2M10 11v6M14 11v6"/>"#),
    ("check", r#"<path d="M20 6 9 17l-5-5"/>"#),
    ("grip", r#"<circle cx="9" cy="5" r="1.2"/><circle cx="9" cy="12" r="1.2"/><circle cx="9" cy="19" r="1.2"/><circle cx="15" cy="5" r="1.2"/><circle cx="15" cy="12" r="1.2"/><circle cx="15" cy="19" r="1.2"/>"#),
    ("more", r#"<circle cx="12" cy="12" r="1.2"/><circle cx="19" cy="12" r="1.2"/><circle cx="5" cy="12" r="1.2"/>"#),
    ("users", r#"<path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2"/><circle cx="9" cy="7" r="4"/><path d="M22 21v-2a4 4 0 0 0-3-3.87M16 3.13a4 4 0 0 1 0 7.75"/>"#),
    ("user", r#"<circle cx="12" cy="8" r="5"/><path d="M20 21a8 8 0 0 0-16 0"/>"#),
    ("activity", r#"<path d="M22 12h-4l-3 9L9 3l-3 9H2"/>"#),
    ("cpu", r#"<rect x="4" y="4" width="16" height="16" rx="2"/><rect x="9" y="9" width="6" height="6"/><path d="M15 2v2M15 20v2M2 15h2M2 9h2M20 15h2M20 9h2M9 2v2M9 20v2"/>"#),
    ("key", r#"<circle cx="7.5" cy="15.5" r="5.5"/><path d="m21 2-9.6 9.6M15.5 7.5l3 3L22 7l-3-3"/>"#),
    ("cookie", r#"<path d="M12 2a10 10 0 1 0 10 10 4 4 0 0 1-5-5 4 4 0 0 1-5-5"/><path d="M8.5 8.5v.01M16 15.5v.01M12 12v.01M11 17v.01M7 14v.01"/>"#),
    ("pencil", r#"<path d="M17 3a2.85 2.85 0 1 1 4 4L7.5 20.5 2 22l1.5-5.5z"/>"#),
    ("top", r#"<path d="M5 3h14M18 13l-6-6-6 6M12 7v14"/>"#),
    ("bottom", r#"<path d="M19 21H5M6 11l6 6 6-6M12 17V3"/>"#),
    ("branch", r#"<path d="M6 3v12"/><circle cx="18" cy="6" r="3"/><circle cx="6" cy="18" r="3"/><path d="M18 9a9 9 0 0 1-9 9"/>"#),
    ("chevron", r#"<path d="m6 9 6 6 6-6"/>"#),
    ("x", r#"<path d="M18 6 6 18M6 6l12 12"/>"#),
    ("minus", r#"<path d="M5 12h14"/>"#),
    ("square", r#"<rect x="4.5" y="4.5" width="15" height="15" rx="2"/>"#),
    ("restore", r#"<rect x="4" y="8" width="12" height="12" rx="2"/><path d="M8 8V6a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-2"/>"#),
    ("plus", r#"<path d="M12 5v14M5 12h14"/>"#),
    ("ok", r#"<circle cx="12" cy="12" r="10"/><path d="m8.5 12 2.5 2.5 4.5-5"/>"#),
    ("alert", r#"<circle cx="12" cy="12" r="10"/><path d="M12 7.5v5M12 16.5h.01"/>"#),
    ("info", r#"<circle cx="12" cy="12" r="10"/><path d="M12 16v-4.5M12 7.5h.01"/>"#),
    ("mouse", r#"<rect x="6" y="3" width="12" height="18" rx="6"/><path d="M12 7v4"/>"#),
    ("dot", r#"<circle cx="12" cy="12" r="1"/>"#),
    ("settings", r#"<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/>"#),
    ("palette", r#"<circle cx="13.5" cy="6.5" r="1.5"/><circle cx="17.5" cy="10.5" r="1.5"/><circle cx="8.5" cy="7.5" r="1.5"/><circle cx="6.5" cy="12.5" r="1.5"/><path d="M12 2a10 10 0 1 0 0 20 2.5 2.5 0 0 0 2.5-2.5c0-.66-.26-1.26-.68-1.7a2.5 2.5 0 0 1 1.8-4.3H18a4 4 0 0 0 4-4 10 10 0 0 0-10-8z"/>"#),
    ("wifi", r#"<path d="M12 20h.01M2 8.82a15 15 0 0 1 20 0M5 12.86a10 10 0 0 1 14 0M8.5 16.43a5 5 0 0 1 7 0"/>"#),
    ("shuffle", r#"<path d="m18 14 4 4-4 4M18 2l4 4-4 4"/><path d="M2 18h1.97a4 4 0 0 0 3.3-1.74l6.46-9.52A4 4 0 0 1 17.03 5H22M2 6h1.97a4 4 0 0 1 3.3 1.74l.52.77M22 18h-4.97a4 4 0 0 1-3.3-1.74l-.52-.77"/>"#),
    ("undo", r#"<path d="M3 7v6h6"/><path d="M21 17a9 9 0 0 0-9-9 9 9 0 0 0-6 2.3L3 13"/>"#),
    ("gauge", r#"<path d="M12 14a2 2 0 0 0 2-2c0-1.1-2-6-2-6s-2 4.9-2 6a2 2 0 0 0 2 2z"/><path d="M3.5 18a9 9 0 1 1 17 0"/>"#),
    ("rewind", r#"<path d="M11 19 2 12l9-7v14zM22 19l-9-7 9-7v14z"/>"#),
    ("folder", r#"<path d="M4 5h5l2 2.5h9a1 1 0 0 1 1 1V18a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1z"/>"#),
    ("type", r#"<path d="M4 7V4h16v3M9 20h6M12 4v16"/>"#),
    ("flag", r#"<path d="M4 22V4M4 4h13l-2 4 2 4H4"/>"#),
    ("clock", r#"<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>"#),
    ("eye", r#"<path d="M2 12s3.5-7 10-7 10 7 10 7-3.5 7-10 7-10-7-10-7z"/><circle cx="12" cy="12" r="3"/>"#),
    ("eyeOff", r#"<path d="M3 3l18 18M10.6 5.2A10.6 10.6 0 0 1 12 5c6.5 0 10 7 10 7a17 17 0 0 1-3.3 4.2M6.6 6.6A16.6 16.6 0 0 0 2 12s3.5 7 10 7a10.4 10.4 0 0 0 5.4-1.6M9.9 9.9a3 3 0 0 0 4.2 4.2"/>"#),
    ("server", r#"<rect x="3" y="4" width="18" height="7" rx="2"/><rect x="3" y="13" width="18" height="7" rx="2"/><path d="M7 7.5h.01M7 16.5h.01"/>"#),
    ("volume", r#"<path d="M11 5 6 9H2v6h4l5 4zM15.5 8.5a5 5 0 0 1 0 7M19 5a10 10 0 0 1 0 14"/>"#),
    ("pointer", r#"<path d="m4 4 7 17 2.5-7.5L21 11z"/>"#),
    ("lock", r#"<rect x="4" y="11" width="16" height="10" rx="2"/><path d="M8 11V7a4 4 0 0 1 8 0v4"/>"#),
    ("chat", r#"<path d="M21 12a8 8 0 0 1-11.6 7.1L4 20l1-4.6A8 8 0 1 1 21 12z"/>"#),
    ("folderPlus", r#"<path d="M4 5h5l2 2.5h9a1 1 0 0 1 1 1V18a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1z"/><path d="M12 11v5M9.5 13.5h5"/>"#),
];

pub enum Seg {
    Move(f32, f32),
    Line(f32, f32),
    Cubic([f32; 6]),
    Arc { rx: f32, ry: f32, rot: f32, large: bool, sweep: bool, x: f32, y: f32 },
    Close,
}

fn attr(tag: &str, name: &str) -> f32 {
    let key = format!(" {name}=\"");
    tag.find(&key).and_then(|i| tag[i + key.len()..].split('"').next()).and_then(|v| v.parse().ok()).unwrap_or(0.0)
}

fn circle(out: &mut Vec<Seg>, cx: f32, cy: f32, r: f32) {
    out.push(Seg::Move(cx - r, cy));
    for x in [cx + r, cx - r] {
        out.push(Seg::Arc { rx: r, ry: r, rot: 0.0, large: false, sweep: true, x, y: cy });
    }
    out.push(Seg::Close);
}

fn rect(out: &mut Vec<Seg>, x: f32, y: f32, w: f32, h: f32, r: f32) {
    let corner = |x, y| Seg::Arc { rx: r, ry: r, rot: 0.0, large: false, sweep: true, x, y };
    out.push(Seg::Move(x + r, y));
    out.push(Seg::Line(x + w - r, y));
    out.push(corner(x + w, y + r));
    out.push(Seg::Line(x + w, y + h - r));
    out.push(corner(x + w - r, y + h));
    out.push(Seg::Line(x + r, y + h));
    out.push(corner(x, y + h - r));
    out.push(Seg::Line(x, y + r));
    out.push(corner(x + r, y));
    out.push(Seg::Close);
}

struct Scan<'a> {
    b: &'a [u8],
    i: usize,
}

impl Scan<'_> {
    fn gap(&mut self) {
        while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b',' | b'\n') {
            self.i += 1;
        }
    }
    fn more(&mut self) -> bool {
        self.gap();
        self.i < self.b.len() && !self.b[self.i].is_ascii_alphabetic()
    }
    fn num(&mut self) -> f32 {
        self.gap();
        let s = self.i;
        let mut dot = false;
        while self.i < self.b.len() {
            match self.b[self.i] {
                b'-' if self.i == s => {}
                b'.' if !dot => dot = true,
                b'0'..=b'9' => {}
                _ => break,
            }
            self.i += 1;
        }
        std::str::from_utf8(&self.b[s..self.i]).ok().and_then(|v| v.parse().ok()).unwrap_or(0.0)
    }
}

fn path(out: &mut Vec<Seg>, d: &str) {
    let mut s = Scan { b: d.as_bytes(), i: 0 };
    let (mut x, mut y, mut sx, mut sy) = (0f32, 0f32, 0f32, 0f32);
    let mut ctrl: Option<(f32, f32)> = None;
    loop {
        s.gap();
        if s.i >= s.b.len() {
            break;
        }
        let mut c = s.b[s.i];
        s.i += 1;
        if c.eq_ignore_ascii_case(&b'z') {
            out.push(Seg::Close);
            (x, y) = (sx, sy);
            continue;
        }
        while s.more() {
            let before = s.i;
            let rel = c.is_ascii_lowercase();
            let (ox, oy) = if rel { (x, y) } else { (0.0, 0.0) };
            let mut next = None;
            match c.to_ascii_lowercase() {
                b'm' => {
                    (x, y) = (ox + s.num(), oy + s.num());
                    (sx, sy) = (x, y);
                    out.push(Seg::Move(x, y));
                    c = if rel { b'l' } else { b'L' };
                }
                b'l' => {
                    (x, y) = (ox + s.num(), oy + s.num());
                    out.push(Seg::Line(x, y));
                }
                b'h' => {
                    x = ox + s.num();
                    out.push(Seg::Line(x, y));
                }
                b'v' => {
                    y = oy + s.num();
                    out.push(Seg::Line(x, y));
                }
                k @ (b'c' | b's') => {
                    let (x1, y1) = if k == b'c' {
                        (ox + s.num(), oy + s.num())
                    } else {
                        ctrl.map(|(a, b)| (2.0 * x - a, 2.0 * y - b)).unwrap_or((x, y))
                    };
                    let (x2, y2) = (ox + s.num(), oy + s.num());
                    (x, y) = (ox + s.num(), oy + s.num());
                    out.push(Seg::Cubic([x1, y1, x2, y2, x, y]));
                    next = Some((x2, y2));
                }
                b'a' => {
                    let (rx, ry, rot, large, sweep) = (s.num(), s.num(), s.num(), s.num() > 0.5, s.num() > 0.5);
                    (x, y) = (ox + s.num(), oy + s.num());
                    out.push(Seg::Arc { rx, ry, rot, large, sweep, x, y });
                }
                _ => return,
            }
            ctrl = next;
            if s.i == before {
                return;
            }
        }
    }
}

pub fn segments(name: &str) -> Vec<Seg> {
    let mut out = Vec::new();
    let Some((_, svg)) = TABLE.iter().find(|t| t.0 == name) else { return out };
    for tag in svg.split('<').skip(1) {
        if tag.starts_with("path") {
            if let Some(d) = tag.split(" d=\"").nth(1).and_then(|v| v.split('"').next()) {
                path(&mut out, d);
            }
        } else if tag.starts_with("circle") {
            circle(&mut out, attr(tag, "cx"), attr(tag, "cy"), attr(tag, "r"));
        } else if tag.starts_with("rect") {
            rect(&mut out, attr(tag, "x"), attr(tag, "y"), attr(tag, "width"), attr(tag, "height"), attr(tag, "rx"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_stays_inside_its_box() {
        assert!(TABLE.len() > 55);
        for (name, _) in TABLE {
            let s = segments(name);
            assert!(s.len() > 1, "{name}");
            for g in s {
                let (x, y) = match g {
                    Seg::Move(x, y) | Seg::Line(x, y) | Seg::Arc { x, y, .. } => (x, y),
                    Seg::Cubic(c) => (c[4], c[5]),
                    Seg::Close => continue,
                };
                assert!((-0.1..=24.1).contains(&x) && (-0.1..=24.1).contains(&y), "{name} {x} {y}");
            }
        }
    }
}
