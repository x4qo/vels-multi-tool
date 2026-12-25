use super::gfx::*;
use super::widgets::Sh;
use super::widgets::id;
use super::{App, Cur, Item};
use windows::Win32::Graphics::DirectWrite::*;

#[derive(Clone)]
pub struct Field {
    pub t: Vec<u16>,
    pub c: usize,
    pub a: usize,
    sx: f32,
    pub sy: f32,
    undo: Vec<(Vec<u16>, usize)>,
    redo: Vec<(Vec<u16>, usize)>,
    typing: bool,
    org: (f32, f32),
    st: T,
    w: f32,
    line: f32,
    pub rect: R,
    max: usize,
    digits: bool,
    secret: bool,
    chase: bool,
}

impl Default for Field {
    fn default() -> Self {
        Field {
            t: Vec::new(),
            c: 0,
            a: 0,
            sx: 0.0,
            sy: 0.0,
            undo: Vec::new(),
            redo: Vec::new(),
            typing: false,
            org: (0.0, 0.0),
            st: t(13.5, W::Norm, WHITE),
            w: 0.0,
            line: 0.0,
            rect: R::default(),
            max: 0,
            digits: false,
            secret: false,
            chase: true,
        }
    }
}

impl Field {
    pub fn text(&self) -> String {
        String::from_utf16_lossy(&self.t)
    }
    pub fn set(&mut self, s: &str) {
        self.t = s.encode_utf16().collect();
        self.c = self.t.len();
        self.a = self.c;
        self.sx = 0.0;
        self.sy = 0.0;
        self.undo.clear();
        self.redo.clear();
        self.chase = true;
    }
    fn shown(&self) -> String {
        if self.secret { "•".repeat(self.t.len()) } else { self.text() }
    }
    pub fn range(&self) -> (usize, usize) {
        (self.c.min(self.a), self.c.max(self.a))
    }
    fn mark(&mut self, typing: bool) {
        if !(typing && self.typing) {
            self.undo.push((self.t.clone(), self.c));
            if self.undo.len() > 100 {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
        self.typing = typing;
    }
    fn swap(&mut self, back: bool) -> bool {
        let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        let Some((t, c)) = from.pop() else { return false };
        to.push((std::mem::replace(&mut self.t, t), self.c));
        self.c = c.min(self.t.len());
        self.a = self.c;
        self.typing = false;
        true
    }
    pub fn insert(&mut self, s: &str, typing: bool) -> bool {
        let mut v: Vec<u16> = s.chars().filter(|c| self.line > 0.0 || !matches!(c, '\r' | '\n' | '\t')).filter(|c| *c != '\r').collect::<String>().encode_utf16().collect();
        if self.digits {
            v.retain(|c| (48..58).contains(c) || (*c == 45 && self.max == 9));
        }
        let (lo, hi) = self.range();
        if self.max > 0 {
            v.truncate(self.max.saturating_sub(self.t.len() - (hi - lo)));
        }
        if v.is_empty() && lo == hi {
            return false;
        }
        self.mark(typing);
        let n = v.len();
        self.t.splice(lo..hi, v);
        self.c = lo + n;
        self.a = self.c;
        true
    }
    fn step(&self, i: usize, by: isize, word: bool) -> usize {
        let n = self.t.len();
        let low = |i: usize| i < n && (0xDC00..0xE000).contains(&self.t[i]);
        let space = |i: usize| matches!(self.t[i], 32 | 9 | 10 | 45 | 46 | 47 | 58 | 61 | 63 | 38);
        let mut i = i as isize;
        let go = |i: isize| (i + by).clamp(0, n as isize);
        i = go(i);
        if low(i as usize) {
            i = go(i);
        }
        if word && !self.secret {
            if by < 0 {
                while i > 0 && space(i as usize) {
                    i -= 1;
                }
                while i > 0 && !space(i as usize - 1) {
                    i -= 1;
                }
            } else {
                while (i as usize) < n && !space(i as usize) {
                    i += 1;
                }
                while (i as usize) < n && space(i as usize) {
                    i += 1;
                }
            }
        } else if word {
            i = if by < 0 { 0 } else { n as isize };
        }
        i as usize
    }
    fn line_edge(&self, i: usize, end: bool) -> usize {
        if end { self.t[i..].iter().position(|c| *c == 10).map(|p| i + p).unwrap_or(self.t.len()) } else { self.t[..i].iter().rposition(|c| *c == 10).map(|p| p + 1).unwrap_or(0) }
    }
    pub fn word(&mut self) {
        self.a = self.step(self.c.min(self.t.len()) + (self.c < self.t.len()) as usize, -1, true).min(self.c);
        while self.c < self.t.len() && !matches!(self.t[self.c], 32 | 10) {
            self.c += 1;
        }
    }
    pub fn all(&mut self) {
        self.a = 0;
        self.c = self.t.len();
    }
    pub fn copied(&self) -> Option<String> {
        let (lo, hi) = self.range();
        (lo < hi && !self.secret).then(|| String::from_utf16_lossy(&self.t[lo..hi]))
    }
}

#[derive(Clone, Copy)]
pub struct F<'a> {
    pub icon: &'static str,
    pub ph: &'a str,
    pub max: usize,
    pub digits: bool,
    pub secret: bool,
    pub off: bool,
    pub right: bool,
    pub suffix: &'a str,
    pub lines: bool,
}

pub fn fld<'a>(icon: &'static str, ph: &'a str, max: usize) -> F<'a> {
    F { icon, ph, max, digits: false, secret: false, off: false, right: false, suffix: "", lines: false }
}

#[derive(Default, Clone, Copy)]
pub struct Ed {
    pub changed: bool,
    pub enter: bool,
    pub blur: bool,
}

fn point(l: &IDWriteTextLayout, at: usize) -> (f32, f32, f32) {
    let (mut x, mut y, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
    unsafe {
        let _ = l.HitTestTextPosition(at as u32, false, &mut x, &mut y, &mut m);
    }
    (x, y, m.height)
}

impl App {
    pub fn field(&mut self, k: u64, q: R, o: F) -> Ed {
        let t0 = self.th;
        let focus = self.focus == k && !o.off;
        self.press(k, q, if o.off { Cur::No } else { Cur::Beam }, "");
        if !o.off {
            self.tabs.push(k);
        }
        let fv = self.anim(k ^ 0x11, focus as u8 as f32, 150.0, Ease2);
        if fv > 0.0 {
            let rad = self.rad(9.0, if o.lines { Sh::Small } else { Sh::Pill });
            self.g.stroke(q.inset(-3.0), if rad > 50.0 { rad } else { rad + 3.0 }, t0.text.a(0.063 * fv), 3.0);
        }
        let rad = self.rad(if o.lines { 10.0 } else { 9.0 }, if o.lines { Sh::Small } else { Sh::Pill });
        self.g.boxed(q, rad, t0.bg2, t0.line2.mix(t0.focus, fv));
        let mut x = q.x + if o.lines { 12.0 } else { 11.0 };
        let mut right = q.right() - if o.lines { 12.0 } else { 11.0 };
        if !o.icon.is_empty() {
            self.g.icon(o.icon, r(x, q.cy() - 7.5, 15.0, 15.0), t0.dim);
            x += 23.0;
        }
        if !o.suffix.is_empty() {
            let st = t(11.5, W::Norm, t0.dim);
            let w = self.g.width(o.suffix, st);
            self.g.text(o.suffix, r(right - w, q.y, w, q.h), st);
            right -= w + 4.0;
        }
        let st = t(if o.lines { 12.0 } else { 13.5 }, W::Norm, t0.text).raw();
        let (w, line) = (right - x, if o.lines { 18.6 } else { 0.0 });
        let view = if o.lines { r(x - 1.0, q.y + 1.0, w + 2.0, q.h - 2.0) } else { r(x - 1.0, q.y, w + 2.0, q.h) };
        let mut f = std::mem::take(self.fields.entry(k).or_default());
        (f.st, f.w, f.line, f.rect, f.max, f.digits, f.secret) = (st, w, line, q, o.max, o.digits, o.secret);
        f.c = f.c.min(f.t.len());
        f.a = f.a.min(f.t.len());
        if let Some(l) = self.g.edit_layout(&f.shown(), st, w, line) {
            let mut m = DWRITE_TEXT_METRICS::default();
            unsafe {
                let _ = l.GetMetrics(&mut m);
            }
            let (cx, cy, ch) = point(&l, f.c);
            if o.lines {
                let maxs = (m.height + 20.0 - q.h).max(0.0);
                if f.chase && focus {
                    f.sy = f.sy.clamp((cy + ch + 20.0 - q.h).max(0.0), cy.max(0.0));
                }
                f.sy = f.sy.min(maxs).max(0.0);
                f.org = (x, q.y + 10.0 - f.sy);
                self.areas.push((k, q));
            } else {
                let tw = m.widthIncludingTrailingWhitespace;
                if focus && f.chase {
                    f.sx = f.sx.clamp((cx - w + 1.0).max(0.0), cx.max(0.0));
                }
                if !focus {
                    f.sx = 0.0;
                }
                f.sx = f.sx.min((tw - w + 1.0).max(0.0));
                let off = if o.right { (w - tw).max(0.0) } else { 0.0 };
                f.org = (x + off - f.sx, q.y + (q.h - m.height) / 2.0);
            }
            f.chase = false;
            self.g.clip(view);
            if f.t.is_empty() {
                let mut ps = T { c: t0.dim, raw: false, ..st };
                if o.lines {
                    self.g.para(o.ph, x, q.y + 10.0, w, ps, line, 0);
                } else {
                    if o.right {
                        ps = ps.right();
                    }
                    self.g.text(o.ph, r(x, q.y, w, q.h), ps);
                }
            }
            let (lo, hi) = f.range();
            if focus && lo < hi && !self.g.mute {
                let mut n = 0u32;
                let mut ms = vec![DWRITE_HIT_TEST_METRICS::default(); 64];
                unsafe {
                    if l.HitTestTextRange(lo as u32, (hi - lo) as u32, f.org.0, f.org.1, Some(&mut ms), &mut n).is_err() {
                        ms = vec![DWRITE_HIT_TEST_METRICS::default(); n as usize];
                        let _ = l.HitTestTextRange(lo as u32, (hi - lo) as u32, f.org.0, f.org.1, Some(&mut ms), &mut n);
                    }
                }
                for m in ms.iter().take(n as usize) {
                    self.g.fill(r(m.left, m.top, m.width.max(3.0), m.height), 0.0, t0.blue.a(0.38));
                }
            }
            self.g.draw_layout(&l, f.org.0, f.org.1, if o.off { t0.dim } else { t0.text });
            if focus && lo == hi && self.active && ((self.now - self.blink) / 0.53) as i64 % 2 == 0 {
                self.g.fill(r(f.org.0 + cx, f.org.1 + cy + 1.0, self.g.hair().max(1.0), ch - 2.0), 0.0, t0.text);
            }
            self.g.unclip();
            if focus {
                self.caret = Some((f.org.0 + cx, f.org.1 + cy, ch));
            }
        }
        self.fields.insert(k, f);
        Ed { changed: self.ev.changed == k, enter: self.ev.enter == k, blur: self.ev.blur == k }
    }

    pub fn focus_on(&mut self, k: u64, all: bool) {
        if self.focus != k {
            if self.focus != 0 {
                self.ev.blur = self.focus;
            }
            self.focus = k;
            if let Some(f) = self.fields.get_mut(&k) {
                f.a = f.c;
                f.chase = true;
            }
        }
        if all && let Some(f) = self.fields.get_mut(&k) {
            f.all();
        }
        self.blink = self.now;
    }

    pub fn field_point(&mut self, k: u64, x: f32, y: f32, extend: bool) {
        let Some(f) = self.fields.get(&k) else { return };
        let (s, st, w, line, org) = (f.shown(), f.st, f.w, f.line, f.org);
        let Some(l) = self.g.edit_layout(&s, st, w, line) else { return };
        let (mut tr, mut ins, mut m) = (Default::default(), Default::default(), DWRITE_HIT_TEST_METRICS::default());
        unsafe {
            let _ = l.HitTestPoint(x - org.0, if line > 0.0 { y - org.1 } else { 2.0 }, &mut tr, &mut ins, &mut m);
        }
        let at = m.textPosition as usize + if windows::core::BOOL::as_bool(tr) { m.length as usize } else { 0 };
        let f = self.fields.get_mut(&k).unwrap();
        f.c = at.min(f.t.len());
        if !extend {
            f.a = f.c;
        }
        f.typing = false;
        f.chase = true;
        self.blink = self.now;
    }

    pub fn field_key(&mut self, vk: u16, ctrl: bool, shift: bool) -> bool {
        let k = self.focus;
        self.blink = self.now;
        let Some(f) = self.fields.get_mut(&k) else { return false };
        let (lo, hi) = f.range();
        let mut to = None;
        let mut changed = false;
        f.chase = true;
        match vk {
            0x25 => to = Some(if lo < hi && !shift { lo } else { f.step(f.c, -1, ctrl) }),
            0x27 => to = Some(if lo < hi && !shift { hi } else { f.step(f.c, 1, ctrl) }),
            0x24 => to = Some(if ctrl { 0 } else { f.line_edge(f.c, false) }),
            0x23 => to = Some(if ctrl { f.t.len() } else { f.line_edge(f.c, true) }),
            0x26 | 0x28 if f.line > 0.0 => {
                let (s, st, w, line, org, c) = (f.shown(), f.st, f.w, f.line, f.org, f.c);
                if let Some(l) = self.g.edit_layout(&s, st, w, line) {
                    let (x, y, h) = point(&l, c);
                    let ny = if vk == 0x26 { y - h / 2.0 } else { y + h * 1.5 };
                    self.field_point(k, org.0 + x, org.1 + ny, shift);
                }
                return true;
            }
            0x08 | 0x2E => {
                if lo < hi {
                    changed = f.insert("", false);
                } else {
                    let e = f.step(f.c, if vk == 8 { -1 } else { 1 }, ctrl);
                    if e != f.c {
                        f.mark(true);
                        let (a, z) = (e.min(f.c), e.max(f.c));
                        f.t.drain(a..z);
                        f.c = a;
                        f.a = a;
                        changed = true;
                    }
                }
            }
            0x41 if ctrl => f.all(),
            0x5A if ctrl => changed = f.swap(!shift),
            0x59 if ctrl => changed = f.swap(false),
            0x43 | 0x58 if ctrl => {
                let c = f.copied();
                if let Some(s) = c {
                    if vk == 0x58 {
                        changed = f.insert("", false);
                    }
                    super::win::copy(&s);
                }
            }
            0x56 if ctrl => {
                if let Some(s) = super::win::paste() {
                    changed = f.insert(&s, false);
                }
            }
            0x0D if f.line > 0.0 => changed = f.insert("\n", false),
            _ => return false,
        }
        if let Some(to) = to {
            f.c = to;
            f.typing = false;
            if !shift {
                f.a = to;
            }
        }
        if changed {
            self.ev.changed = k;
        }
        true
    }

    pub fn field_char(&mut self, s: &str) {
        self.blink = self.now;
        if let Some(f) = self.fields.get_mut(&self.focus) {
            f.chase = true;
            if f.insert(s, true) {
                self.ev.changed = self.focus;
            }
        }
    }

    pub fn field_menu(&mut self, k: u64, x: f32, y: f32) {
        let Some(f) = self.fields.get(&k) else { return };
        let has = f.copied().is_some();
        let key = move |vk: u16| move |a: &mut App| {
            a.focus = k;
            a.field_key(vk, true, false);
            a.ev.changed = k;
        };
        self.menu(
            r(x, y, 0.0, 0.0),
            id("fieldmenu", 0),
            vec![
                Item::new("external", "Cut", key(0x58)).off(!has),
                Item::new("clipboard", "Copy", key(0x43)).off(!has),
                Item::new("file", "Paste", key(0x56)),
                Item::new("check", "Select all", key(0x41)),
            ],
            190.0,
            false,
        );
    }
}

#[allow(non_upper_case_globals)]
const Ease2: super::widgets::Ease = super::widgets::Ease::Out;

#[cfg(test)]
mod tests {
    use super::*;

    fn with(s: &str) -> Field {
        let mut f = Field::default();
        f.set(s);
        f
    }

    #[test]
    fn typing_undo_and_limits() {
        let mut f = Field { max: 5, ..with("") };
        for c in ["a", "b", "c", "d", "e", "f"] {
            f.insert(c, true);
        }
        assert_eq!(f.text(), "abcde");
        assert!(f.swap(true));
        assert_eq!(f.text(), "");
        assert!(f.swap(false));
        assert_eq!(f.text(), "abcde");
        let mut d = Field { digits: true, max: 20, ..with("") };
        d.insert("12a-3\n4", false);
        assert_eq!(d.text(), "1234");
    }

    #[test]
    fn word_moves_and_emoji() {
        let f = with("one two😀x");
        assert_eq!(f.step(0, 1, true), 4);
        assert_eq!(f.step(7, 1, false), 9);
        assert_eq!(f.step(9, -1, false), 7);
        let mut g = with("hello there");
        g.c = 2;
        g.a = 2;
        g.word();
        assert_eq!(g.copied().as_deref(), Some("hello"));
        let mut s = Field { secret: true, ..with("pass") };
        s.all();
        assert_eq!(s.copied(), None);
    }
}
