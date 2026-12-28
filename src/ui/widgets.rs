use super::edit::Field;
use super::gfx::*;
use super::theme::Radius;
use super::{App, Cur, Hit};

pub const fn id(name: &str, n: i64) -> u64 {
    let (b, mut h, mut i) = (name.as_bytes(), 0xcbf29ce484222325u64, 0);
    while i < b.len() {
        h = (h ^ b[i] as u64).wrapping_mul(0x100000001b3);
        i += 1;
    }
    let mut n = n as u64;
    let mut k = 0;
    while k < 8 {
        h = (h ^ (n & 255)).wrapping_mul(0x100000001b3);
        n >>= 8;
        k += 1;
    }
    h | 1
}

pub fn sid(name: &str, s: &str) -> u64 {
    id(s, id(name, 0) as i64)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Ease {
    Out,
    Spring,
    Slow,
}

pub fn ease(e: Ease, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    match e {
        Ease::Out => 1.0 - (1.0 - t).powi(3),
        Ease::Slow => 1.0 - (1.0 - t).powi(4),
        Ease::Spring => {
            let u = t - 1.0;
            1.0 + 2.1 * u * u * u + 1.1 * u * u
        }
    }
}

pub struct Anim {
    pub from: f32,
    pub to: f32,
    pub t0: f64,
    pub used: u32,
}

#[derive(Clone, Copy, PartialEq)]
pub enum K {
    Normal,
    Primary,
    Danger,
    Solid,
    Good,
    Amber,
    Ghost,
    GhostDanger,
    Bar,
    BarDanger,
}

#[derive(Clone, Copy)]
pub struct B<'a> {
    pub icon: &'static str,
    pub s: &'a str,
    pub k: K,
    pub sm: bool,
    pub off: bool,
    pub count: Option<usize>,
    pub tip: &'a str,
    pub pad: f32,
    pub join: i8,
    pub chev: bool,
}

pub fn btn<'a>(s: &'a str) -> B<'a> {
    B { icon: "", s, k: K::Normal, sm: false, off: false, count: None, tip: "", pad: 0.0, join: 0, chev: false }
}
impl<'a> B<'a> {
    pub fn icon(mut self, i: &'static str) -> Self {
        self.icon = i;
        self
    }
    pub fn k(mut self, k: K) -> Self {
        self.k = k;
        self
    }
    pub fn sm(mut self) -> Self {
        self.sm = true;
        self
    }
    pub fn off(mut self, v: bool) -> Self {
        self.off = v;
        self
    }
    pub fn tip(mut self, s: &'a str) -> Self {
        self.tip = s;
        self
    }
    pub fn chev(mut self) -> Self {
        self.chev = true;
        self
    }
    pub fn count(mut self, n: usize) -> Self {
        self.count = Some(n);
        self
    }
    pub fn join(mut self, j: i8) -> Self {
        self.join = j;
        self
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Sh {
    Pill,
    Tile,
    Card,
    Small,
    Pop,
}

#[derive(Default, Clone, Copy)]
pub struct Press {
    pub hov: f32,
    pub over: bool,
    pub down: bool,
    pub click: bool,
}

impl App {
    pub fn rad(&self, base: f32, s: Sh) -> f32 {
        match (self.p.radius, s) {
            (Radius::Default, _) => base,
            (Radius::Sharp, Sh::Card | Sh::Pop) => 5.0,
            (Radius::Sharp, _) => 3.0,
            (Radius::Round, Sh::Pill) => 999.0,
            (Radius::Round, Sh::Tile) => 14.0,
            (Radius::Round, Sh::Card) => 22.0,
            (Radius::Round, _) => base,
        }
    }

    pub fn anim(&mut self, id: u64, to: f32, ms: f32, e: Ease) -> f32 {
        let (now, tick, on) = (self.now, self.tick, self.p.motion);
        let a = self.anims.entry(id).or_insert(Anim { from: to, to, t0: now - 10.0, used: tick });
        a.used = tick;
        let v = |a: &Anim| a.from + (a.to - a.from) * ease(e, ((now - a.t0) as f32 * 1000.0) / ms);
        if a.to != to {
            a.from = v(a);
            a.to = to;
            a.t0 = now;
        }
        if !on || (now - a.t0) as f32 * 1000.0 >= ms {
            return a.to;
        }
        let out = v(a);
        self.moving = true;
        out
    }

    pub fn replay(&mut self, id: u64) {
        self.stamps.insert(id, self.now);
    }

    pub fn since(&mut self, id: u64, delay: f32, ms: f32) -> f32 {
        let Some(t) = self.stamps.get(&id) else { return 1.0 };
        self.rise(*t, delay, ms)
    }

    pub fn rise(&mut self, born: f64, delay: f32, ms: f32) -> f32 {
        if !self.p.motion {
            return 1.0;
        }
        let v = ((self.now - born) as f32 * 1000.0 - delay) / ms;
        if v < 1.0 {
            self.moving = true;
        }
        v.clamp(0.0, 1.0)
    }

    pub fn press(&mut self, id: u64, q: R, cur: Cur, tip: &str) -> Press {
        let vis = q.cut(&self.g.clip_rect());
        if vis.w > 0.0 && vis.h > 0.0 {
            self.hits.push(Hit { id, r: vis, cur, tip: if tip.is_empty() { None } else { Some(tip.into()) } });
        }
        let over = self.hover == id;
        let hov = self.anim(id ^ 0x55, over as u8 as f32, 200.0, Ease::Out);
        Press { hov, over, down: self.down == id && over, click: self.ev.click == id }
    }

    pub fn kind(&self, k: K) -> ([C; 3], [C; 3]) {
        let t = &self.th;
        match k {
            K::Normal => ([t.panel2, t.line2, t.text], [t.hover, t.edge, t.text]),
            K::Primary => {
                let (c, ink) = if t.xmas { (hex(0xeef0f4), hex(0x101114)) } else { (t.accent, t.ink) };
                let v = c.mix(WHITE, 0.25);
                ([c, c, ink], [v, v, ink])
            }
            K::Danger => ([t.panel2, t.line2, t.red], [t.bad_bg, t.bad_line, t.red]),
            K::Solid => ([hex(0xe05555), hex(0xe05555), WHITE], [hex(0xea6363), hex(0xea6363), WHITE]),
            K::Good => ([t.panel2, t.line2, t.green], [t.good_bg, t.good_line, t.green]),
            K::Amber => ([t.panel2, t.line2, t.amber], [t.warn_bg, t.warn_line, t.amber]),
            K::Ghost => ([NONE, NONE, t.muted], [t.hover, NONE, t.text]),
            K::GhostDanger => ([NONE, NONE, t.muted], [t.hover, t.bad_line, t.text]),
            K::Bar => ([NONE, NONE, t.text], [t.hover, NONE, t.text]),
            K::BarDanger => ([NONE, NONE, t.red], [t.bad_bg, NONE, t.red]),
        }
    }

    fn btn_text(&self, b: &B) -> T {
        t(if b.sm { 12.0 } else { 13.0 }, W::Btn, WHITE).track(if self.g.faces.custom { 0.012 } else { 0.0 })
    }

    pub fn btn_w(&mut self, b: &B) -> f32 {
        let st = self.btn_text(b);
        let pad = if b.pad > 0.0 {
            b.pad
        } else if b.sm {
            9.0
        } else {
            13.0
        };
        let mut w = pad * 2.0 + 2.0;
        let mut n = 0;
        if !b.icon.is_empty() {
            w += 15.0;
            n += 1;
        }
        if !b.s.is_empty() {
            w += self.g.width(b.s, st);
            n += 1;
        }
        if let Some(c) = b.count {
            w += self.count_w(c);
            n += 1;
        }
        (w + 7.0 * (n as f32 - 1.0).max(0.0)).ceil()
    }

    fn count_w(&mut self, n: usize) -> f32 {
        (self.g.width(&n.to_string(), t(11.0, W::Btn, WHITE).tnum()) + 12.0).max(20.0)
    }

    pub fn squash(&mut self, id: u64, q: R, down: bool, k: f32) -> bool {
        let s = self.anim(id ^ 0x77, if down { k } else { 1.0 }, 200.0, Ease::Spring);
        if (s - 1.0).abs() > 0.001 {
            self.g.push(s, s, 0.0, q.cx(), q.cy(), 0.0, 0.0);
            return true;
        }
        false
    }

    pub fn btn(&mut self, id: u64, q: R, b: B) -> bool {
        let p = if b.off {
            let p = self.press(id, q, Cur::Arrow, b.tip);
            Press { click: false, down: false, hov: 0.0, ..p }
        } else {
            self.press(id, q, Cur::Hand, b.tip)
        };
        if self.g.mute {
            return p.click;
        }
        let split_off = b.off && b.join != 0;
        let keep = self.g.alpha;
        if b.off && !split_off {
            self.g.alpha *= 0.42;
        }
        let sq = b.join == 0 && self.squash(id, q, p.down, 0.96);
        let (n, h) = self.kind(b.k);
        let [bg, line, mut fg] = [0, 1, 2].map(|i| n[i].mix(h[i], p.hov));
        if split_off {
            fg = self.th.dim;
        }
        let only_icon = b.s.is_empty() && b.count.is_none();
        let rad = self.rad(if b.sm { 8.0 } else { 9.0 }, if only_icon { Sh::Tile } else { Sh::Pill });
        if b.join != 0 {
            self.g.clip(q);
            let wide = if b.join > 0 { r(q.x, q.y, q.w + 40.0, q.h) } else { r(q.x - 40.0, q.y, q.w + 40.0, q.h) };
            self.g.boxed(wide, rad, bg, line);
            self.g.unclip();
        } else {
            self.g.boxed(q, rad, bg, line);
        }
        let mut st = self.btn_text(&b);
        st.c = fg;
        let isz = if b.join < 0 { 13.0 } else { 15.0 };
        if only_icon {
            let i = q.mid(isz, isz);
            self.g.icon(b.icon, i, fg);
        } else {
            let cw = b.count.map(|c| self.count_w(c)).unwrap_or(0.0);
            let tw = if b.s.is_empty() { 0.0 } else { self.g.width(b.s, st) };
            let parts = (!b.icon.is_empty()) as i32 + (!b.s.is_empty()) as i32 + b.count.is_some() as i32;
            let full = if b.icon.is_empty() { 0.0 } else { 15.0 } + tw + cw + 7.0 * (parts - 1).max(0) as f32;
            let room = q.w - if b.sm { 18.0 } else { 20.0 } - if b.chev { 20.0 } else { 0.0 };
            let over = (full - room).max(0.0);
            let mut x = if b.chev { q.x + 10.0 } else { q.x + (q.w - full.min(room)) / 2.0 };
            if !b.icon.is_empty() {
                self.g.icon(b.icon, r(x, q.cy() - 7.5, 15.0, 15.0), fg);
                x += 22.0;
            }
            if !b.s.is_empty() {
                self.g.text(b.s, r(x, q.y, tw - over + 0.5, q.h), st);
                x += tw - over + 7.0;
            }
            if let Some(c) = b.count {
                let cq = r(x, q.cy() - 9.0, cw, 18.0);
                self.g.fill(cq, 9.0, if self.th.light && b.k != K::Primary { BLACK.a(0.07) } else { BLACK.a(0.12) });
                self.g.text(&c.to_string(), cq, t(11.0, W::Btn, fg.a(if split_off { 0.6 } else { 1.0 })).tnum().center());
            }
            if b.chev {
                self.g.icon("chevron", r(q.right() - 24.0, q.cy() - 7.5, 15.0, 15.0), fg);
            }
        }
        if sq {
            self.g.pop();
        }
        self.g.alpha = keep;
        p.click
    }

    pub fn sw(&mut self, id: u64, x: f32, cy: f32, on: bool, big: bool) {
        let v = self.anim(id ^ 0x99, on as u8 as f32, 300.0, Ease::Spring);
        let (w, h, k, pad) = if big { (34.0, 20.0, 14.0, 3.0) } else { (28.0, 16.0, 12.0, 2.0) };
        let q = r(x, cy - h / 2.0, w, h);
        let c = v.clamp(0.0, 1.0);
        if self.p.glow && !big && c > 0.0 {
            self.g.shadow(q, h / 2.0, 0.0, 14.0, 0.0, self.th.green.a(0.38 * c));
        }
        self.g.fill(q, h / 2.0, self.th.track.mix(self.th.green, c));
        self.g.dot(x + pad + k / 2.0 + (w - k - 2.0 * pad) * v, cy, k / 2.0, self.th.knob.mix(WHITE, c));
    }

    pub fn toggle(&mut self, id: u64, right: f32, cy: f32, on: bool, off: bool, tip: &str) -> bool {
        let q = r(right - 28.0, cy - 12.0, 28.0, 24.0);
        let p = self.press(id, q, if off { Cur::Arrow } else { Cur::Hand }, tip);
        let keep = self.g.alpha;
        if off {
            self.g.alpha *= 0.42;
        }
        self.sw(id, q.x, cy, on, false);
        self.g.alpha = keep;
        p.click && !off
    }

    pub fn toggle_btn(&mut self, id: u64, q: R, label: &str, on: bool, bare_bg: bool, tip: &str) -> bool {
        let p = self.press(id, q, Cur::Hand, tip);
        let sq = self.squash(id, q, p.down, 0.96);
        let v = self.anim(id ^ 0x33, on as u8 as f32, 250.0, Ease::Out);
        let t0 = self.th;
        let base = if bare_bg { NONE } else { t0.panel2 };
        let bg = base.mix(t0.hover, p.hov).mix(t0.good_bg, v);
        let line = (if bare_bg { NONE } else { t0.line2.mix(t0.edge, p.hov) }).mix(t0.good_line, v);
        self.g.boxed(q, if self.p.radius == Radius::Sharp { 3.0 } else { 9.0 }, bg, line);
        self.sw(id, q.x + if label.is_empty() { (q.w - 28.0) / 2.0 } else { 13.0 }, q.cy(), on, false);
        let st = self.btn_text(&btn(label));
        let st = T { size: if bare_bg { 13.0 } else { 12.0 }, c: t0.text.mix(t0.green, v), ..st };
        self.g.text(label, r(q.x + 48.0, q.y, q.w - 48.0, q.h), st);
        if sq {
            self.g.pop();
        }
        p.click
    }

    pub fn seg(&mut self, name: &str, q: R, items: &[&str], cur: Option<usize>, size: f32) -> Option<usize> {
        let t0 = self.th;
        let rad = self.rad(9.0, Sh::Pill);
        self.g.boxed(q, rad, t0.bg2, t0.line2);
        let w = q.w / items.len() as f32;
        let mut out = None;
        for (i, s) in items.iter().enumerate() {
            let c = r(self.g.px(q.x + w * i as f32), q.y, w, q.h);
            let k = sid(name, "") ^ id("seg", i as i64);
            let p = self.press(k, c, Cur::Hand, "");
            let on = self.anim(k ^ 0x33, (cur == Some(i)) as u8 as f32, 200.0, Ease::Out);
            if on > 0.0 {
                self.g.clip(c);
                self.g.fill(q.inset(self.g.hair()), rad - 1.0, t0.picked.a(on));
                self.g.unclip();
            }
            if i > 0 {
                self.g.fill(r(c.x, q.y + 1.0, self.g.hair(), q.h - 2.0), 0.0, t0.line2);
            }
            self.g.text(s, c, t(size, W::Norm, t0.muted.mix(t0.text, on.max(p.hov * 0.6))).center());
            if p.click {
                out = Some(i);
            }
        }
        out
    }

    pub fn picker(&mut self, k: u64, q: R, label: &str, extra: &str, off: bool, tip: &str) -> bool {
        let p = self.press(k, q, if off { Cur::Arrow } else { Cur::Hand }, tip);
        let t0 = self.th;
        let keep = self.g.alpha;
        if off {
            self.g.alpha *= 0.6;
        }
        let rad = self.rad(9.0, Sh::Pill);
        self.g.boxed(q, rad, t0.bg2, t0.line2.mix(t0.edge, if off { 0.0 } else { p.hov }));
        let st = t(12.5, W::Norm, t0.text);
        let mut right = q.right() - 10.0 - 14.0;
        self.g.icon("chevron", r(right, q.cy() - 7.0, 14.0, 14.0), t0.dim);
        right -= 8.0;
        if !extra.is_empty() {
            let w = self.g.width(extra, st.tnum());
            self.g.text(extra, r(right - w, q.y, w, q.h), T { c: t0.muted, ..st }.tnum());
            right -= w + 8.0;
        }
        self.g.text(label, r(q.x + 12.0, q.y, right - q.x - 12.0, q.h), st);
        self.g.alpha = keep;
        p.click && !off
    }

    pub fn label(&mut self, s: &str, x: f32, y: f32) {
        let c = self.th.dim;
        self.g.text(&s.to_uppercase(), r(x, y, 400.0, 15.0), t(10.5, W::Norm, c).track(0.07));
    }

    pub fn note(&mut self, icon: &'static str, s: &str, x: f32, y: f32, w: f32) -> f32 {
        let c = self.th.dim;
        let h = self.g.para(s, x + 17.0, y, w - 17.0, t(11.0, W::Norm, c), 16.0, 0);
        self.g.icon(icon, r(x, y + 2.0, 12.0, 12.0), c);
        h
    }

    pub fn runs(&mut self, mut x: f32, y: f32, h: f32, parts: &[(&str, T)]) -> f32 {
        for (s, st) in parts {
            let w = self.g.width(s, *st);
            self.g.text(s, r(x, y, w + 1.0, h), *st);
            x += w;
        }
        x
    }

    pub fn avatar(&mut self, q: R, data: Option<&std::sync::Arc<Vec<u8>>>, name: &str, hide: bool) {
        let t0 = self.th;
        let rad = q.w / 2.0;
        self.g.dot(q.cx(), q.cy(), rad, if hide { hex(0x1d1f25) } else { t0.track.mix(t0.bg2, 0.25) });
        if hide {
            let k = q.w / 36.0;
            self.g.clip(r(q.x, q.y, q.w, 32.0 * k));
            self.g.dot(q.cx(), q.y + 14.0 * k, 5.5 * k, hex(0x666b77));
            self.g.unclip();
            self.g.clip(r(q.x, q.y + 22.5 * k, q.w, 10.0 * k));
            self.g.dot(q.cx(), q.y + 33.5 * k, 10.8 * k, hex(0x666b77));
            self.g.unclip();
        } else if !data.is_some_and(|d| self.g.image(d, q, rad)) {
            let first: String = name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
            self.g.text(&first, q, t(q.w * 0.38, W::Norm, t0.muted).center());
        }
        self.g.ring(q.cx(), q.cy(), rad - self.g.hair() / 2.0, t0.line2, self.g.hair());
    }

    pub fn scroll(&mut self, k: u64, view: R) -> f32 {
        let s = self.scrolls.entry(k).or_default();
        s.view = view;
        let max = (s.content - view.h).max(0.0);
        s.to = s.to.clamp(0.0, max);
        if self.p.motion && (s.to - s.at).abs() > 0.4 {
            let dt = self.dt.min(0.05);
            s.at += (s.to - s.at) * (1.0 - (-dt * 18.0).exp());
            self.moving = true;
        } else {
            s.at = s.to;
        }
        let at = s.at;
        self.areas.push((k, view.cut(&self.g.clip_rect())));
        self.g.clip(view);
        view.y - self.g.px(at)
    }

    pub fn scroll_end(&mut self, k: u64, content: f32, bar_x: f32) {
        self.g.unclip();
        let s = self.scrolls.entry(k).or_default();
        s.content = content;
        let (v, at) = (s.view, s.at);
        if content <= v.h + 0.5 {
            return;
        }
        let h = (v.h * v.h / content).max(28.0);
        let y = v.y + (v.h - h) * (at / (content - v.h)).clamp(0.0, 1.0);
        let q = r(bar_x, y, 10.0, h);
        let tid = k ^ 0xBA2;
        let p = self.press(tid, q, Cur::Arrow, "");
        let on = p.hov.max((self.down == tid) as u8 as f32);
        self.g.fill(r(q.x + 3.0, q.y + 2.0, 4.0, q.h - 4.0), 2.0, self.th.track.mix(self.th.knob, on * 0.5));
        self.bars.insert(tid, (k, h));
    }

    pub fn scroll_to(&mut self, k: u64, y: f32) {
        if let Some(s) = self.scrolls.get_mut(&k) {
            s.to = y;
            s.at = y;
        }
    }

    pub fn spinner(&mut self, cx: f32, cy: f32, size: f32, w: f32) {
        self.slow = true;
        let ph = (self.now / 0.7).fract() as f32;
        let c = self.th.text;
        self.g.spinner(cx, cy, size, w, c, ph);
    }

    pub fn field_text(&mut self, k: u64) -> String {
        self.fields.get(&k).map(Field::text).unwrap_or_default()
    }

    pub fn set_field(&mut self, k: u64, s: &str) {
        let f = self.fields.entry(k).or_default();
        if f.text() != s {
            f.set(s);
        }
    }
}
