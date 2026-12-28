use super::home::LAYOUTS;
use super::modals::M;
use super::theme::{ACCENTS, FONTS, Radius, THEMES, font_names, parse_hex};
use super::widgets::*;
use super::*;
use crate::engine::client::{self, Channel};
use std::sync::atomic::Ordering::Relaxed;

const TABS: [(&str, &str, &str); 9] = [
    ("settings", "General", "How Velstrap starts and updates"),
    ("palette", "Appearance", "Theme, text and spacing of this tool"),
    ("chat", "Discord", "What your Discord profile shows while you play"),
    ("lock", "Privacy", "Hide your accounts, clear logins, change your MAC address"),
    ("gamepad", "Game", "Language, version and performance"),
    ("type", "Game mods", "Change the in-game font, cursors and death sound"),
    ("monitor", "Instances", "Run several games at once, and choose when they close"),
    ("layout", "Window layout", "Tile every Roblox window across a display"),
    ("mouse", "Anti-AFK", "Stop Roblox kicking idle games after 20 minutes"),
];
const GROUPS: [(usize, &str); 2] = [(0, "Velstrap"), (4, "Roblox")];
const PRIVACY_TAB: usize = 3;
pub const AFK_TAB: usize = 8;
const PANE: u64 = id("spane", 0);
const TAB_IN: u64 = id("tabin", 0);
const SV: u64 = id("csv", 0);
const HUE: u64 = id("chue", 0);
const HEXF: u64 = id("chex", 0);
const RPC_H: u64 = id("rpch", 0);
const RPC_M: u64 = id("rpcm", 0);

pub fn to_hsv(c: u32) -> (f32, f32, f32) {
    let [r, g, b] = [16, 8, 0].map(|s| ((c >> s) & 255) as f32 / 255.0);
    let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
    let d = hi - lo;
    let h = if d == 0.0 {
        0.0
    } else if hi == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if hi == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    (h / 6.0, if hi > 0.0 { d / hi } else { 0.0 }, hi)
}

pub fn from_hsv(h: f32, s: f32, v: f32) -> u32 {
    let f = |n: f32| {
        let k = (n + h * 6.0).rem_euclid(6.0);
        ((v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round() as u32
    };
    (f(5.0) << 16) | (f(3.0) << 8) | f(1.0)
}

fn left(next: i64) -> String {
    let s = (next - util::now()).max(0);
    format!("{}:{:02}", s / 60, s % 60)
}

fn lasted(s: i64) -> String {
    let s = s.max(0);
    if s >= 3600 { format!("{}h {:02}m", s / 3600, s % 3600 / 60) } else { format!("{}m {:02}s", s / 60, s % 60) }
}

impl App {
    fn hit_rect(&self, k: u64) -> Option<R> {
        self.hits.iter().rev().find(|h| h.id == k).map(|h| h.r)
    }

    pub fn colour_drag(&mut self, hit: u64) -> bool {
        if hit != SV && hit != HUE {
            return false;
        }
        let Some(PopKind::Colour(accent)) = self.pop.as_ref().map(|p| p.kind.clone()) else { return false };
        let Some(q) = self.hit_rect(hit) else { return false };
        let (_, s, v) = to_hsv(if accent { self.p.accent } else { self.p.custom });
        let (fx, fy) = (((self.mx - q.x) / q.w).clamp(0.0, 1.0), ((self.my - q.y) / q.h).clamp(0.0, 1.0));
        let c = if hit == SV {
            from_hsv(self.hue, fx, 1.0 - fy)
        } else {
            self.hue = fx.min(0.9999);
            from_hsv(self.hue, s, v)
        };
        self.set_colour(accent, c);
        self.set_field(HEXF, &format!("#{c:06x}"));
        true
    }

    fn set_colour(&mut self, accent: bool, c: u32) {
        self.look(|p| {
            if accent {
                p.accent = c;
            } else {
                p.custom = c;
                p.theme = "custom".into();
            }
        });
    }

    pub fn draw_colour(&mut self, accent: bool, x: f32, y: f32, w: f32) -> f32 {
        let t0 = self.th;
        let cur = if accent { self.p.accent } else { self.p.custom };
        let (_, s, v) = to_hsv(cur);
        let (x, w) = (x + 5.0, w - 10.0);
        let q = r(x, y + 5.0, w, 140.0);
        self.press(SV, q, Cur::Arrow, "");
        self.g.grad(q, 0.0, WHITE, hex(from_hsv(self.hue, 1.0, 1.0)), false);
        self.g.grad(q, 0.0, BLACK.a(0.0), BLACK, true);
        self.g.stroke(q, 0.0, t0.line2, self.g.hair());
        let (px, py) = (q.x + s * q.w, q.y + (1.0 - v) * q.h);
        self.g.ring(px, py, 6.5, BLACK.a(0.6), 1.0);
        self.g.ring(px, py, 5.5, WHITE, 2.0);
        let hq = r(x, q.bottom() + 12.0, w, 14.0);
        self.press(HUE, hq, Cur::Arrow, "");
        for i in 0..6 {
            let f = i as f32 / 6.0;
            let c = r(self.g.px(hq.x + f * w), hq.y, w / 6.0 + 1.0, hq.h);
            self.g.grad(c, 0.0, hex(from_hsv(f, 1.0, 1.0)), hex(from_hsv(f + 1.0 / 6.0, 1.0, 1.0)), false);
        }
        self.g.stroke(hq, 0.0, t0.line2, self.g.hair());
        let hx = hq.x + self.hue * w;
        self.g.boxed(r(hx - 3.0, hq.y - 3.0, 6.0, 20.0), 3.0, WHITE, BLACK.a(0.5));
        let y = hq.bottom() + 12.0;
        self.g.boxed(r(x, y, 30.0, 30.0), 8.0, hex(cur), t0.line2);
        let e = self.field(HEXF, r(x + 38.0, y, w - 38.0, 30.0), fld("hash", "#141824", 7));
        if e.changed
            && let Some(c) = parse_hex(&self.field_text(HEXF)).filter(|_| self.field_text(HEXF).trim_start_matches('#').len() == 6)
        {
            self.hue = to_hsv(c).0;
            self.set_colour(accent, c);
        }
        if e.enter {
            self.close_pop();
        }
        y + 35.0
    }

    fn pick_colour(&mut self, accent: bool, q: R, k: u64) {
        let c = if accent { self.p.accent } else { self.p.custom };
        self.hue = to_hsv(c).0;
        self.set_field(HEXF, &format!("#{c:06x}"));
        if !accent {
            self.set_colour(false, c);
        }
        self.popup(PopKind::Colour(accent), q, k, 240.0, false);
    }

    fn slabel(&mut self, s: &str, x: f32, y: f32, first: bool) -> f32 {
        let y = y + if first { 4.0 } else { 14.0 };
        self.label(s, x, y);
        y + 19.0
    }

    fn srow(&mut self, title: &str, sub: &str, x: f32, y: f32, w: f32, room: f32) -> f32 {
        let t0 = self.th;
        let h = 48.0;
        let tw = w - room - 12.0;
        if sub.is_empty() {
            self.g.text(title, r(x, y, tw, h), t(12.5, W::Bold, t0.text));
        } else {
            self.g.text(title, r(x, y + 7.0, tw, 17.0), t(12.5, W::Bold, t0.text));
            self.g.text(sub, r(x, y + 25.0, tw, 16.0), t(11.0, W::Norm, t0.muted));
            if self.g.width(sub, t(11.0, W::Norm, t0.muted)) > tw {
                self.press(sid("srow", title), r(x, y + 4.0, tw, 40.0), Cur::Arrow, sub);
            }
        }
        self.g.fill(r(x, y + h, w, self.g.hair()), 0.0, t0.line);
        y + h + 1.0
    }

    fn flip(&mut self, title: &str, sub: &str, on: bool, x: f32, y: &mut f32, w: f32) -> bool {
        let y0 = *y;
        *y = self.srow(title, sub, x, y0, w, 28.0);
        self.toggle(sid("flip", title), x + w, y0 + 24.0, on, false, "")
    }

    fn segs(&mut self, title: &str, sub: &str, items: &[&str], cur: usize, x: f32, y: &mut f32, w: f32) -> Option<usize> {
        let y0 = *y;
        *y = self.srow(title, sub, x, y0, w, 210.0);
        self.seg(title, r(x + w - 210.0, y0 + 9.0, 210.0, 30.0), items, Some(cur), 12.0).filter(|i| *i != cur)
    }

    pub fn settings(&mut self, w: f32, h: f32) -> bool {
        let t0 = self.th;
        let q = self.sheet(680.0, 540f32.min(h - 40.0), w, h);
        let hair = self.g.hair();
        let rad = self.rad(16.0, Sh::Card);
        self.g.clip(r(q.x + hair, q.y + hair, 172.0, q.h - 2.0 * hair));
        self.g.fill(r(q.x + hair, q.y + hair, 172.0 + 40.0, q.h - 2.0 * hair), rad - 1.0, t0.bg2);
        self.g.unclip();
        self.g.fill(r(q.x + 172.0, q.y + hair, hair, q.h - 2.0 * hair), 0.0, t0.line);
        let ny = q.y + 12.0;
        let row = |i: usize| ny + GROUPS.iter().filter(|g| g.0 <= i).count() as f32 * 28.0 + i as f32 * 34.0 + if i >= GROUPS[1].0 { 8.0 } else { 0.0 };
        for (i, name) in GROUPS {
            self.label(name, q.x + 19.0, row(i) - 21.0);
        }
        let iy = self.anim(id("snavy", 0), row(self.tab) - ny, 450.0, Ease::Spring);
        self.g.fill(r(q.x + 9.0, ny + iy, 156.0, 32.0), self.rad(8.0, Sh::Small), t0.hover);
        for (i, (ic, name, _)) in TABS.into_iter().enumerate() {
            let c = r(q.x + 9.0, row(i), 156.0, 32.0);
            let k = id("snav", i as i64);
            let p = self.press(k, c, Cur::Hand, "");
            let on = self.anim(k ^ 0x33, (i == self.tab) as u8 as f32, 250.0, Ease::Out);
            let fg = t0.muted.mix(t0.text, on.max(p.hov));
            let z = 15.0 * (1.0 + 0.12 * on);
            self.g.icon(ic, r(c.x + 10.0, c.cy() - 7.5, 15.0, 15.0).mid(z, z), fg);
            self.g.text(name, r(c.x + 34.0, c.y, 118.0, 32.0), t(12.5, if i == self.tab { W::Btn } else { W::Norm }, fg));
            if p.click && i != self.tab {
                self.tab_dir = if i > self.tab { 1.0 } else { -1.0 };
                self.tab = i;
                self.scroll_to(PANE, 0.0);
                self.replay(TAB_IN);
                if i == PRIVACY_TAB {
                    bg(network::refresh);
                }
            }
        }
        let bx = q.x + 173.0;
        let bw = q.right() - bx - 1.0;
        let e = ease(Ease::Slow, self.since(TAB_IN, 0.0, 420.0));
        let keep = self.g.alpha;
        self.g.alpha = keep * e;
        let hx = bx + 18.0 - 8.0 * (1.0 - e);
        self.g.text(TABS[self.tab].1, r(hx, q.y + 13.0, bw - 80.0, 19.0), t(14.0, W::Name, t0.text));
        self.g.text(TABS[self.tab].2, r(hx, q.y + 33.0, bw - 80.0, 16.0), t(11.5, W::Norm, t0.muted));
        self.g.alpha = keep;
        self.g.fill(r(bx, q.y + 60.0, bw, hair), 0.0, t0.line);
        let shut = self.btn(id("setx", 0), r(q.right() - 41.0, q.y + 17.0, 28.0, 28.0), btn("").icon("x").sm().k(K::Ghost).tip("Close"));
        let v = r(bx, q.y + 61.0, bw, q.h - 62.0 - (rad * 0.3).min(5.0));
        let y0 = self.scroll(PANE, v);
        let (x, pw) = (bx + 18.0, bw - 36.0);
        self.g.alpha = keep * e;
        if e < 1.0 {
            self.g.push(1.0, 1.0, 0.0, 0.0, 0.0, 0.0, self.tab_dir * 18.0 * (1.0 - e));
        }
        let y1 = y0 + 10.0;
        let end = match self.tab {
            0 => self.tab_general(x, y1, pw),
            1 => self.tab_look(x, y1, pw),
            2 => self.tab_discord(x, y1, pw),
            PRIVACY_TAB => self.tab_privacy(x, y1, pw),
            4 => self.tab_game(x, y1, pw),
            5 => self.tab_mods(x, y1, pw),
            6 => self.tab_clients(x, y1, pw),
            7 => self.tab_windows(x, y1, pw),
            _ => self.tab_afk(x, y1, pw),
        };
        if e < 1.0 {
            self.g.pop();
        }
        self.g.alpha = keep;
        self.scroll_end(PANE, end + 16.0 - y0, q.right() - 11.0);
        !shut
    }

    fn tab_look(&mut self, x: f32, y: f32, w: f32) -> f32 {
        let t0 = self.th;
        let mut y = self.slabel("Theme", x, y, true);
        let cw = (w - 12.0) / 3.0;
        for i in 0..=THEMES.len() {
            let c = r(x + (i % 3) as f32 * (cw + 6.0), y + (i / 3) as f32 * 46.0, cw, 40.0);
            let own = i == THEMES.len();
            let (key, name, sw) = if own { ("custom", "Custom", self.p.custom) } else { (THEMES[i].0, THEMES[i].1, THEMES[i].2) };
            let k = id("theme", i as i64);
            let p = self.press(k, c, Cur::Hand, if own { "Pick your own background colour" } else { "" });
            let on = self.anim(k ^ 0x33, (self.p.theme == key) as u8 as f32, 220.0, Ease::Out);
            let rad = self.rad(9.0, Sh::Tile);
            if self.p.glow && on > 0.0 {
                self.g.shadow(c, rad, 0.0, 22.0, 0.0, t0.glow.a(on * 0.13));
            }
            self.g.boxed(c, rad, t0.bg2, t0.line2.mix(t0.edge, p.hov).mix(t0.accent, on));
            self.g.boxed(r(c.x + 11.0, c.y + 9.0, 22.0, 22.0), 6.0, hex(sw), if t0.light { BLACK.a(0.18) } else { WHITE.a(0.1) });
            if key == "christmas" {
                self.g.clip(r(c.x + 12.0, c.y + 10.0, 20.0, 20.0));
                self.g.oval(c.x + 17.0, c.y + 32.0, 13.0, 7.0, hex(0xe6efff));
                for (x, y) in [(16.0, 14.0), (22.0, 18.0), (28.0, 13.5)] {
                    self.g.dot(c.x + x, c.y + y, 1.1, WHITE);
                }
                self.g.unclip();
            }
            self.g.text(name, r(c.x + 41.0, c.y, cw - 48.0, 40.0), t(12.0, W::Norm, t0.text));
            if p.click {
                if own {
                    self.pick_colour(false, c, k);
                } else {
                    self.look(|p| p.theme = key.into());
                }
            }
        }
        y += 46.0 * 3.0 - 6.0;
        y = self.slabel("Accent colour", x, y, false) + 2.0;
        let cur = self.p.accent;
        let preset = ACCENTS.iter().any(|a| a.0 == cur);
        for i in 0..=ACCENTS.len() {
            let c = r(x + 1.0 + i as f32 * 36.0, y, 28.0, 28.0);
            let own = i == ACCENTS.len();
            let (col, name) = if own { (cur, "Pick your own accent colour") } else { (ACCENTS[i].0, ACCENTS[i].1) };
            let k = id("accent", i as i64);
            let p = self.press(k, c, Cur::Hand, name);
            let on = if own { !preset } else { col == cur };
            let z = 12.0 * (1.0 + 0.08 * p.hov);
            if !own || on {
                self.g.dot(c.cx(), c.cy(), z, if i == 0 && t0.xmas { hex(0xffd27a) } else { hex(col) });
            } else {
                self.g.icon("plus", c.mid(14.0, 14.0), t0.muted);
            }
            self.g.ring(c.cx(), c.cy(), z + 2.5, if on { t0.text } else { t0.line2 }, if on { 2.0 } else { 1.0 });
            if p.click {
                if own {
                    self.pick_colour(true, c, k);
                } else {
                    self.look(|p| p.accent = col);
                }
            }
        }
        y += 32.0;
        y = self.slabel("Text", x, y, false);
        let y0 = y;
        y = self.srow("App font", "The typeface used across the whole tool", x, y, w, 180.0);
        let name = if self.p.font == "system" { "Segoe UI".to_string() } else { self.p.font.clone() };
        let fq = r(x + w - 180.0, y0 + 9.0, 180.0, 30.0);
        let fk = id("setfont", 0);
        if self.picker(fk, fq, &name, "", false, "") {
            self.font_menu(fq, fk);
        }
        let i = self.p.soft as usize;
        if let Some(i) = self.segs("Text smoothing", "Soft is thinner and smoother", &["Sharp", "Soft"], i, x, &mut y, w) {
            self.look(|p| p.soft = i == 1);
        }
        y = self.slabel("Shape and spacing", x, y, false);
        let i = match self.p.radius {
            Radius::Sharp => 0,
            Radius::Default => 1,
            Radius::Round => 2,
        };
        if let Some(i) = self.segs("Corners", "How rounded buttons and panels are", &["Sharp", "Default", "Round"], i, x, &mut y, w) {
            self.look(|p| p.radius = [Radius::Sharp, Radius::Default, Radius::Round][i]);
        }
        let i = self.p.compact as usize;
        if let Some(i) = self.segs("Density", "Compact fits more accounts on screen", &["Comfortable", "Compact"], i, x, &mut y, w) {
            self.look(|p| p.compact = i == 1);
        }
        let p = self.p.clone();
        if self.flip("Glow", "Soft halo on switches and selected options", p.glow, x, &mut y, w) {
            self.look(|p| p.glow = !p.glow);
        }
        if self.flip("Reduce motion", "Turn off the animations when things open, close and change", !p.motion, x, &mut y, w) {
            self.look(|p| p.motion = !p.motion);
        }
        y
    }

    pub fn load_previews(&mut self) {
        for i in 0..font_names().len() {
            if !self.g.faces.previews.contains_key(&(i as u8))
                && let Some(d) = fontload::preview(i)
            {
                self.g.add_preview(i as u8, &d);
            }
        }
        self.g.clear_texts();
    }

    fn font_menu(&mut self, q: R, k: u64) {
        fontload::fetch_previews();
        self.load_previews();
        self.previews = true;
        let cur = self.p.font.clone();
        let pick = |n: &'static str| move |a: &mut App| a.look(|p| p.font = n.into());
        let mut v = vec![Item::new("type", "Segoe UI", pick("system")).active(cur == "system")];
        let mut i = 0;
        for g in FONTS {
            v.push(Item::sep());
            for n in g {
                let mut it = Item::new("type", if *n == "Inter" { "Inter (default)" } else { n }, pick(n)).active(cur == *n);
                it.font = (*n != "Inter").then_some(i);
                v.push(it);
                i += 1;
            }
        }
        self.menu(q, k, v, 250.0, true);
    }

    fn file_btn(&mut self, k: u64, right: f32, y: f32, icon: &'static str, s: &str, tip: &str) -> bool {
        let b = btn(s).icon(icon).sm().tip(tip);
        let bw = self.btn_w(&b).min(190.0);
        self.btn(k, r(right - bw, y, bw, 28.0), b)
    }

    fn client_rows(&mut self, x: f32, y: f32, w: f32) -> f32 {
        const PICK: f32 = 190.0;
        let t0 = self.th;
        let mut y = self.slabel("Installed Roblox", x, y, true);
        let p = client::PREFS.lock().unwrap().clone();
        let y0 = y;
        y = self.srow("Language", "For every account you launch", x, y, w, PICK);
        let (k, q) = (id("rlang", 0), r(x + w - PICK, y0 + 8.0, PICK, 32.0));
        if self.picker(k, q, client::language_name(&p.lang).unwrap_or("Leave as it is"), "", false, "") {
            let mut v = vec![Item::new("undo", "Leave as it is", |_| bg(|| client::set_language(""))).active(p.lang.is_empty()), Item::sep()];
            v.extend(client::LANGUAGES.iter().map(|(c, n)| Item::new("globe", *n, move |_| bg(move || client::set_language(c))).active(p.lang == *c)));
            self.menu(q, k, v, 220.0, true);
        }
        let y0 = y;
        y = self.srow("Channel", "Which release of Roblox to use", x, y, w, PICK);
        let (k, q) = (id("rchan", 0), r(x + w - PICK, y0 + 8.0, PICK, 32.0));
        let custom = if let Channel::Custom(c) = &p.channel { Some(c.clone()) } else { None };
        let name = match &p.channel {
            Channel::Auto => "Automatic",
            Channel::Production => "Production",
            Channel::Custom(_) => "Custom",
        };
        if self.picker(k, q, name, "", false, "") {
            let had = custom.clone().unwrap_or_default();
            let v = vec![
                Item::new("refresh", "Automatic", |_| client::set_channel(Channel::Auto)).active(p.channel == Channel::Auto),
                Item::new("check", "Production", |_| client::set_channel(Channel::Production)).active(p.channel == Channel::Production),
                Item::new("branch", "Custom…", move |a| {
                    a.set_field(CHAN, &had);
                    if had.is_empty() {
                        client::set_channel(Channel::Custom(String::new()));
                    }
                    a.focus_on(CHAN, false);
                })
                .active(custom.is_some()),
            ];
            self.menu(q, k, v, 190.0, true);
        }
        if let Some(cur) = custom {
            let y0 = y;
            y = self.srow("Channel name", "Needs an account Roblox gave access", x, y, w, PICK);
            if self.focus != CHAN && self.field_text(CHAN).is_empty() && !cur.is_empty() {
                self.set_field(CHAN, &cur);
            }
            let e = self.field(CHAN, r(x + w - PICK, y0 + 8.0, PICK, 32.0), fld("branch", "Channel name", 64));
            let typed = self.field_text(CHAN).trim().to_string();
            if (e.enter || e.blur) && typed != cur && (typed.is_empty() || client::valid_channel(&typed)) {
                client::set_channel(Channel::Custom(typed));
            }
        }
        let d = self.s.build.clone();
        let y0 = y;
        let sub = if d.busy && !d.status.is_empty() { d.status.as_str() } else { "Gets a fresh copy. Accounts and settings stay" };
        y = self.srow("Force reinstall Roblox", sub, x, y, w, 150.0);
        let label = if d.busy { format!("{}%", (d.progress.clamp(0.0, 1.0) * 100.0).round()) } else { "Force reinstall".into() };
        let bt = btn(&label).icon("download").sm().k(K::Danger).off(d.busy);
        let bw = self.btn_w(&bt);
        if self.btn(id("rfix", 0), r(x + w - bw, y0 + 10.0, bw, 28.0), bt) {
            self.confirm("Force reinstall Roblox?", &format!("A fresh copy is downloaded first. Then {} while it is swapped in.", b("every open Roblox window closes")), "Force reinstall", true, |_| client::reinstall());
        }
        if d.busy {
            self.g.fill(r(x, y - 2.0, w * d.progress.clamp(0.0, 1.0), 2.0), 1.0, t0.accent);
        }
        y
    }

    fn tab_game(&mut self, x: f32, y: f32, w: f32) -> f32 {
        let y = self.client_rows(x, y, w);
        let y = self.draw_client(x, y, w);
        let mut y = self.slabel("Performance", x, y, false);
        let max = extras::FPS_MAX.load(Relaxed);
        if self.flip("Remove frame rate cap", "Lets Roblox run as fast as your PC can", max, x, &mut y, w) {
            extras::set_fps_max(!max);
        }
        let n = extras::FLAGS.lock().unwrap().len();
        let y0 = y;
        y = self.srow("Fast flags", "The 18 rendering flags Roblox still accepts", x, y, w, 130.0);
        if self.file_btn(id("flags", 0), x + w, y0 + 10.0, "flag", &if n > 0 { format!("{n} set") } else { "Configure".into() }, "") {
            self.open(M::Flags);
        }
        y + 9.0 + self.note("info", "Applied to every install, Bloxstrap and Fishstrap included. Restart Roblox to see a change.", x, y + 9.0, w)
    }

    fn tab_mods(&mut self, x: f32, y: f32, w: f32) -> f32 {
        let mut y = y;
        let f = fonts::STATE.lock().unwrap().clone();
        let y0 = y;
        y = self.srow("Font", "Used for all in-game text", x, y, w, 230.0);
        if self.toggle(id("fonton", 0), x + w, y0 + 24.0, f.on, !f.has, "Use the custom font") {
            bg(move || fonts::set_on(!f.on));
        }
        if self.file_btn(id("fontpick", 0), x + w - 34.0, y0 + 10.0, "type", if f.has { &f.name } else { "Choose…" }, if f.has { "Pick a different font file" } else { "Pick a font file" }) {
            self.dialogs.push(Dialog::Font);
        }
        let names = extras::MOD_NAMES.lock().unwrap().clone();
        const HINTS: [(&str, &str); 3] = [("pointer", ".png, 64×64 works best"), ("lock", ".png, shown while shift-locked"), ("volume", ".ogg, played when you die")];
        for i in 0..3 {
            let y0 = y;
            let n = names[i].clone();
            y = self.srow(extras::MODS[i].label, HINTS[i].1, x, y, w, 230.0);
            if self.btn(id("modx", i as i64), r(x + w - 28.0, y0 + 10.0, 28.0, 28.0), btn("").icon("undo").sm().k(K::Ghost).off(n.is_none()).tip("Back to Roblox's default")) {
                bg(move || extras::clear_mod(i));
            }
            if self.file_btn(id("mod", i as i64), x + w - 34.0, y0 + 10.0, HINTS[i].0, n.as_deref().unwrap_or("Choose…"), if n.is_some() { "Pick a different file" } else { "Pick a file" }) {
                self.dialogs.push(Dialog::Mod(i));
            }
        }
        y + 9.0 + self.note("info", "Applied to every install, Bloxstrap and Fishstrap included. Restart Roblox to see a change.", x, y + 9.0, w)
    }

    fn tab_clients(&mut self, x: f32, y: f32, w: f32) -> f32 {
        let mut y = self.slabel("Multi Instance", x, y, true);
        let always = launch::ALWAYS.load(Relaxed);
        if self.flip("Always on", "Turn Multi Instance on by itself every time the tool opens", always, x, &mut y, w) {
            launch::set_always(!always);
        }
        y = self.slabel("Close Roblox by itself", x, y, false);
        let ct = afk::CLOSE_TRAY.load(Relaxed);
        if self.flip("When only in the tray", "Quits Roblox once its window is gone. Open games stay open", ct, x, &mut y, w) {
            afk::set_close_tray(!ct);
        }
        y = self.slabel("Kill All", x, y, false);
        let p = self.p.clone();
        if self.flip("Ask first", "Kill All checks with you before closing every game", p.confirm_kill, x, &mut y, w) {
            self.look(|p| p.confirm_kill = !p.confirm_kill);
        }
        y
    }

    fn preview(&mut self, i: usize, q: R, c: C) {
        let (w, h, g) = (96.0, 54.0, 3.0);
        let mut v: Vec<R> = Vec::new();
        let mut grid = |c: i32, rows: i32| {
            let (tw, th) = ((w - g * (c + 1) as f32) / c as f32, (h - g * (rows + 1) as f32) / rows as f32);
            for n in 0..4 {
                v.push(r(g + (n % c) as f32 * (tw + g), g + (n / c) as f32 * (th + g), tw, th));
            }
        };
        match i {
            0 => grid(2, 2),
            1 => grid(4, 1),
            2 => grid(1, 4),
            3 => {
                let (mw, th) = ((w - g * 3.0) * 2.0 / 3.0, (h - g * 4.0) / 3.0);
                v.push(r(g, g, mw, h - 2.0 * g));
                (0..3).for_each(|n| v.push(r(g * 2.0 + mw, g + n as f32 * (th + g), w - mw - g * 3.0, th)));
            }
            4 => (0..4).for_each(|n| v.push(r(g + n as f32 * 7.0, g + n as f32 * 6.0, w * 0.6, h * 0.6))),
            _ => (0..4).for_each(|n| v.push(r(g + (n % 3) as f32 * 26.0, g + (n / 3) as f32 * 16.0, 23.0, 13.0))),
        }
        let k = q.w / w;
        let bg = if self.th.light { self.th.hover } else { hex(0x0d0e11) };
        self.g.fill(q, 5.0, bg);
        for (n, b) in v.into_iter().enumerate() {
            let b = r(q.x + b.x * k, q.y + b.y * k, b.w * k, b.h * k);
            if i == 4 && n > 0 {
                self.g.fill(b.inset(-1.0), 2.5, bg);
            }
            self.g.fill(b, 1.5 * k, c);
        }
    }

    fn tab_windows(&mut self, x: f32, y: f32, w: f32) -> f32 {
        let t0 = self.th;
        let s = arrange::SETTINGS.lock().unwrap().clone();
        let wins = self.s.windows;
        let apply = move || {
            if wins > 0 {
                bg(|| arrange::run(None, true, true));
            }
        };
        let mut y = y + 2.0;
        let cw = (w - 12.0) / 3.0;
        let ph = (cw - 18.0) * 54.0 / 96.0;
        for (i, n) in LAYOUTS.into_iter().enumerate() {
            let c = r(x + (i % 3) as f32 * (cw + 6.0), y + (i / 3) as f32 * (ph + 48.0), cw, ph + 42.0);
            let k = id("arpre", i as i64);
            let p = self.press(k, c, Cur::Hand, "");
            let on = self.anim(k ^ 0x33, (i == s.preset) as u8 as f32, 220.0, Ease::Out);
            let rad = self.rad(9.0, Sh::Tile);
            if self.p.glow && on > 0.0 {
                self.g.shadow(c, rad, 0.0, 22.0, 0.0, t0.glow.a(on * 0.13));
            }
            self.g.boxed(c, rad, t0.bg2.mix(t0.picked, on), t0.line2.mix(t0.edge, p.hov).mix(t0.accent, on));
            self.preview(i, r(c.x + 9.0, c.y + 9.0, cw - 18.0, ph), t0.track.mix(t0.accent, on.max(p.hov)));
            self.g.text(n, r(c.x + 9.0, c.y + ph + 13.0, cw - 18.0, 20.0), t(12.0, W::Norm, t0.muted.mix(t0.text, on.max(p.hov))));
            if p.click {
                arrange::change(|s| s.preset = i);
                apply();
            }
        }
        y += 2.0 * (ph + 48.0) - 2.0;
        const G: [i32; 3] = [0, 6, 14];
        let gi = G.iter().position(|g| *g == s.gap).unwrap_or(9);
        if let Some(i) = self.segs("Spacing", "", &["None", "Tight", "Roomy"], gi, x, &mut y, w) {
            arrange::change(|s| s.gap = G[i]);
            apply();
        }
        let y0 = y;
        y = self.srow("Display", "", x, y, w, 290.0);
        let mons = arrange::monitor_labels();
        let mi = s.monitor.min(mons.len().max(1) - 1);
        let mq = r(x + w - 290.0, y0 + 9.0, 290.0, 30.0);
        let mk = id("armon", 0);
        if self.picker(mk, mq, mons.get(mi).map(String::as_str).unwrap_or("Main display"), "", mons.len() < 2, "") {
            let items = mons.iter().enumerate().map(|(i, n)| {
                Item::new("monitor", n.clone(), move |_| {
                    arrange::change(|s| s.monitor = i);
                    apply();
                })
                .active(i == mi)
            });
            self.menu(mq, mk, items.collect(), 300.0, true);
        }
        if self.flip("Auto-arrange", "Re-tile when a Roblox window opens or closes", s.auto, x, &mut y, w) {
            arrange::change(|s| s.auto = !s.auto);
        }
        let l = if wins > 0 { format!("Arrange {}", util::plural(wins, "window")) } else { "No Roblox windows open".into() };
        if self.btn(id("arnow", 0), r(x, y + 10.0, w, 28.0), btn(&l).icon("layout").sm().k(K::Primary).off(wins == 0)) {
            bg(|| arrange::run(None, false, true));
        }
        y + 38.0
    }

    fn tab_afk(&mut self, x: f32, y: f32, w: f32) -> f32 {
        let t0 = self.th;
        let s = self.s.clone();
        let on = afk::ON.load(Relaxed);
        let mut y = y;
        if self.flip("Anti-AFK", "Click twice in every Roblox window every 18 minutes", on, x, &mut y, w) {
            afk::set_on(!on);
        }
        let next = if on { format!("Next click in {}", left(afk::NEXT.load(Relaxed))) } else { "Next click".into() };
        let mut sub = format!("{} open", util::plural(s.windows, "Roblox window"));
        let last = afk::LAST.load(Relaxed);
        if last > 0 {
            sub += &format!(" · last run {}, {} of {} clicked", ago(last), afk::CLICKED.load(Relaxed), afk::TOTAL.load(Relaxed));
        }
        let y0 = y;
        y = self.srow(&next, &sub, x, y, w, 100.0);
        let b = btn("Click now").icon("mouse").sm().off(s.windows == 0);
        let bw = self.btn_w(&b);
        if self.btn(id("afknow", 0), r(x + w - bw, y0 + 10.0, bw, 28.0), b) {
            afk::run_now();
        }
        y = self.slabel("Instances", x, y, false);
        let tail = if on { next } else { "Anti-AFK off".into() };
        let mut rows: Vec<(Option<Row>, String, String)> = s
            .accs
            .iter()
            .filter(|a| a.pid > 0)
            .map(|a| (Some(a.clone()), self.shown(a), if a.since > 0 { format!("In game for {}", lasted(util::now() - a.since)) } else { format!("PID {}", a.pid) }))
            .collect();
        let others = s.windows.saturating_sub(rows.len());
        if others > 0 {
            rows.push((None, format!("{} other Roblox window{}", others, if others == 1 { "" } else { "s" }), "Not launched from this tool".into()));
        }
        if rows.is_empty() {
            let q = r(x, y, w, 46.0);
            let rad = self.rad(10.0, Sh::Small);
            self.g.stroke(q, rad, t0.line, self.g.hair());
            self.g.text("No Roblox instances are running.", q, t(12.0, W::Norm, t0.dim).center());
            return y + 46.0;
        }
        for (a, name, sub) in rows {
            let q = r(x, y, w, 52.0);
            self.g.boxed(q, 10.0, t0.bg2, t0.line);
            let aq = r(x + 11.0, y + 9.0, 34.0, 34.0);
            match &a {
                Some(a) => {
                    let anon = self.p.anon;
                    self.avatar(aq, a.avatar.as_ref(), &a.name, anon);
                }
                None => {
                    self.g.dot(aq.cx(), aq.cy(), 17.0, t0.track);
                    self.g.icon("monitor", aq.mid(15.0, 15.0), t0.muted);
                }
            }
            let ts = t(11.5, W::Norm, if on { t0.green } else { t0.dim }).tnum();
            let tw = self.g.width(&tail, ts);
            self.g.text(&tail, r(q.right() - 11.0 - tw, y, tw + 1.0, 52.0), ts);
            self.g.text(&name, r(x + 55.0, y + 8.0, w - tw - 80.0, 19.0), t(13.5, W::Bold, t0.text));
            self.g.text(&sub, r(x + 55.0, y + 28.0, w - tw - 80.0, 16.0), t(11.5, W::Norm, t0.muted).tnum());
            y += 58.0;
        }
        y - 6.0
    }

    fn tab_general(&mut self, x: f32, y: f32, w: f32) -> f32 {
        let mut y = self.slabel("Startup and tray", x, y, true);
        let (boot, tray) = (startup::ON.load(Relaxed), startup::TRAY.load(Relaxed));
        if self.flip("Start with Windows", if tray { "Opens in the tray when you sign in" } else { "Opens minimised when you sign in" }, boot, x, &mut y, w) {
            startup::set_on(!boot);
        }
        if self.flip("Minimise to tray", "The minimise button hides the tool next to the clock", tray, x, &mut y, w) {
            startup::set_tray(!tray);
        }
        let y0 = y;
        y = self.srow("Playtime", "Time played per game and account", x, y, w, 100.0);
        let pb = btn("View").icon("clock").sm();
        let pw = self.btn_w(&pb);
        if self.btn(id("playtime", 0), r(x + w - pw, y0 + 10.0, pw, 28.0), pb) {
            self.open(M::Playtime(0));
        }
        y = self.slabel("Updates", x, y, false);
        let (n, a) = (update::NOTIFY.load(Relaxed), update::AUTO.load(Relaxed));
        if self.flip("Ask at startup", "Offer new builds when the tool opens", n, x, &mut y, w) {
            update::set(!n, a);
        }
        if self.flip("Auto-update", "Install new builds without asking", a, x, &mut y, w) {
            update::set(n, !a);
        }
        let u = update::STATE.lock().unwrap().clone();
        use update::Stage::*;
        let l = match u.stage {
            Checking => "Checking…".to_string(),
            Downloading => format!("Downloading… {}%", (u.progress * 100.0) as i32),
            Ready => "Restarting…".into(),
            Available => "Update and restart".into(),
            _ => "Check for updates".into(),
        };
        let k = if u.stage == Available { K::Primary } else { K::Normal };
        if self.btn(id("updbtn", 0), r(x, y + 10.0, w, 28.0), btn(&l).sm().k(k).off(matches!(u.stage, Checking | Downloading | Ready))) {
            if u.stage == Available {
                self.run_update();
            } else {
                bg(update::check);
            }
        }
        y += 38.0;
        if !u.text.is_empty() {
            let ic = match u.stage {
                Error => "alert",
                Current => "ok",
                _ => "info",
            };
            y += 9.0 + self.note(ic, &u.text, x, y + 9.0, w);
        }
        y
    }

    fn tab_discord(&mut self, x: f32, y: f32, w: f32) -> f32 {
        let mut y = y;
        let on = discord::ON.load(Relaxed);
        if self.flip("Rich Presence", "Show the game you launched, with its thumbnail", on, x, &mut y, w) {
            discord::set_on(!on);
        }
        let (mode, off) = (discord::MODE.load(Relaxed), discord::OFFSET.load(Relaxed));
        let mut send = None;
        if let Some(i) = self.segs("Time played", "What the timer on the card shows", &["Real", "Custom", "Hidden"], mode as usize, x, &mut y, w) {
            send = Some(i as i32);
        }
        if mode == 1 {
            let y0 = y;
            y = self.srow("Start the timer at", "It keeps counting up from here", x, y, w, 160.0);
            if self.focus != RPC_H && self.focus != RPC_M && self.ev.blur != RPC_H && self.ev.blur != RPC_M {
                let f = |v: i32| if v > 0 { v.to_string() } else { String::new() };
                self.set_field(RPC_H, &f(off / 3600));
                self.set_field(RPC_M, &f(off % 3600 / 60));
            }
            let a = self.field(RPC_H, r(x + w - 154.0, y0 + 9.0, 74.0, 30.0), edit::F { digits: true, right: true, suffix: "h", ..fld("", "0", 4) });
            let b = self.field(RPC_M, r(x + w - 74.0, y0 + 9.0, 74.0, 30.0), edit::F { digits: true, right: true, suffix: "m", ..fld("", "0", 2) });
            if a.enter || b.enter {
                self.focus = 0;
            }
            if a.enter || a.blur || b.enter || b.blur {
                send = Some(1);
            }
        }
        if let Some(m) = send {
            let v = if mode == 1 {
                let h = self.field_text(RPC_H).parse::<i32>().unwrap_or(0).min(9999);
                h * 3600 + self.field_text(RPC_M).parse::<i32>().unwrap_or(0).min(59) * 60
            } else {
                off
            };
            discord::set_time(m, v);
        }
        if on {
            let c = discord::CONNECTED.load(Relaxed);
            y += 9.0 + self.note(if c { "ok" } else { "info" }, if c { "Connected to Discord." } else { "Shows up once a game is running and Discord is open." }, x, y + 9.0, w);
        }
        y
    }

    fn ask_admin(&mut self) {
        self.confirm(
            "Administrator rights needed",
            &format!("Changing your MAC address needs {}. The tool reopens as administrator in the same spot. Your accounts and settings carry over.", b("administrator rights")),
            "Restart as admin",
            false,
            |a| {
                if std::mem::replace(&mut a.elevating, true) {
                    return;
                }
                a.handoff("Waiting for permission", "Say yes to the Windows prompt to carry on.", false);
                let (h, multi) = (a.hwnd.0 as isize, a.s.multi);
                bg(move || {
                    let ok = extras::relaunch_admin(h, multi);
                    util::post(win::MSG_ELEVATED, ok as usize);
                });
            },
        );
    }

    fn tab_privacy(&mut self, x: f32, y: f32, w: f32) -> f32 {
        let mut y = y;
        let p = self.p.clone();
        if self.flip("Anonymous mode", "Hides names, IDs and avatars for screenshots", p.anon, x, &mut y, w) {
            self.look(|p| p.anon = !p.anon);
            self.replay(SWAP);
        }
        let y0 = y;
        y = self.srow("Clear Roblox logins", "Signs Roblox itself out. Your saved accounts stay", x, y, w, 100.0);
        let cb = self.cookies_busy.load(Relaxed);
        let b2 = btn(if cb { "Clearing…" } else { "Clear" }).icon("cookie").sm().k(K::Amber).off(cb);
        let bw = self.btn_w(&b2);
        if self.btn(id("cookies", 0), r(x + w - bw, y0 + 10.0, bw, 28.0), b2) {
            self.confirm(
                "Clear Roblox cookies?",
                &format!("This wipes the {} file for the stock Roblox client and, if installed, Bloxstrap and Fishstrap. Your browser cookies and the accounts saved in this tool are not touched.", b("RobloxCookies.dat")),
                "Clear cookies",
                true,
                |a| {
                    let f = a.cookies_busy.clone();
                    f.store(true, Relaxed);
                    bg(move || {
                        launch::clear_login_files();
                        f.store(false, Relaxed);
                        util::touch();
                    });
                },
            );
        }
        let list = network::ADAPTERS.lock().unwrap().clone();
        let busy = network::BUSY.load(Relaxed);
        if self.net_sel.is_none_or(|i| i >= list.len()) {
            self.net_sel = list.iter().position(|a| a.active).or((!list.is_empty()).then_some(0));
        }
        let cur = self.net_sel.map(|i| (i, list[i].clone()));
        y = self.slabel("MAC address", x, y, false);
        let q = r(x, y, w, 34.0);
        let k = id("adapter", 0);
        let (name, mac, tip) = cur.as_ref().map(|c| (c.1.name.as_str(), c.1.mac.as_str(), c.1.desc.as_str())).unwrap_or(("No network adapters found", "", ""));
        if self.picker(k, q, name, mac, list.len() < 2, tip) {
            let sel = self.net_sel;
            let items = list.iter().enumerate().map(|(i, a)| Item::new("wifi", a.name.clone(), move |x: &mut App| x.net_sel = Some(i)).meta(a.mac.clone()).active(Some(i) == sel));
            self.menu(q, k, items.collect(), 360.0, false);
        }
        y += 44.0;
        let hw = (w - 8.0) / 2.0;
        let off = cur.is_none() || busy;
        let spoof = self.btn(id("spoof", 0), r(x, y, hw, 28.0), btn(if busy { "Working…" } else { "Spoof MAC" }).icon("shuffle").sm().off(off));
        let back = self.btn(id("revert", 0), r(x + hw + 8.0, y, hw, 28.0), btn("Revert MAC").icon("undo").sm().off(off));
        if let Some((i, a)) = cur.filter(|_| spoof || back) {
            if !self.elevated {
                self.ask_admin();
            } else if spoof {
                self.confirm("Spoof MAC address?", &format!("{} gets a random MAC address and restarts, so your internet drops for a few seconds.", b(&a.name)), "Spoof MAC", false, move |_| bg(move || network::spoof(i)));
            } else {
                self.confirm("Revert MAC address?", &format!("{} goes back to its original hardware MAC and restarts, so your internet drops for a few seconds.", b(&a.name)), "Revert MAC", false, move |_| bg(move || network::revert(i)));
            }
        }
        y += 28.0;
        y += 9.0 + self.note("info", "The adapter restarts, so your internet drops for a few seconds.", x, y + 9.0, w);
        if !self.elevated {
            y += 9.0 + self.note("shield", "Needs administrator rights. You'll be asked to restart as admin.", x, y + 9.0, w);
        }
        y
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn colours_round_trip() {
        for c in [0x141824, 0xff7a7a, 0x43d18f, 0x7cc4ff, 0x000000, 0xffffff, 0x8b9dff] {
            let (h, s, v) = to_hsv(c);
            assert_eq!(from_hsv(h, s, v), c, "{c:06x}");
        }
    }
}
