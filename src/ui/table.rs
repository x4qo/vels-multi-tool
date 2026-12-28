use super::modals::M;
use super::theme::Radius;
use super::widgets::*;
use super::*;

#[derive(Default, Clone)]
pub struct Geo {
    pub view: R,
    pub top: f32,
    pub h: f32,
    pub ids: Vec<i64>,
    pub open: bool,
}

const BG: u64 = id("listbg", 0);

impl App {
    pub fn visible(&mut self) -> Vec<usize> {
        let q = self.field_text(SEARCH).trim().to_lowercase();
        let g = self.group.clone();
        self.s
            .accs
            .iter()
            .enumerate()
            .filter(|(_, a)| match &g {
                Some(g) if *g != a.group => false,
                _ => q.is_empty() || [&a.user, &a.alias, &a.group].iter().any(|s| s.to_lowercase().contains(&q)) || a.id.to_string().contains(&q),
            })
            .map(|(i, _)| i)
            .collect()
    }

    pub fn groups(&self) -> Vec<(String, usize)> {
        let mut m = std::collections::BTreeMap::<String, usize>::new();
        for a in self.s.accs.iter().filter(|a| !a.group.is_empty()) {
            *m.entry(a.group.clone()).or_default() += 1;
        }
        let mut v: Vec<_> = m.into_iter().collect();
        v.sort_by_key(|g| g.0.to_lowercase());
        v
    }

    fn row_y(&self, i: usize) -> f32 {
        self.list.top + i as f32 * (self.list.h + 2.0)
    }

    pub fn list_down(&mut self, hit: u64, shift: bool, ctrl: bool) {
        let g = self.list.clone();
        for (k, a) in g.ids.iter().enumerate() {
            if hit == id("grip", *a) && self.field_text(SEARCH).trim().is_empty() {
                self.drag = Some((*a, k, k));
                return;
            }
        }
        let row = g.ids.iter().copied().find(|a| hit == id("row", *a));
        if (row.is_some() || hit == BG) && g.open && !shift && !ctrl {
            self.mark = Some(Marquee {
                start: (self.mx, self.my),
                start_c: self.my - g.top,
                add: row.is_none_or(|a| !self.sel.contains(&a)),
                base: if row.is_some() { self.sel.clone() } else { HashSet::new() },
                on: false,
                row,
                shift,
            });
        }
    }

    pub fn list_move(&mut self) -> bool {
        let g = self.list.clone();
        let y = self.my;
        if let Some((_, _, slot)) = &mut self.drag {
            *slot = g.ids.len();
            for k in 0..g.ids.len() {
                if y < g.top + k as f32 * (g.h + 2.0) + g.h / 2.0 {
                    *slot = k;
                    break;
                }
            }
            return true;
        }
        let Some(m) = &mut self.mark else { return false };
        if !m.on {
            if (y - m.start.1).abs() < 6.0 && (self.mx - m.start.0).abs() < 6.0 {
                return false;
            }
            m.on = true;
        }
        let y0 = m.start_c + g.top;
        let (lo, hi) = (y0.min(y), y0.max(y));
        let mut sel = m.base.clone();
        for (k, a) in g.ids.iter().enumerate() {
            let top = g.top + k as f32 * (g.h + 2.0);
            if top + g.h > lo && top < hi {
                if m.add {
                    sel.insert(*a);
                } else {
                    sel.remove(a);
                }
                self.last_click = Some(*a);
            }
        }
        self.sel = sel;
        true
    }

    pub fn list_up(&mut self) -> bool {
        if let Some((a, from, slot)) = self.drag.take() {
            let g = self.list.clone();
            let at = |a: i64| self.s.accs.iter().position(|x| x.id == a);
            if slot != from && slot != from + 1 {
                let want = if slot < g.ids.len() { at(g.ids[slot]) } else { g.ids.last().and_then(|l| at(*l)).map(|i| i + 1) };
                if let (Some(f), Some(t)) = (at(a), want) {
                    accounts::move_to(f, if t > f { t - 1 } else { t });
                }
            }
            return true;
        }
        self.mark.take().is_some_and(|m| m.on)
    }

    fn toggle_row(&mut self, a: i64, shift: bool) {
        let ids = self.list.ids.clone();
        let at = |x: i64| ids.iter().position(|i| *i == x);
        if shift && let (Some(p), Some(q)) = (self.last_click.and_then(at), at(a)) {
            self.sel.extend(&ids[p.min(q)..=p.max(q)]);
        } else if !self.sel.remove(&a) {
            self.sel.insert(a);
        }
        self.last_click = Some(a);
    }

    pub fn open_web(&mut self, ids: Vec<i64>) {
        if login::chrome().is_none() {
            self.open(M::Chrome(false));
        } else {
            login::open_web(ids);
        }
    }

    pub fn browser_login(&mut self) {
        if login::chrome().is_none() {
            self.open(M::Chrome(true));
        } else {
            self.login_hidden = false;
            login::sign_in();
        }
    }

    pub fn copy_from(&mut self, a: i64, what: u8) {
        let Some(x) = accounts::get(a) else { return };
        if what >= 2 && x.password.is_empty() {
            return self.ask_password(a, what);
        }
        let (v, n) = match what {
            0 => (x.cookie, "Cookie"),
            1 => (x.username, "Username"),
            2 => (x.password, "Password"),
            _ => (format!("{}:{}", x.username, x.password), "Username and password"),
        };
        if win::copy(&v) {
            self.toast('v', &format!("{n} copied."));
        } else {
            self.toast('!', "Could not copy that. Try again.");
        }
    }

    fn row_menu(&mut self, anchor: R, from: u64, a: i64) {
        let Some(x) = self.row(a) else { return };
        let s = self.s.clone();
        let pri = s.accs.iter().filter(|a| a.pri).count();
        let bulk = self.sel.contains(&a) && self.sel.len() > 1;
        let ids = if bulk { self.picked() } else { vec![a] };
        let many = if ids.len() > 1 { format!(" ({})", ids.len()) } else { String::new() };
        let all = ids.iter().all(|i| s.accs.iter().any(|a| a.id == *i && a.pri));
        let n = |s: &str| format!("{s}{many}");
        let go = |f: fn(&mut App, Vec<i64>)| {
            let ids = ids.clone();
            move |x: &mut App| f(x, ids.clone())
        };
        let to = move |t: usize| {
            move |_: &mut App| {
                if let Some(f) = accounts::index_of(a) {
                    accounts::move_to(f, t);
                }
            }
        };
        let pr = ids.clone();
        let items = vec![
            Item::new("play", n("Launch"), go(|_, i| launch::launch_selected(&i))),
            Item::new("globe", n("Open in browser"), go(|a, i| a.open_web(i))),
            Item::new("star", n(if all { "Remove priority" } else { "Prioritise" }), move |_| accounts::set_priority(&pr, !all)),
            Item::new("top", "Move to top", to(if x.pri { 0 } else { pri })),
            Item::new("bottom", "Move to bottom", to(if x.pri { pri - 1 } else { s.accs.len() - 1 })),
            Item::sep(),
            Item::new("cookie", "Copy cookie", move |x| x.copy_from(a, 0)),
            Item::new("user", "Copy username", move |x| x.copy_from(a, 1)),
            Item::new("key", "Copy password", move |x| x.copy_from(a, 2)),
            Item::new("key", "Copy user:pass", move |x| x.copy_from(a, 3)),
            Item::sep(),
            Item::new("folder", if bulk { n("Set group") } else if x.group.is_empty() { "Add to group".into() } else { format!("Group: {}", x.group) }, go(|a, i| a.ask_group(i))),
            Item::new("gauge", n("FPS limit"), go(|a, i| a.ask_fps(i))).meta(if bulk { String::new() } else if x.fps > 0 { format!("{} FPS", x.fps) } else { "Default".into() }),
            Item::new("shield", n("Privacy settings"), go(|a, i| a.ask_privacy(i))),
            Item::new("pencil", "Edit alias & password", move |x| x.ask_edit(a)),
            Item::new("trash", n("Remove account"), go(|a, i| a.ask_delete(i))).danger(),
        ];
        self.menu(anchor, from, items, 220.0, true);
    }

    fn edge_scroll(&mut self) {
        let v = self.list.view;
        let on = self.drag.is_some() || self.mark.as_ref().is_some_and(|m| m.on);
        if !on || self.g.mute {
            return;
        }
        let edge = 44.0;
        let d = if self.my < v.y + edge { -(v.y + edge - self.my) / 4.0 } else { (self.my - (v.bottom() - edge)).max(0.0) / 4.0 };
        if d == 0.0 {
            return;
        }
        self.moving = true;
        if let Some(s) = self.scrolls.get_mut(&LIST) {
            s.to = (s.to + d.clamp(-14.0, 14.0)).clamp(0.0, (s.content - s.view.h).max(0.0));
            s.at = s.to;
        }
        self.list_move();
    }

    pub fn accounts_card(&mut self, q: R, wide: bool) {
        let t0 = self.th;
        let s = self.s.clone();
        let tight = self.p.compact;
        let rad = self.rad(14.0, Sh::Card);
        self.g.boxed(q, rad, t0.card, t0.line);
        self.caps.push((q, rad));
        if t0.xmas {
            let c = hex(0x0b1531);
            self.g.grad(r(q.x + 1.0, q.y + q.h * 0.4, q.w - 2.0, q.h * 0.6 - 1.0), rad - 1.0, c.a(0.0), c.a(0.5), true);
        }
        let hair = self.g.hair();
        let py = if tight { 9.0 } else { 12.0 };
        let n = self.sel.len();
        let y = q.y + 1.0 + py;
        let mut x = q.x + 15.0;
        let ht = t(15.0, W::Name, t0.text).track(-0.015);
        let tw = self.g.width("Accounts", ht);
        self.g.text("Accounts", r(x, y, tw + 2.0, 32.0), ht);
        x += tw + 10.0;
        let cs = t(11.5, W::Btn, t0.soft).tnum();
        let cw = (self.g.width(&s.accs.len().to_string(), cs) + 16.0).max(24.0);
        self.g.boxed(r(x, y + 6.0, cw, 20.0), 10.0, t0.sk, t0.line2);
        self.g.text(&s.accs.len().to_string(), r(x, y + 6.0, cw, 20.0), cs.center());
        x += cw + 10.0;
        let ids = self.picked();
        let all = n > 0 && s.accs.iter().filter(|a| self.sel.contains(&a.id)).all(|a| a.pri);
        let names = [if all { "Unprioritise" } else { "Prioritise" }, "Group", "Browser", "Delete"];
        let mut bs = [
            btn(names[0]).icon("star").sm().off(n == 0),
            btn(names[1]).icon("folder").sm().off(n == 0),
            btn(names[2]).icon("globe").sm().k(K::Good).off(n == 0),
            btn(names[3]).icon("trash").sm().k(K::Danger).off(n == 0),
        ];
        let mut ws = bs.map(|b| self.btn_w(&b));
        if q.right() - 55.0 - ws.iter().sum::<f32>() - x < 150.0 {
            for i in 0..4 {
                bs[i].s = "";
                bs[i].tip = names[i];
                ws[i] = 32.0;
            }
        }
        let mut bx = q.right() - 15.0 - ws.iter().sum::<f32>() - 30.0;
        let sw = 230f32.min(bx - 10.0 - x);
        if self.field(SEARCH, r(x, y, sw, 32.0), fld("search", "Search accounts", 60)).changed {
            self.scroll_to(LIST, 0.0);
        }
        for (i, b) in bs.into_iter().enumerate() {
            if self.btn(id("acth", i as i64), r(bx, y + 2.0, ws[i], 28.0), b) {
                match i {
                    0 => accounts::set_priority(&ids, !all),
                    1 => self.ask_group(ids.clone()),
                    2 => self.open_web(ids.clone()),
                    _ => self.ask_delete(ids.clone()),
                }
            }
            bx += ws[i] + 10.0;
        }
        let mut y = y + 32.0 + py;
        self.g.fill(r(q.x, y, q.w, hair), 0.0, t0.line);
        y += 1.0;
        y = self.group_bar(q, y);
        let hh = if tight { 28.0 } else { 34.0 };
        let last = if wide { 62.0 } else { 56.0 };
        self.g.fill(r(q.x + hair, y, q.w - 2.0 * hair, hh), 0.0, t0.bg2);
        self.g.fill(r(q.x, y + hh, q.w, hair), 0.0, t0.line);
        let cols = |x0: f32, w: f32| {
            let c5 = x0 + w - 104.0;
            let c4 = c5 - 8.0 - last;
            let c3 = x0 + 100.0;
            [x0, x0 + 30.0, x0 + 62.0, c3, c4, c5]
        };
        let (rx, rw) = (q.x + 7.0, q.w - 14.0);
        let c = cols(rx + 14.0, rw - 28.0);
        let vis = self.visible();
        let on = vis.iter().filter(|i| self.sel.contains(&s.accs[**i].id)).count();
        let full = !vis.is_empty() && on == vis.len();
        if self.check(id("all", 0), c[1], y + hh / 2.0, full as i32 as f32, on > 0 && !full, "Select all") {
            for i in &vis {
                if full {
                    self.sel.remove(&s.accs[*i].id);
                } else {
                    self.sel.insert(s.accs[*i].id);
                }
            }
        }
        let hs = t(10.5, W::Norm, t0.dim).track(0.07);
        self.g.text("#", r(c[2], y, 30.0, hh), hs.center());
        self.g.text("ACCOUNT", r(c[3], y, 120.0, hh), hs);
        self.g.text("PRIORITY", r(c[4] - 8.0, y, last + 16.0, hh), hs.center());
        self.g.text("ACTIONS", r(c[5], y, 104.0, hh), hs.right());
        y += hh + 1.0;

        let fh = 36.0;
        let fy = q.bottom() - fh;
        self.g.fill(r(q.x, fy - 1.0, q.w, hair), 0.0, t0.line);
        let mut fx = q.x + 17.0;
        let (d, m) = (t(11.5, W::Norm, t0.dim), t(11.5, W::Bold, t0.muted));
        let foot: [(&'static str, &str, &str); 3] =
            [("grip", "Drag", " to reorder"), ("star", "Priority", " accounts stay on top and launch first"), ("mouse", "Shift-click", " to select a range")];
        for (i, (ic, a, z)) in foot.into_iter().enumerate() {
            if i == 2 && self.g.wh().0 <= 1320.0 {
                break;
            }
            let fw = self.g.width(a, m) + self.g.width(z, d) + 18.0;
            if fx + fw > q.right() - 10.0 {
                break;
            }
            self.g.icon(ic, r(fx, fy + 11.0, 13.0, 13.0), t0.dim);
            fx = self.runs(fx + 18.0, fy, fh - 1.0, &[(a, m), (z, d)]) + 14.0;
        }

        let view = r(q.x + hair, y, q.w - 2.0 * hair, fy - 1.0 - y);
        let rh = if tight { 42.0 } else { 52.0 };
        self.list.view = view;
        self.list.h = rh;
        self.list.open = !vis.is_empty();
        self.list.ids = vis.iter().map(|i| s.accs[*i].id).collect();
        self.edge_scroll();
        self.press(BG, view, Cur::Arrow, "");
        let y0 = self.scroll(LIST, view) + 6.0;
        self.list.top = y0;
        if self.ev.click == BG && vis.len() > 0 && !self.shift {
            self.sel.clear();
        }
        if vis.is_empty() {
            self.empty_list(view, s.accs.is_empty());
            self.scroll_end(LIST, 0.0, 0.0);
            return;
        }
        let drag = self.drag;
        let filtered = !self.field_text(SEARCH).trim().is_empty();
        for (k, i) in vis.iter().enumerate() {
            let ry = y0 + k as f32 * (rh + 2.0);
            if ry > view.bottom() || ry + rh < view.y {
                continue;
            }
            let a = &s.accs[*i];
            let rq = r(rx, ry, rw, rh);
            let keep = self.g.alpha;
            let e = ease(Ease::Out, self.since(SWAP, (k.min(16) as f32) * 22.0, 420.0));
            self.g.alpha *= e;
            let lift = e < 1.0;
            if lift {
                self.g.push(1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 10.0 * (1.0 - e));
            }
            if drag.is_some_and(|d| d.0 == a.id) {
                self.g.alpha *= 0.35;
            }
            self.draw_row(a, *i, rq, c, last, filtered);
            if lift {
                self.g.pop();
            }
            self.g.alpha = keep;
        }
        if let Some((_, from, slot)) = drag
            && slot != from
            && slot != from + 1
        {
            let ly = self.row_y(slot) - 2.0;
            let lq = r(rx + 4.0, ly, rw - 8.0, 2.0);
            if self.p.glow {
                self.g.shadow(lq, 1.0, 0.0, 12.0, 0.0, WHITE.a(0.5));
            }
            self.g.fill(lq, 1.0, t0.accent);
            self.g.dot(lq.x, lq.cy(), 4.0, t0.accent);
        }
        if let Some((st, sc)) = self.mark.as_ref().filter(|m| m.on).map(|m| (m.start, m.start_c)) {
            let a = r(st.0.min(self.mx), (sc + y0).min(self.my), (st.0 - self.mx).abs(), (sc + y0 - self.my).abs()).cut(&view);
            self.g.boxed(a, 3.0, t0.accent.a(0.12), t0.accent2);
        }
        let end = vis.len() as f32 * (rh + 2.0) + 14.0;
        self.scroll_end(LIST, end, q.right() - 11.0);
    }

    pub fn check(&mut self, k: u64, x: f32, cy: f32, v: f32, some: bool, tip: &str) -> bool {
        let q = r(x, cy - 9.0, 18.0, 18.0);
        let p = self.press(k, q.inset(-4.0), Cur::Hand, tip);
        self.check_box(k, q, v, some, p.hov);
        p.click
    }

    fn check_box(&mut self, k: u64, q: R, v: f32, some: bool, hov: f32) {
        let t0 = self.th;
        let a = self.anim(k ^ 0x22, v, 200.0, Ease::Out);
        let pop = self.anim(k ^ 0x23, v, 340.0, Ease::Spring);
        let rad = if self.p.radius == Radius::Sharp { 3.0 } else { 5.0 };
        let off = if some { t0.edge } else { NONE };
        self.g.fill(q, rad, off.mix(t0.accent, a));
        self.g.stroke(q, rad, if some { t0.edge } else { t0.track.mix(t0.knob, 0.25 + hov * 0.45) }.mix(t0.accent, a), 1.5);
        if a > 0.0 {
            let z = 12.0 * (0.3 + 0.7 * pop);
            self.g.icon_ex("check", q.mid(z, z), t0.ink.a(a), 3.2, NONE, -18.0 * (1.0 - pop));
        } else if some {
            self.g.fill(r(q.x + 5.0, q.cy() - 1.0, 8.0, 2.0), 1.0, WHITE);
        }
    }

    fn pill(&mut self, x: f32, cy: f32, room: f32, s: &str, bg: C, line: C, fg: C, dot: bool, tip: &str) -> f32 {
        let st = t(10.0, W::Btn, fg).tnum();
        let lead = if dot { 10.0 } else { 0.0 };
        let w = (self.g.width(s, st) + 16.0 + lead).ceil().min(room);
        if w < 30.0 {
            return 0.0;
        }
        let q = r(x, cy - 8.5, w, 17.0);
        self.press(sid("pill", s) ^ cy.to_bits() as u64, q, Cur::Arrow, tip);
        let rad = if self.p.radius == Radius::Sharp { 3.0 } else { 5.0 };
        self.g.boxed(q, rad, bg, line);
        if dot {
            self.g.dot(q.x + 9.5, cy, 4.5, fg.a(0.18));
            self.g.dot(q.x + 9.5, cy, 2.5, fg);
        }
        self.g.text(s, r(q.x + 8.0 + lead, q.y, w - 15.0 - lead, 17.0), st);
        w
    }

    fn draw_row(&mut self, a: &Row, i: usize, q: R, c: [f32; 6], last: f32, filtered: bool) {
        let t0 = self.th;
        let k = id("row", a.id);
        let on = self.sel.contains(&a.id);
        let p = self.press(k, q, Cur::Arrow, "");
        let keys = [id("grip", a.id), id("star", a.id), id("rplay", a.id), id("rweb", a.id), id("rmore", a.id)];
        let over = q.has(self.mx, self.my) && self.pop.is_none() && self.mark.as_ref().is_none_or(|m| !m.on) && self.drag.is_none() && self.hover != 0;
        let hov = self.anim(k ^ 0x44, over as u8 as f32, 200.0, Ease::Out);
        let sv = self.anim(k ^ 0x45, on as u8 as f32, 260.0, Ease::Out);
        let rad = match self.p.radius {
            Radius::Sharp => 3.0,
            Radius::Round => 14.0,
            _ => 10.0,
        };
        self.g.fill(q, rad, NONE.mix(t0.row, hov).mix(t0.picked, sv));
        let bar = self.anim(k ^ 0x46, (on || a.pri) as u8 as f32, 360.0, Ease::Spring);
        if bar > 0.0 {
            let h = (q.h - 24.0) * bar;
            self.g.fill(r(q.x, q.cy() - h / 2.0, 3.0, h), 1.5, if on { t0.accent } else { t0.amber.a(0.7) });
        }
        let cy = q.cy();
        if !filtered {
            let gq = r(c[0], cy - 16.0, 22.0, 32.0);
            let g = self.press(keys[0], gq, Cur::Grab, "Drag to reorder");
            self.g.fill(gq, 6.0, NONE.mix(t0.hover, g.hov));
            self.g.icon("grip", gq.mid(14.0, 14.0), t0.dim.mix(t0.text, g.hov));
        }
        self.check_box(k ^ 0x9, r(c[1], cy - 9.0, 18.0, 18.0), on as u8 as f32, false, hov * 0.5);
        self.g.text(&(i + 1).to_string(), r(c[2], q.y, 30.0, q.h), t(12.0, W::Btn, t0.dim).tnum().center());
        let av = if self.p.compact { 28.0 } else { 34.0 };
        let name = if self.p.anon { format!("Account {}", i + 1) } else { a.name.clone() };
        let anon = self.p.anon;
        self.avatar(r(c[3], cy - av / 2.0, av, av), a.avatar.as_ref(), &a.name, anon);
        let x = c[3] + av + 11.0;
        let end = c[4] - 8.0;
        let ns = t(14.5, W::Name, t0.text).track(-0.005);
        let nw = self.g.width(&name, ns).ceil() + 1.0;
        let (ny, uy) = if self.p.compact { (cy - 17.0, cy + 1.0) } else { (cy - 18.0, cy + 1.5) };
        let mut pills: Vec<(String, C, C, C, bool, String)> = Vec::new();
        if !a.group.is_empty() {
            pills.push((a.group.clone(), t0.sk, t0.line2, t0.muted, false, format!("Group: {}", a.group)));
        }
        if a.moderated {
            let red = if t0.light { t0.red } else { WHITE };
            pills.push(("Moderated".into(), t0.bad_bg, t0.bad_line, red, false, "Roblox has moderated (banned) this account".into()));
        }
        if a.fps > 0 {
            pills.push((format!("{} FPS", a.fps), t0.warn_bg, t0.warn_line, t0.amber, false, format!("This account launches limited to {} FPS", a.fps)));
        }
        if a.pid > 0 {
            pills.push((format!("PID {}", a.pid), t0.good_bg, t0.good_line, t0.green, true, format!("Running — Roblox process {}", a.pid)));
        }
        let mut need = 0.0;
        for p in &pills {
            need += (self.g.width(&p.0, t(10.0, W::Btn, WHITE).tnum()) + if p.4 { 26.0 } else { 16.0 }).min(110.0) + 7.0;
        }
        let nw = nw.min((end - x - need).max(60.0));
        self.g.text(&name, r(x, ny, nw, 19.0), ns);
        let mut px = x + nw + 7.0;
        for (s, bg, ln, fg, dot, tip) in &pills {
            let room = (end - px).min(110.0);
            px += self.pill(px, ny + 9.5, room, s, *bg, *ln, *fg, *dot, tip) + 7.0;
        }
        let sub = if anon {
            "ID ••••••••".to_string()
        } else if a.alias.is_empty() {
            format!("ID {}", a.id)
        } else {
            format!("@{}", a.user)
        };
        self.g.text(&sub, r(x, uy, end - x, 16.0), t(11.5, W::Norm, t0.dim));

        let sq = r(c[4] + last / 2.0 - 15.0, cy - 15.0, 30.0, 30.0);
        let st = self.press(keys[1], sq, Cur::Hand, if a.pri { "Remove priority" } else { "Prioritise: keep at the top and launch first" });
        let squash = self.squash(keys[1], sq, st.down, 0.8);
        self.g.fill(sq, 8.0, NONE.mix(t0.hover, st.hov));
        let pv = self.anim(k ^ 0x47, a.pri as u8 as f32, 350.0, Ease::Spring);
        let sc = t0.dim.mix(t0.amber, st.hov.max(pv.clamp(0.0, 1.0)));
        let z = 15.0 * (1.0 + 0.12 * pv);
        self.g.icon_ex("star", sq.mid(z, z), sc, 2.0, NONE.mix(t0.amber, pv.clamp(0.0, 1.0)), 0.0);
        if squash {
            self.g.pop();
        }
        let acts: [(&'static str, &str); 3] = [("play", "Launch into the current place"), ("globe", "Open in browser"), ("more", "More")];
        let mut hit = [false; 3];
        let mut more = R::default();
        for (n, (ic, tip)) in acts.into_iter().enumerate() {
            let bq = r(c[5] + 12.0 + n as f32 * 32.0, cy - 14.0, 28.0, 28.0);
            let b = self.press(keys[n + 2], bq, Cur::Hand, tip);
            let z = self.squash(keys[n + 2], bq, b.down, 0.88);
            let good = n == 0;
            let rad = self.rad(8.0, Sh::Tile);
            let bg = NONE.mix(t0.panel2, hov).mix(if good { t0.good_bg } else { t0.hover }, b.hov);
            let ln = NONE.mix(t0.line2, hov).mix(if good { t0.good_line } else { t0.edge }, b.hov);
            self.g.boxed(bq, rad, bg, ln);
            self.g.icon(ic, bq.mid(15.0, 15.0), t0.muted.mix(if good { t0.green } else { t0.text }, b.hov));
            if z {
                self.g.pop();
            }
            hit[n] = b.click;
            more = bq;
        }
        if st.click {
            accounts::set_priority(&[a.id], !a.pri);
        } else if hit[0] {
            launch::launch_selected(&[a.id]);
        } else if hit[1] {
            self.open_web(vec![a.id]);
        } else if hit[2] {
            self.row_menu(more, keys[4], a.id);
        } else if self.ev.right == k || keys.contains(&self.ev.right) {
            let at = r(self.mx, self.my, 0.0, 0.0);
            self.row_menu(at, id("ctx", 0), a.id);
        } else if self.ev.dbl == k && self.mx >= x && self.mx < end {
            self.ask_edit(a.id);
        } else if p.click {
            let sh = self.shift;
            self.toggle_row(a.id, sh);
        }
    }

    fn empty_list(&mut self, v: R, none: bool) {
        let t0 = self.th;
        if !none {
            let q = self.field_text(SEARCH);
            let s = if q.trim().is_empty() { "No accounts in this group".to_string() } else { format!("No accounts match “{}”", q.trim()) };
            self.g.text(&s, r(v.x + 24.0, v.y, v.w - 48.0, 146.0), t(13.5, W::Norm, t0.muted).center());
            return;
        }
        let y = v.cy() - 98.0;
        let i = r(v.cx() - 28.0, y, 56.0, 56.0);
        self.g.boxed(i, 16.0, t0.panel2, t0.line2);
        self.g.icon("users", i.mid(24.0, 24.0), t0.muted);
        self.g.text("No accounts yet", r(v.x, y + 70.0, v.w, 21.0), t(15.0, W::Head, t0.text).center());
        let st = t(13.5, W::Norm, t0.muted).strong(t0.text).center();
        let y = y - 56.0 + self.g.para(&format!("Sign in through the browser, paste {} cookies, or load a cookie file.", b(".ROBLOSECURITY")), v.cx() - 160.0, y + 95.0, 320.0, st, 19.6, 0) + 16.0;
        let (a, z) = (btn("Browser login").icon("login").k(K::Good), btn("Paste cookies").icon("clipboard"));
        let (aw, zw) = (self.btn_w(&a), self.btn_w(&z));
        let x = v.cx() - (aw + zw + 8.0) / 2.0;
        if self.btn(id("elogin", 0), r(x, y + 151.0, aw, 34.0), a) {
            self.browser_login();
        }
        if self.btn(id("epaste", 0), r(x + aw + 8.0, y + 151.0, zw, 34.0), z) {
            self.ask_paste();
        }
    }

    fn group_bar(&mut self, q: R, y: f32) -> f32 {
        let gs = self.groups();
        let s = self.s.clone();
        let loose = s.accs.iter().filter(|a| a.group.is_empty()).count();
        if gs.is_empty() {
            self.group = None;
            return y;
        }
        if self.group.as_ref().is_some_and(|g| if g.is_empty() { loose == 0 } else { !gs.iter().any(|x| x.0 == *g) }) {
            self.group = None;
        }
        let t0 = self.th;
        let pad = if self.p.compact { 7.0 } else { 11.0 };
        let hk = id("groupbar", 0);
        let h = self.heights.get(&hk).copied().unwrap_or(27.0);
        let hair = self.g.hair();
        self.g.fill(r(q.x + hair, y, q.w - 2.0 * hair, h + 2.0 * pad), 0.0, t0.bg2);
        self.g.fill(r(q.x, y + h + 2.0 * pad, q.w, hair), 0.0, t0.line);
        let mut x = q.x + 17.0;
        let mut cy = y + pad;
        let ls = t(10.5, W::Norm, t0.dim).track(0.07);
        self.g.text("GROUPS", r(x, cy, 80.0, 27.0), ls);
        x += self.g.width("GROUPS", ls) + 9.0;
        let mut items: Vec<(Option<String>, String, usize, bool)> = vec![(None, "All".into(), s.accs.len(), false)];
        items.extend(gs.into_iter().map(|(n, c)| (Some(n.clone()), n, c, true)));
        if loose > 0 {
            items.push((Some(String::new()), "Ungrouped".into(), loose, false));
        }
        let (ns, cs) = (t(11.5, W::Btn, t0.soft), t(10.5, W::Btn, t0.soft).tnum());
        for (n, (val, name, c, play)) in items.into_iter().enumerate() {
            let nw = self.g.width(&name, ns).min(180.0).ceil();
            let cw = (self.g.width(&c.to_string(), cs) + 10.0).max(17.0).ceil();
            let w = 12.0 + nw + 7.0 + cw + if play { 26.0 } else { 0.0 } + 6.0;
            if x + w > q.right() - 16.0 {
                x = q.x + 17.0;
                cy += 34.0;
            }
            let cq = r(x, cy, w, 27.0);
            let k = id("grp", n as i64);
            let on = self.group == val;
            let p = self.press(k, cq, Cur::Hand, "");
            let v = self.anim(k ^ 0x33, on as u8 as f32, 220.0, Ease::Out);
            let rad = self.rad(8.0, Sh::Pill);
            self.g.boxed(cq, rad, t0.panel2.mix(t0.hover, v.max(p.hov)), t0.line2.mix(t0.edge, p.hov).mix(t0.accent, v));
            self.g.text(&name, r(x + 12.0, cy, nw + 1.0, 27.0), T { c: t0.soft.mix(t0.text, v), ..ns });
            let bq = r(x + 19.0 + nw, cy + 5.5, cw, 16.0);
            self.g.fill(bq, 8.0, t0.text.a(0.08));
            self.g.text(&c.to_string(), bq, cs.center());
            let mut played = false;
            if play {
                let pq = r(bq.right() + 7.0, cy + 4.0, 19.0, 19.0);
                let l = self.press(k ^ 5, pq, Cur::Hand, &format!("Launch everyone in {name}"));
                self.g.fill(pq, 6.0, NONE.mix(t0.good_bg, l.hov));
                self.g.icon("play", pq.mid(12.0, 12.0), t0.muted.mix(t0.green, l.hov));
                if l.click {
                    played = true;
                    let ids: Vec<i64> = s.accs.iter().filter(|a| a.group == name).map(|a| a.id).collect();
                    launch::launch_selected(&ids);
                }
            }
            if p.click && !played {
                self.group = val;
                self.scroll_to(LIST, 0.0);
                self.replay(SWAP);
            }
            x += w + 7.0;
        }
        self.heights.insert(hk, cy + 27.0 - y - pad);
        y + h + 2.0 * pad + 1.0
    }
}
