use super::modals::M;
use super::widgets::*;
use super::*;
use std::sync::atomic::Ordering::Relaxed;

const GAPS: [(i32, &str); 3] = [(0, "No spacing"), (6, "Tight spacing"), (14, "Roomy spacing")];
pub const LAYOUTS: [&str; 6] = ["Smart grid", "Side by side", "Stacked", "Focus + side", "Cascade", "Mini tiles"];

pub fn job_link(s: &str, current: i64) -> Option<(i64, String)> {
    let hexed = |b: &[u8]| b.len() == 36 && b.iter().enumerate().all(|(i, c)| if matches!(i, 8 | 13 | 18 | 23) { *c == b'-' } else { c.is_ascii_hexdigit() });
    let b = s.as_bytes();
    let at = (0..b.len().saturating_sub(35)).find(|i| hexed(&b[*i..*i + 36]))?;
    let low = s.to_ascii_lowercase();
    let digits = |k: &str| {
        let i = low.find(k)? + k.len();
        let r = low[i..].trim_start();
        r[..r.find(|c: char| !c.is_ascii_digit()).unwrap_or(r.len())].parse::<i64>().ok()
    };
    let place = digits("joingameinstance(").or_else(|| digits("placeid=")).or_else(|| digits("games/")).unwrap_or(current);
    Some((place, low.get(at..at + 36)?.to_string()))
}

fn untag(s: &str) -> &str {
    let v = s.strip_prefix('[').and_then(|v| v.split_once(']')).map_or("", |v| v.1.trim());
    if v.is_empty() { s } else { v }
}

impl App {
    fn enter(&mut self, k: u64, delay: f32, ms: f32, dy: f32) -> Option<f32> {
        let v = ease(Ease::Slow, self.since(k, delay, ms));
        if v >= 1.0 {
            return None;
        }
        let keep = self.g.alpha;
        self.g.alpha *= v;
        self.g.push(1.0, 1.0, 0.0, 0.0, 0.0, 0.0, dy * (1.0 - v));
        Some(keep)
    }
    fn leave(&mut self, k: Option<f32>) {
        if let Some(a) = k {
            self.g.pop();
            self.g.alpha = a;
        }
    }

    pub fn home(&mut self, w: f32, h: f32) {
        self.winter(w, h);
        let e = self.enter(ENTER, 0.0, 500.0, -10.0);
        self.top_bar(w);
        self.leave(e);
        let tight = self.p.compact;
        let (px, py, gap) = if tight { (16.0, 12.0, 12.0) } else { (20.0, 16.0, 16.0) };
        let y = self.top_h() + 1.0 + py + if self.th.xmas { 11.0 } else { 0.0 };
        let wide = w > 1180.0;
        let sw = if wide { 372.0 } else { 330.0 };
        let body = h - y - py;
        self.side(px, y, sw, body);
        let q = r(px + sw + gap, y, w - 2.0 * px - sw - gap, body);
        let e = self.enter(ENTER, 80.0, 550.0, 10.0);
        self.accounts_card(q, wide);
        self.leave(e);
        self.winter_top(w, self.top_h());
    }

    fn top_bar(&mut self, w: f32) {
        let t0 = self.th;
        let s = self.s.clone();
        let h = self.top_h();
        self.g.fill(r(0.0, 0.0, w, h), 0.0, t0.top);
        self.g.fill(r(0.0, h, w, self.g.hair()), 0.0, t0.line);
        let n = self.sel.len();
        let wins = s.windows;
        let bst = t(13.0, W::Name, t0.text).track(-0.01);
        let multi_w = 62.0 + self.g.width("Multi Instance", t(13.0, W::Btn, WHITE));
        let (live, cpu) = (s.alive.to_string(), format!("{}%", s.cpu));
        let (cb, cn) = (t(12.0, W::Btn, t0.text).tnum(), t(12.0, W::Norm, t0.muted));
        let w1 = 36.0 + self.g.width(&live, cb) + self.g.width(" running", cn);
        let w2 = if w > 1320.0 { 38.0 + self.g.width(&cpu, cb) + self.g.width(" CPU", cn) } else { 0.0 };
        let right = w - 219.0;
        let mut c = 0;
        let (mut client, mut arr, mut kill, mut go);
        let (mut cw, mut aw, mut kw, mut gw);
        loop {
            client = btn(if c < 3 { "Launch Client" } else { "" }).icon("monitor").k(K::Bar).tip("Open the Roblox app signed in (selected account, or the top one) without joining a game");
            arr = btn(if c < 3 { "Arrange" } else { "" }).icon("layout").k(K::Bar).count(wins).off(wins == 0);
            kill = btn(if c < 4 { "Kill All" } else { "" }).icon("octagon").k(K::BarDanger).tip("Close every running Roblox client");
            go = btn("Launch Selected").icon("play").k(K::Primary).count(n).off(n == 0).tip("Launch the selected accounts, in list order");
            go.pad = 14.0;
            cw = self.btn_w(&client);
            aw = self.btn_w(&arr);
            kw = self.btn_w(&kill);
            gw = self.btn_w(&go);
            let brand = 24.0 + if c < 2 { 9.0 + self.g.width("Vels Multi Tool", bst) } else { 0.0 };
            let m = if c < 4 { multi_w } else { 54.0 };
            let st = if c < 1 { w1 + w2 + 12.0 } else { 0.0 };
            let acts = cw + aw + 22.0 + kw + gw + 18.0;
            if c == 4 || 16.0 + brand + 29.0 + m + 10.0 + st + 34.0 + acts <= right {
                break;
            }
            c += 1;
        }
        let cy = h / 2.0;
        let mut x = 16.0;
        let brand = self.brand.clone();
        self.g.image(&brand, r(x, cy - 12.0, 24.0, 24.0), 0.0);
        x += 24.0;
        if c < 2 {
            let bw = self.g.width("Vels Multi Tool", bst);
            self.g.text("Vels Multi Tool", r(x + 9.0, 0.0, bw + 2.0, h), bst);
            x += 9.0 + bw;
        }
        x += 14.0;
        self.g.fill(r(x, cy - 10.0, 1.0, 20.0), 0.0, t0.line2);
        x += 15.0;
        let mw = if c < 4 { multi_w } else { 54.0 };
        let tip = if s.multi { "Multi Instance is on. Click to turn it off." } else { "Allow several Roblox clients at once" };
        if self.toggle_btn(id("multi", 0), r(x, cy - 16.0, mw, 32.0), if c < 4 { "Multi Instance" } else { "" }, s.multi, true, tip) {
            if s.multi {
                launch::stop_watching();
            } else {
                launch::start_watching();
            }
        }
        x += mw + 10.0;
        if c < 1 {
            let on = s.alive > 0;
            self.g.icon("activity", r(x + 9.0, cy - 7.0, 14.0, 14.0), if on { t0.green } else { t0.muted });
            self.runs(x + 29.0, 0.0, h, &[(&live, T { c: if on { t0.green } else { t0.text }, ..cb }), (" running", cn)]);
            if w2 > 0.0 {
                x += w1 + 2.0;
                self.g.icon("cpu", r(x + 9.0, cy - 7.0, 14.0, 14.0), t0.muted);
                self.runs(x + 29.0, 0.0, h, &[(&cpu, cb), (" CPU", cn)]);
            }
        }
        let y = cy - 16.0;
        let mut x = right - (cw + aw + 22.0 + kw + gw + 18.0);
        if self.btn(id("client", 0), r(x, y, cw, 32.0), client) {
            launch::open_client(&self.picked());
        }
        x += cw + 4.0;
        let set = arrange::SETTINGS.lock().unwrap().clone();
        let tip = if wins > 0 { format!("Tile {} ({}). Use the arrow to pick a layout.", util::plural(wins, "Roblox window"), LAYOUTS[set.preset.min(5)]) } else { "No Roblox windows open".into() };
        let ak = id("arrange", 0);
        if self.btn(ak, r(x, y, aw, 32.0), arr.tip(&tip).join(1)) {
            bg(|| arrange::run(None, false, true));
        }
        let mq = r(x + aw, y, 22.0, 32.0);
        let mk = id("arrmenu", 0);
        if self.btn(mk, mq, btn("").icon("chevron").k(K::Bar).join(-1).tip("Pick a layout")) || self.ev.right == ak {
            self.arrange_menu(mq, mk);
        }
        x += aw + 26.0;
        if self.btn(id("kill", 0), r(x, y, kw, 32.0), kill) {
            if s.alive == 0 || !self.p.confirm_kill {
                bg(launch::kill_all);
            } else {
                let html = format!("This force-closes {} running {}. Unsaved progress in game is lost.", b(&s.alive.to_string()), if s.alive == 1 { "client" } else { "clients" });
                self.confirm("Close all Roblox clients?", &html, "Kill all", true, |_| bg(launch::kill_all));
            }
        }
        x += kw + 10.0;
        if self.btn(id("launch", 0), r(x, y, gw, 32.0), go) {
            launch::launch_selected(&self.picked());
        }
        x = right + 14.0;
        self.g.fill(r(x, cy - 10.0, 1.0, 20.0), 0.0, t0.line2);
        x += 15.0;
        let q = r(x, y, 36.0, 32.0);
        let p = self.press(id("settings", 0), q, Cur::Hand, "Settings");
        self.g.fill(q, 8.0, NONE.mix(t0.hover, p.hov));
        self.g.icon("settings", q.mid(15.0, 15.0), t0.muted.mix(t0.text, p.hov));
        if p.click {
            self.open(M::Settings);
        }
        x = w - 138.0;
        for (i, ic) in ["minus", if self.maxed { "restore" } else { "square" }, "x"].into_iter().enumerate() {
            let q = r(x, 0.0, 46.0, h);
            let p = self.press(id("wctl", i as i64), q, Cur::Arrow, if i == 1 { if self.maxed { "Restore" } else { "Maximise" } } else { "" });
            let close = i == 2;
            self.g.fill(q, 0.0, NONE.mix(if close { hex(0xe5484d) } else { t0.hover }, p.hov));
            let z = if i == 1 { 13.0 } else { 15.0 };
            self.g.icon(ic, q.mid(z, z), t0.muted.mix(if close { WHITE } else { t0.text }, p.hov));
            if p.click {
                win::command(self.hwnd, i);
            }
            x += 46.0;
        }
    }

    fn arrange_menu(&mut self, q: R, k: u64) {
        let s = arrange::SETTINGS.lock().unwrap().clone();
        let set = |f: fn(&mut arrange::Settings, i32), v: i32| {
            move |_: &mut App| {
                arrange::change(|s| f(s, v));
                bg(|| arrange::run(None, true, true));
            }
        };
        let mut v: Vec<Item> = LAYOUTS.iter().enumerate().map(|(i, n)| Item::new("layout", *n, set(|s, v| s.preset = v as usize, i as i32)).active(i == s.preset)).collect();
        v.push(Item::sep());
        v.extend(GAPS.iter().map(|(g, n)| Item::new("dot", *n, set(|s, v| s.gap = v, *g)).active(*g == s.gap)));
        v.push(Item::sep());
        v.push(Item::new("refresh", if s.auto { "Turn off auto-arrange" } else { "Turn on auto-arrange" }, |_| arrange::change(|s| s.auto = !s.auto)).active(s.auto));
        self.menu(q, k, v, 240.0, true);
    }

    fn card(&mut self, n: i64, icon: &'static str, title: &str, x: f32, y: f32, w: f32) -> f32 {
        let t0 = self.th;
        let pad = if self.p.compact { 11.0 } else { 14.0 };
        let h = self.heights.get(&id("card", n)).copied().unwrap_or(100.0);
        let rad = self.rad(14.0, Sh::Card);
        self.g.boxed(r(x, y, w, h), rad, t0.card, t0.line);
        self.caps.push((r(x, y, w, h), rad));
        let y = y + 1.0 + pad;
        self.g.icon(icon, r(x + 1.0 + pad, y + 6.5, 15.0, 15.0), t0.muted);
        self.g.text(title, r(x + 24.0 + pad, y, 160.0, 28.0), t(13.0, W::Name, t0.text).track(-0.005));
        y + 28.0 + if self.p.compact { 8.0 } else { 10.0 }
    }
    fn card_end(&mut self, n: i64, top: f32, y: f32) -> f32 {
        let pad = if self.p.compact { 12.0 } else { 15.0 };
        let h = y + pad - top;
        if self.heights.insert(id("card", n), h).is_some_and(|o| (o - h).abs() > 0.5) {
            self.moving = true;
        }
        top + h
    }

    fn split_row(&mut self, x: f32, y: f32, w: f32, items: &[(u64, B)]) -> Option<usize> {
        let n = items.len() as f32;
        let mut ws: Vec<f32> = items.iter().map(|(_, b)| self.btn_w(b)).collect();
        let extra = (w - ws.iter().sum::<f32>() - 8.0 * (n - 1.0)) / n;
        for v in &mut ws {
            *v += extra;
        }
        let mut x = x;
        let mut out = None;
        for (i, (k, b)) in items.iter().enumerate() {
            if self.btn(*k, r(x, y, ws[i], 34.0), *b) {
                out = Some(i);
            }
            x += ws[i] + 8.0;
        }
        out
    }

    fn side(&mut self, x: f32, y: f32, w: f32, h: f32) {
        let k = id("side", 0);
        let gap = if self.p.compact { 9.0 } else { 12.0 };
        let v = r(x - 4.0, y, w + 14.0, h);
        let y0 = self.scroll(k, v);
        let mut cy = y0;
        type Card = fn(&mut App, f32, f32, f32) -> f32;
        let z = if self.p.compact { 64.0 } else { 72.0 };
        let grow = (self.heights.get(&id("hero", 9)).copied().unwrap_or(z) - z).max(0.0);
        let (tall, low) = if self.p.compact { (586.0 + grow, 448.0 + grow) } else { (634.0 + grow, 489.0 + grow) };
        let short = h < tall + 68.0;
        self.fav_rows = (((h - if short { low } else { tall }) / 34.0).floor() as usize).clamp(1, 8);
        let cards: &[Card] = if short { &[App::card_target, App::card_private, App::card_more] } else { &[App::card_target, App::card_private, App::card_add, App::card_client] };
        for (i, f) in cards.iter().enumerate() {
            let e = self.enter(ENTER, i as f32 * 60.0, 550.0, 10.0);
            cy = f(self, x, cy, w) + gap;
            self.leave(e);
        }
        let total = cy - y0 + 22.0;
        let ty = if total < h { y0 + h - 22.0 } else { cy };
        let t0 = self.th;
        let (a, b) = if t0.xmas { (t(11.0, W::Norm, t0.soft), t(11.0, W::Bold, t0.text)) } else { (t(11.0, W::Norm, t0.dim), t(11.0, W::Bold, t0.muted)) };
        let cw = self.g.width("credits to ", a) + self.g.width("vzqnx", b);
        if t0.xmas {
            self.lids.push(r(x + (w - cw) / 2.0, ty + 3.0, cw, 16.0));
        }
        self.runs(x + (w - cw) / 2.0, ty, 22.0, &[("credits to ", a), ("vzqnx", b)]);
        self.scroll_end(k, total, x + w);
    }

    fn card_target(&mut self, x: f32, top: f32, w: f32) -> f32 {
        let t0 = self.th;
        let s = self.s.clone();
        let y = self.card(0, "gamepad", "Launch Target", x, top, w);
        let hy = top + if self.p.compact { 12.0 } else { 15.0 };
        let pad = if self.p.compact { 12.0 } else { 15.0 };
        let (x, w) = (x + pad, w - 2.0 * pad);
        let pid = s.place_id;
        let saved = s.saved.iter().find(|p| p.id == pid);
        let label = saved.map(|p| p.name.clone()).filter(|n| !n.is_empty()).unwrap_or("Saved".into());
        let sb = btn(&label).icon("bookmark").sm();
        let sw = self.btn_w(&sb).min(w - 170.0);
        let sq = r(x + w - sw, hy, sw, 28.0);
        let sk = id("saved", 0);
        if self.btn(sk, sq, sb) {
            self.popup(PopKind::Saved, sq, sk, 310.0, true);
        }
        let oq = r(sq.x - 32.0, hy, 28.0, 28.0);
        if self.btn(id("opengame", 0), oq, btn("").icon("external").sm().k(K::Ghost).off(pid <= 0).tip("Open the game page on Roblox")) {
            win::open_url(&format!("https://www.roblox.com/games/{pid}"));
        }
        let mut y = self.hero(x, y, w) + 10.0;

        let iw = 146f32.min(w * 0.44);
        let e = self.field(PLACE_ID, r(x, y, iw, 34.0), edit::F { digits: true, ..fld("hash", "Place ID", 20) });
        if e.changed {
            self.place_due = Some(self.now + 0.45);
        }
        if e.enter {
            self.focus = 0;
        }
        let typed: i64 = self.field_text(PLACE_ID).parse().unwrap_or(0);
        let here = s.saved.iter().find(|p| p.id == typed);
        let fav = here.is_some_and(|p| p.fav);
        let fq = r(x + w - 34.0, y, 34.0, 34.0);
        let off = typed <= 0;
        let p = self.press(id("fav", 0), fq, if off { Cur::Arrow } else { Cur::Hand }, if fav { "Remove from favourites" } else { "Favourite this place" });
        let fv = self.anim(id("fav", 1), fav as u8 as f32, 250.0, Ease::Out);
        let keep = self.g.alpha;
        if off {
            self.g.alpha *= 0.42;
        }
        let sqz = self.squash(id("fav", 0), fq, p.down && !off, 0.92);
        let rad = self.rad(9.0, Sh::Tile);
        self.g.boxed(fq, rad, t0.panel2.mix(t0.hover, p.hov).mix(t0.warn_bg, fv), t0.line2.mix(t0.edge, p.hov).mix(t0.warn_line, fv));
        self.g.icon_ex("star", fq.mid(15.0, 15.0), t0.dim.mix(t0.amber, fv.max(p.hov)), 2.0, NONE.mix(t0.amber, fv), 0.0);
        if sqz {
            self.g.pop();
        }
        self.g.alpha = keep;
        let info = s.place.as_ref().filter(|p| p.loaded);
        let best_name = info.map(|p| if p.place_name.is_empty() { p.name.clone() } else { p.place_name.clone() }).unwrap_or_default();
        if p.click && !off {
            let named = self.field_text(PLACE_NAME).trim().to_string();
            places::favourite(typed, !fav, if named.is_empty() { &best_name } else { &named });
        }
        let ph = if pid <= 0 {
            "Set a Place ID first".to_string()
        } else if best_name.is_empty() {
            "Name this place".into()
        } else {
            best_name.clone()
        };
        let e = self.field(PLACE_NAME, r(x + iw + 8.0, y, w - iw - 50.0, 34.0), edit::F { off: pid <= 0 && self.place_due.is_none(), ..fld("pencil", &ph, 60) });
        if e.enter {
            self.focus = 0;
        }
        if e.enter || e.blur {
            let name = self.field_text(PLACE_NAME).trim().to_string();
            if typed > 0 && !name.is_empty() && here.is_none_or(|p| p.name != name) {
                places::save_place(typed, &name);
            }
        }
        y += 34.0;
        let favs: Vec<_> = s.saved.iter().filter(|p| p.fav).collect();
        if !favs.is_empty() {
            y += 10.0;
            let cw = (w - 6.0) / 2.0;
            let room = self.fav_rows * 2;
            let more = favs.len() > room;
            let shown = if more { room - 1 } else { favs.len() };
            let rad = self.rad(8.0, Sh::Pill);
            for (i, f) in favs.iter().take(shown).enumerate() {
                let name = if f.name.is_empty() { f.id.to_string() } else { f.name.clone() };
                let q = r(self.g.px(x + (i % 2) as f32 * (cw + 6.0)), y + (i / 2) as f32 * 34.0, cw, 28.0);
                let k = id("pchip", f.id);
                let p = self.press(k, q, Cur::Hand, &format!("{name}\nPlace {}", f.id));
                let on = self.anim(k ^ 0x33, (f.id == pid) as u8 as f32, 220.0, Ease::Out);
                self.g.boxed(q, rad, t0.panel2.mix(t0.hover, p.hov).mix(t0.picked, on), t0.line2.mix(t0.edge, p.hov).mix(t0.focus, on));
                self.g.icon_ex("star", r(q.x + 10.0, q.cy() - 6.0, 12.0, 12.0), t0.amber, 2.0, t0.amber, 0.0);
                self.g.text(untag(&name), r(q.x + 28.0, q.y, cw - 36.0, 28.0), t(12.0, W::Norm, t0.text));
                if p.click {
                    self.go_place(f.id);
                }
            }
            if more {
                let q = r(self.g.px(x + cw + 6.0), y + (room / 2 - 1) as f32 * 34.0, cw, 28.0);
                let mk = id("favmore", 0);
                if self.btn(mk, q, btn(&format!("{} more", favs.len() - shown)).icon("bookmark").sm()) {
                    self.popup(PopKind::Saved, q, mk, 310.0, true);
                }
            }
            y += (shown + more as usize).div_ceil(2) as f32 * 34.0 - 6.0;
        }
        y += 10.0;
        let hw = (w - 6.0) / 2.0;
        if self.toggle_btn(id("best", 0), r(x, y, hw, 34.0), "Best ping", s.best, false, "When on, Launch Selected joins the lowest-ping public server instead of letting Roblox pick.") {
            places::set_best(!s.best);
        }
        let has = s.last.is_some();
        let tip = match &s.last {
            Some(l) => format!("Relaunch the selected accounts (or the top one) into the last server you joined (place {})", l.0),
            None => "No last server yet — launch into a chosen server first".into(),
        };
        if self.btn(id("rejoin", 0), r(self.g.px(x + hw + 6.0), y, hw, 34.0), btn("Rejoin last").icon("rewind").k(K::Good).off(!has).tip(&tip)) {
            launch::rejoin_last(&self.picked());
        }
        y += 40.0;
        let tiles: [(&'static str, &str, &str); 4] = [
            ("server", "Servers", "Browse this place's public servers by players, ping and region"),
            ("users", "Friends", "See which friends are in a game and join them"),
            ("history", "History", "Servers you joined before — pick one to go back in"),
            ("clock", "Playtime", "Time played per game and account"),
        ];
        let tw = (w - 18.0) / 4.0;
        for (i, (ic, l, tip)) in tiles.into_iter().enumerate() {
            let q = r(x + i as f32 * (tw + 6.0), y, tw, 48.0);
            if self.tile(id("look", i as i64), q, ic, l, t0.soft, false, tip) {
                match i {
                    0 => self.ask_servers(),
                    1 => self.ask_friends(),
                    2 => self.open(M::History),
                    _ => self.open(M::Playtime(0)),
                }
            }
        }
        self.card_end(0, top, y + 48.0)
    }

    fn hero(&mut self, x: f32, y: f32, w: f32) -> f32 {
        let t0 = self.th;
        let s = self.s.clone();
        let z: f32 = if self.p.compact { 64.0 } else { 72.0 };
        let hk = id("hero", 9);
        let th = self.heights.get(&hk).copied().unwrap_or(60.0);
        let h = z.max(th);
        let i = r(x, y + (h - z) / 2.0, z, z);
        let rad = self.rad(16.0, Sh::Tile);
        let (tx, tw) = (x + z + 14.0, w - z - 14.0);
        let mut ty = y + (h - th) / 2.0;
        let y1 = ty;
        self.g.shadow(i, rad, 10.0, 24.0, -14.0, BLACK.a(if t0.light { 0.35 } else { 0.9 }));
        let info = s.place.as_ref().filter(|p| p.loaded && s.place_id > 0);
        let e = self.enter(HERO, 0.0, 450.0, 10.0);
        match info {
            None if s.place_id <= 0 => {
                self.g.boxed(i, rad, t0.bg2, t0.line2);
                self.g.icon("gamepad", i.mid(30.0, 30.0), t0.dim);
                self.g.text("No place selected", r(tx, ty, tw, 19.4), t(15.5, W::Head, t0.muted).track(-0.015));
                ty += 21.4;
                ty += self.g.para("Enter a Place ID or pick a saved place.", tx, ty, tw, t(12.0, W::Norm, t0.muted), 17.4, 0);
            }
            None => {
                self.slow = true;
                let a = 0.725 + 0.275 * (self.now as f32 * std::f32::consts::TAU / 1.4).cos();
                self.g.fill(i, rad, t0.sk.a(a));
                for k in [0.72, 0.44, 0.60] {
                    self.g.fill(r(tx, ty + 7.0, tw * k, 11.0), 5.0, t0.sk.a(a));
                    ty += 25.0;
                }
            }
            Some(p) => {
                self.g.boxed(i, rad, t0.bg2, t0.line2);
                if !p.icon.as_ref().is_some_and(|d| self.g.image(d, i, rad)) {
                    self.g.icon("gamepad", i.mid(30.0, 30.0), t0.dim);
                } else {
                    self.g.stroke(i, rad, t0.line2, self.g.hair());
                }
                ty += self.g.para(&p.name, tx, ty, tw, t(15.5, W::Head, t0.text).track(-0.015), 19.4, 2);
                if !p.creator.is_empty() {
                    self.g.text(&format!("by {}", b(&p.creator)), r(tx, ty + 2.0, tw, 17.4), t(12.0, W::Norm, t0.muted).strong(t0.soft));
                    ty += 19.4;
                }
                if p.root > 0 && p.root != p.id {
                    let nm = if p.place_name.is_empty() { format!("#{}", p.id) } else { p.place_name.clone() };
                    let (a, z) = (t(11.0, W::Norm, t0.muted), t(11.0, W::Bold, t0.text));
                    let lw = self.g.width("Sub-place", a);
                    let cw = (lw + self.g.width(&nm, z) + 38.0).ceil().min(tw);
                    let q = r(tx, ty + 6.0, cw, 22.0);
                    self.press(id("subplace", 0), q, Cur::Arrow, &format!("Place {} is a sub-place of {} (root place {})", p.id, p.name, p.root));
                    self.g.boxed(q, 6.0, t0.sk, t0.line2);
                    self.g.icon("branch", r(tx + 7.0, q.y + 5.0, 12.0, 12.0), t0.muted);
                    self.g.text("Sub-place", r(tx + 24.0, q.y, lw + 1.0, 22.0), a);
                    self.g.text(&nm, r(tx + 29.0 + lw, q.y, cw - lw - 37.0, 22.0), z);
                    ty += 28.0;
                }
                let stats = [(p.playing, " playing"), (p.visits, " visits"), (p.favourites, " favs")];
                let (bs, ns) = (t(12.0, W::Btn, t0.text).tnum(), t(12.0, W::Norm, t0.muted));
                let mut sx = tx;
                let mut any = false;
                for (n, (v, l)) in stats.into_iter().enumerate() {
                    if v < 0 {
                        continue;
                    }
                    let v = compact(v);
                    let live = n == 0;
                    let sw = self.g.width(&v, bs) + self.g.width(l, ns) + if live { 13.0 } else { 0.0 };
                    if !any {
                        ty += 7.0;
                        any = true;
                    } else if sx + sw > tx + tw {
                        break;
                    }
                    let mut dx = sx;
                    if live {
                        self.g.dot(sx + 3.5, ty + 8.7, 6.5, t0.green.a(0.14));
                        self.g.dot(sx + 3.5, ty + 8.7, 3.5, t0.green);
                        dx += 13.0;
                    }
                    self.runs(dx, ty, 17.4, &[(&v, if live { T { c: t0.green, ..bs } } else { bs }), (l, ns)]);
                    sx += sw + 9.0;
                }
                if any {
                    ty += 17.4;
                }
            }
        }
        self.leave(e);
        if self.heights.insert(hk, ty - y1).is_some_and(|o| (o - ty + y1).abs() > 0.5) {
            self.moving = true;
        }
        y + h
    }

    fn card_private(&mut self, x: f32, top: f32, w: f32) -> f32 {
        let t0 = self.th;
        let s = self.s.clone();
        let y = self.card(1, "shield", "Private Server", x, top, w);
        let pad = if self.p.compact { 12.0 } else { 15.0 };
        let (x, w) = (x + pad, w - 2.0 * pad);
        let sb = btn("Saved").icon("bookmark").sm();
        let sw = self.btn_w(&sb);
        let sq = r(x + w - sw, top + pad, sw, 28.0);
        let sk = id("savedps", 0);
        if self.btn(sk, sq, sb) {
            self.popup(PopKind::SavedPs, sq, sk, 310.0, true);
        }
        let ub = btn("Use").off(s.resolving);
        let uw = self.btn_w(&ub);
        let busy = s.resolving || s.ps.is_some();
        let e = if busy { Default::default() } else { self.field(PS_LINK, r(x, y, w - uw - 8.0, 34.0), fld("link", "Private server or job ID link", 600)) };
        if !busy && (self.btn(id("psuse", 0), r(x + w - uw, y, uw, 34.0), ub) || e.enter) {
            let link = self.field_text(PS_LINK).trim().to_string();
            if link.is_empty() {
                self.focus_on(PS_LINK, false);
            } else if let Some((place, game)) = job_link(&link, s.place_id) {
                if place <= 0 {
                    self.toast('!', "No place ID in that link. Set the Place ID above first.");
                } else {
                    launch::join_server(&self.picked(), place, &game);
                    self.set_field(PS_LINK, "");
                }
            } else {
                places::use_private_link(&link);
            }
        }
        if !busy {
            return self.card_end(1, top, y + 34.0);
        }
        let q = r(x, y, w, 34.0);
        let on = s.ps.is_some() && !s.resolving;
        let v = self.anim(id("psst", 0), on as u8 as f32, 220.0, Ease::Out);
        let rad = self.rad(9.0, Sh::Pill);
        self.g.boxed(q, rad, t0.bg2.mix(t0.good_bg, v), t0.line2.mix(t0.good_line, v));
        let tx = x + 25.0;
        let st = t(13.5, W::Norm, t0.muted);
        if s.resolving {
            self.spinner(x + 18.0, q.cy(), 13.0, 2.0);
            self.g.text("Resolving link…", r(tx + 6.0, q.y, w - 50.0, 34.0), st);
        } else if let Some(p) = &s.ps {
            self.g.dot(x + 15.5, q.cy(), 6.5, t0.green.a(0.14));
            self.g.dot(x + 15.5, q.cy(), 3.5, t0.green);
            let ms = t(11.5, W::Norm, t0.dim);
            let meta = format!("place {}", p.place);
            let mw = self.g.width(&meta, ms);
            let name = if p.name.is_empty() { "Private server" } else { &p.name };
            let ns = t(13.5, W::Bold, t0.text);
            let nw = self.g.width(name, ns).min(w - 80.0 - mw);
            self.g.text(name, r(tx + 3.0, q.y, nw + 1.0, 34.0), ns);
            self.g.text(&meta, r(tx + 9.0 + nw, q.y, mw + 1.0, 34.0), ms);
            if self.btn(id("psclear", 0), r(q.right() - 33.0, q.y + 3.0, 28.0, 28.0), btn("").icon("x").sm().k(K::Ghost).tip("Back to public servers")) {
                places::clear_active();
            }
        }
        self.card_end(1, top, y + 34.0)
    }

    fn tile(&mut self, k: u64, q: R, ic: &'static str, s: &str, c: C, off: bool, tip: &str) -> bool {
        let t0 = self.th;
        let p = self.press(k, q, if off { Cur::Arrow } else { Cur::Hand }, tip);
        let hov = if off { 0.0 } else { p.hov };
        let keep = self.g.alpha;
        if off {
            self.g.alpha *= 0.5;
        }
        let z = self.squash(k, q, p.down && !off, 0.97);
        let rad = self.rad(9.0, Sh::Tile);
        self.g.boxed(q, rad, t0.panel2.mix(t0.hover, hov), t0.line2.mix(t0.edge, hov));
        self.g.icon(ic, r(q.cx() - 8.0, q.cy() - 17.0, 16.0, 16.0), c);
        self.g.text(s, r(q.x + 2.0, q.cy() + 2.0, q.w - 4.0, 17.0), t(12.0, W::Btn, t0.text).center());
        if z {
            self.g.pop();
        }
        self.g.alpha = keep;
        p.click && !off
    }

    fn client_btn(&mut self, q: R, icon: &'static str, label: &str) {
        let d = &self.s.build;
        let busy = format!("Downloading {}%", (d.progress.clamp(0.0, 1.0) * 100.0).round());
        let s = if d.busy { busy.as_str() } else { label };
        let k = id("clientpop", 0);
        if self.btn(k, q, btn(s).icon(icon).sm().chev().tip("Pick which Roblox version your accounts launch with")) {
            self.popup(PopKind::Client, q, k, 330.0, true);
        }
    }

    fn card_more(&mut self, x: f32, top: f32, w: f32) -> f32 {
        let hw = (w - 8.0) / 2.0;
        if self.th.xmas {
            let (rad, c) = (self.rad(9.0, Sh::Pill), self.th.card);
            self.caps.push((r(x, top, w, 34.0), 0.0));
            self.g.fill(r(x, top, hw, 34.0), rad, c);
            self.g.fill(r(x + hw + 8.0, top, w - hw - 8.0, 34.0), rad, c);
        }
        let (a, k) = (r(x, top, hw, 34.0), id("addpop", 0));
        if self.btn(k, a, btn("Add accounts").icon("userPlus").sm().chev()) {
            let v = vec![
                Item::new("login", "Browser login", |a| a.browser_login()).off(self.s.login),
                Item::new("clipboard", "Paste cookies", |a| a.ask_paste()),
                Item::new("file", "Load file", |a| a.dialogs.push(Dialog::Cookies)),
            ];
            self.menu(a, k, v, 220.0, false);
        }
        self.client_btn(r(x + hw + 8.0, top, w - hw - 8.0, 34.0), "download", "Roblox client");
        top + 34.0
    }

    fn card_add(&mut self, x: f32, top: f32, w: f32) -> f32 {
        let t0 = self.th;
        let y = self.card(2, "userPlus", "Add Accounts", x, top, w);
        let pad = if self.p.compact { 12.0 } else { 15.0 };
        let (x, w) = (x + pad, w - 2.0 * pad);
        let h = 48.0;
        let tw = (w - 12.0) / 3.0;
        let tiles: [(&'static str, &str, C); 3] = [("login", "Browser login", t0.green), ("clipboard", "Paste cookies", t0.amber), ("file", "Load file", t0.blue)];
        for (i, (ic, s, c)) in tiles.into_iter().enumerate() {
            let q = r(self.g.px(x + i as f32 * (tw + 6.0)), y, tw, h);
            let off = i == 0 && self.s.login;
            if self.tile(id("tile", i as i64), q, ic, s, c, off, "") {
                match i {
                    0 => self.browser_login(),
                    1 => self.ask_paste(),
                    _ => self.dialogs.push(Dialog::Cookies),
                }
            }
        }
        self.card_end(2, top, y + h)
    }

    fn card_client(&mut self, x: f32, top: f32, w: f32) -> f32 {
        let y = self.card(3, "download", "Roblox Client", x, top, w);
        let pad = if self.p.compact { 12.0 } else { 15.0 };
        let on = !self.s.build.active.is_empty();
        let bw = 168f32;
        self.client_btn(r(x + w - pad - bw, top + pad, bw, 28.0), "", if on { "Downloaded" } else { "Installed" });
        self.card_end(3, top, y - if self.p.compact { 8.0 } else { 10.0 })
    }

    pub fn draw_client(&mut self, x: f32, top: f32, w: f32) -> f32 {
        let t0 = self.th;
        let s = self.s.clone();
        let d = &s.build;
        let pad = 0.0;
        let (x, w) = (x + 5.0, w - 10.0);
        let mut y = top + 38.0;
        self.g.text("Roblox version", r(x + 4.0, top + 2.0, 160.0, 28.0), t(13.0, W::Name, t0.text));
        let short = |v: &str| v.trim_start_matches("version-").chars().take(12).collect::<String>();
        let live = if !d.loaded { "checking…".into() } else if d.live.is_empty() { "unknown".into() } else { short(&d.live) };
        let ms = t(11.5, W::Norm, t0.muted).fam(Fam::Mono);
        let vw = self.g.width(&live, ms) + 42.0;
        let vq = r(x + w - vw, top + pad, vw, 28.0);
        let mut tip = if d.loaded { format!("Live: {}", d.live) } else { "Checking WEAO…".into() };
        if d.loaded {
            if !d.live_date.is_empty() {
                tip += &format!("\n{}", d.live_date);
            }
            if !d.future.is_empty() {
                tip += &format!("\nNext: {}", d.future);
            }
            tip += "\nClick to re-check";
        }
        let p = self.press(id("weao", 0), vq, Cur::Hand, &tip);
        let rad = self.rad(8.0, Sh::Pill);
        self.g.fill(vq, rad, NONE.mix(t0.hover, p.hov));
        let fg = t0.muted.mix(t0.text, p.hov);
        self.g.icon("refresh", r(vq.x + 10.0, vq.cy() - 7.5, 15.0, 15.0), fg);
        self.g.text(&live, r(vq.x + 32.0, vq.y, vw - 41.0, 28.0), T { c: fg, ..ms });
        if p.click {
            bg(builds::fetch_versions);
        }
        let t1 = if d.live.is_empty() { "Download the live build".into() } else { format!("Download {}", d.live) };
        let t2 = if d.past.is_empty() {
            "Download the build before the live one".into()
        } else {
            format!("Download {}{}", d.past, if d.past_date.is_empty() { String::new() } else { format!("\n{}", d.past_date) })
        };
        let row = [
            (id("dll", 0), btn("Latest").icon("download").k(K::Good).off(d.busy).tip(&t1)),
            (id("dlp", 0), btn("Previous").icon("history").k(K::Amber).off(d.busy).tip(&t2)),
        ];
        match self.split_row(x, y, w, &row) {
            Some(0) => bg(|| builds::download(builds::Want::Live)),
            Some(_) => bg(|| builds::download(builds::Want::Previous)),
            None => {}
        }
        y += 44.0;
        let db = btn("Downgrade").off(d.busy);
        let dw = self.btn_w(&db);
        let e = self.field(HASH, r(x, y, w - dw - 8.0, 34.0), fld("hash", "version-hash (rdd.weao.gg)", 60));
        if self.btn(id("downgrade", 0), r(x + w - dw, y, dw, 34.0), db) || (e.enter && !d.busy) {
            let v = self.field_text(HASH).trim().to_string();
            if v.is_empty() {
                self.focus_on(HASH, false);
            } else {
                bg(move || builds::download(builds::Want::Hash(v)));
            }
        }
        y += 34.0;
        if d.busy {
            let v = d.progress.clamp(0.0, 1.0);
            let pct = format!("{}%", (v * 100.0).round());
            let st = if d.status.is_empty() { "Working…" } else { &d.status };
            self.g.text(st, r(x, y + 12.0, w - 50.0, 17.4), t(12.0, W::Norm, t0.muted));
            self.g.text(&pct, r(x + w - 50.0, y + 12.0, 50.0, 17.4), t(12.0, W::Bold, t0.text).tnum().right());
            self.progress(id("dlbar", 0), r(x, y + 36.4, w, 6.0), v);
            y += 42.4;
        } else if d.downloaded.is_empty() {
            y += 10.0;
            y += self.g.para("No downloaded client. Launches use your installed Roblox.", x, y, w, t(12.0, W::Norm, t0.dim), 17.4, 0);
        } else {
            let on = !d.active.is_empty();
            let shown = if on {
                d.active.clone()
            } else if d.downloaded.contains(&d.preferred) {
                d.preferred.clone()
            } else {
                d.downloaded.last().cloned().unwrap_or_default()
            };
            let many = d.downloaded.len() > 1;
            let q = r(x, y + 12.0, w, 52.0);
            self.g.boxed(q, 10.0, t0.bg2, t0.line);
            let sq = r(q.x + 11.0, q.cy() - 10.0, 34.0, 20.0);
            let k = id("buildon", 0);
            let p = self.press(k, sq.inset(-4.0), Cur::Hand, if on { "Go back to your normal Roblox install" } else { "Launch with this downloaded build" });
            self.sw(k, sq.x, sq.cy(), on, true);
            let tx = sq.right() + 10.0;
            self.g.text(if on { "Using downloaded client" } else { "Use downloaded client" }, r(tx, q.y + 8.0, w - 100.0, 18.0), t(12.5, W::Bold, t0.text));
            let vs = t(11.0, W::Norm, t0.muted).fam(Fam::Mono);
            let vw = self.g.width(&shown, vs).min(q.right() - tx - 60.0);
            let vq = r(tx, q.y + 27.0, vw + if many { 16.0 } else { 1.0 }, 16.0);
            let vk = id("buildpick", 0);
            let v = self.press(vk, vq, if many { Cur::Hand } else { Cur::Arrow }, "");
            let fg = t0.muted.mix(t0.text, if many { v.hov } else { 0.0 });
            self.g.text(&shown, r(tx, vq.y, vw + 1.0, 16.0), T { c: fg, ..vs });
            if many {
                self.g.icon("chevron", r(tx + vw + 4.0, vq.y + 2.0, 12.0, 12.0), fg);
            }
            if p.click {
                builds::set_active(if on { "" } else { &shown });
            }
            if v.click && many {
                let items = d.downloaded.iter().map(|n| {
                    let v = n.clone();
                    Item::new("download", n.clone(), move |_| builds::set_active(&v)).active(*n == shown)
                });
                self.menu(vq, vk, items.collect(), 260.0, false);
            }
            if self.btn(id("buildx", 0), r(q.right() - 35.0, q.cy() - 14.0, 28.0, 28.0), btn("").icon("trash").sm().k(K::GhostDanger).tip(&format!("Delete Builds\\{shown}"))) {
                let v = shown.clone();
                self.confirm("Delete downloaded client?", &format!("{} will be removed from the Builds folder.", b(&shown)), "Delete", true, move |_| {
                    let v = v.clone();
                    bg(move || builds::delete(v));
                });
            }
            y += 64.0;
        }
        y + 6.0
    }

    pub fn progress(&mut self, k: u64, q: R, v: f32) {
        let t0 = self.th;
        let v = self.anim(k, v, 450.0, Ease::Out);
        self.g.boxed(q, q.h / 2.0, t0.bg2, t0.line);
        let i = q.inset(self.g.hair());
        if v > 0.0 {
            self.g.fill(r(i.x, i.y, (i.w * v).max(i.h), i.h), i.h / 2.0, t0.accent);
        }
    }

    pub fn update_prompt(&mut self) {
        let (stage, prompt) = {
            let s = update::STATE.lock().unwrap();
            (s.stage, s.prompt)
        };
        if self.update_seen || !prompt || stage != update::Stage::Available {
            return;
        }
        self.update_seen = true;
        self.update_auto = update::AUTO.load(Relaxed);
        self.open(M::Update);
        if self.update_auto {
            self.run_update();
        }
    }

    pub fn run_update(&mut self) {
        bg(|| {
            if update::install() {
                util::post(win::MSG_UPDATED, 0);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::job_link;
    #[test]
    fn tags() {
        use super::untag;
        assert_eq!(untag("[TVR] The Vampires"), "The Vampires");
        assert_eq!(untag("[TVR]"), "[TVR]");
        assert_eq!(untag("Nightfall"), "Nightfall");
    }
    #[test]
    fn job_links() {
        let g = "0a1b2c3d-1111-2222-3333-444455556666";
        assert_eq!(job_link(&format!("https://x/join?placeId=123&jobId={g}"), 9), Some((123, g.into())));
        assert_eq!(job_link(&format!("Roblox.GameLauncher.joinGameInstance( 77, \"{}\")", g.to_uppercase()), 9), Some((77, g.into())));
        assert_eq!(job_link(g, 9), Some((9, g.into())));
        assert_eq!(job_link("https://www.roblox.com/share?code=abcdef0123456789abcdef0123456789&type=Server", 9), None);
        assert_eq!(job_link("héé", 9), None);
    }
}
