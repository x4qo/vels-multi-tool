use super::widgets::*;
use super::*;
use std::sync::atomic::Ordering::Relaxed;

pub enum M {
    Confirm { title: String, html: String, ok: String, danger: bool, act: Act },
    Paste,
    Edit(i64, bool),
    Rename(i64),
    Password(i64, u8),
    Privacy(Vec<i64>),
    Fps(Vec<i64>),
    Chrome(bool),
    Group(Vec<i64>),
    History,
    Servers { mode: usize, region: String, hide: bool },
    Friends(i64),
    Playtime(i64),
    Flags,
    PasteFlags(bool),
    Update,
    Settings,
}

const F1: u64 = id("mfield", 1);
const F2: u64 = id("mfield", 2);
const ML: u64 = id("mlist", 0);

const PRIVACY: [(&str, &str, &str); 13] = [
    ("whoCanSeeMyOnlineStatus", "Online status", "Who can see your online status"),
    ("whoCanJoinMeInExperiences", "Show current game", "Who can see your current game and join you"),
    ("whoCanSeeMyInventory", "Inventory visibility", "Who can see your inventory"),
    ("whoCanTradeWithMe", "Trading", "Who can send you trade requests"),
    ("whoCanSeeMySocialNetworks", "Social links", "Who can see your social links"),
    ("privateServerPrivacy", "Private server invites", "Who can invite you to private servers"),
    ("whoCanChatWithMeInExperiences", "Chat in experiences", "Who can chat with you in experiences"),
    ("whoCanWhisperChatWithMeInExperiences", "Private chat in experiences", "Who can send you one-to-one chats in experiences"),
    ("whoCanChatWithMeInApp", "Chat in the app", "Who can chat with you outside experiences"),
    ("whoCanPartyWithMe", "Parties", "Who can invite you to a party"),
    ("updateFriendsAboutMyActivity", "Share activity with friends", "Tell friends what you are playing"),
    ("friendSuggestions", "Friend suggestions", "Show up in friend suggestions"),
    ("doNotDisturb", "Do not disturb", "Mute notifications"),
];

fn privacy_word(v: &str) -> &str {
    match v {
        "All" | "AllUsers" => "Everyone",
        "FriendsFollowingAndFollowers" => "Friends, followers & people I follow",
        "FriendsAndFollowing" => "Friends & people I follow",
        "Following" => "People I follow",
        "TrustedFriends" => "Trusted friends",
        "NoOne" => "No one",
        "AllConnections" => "All connections",
        "TrustedConnectionsOnly" => "Trusted connections",
        "Enabled" => "On",
        "Disabled" => "Off",
        v => v,
    }
}

pub const FLAGS: [(&str, &[(&str, &str, &str)]); 3] = [
    (
        "Rendering",
        &[
            ("FFlagDebugGraphicsPreferD3D11", "Prefer Direct3D 11", ""),
            ("FFlagDebugGraphicsPreferVulkan", "Prefer Vulkan", ""),
            ("FFlagDebugGraphicsPreferOpenGL", "Prefer OpenGL", ""),
            ("DFIntDebugFRMQualityLevelOverride", "Graphics quality level", "1 – 21"),
            ("FIntDebugForceMSAASamples", "Anti-aliasing samples (MSAA)", "0, 1, 2, 4"),
            ("DFFlagTextureQualityOverrideEnabled", "Override texture quality", ""),
            ("DFIntTextureQualityOverride", "Texture quality", "0 – 3"),
            ("DFFlagDebugPauseVoxelizer", "Pause voxel lighting", ""),
            ("FFlagDebugSkyGray", "Plain gray sky", ""),
            ("FIntFRMMaxGrassDistance", "Grass max distance", "studs"),
            ("FIntFRMMinGrassDistance", "Grass min distance", "studs"),
            ("DFFlagDisableDPIScale", "Disable DPI scaling", ""),
            ("FFlagHandleAltEnterFullscreenManually", "Handle Alt+Enter fullscreen manually", ""),
        ],
    ),
    (
        "Geometry",
        &[
            ("DFIntCSGLevelOfDetailSwitchingDistance", "Mesh detail distance (level 0 → 1)", "studs"),
            ("DFIntCSGLevelOfDetailSwitchingDistanceL12", "Mesh detail distance (level 1 → 2)", "studs"),
            ("DFIntCSGLevelOfDetailSwitchingDistanceL23", "Mesh detail distance (level 2 → 3)", "studs"),
            ("DFIntCSGLevelOfDetailSwitchingDistanceL34", "Mesh detail distance (level 3 → 4)", "studs"),
        ],
    ),
    ("Interface", &[("FIntGrassMovementReducedMotionFactor", "Grass movement", "0 = still")]),
];

fn play_time(m: i64) -> String {
    match m {
        ..1 => "under a minute".into(),
        1..60 => format!("{m}m"),
        _ => format!("{}h {:02}m", m / 60, m % 60),
    }
}

impl App {
    pub fn confirm(&mut self, title: &str, html: &str, ok: &str, danger: bool, f: impl Fn(&mut App) + 'static) {
        self.open(M::Confirm { title: title.into(), html: html.into(), ok: ok.into(), danger, act: Rc::new(f) });
    }

    pub fn ask_delete(&mut self, ids: Vec<i64>) {
        let names: Vec<String> = self.s.accs.iter().filter(|a| ids.contains(&a.id)).map(|a| b(&self.shown(a))).collect();
        if names.is_empty() {
            return;
        }
        let n = names.len();
        let mut list = if self.p.anon && n > 1 { b(&format!("{n} accounts")) } else { names[..n.min(3)].join(", ") };
        if n > 3 && !self.p.anon {
            list += &format!(" and {} more", n - 3);
        }
        let (title, what) = if n == 1 { ("Remove account?".to_string(), "and its saved cookie") } else { (format!("Remove {n} accounts?"), "and their saved cookies") };
        self.confirm(&title, &format!("{list} {what} will be deleted from this PC."), "Remove", true, move |a| {
            accounts::remove(&ids);
            a.sel.retain(|i| !ids.contains(i));
        });
    }

    pub fn ask_paste(&mut self) {
        self.set_field(F1, "");
        self.open(M::Paste);
        self.focus_on(F1, false);
    }

    pub fn ask_edit(&mut self, a: i64) {
        let Some(x) = self.row(a) else { return };
        self.set_field(F1, &x.alias);
        self.set_field(F2, "");
        self.open(M::Edit(a, false));
        self.focus_on(F1, false);
    }

    pub fn ask_group(&mut self, ids: Vec<i64>) {
        if ids.is_empty() {
            return;
        }
        self.set_field(F1, "");
        self.open(M::Group(ids));
        self.focus_on(F1, false);
    }

    pub fn ask_fps(&mut self, ids: Vec<i64>) {
        let cur = if ids.len() == 1 { self.row(ids[0]).map(|a| a.fps).unwrap_or(0) } else { 0 };
        self.set_field(F1, &if cur > 0 && ![15, 30, 60, 120, 144, 240].contains(&cur) { cur.to_string() } else { String::new() });
        self.open(M::Fps(ids));
    }

    pub fn ask_privacy(&mut self, ids: Vec<i64>) {
        self.scroll_to(ML, 0.0);
        self.open(M::Privacy(ids.clone()));
        bg(move || social::load_privacy(ids));
    }

    fn load_servers(&mut self, smallest: bool) {
        let who = self.picked().first().copied().or(self.s.accs.first().map(|a| a.id)).unwrap_or(0);
        let place = self.s.place_id;
        self.scroll_to(ML, 0.0);
        {
            let mut s = social::SERVERS.lock().unwrap();
            s.loading = true;
            s.rows.clear();
            s.error.clear();
        }
        bg(move || social::load_servers(place, smallest, who));
    }

    pub fn ask_servers(&mut self) {
        if self.s.place_id <= 0 {
            self.toast('i', "Set a Place ID first, then browse its servers.");
            return;
        }
        self.open(M::Servers { mode: 0, region: String::new(), hide: true });
        self.load_servers(false);
    }

    fn load_friends(&mut self, who: i64) {
        self.scroll_to(ML, 0.0);
        {
            let mut f = social::FRIENDS.lock().unwrap();
            f.user = who;
            f.loading = true;
            f.rows.clear();
            f.error.clear();
        }
        bg(move || social::load_friends(who));
    }

    pub fn ask_friends(&mut self) {
        let Some(who) = self.picked().first().copied().or(self.s.accs.first().map(|a| a.id)) else {
            self.toast('i', "Add an account first.");
            return;
        };
        self.open(M::Friends(who));
        self.load_friends(who);
    }

    pub fn top_modal(&mut self, f: impl FnOnce(&mut M)) {
        if let Some(m) = self.modals.iter_mut().rev().find(|m| m.gone.is_none()) {
            f(&mut m.m);
        }
    }

    pub fn sheet(&mut self, bw: f32, bh: f32, w: f32, h: f32) -> R {
        let t0 = self.th;
        let q = r(self.g.px((w - bw) / 2.0), self.g.px((h - bh) / 2.0), bw, bh);
        let rad = self.rad(16.0, Sh::Card);
        self.g.shadow(q, rad, 30.0, 70.0, -20.0, BLACK.a(if t0.light { 0.4 } else { 1.0 }));
        self.g.boxed(q, rad, t0.panel, t0.line2);
        self.hits.push(Hit { id: id("sheet", 0), r: q, cur: Cur::Arrow, tip: None });
        q
    }

    fn head(&mut self, x: f32, y: f32, w: f32, title: &str, text: &str) -> f32 {
        let t0 = self.th;
        self.g.text(title, r(x, y, w, 22.0), t(16.0, W::Head, t0.text).track(-0.015));
        y + 26.0 + self.g.para(text, x, y + 26.0, w, t(13.5, W::Norm, t0.muted).strong(t0.text), 19.6, 0) + 14.0
    }

    fn foot(&mut self, k: u64, x: f32, y: f32, w: f32, left: &[B], right: &[B]) -> Option<usize> {
        let mut out = None;
        let mut lx = x;
        for (i, b) in left.iter().enumerate() {
            let bw = self.btn_w(b);
            if self.btn(k ^ id("foot", i as i64), r(lx, y, bw, 34.0), *b) {
                out = Some(i);
            }
            lx += bw + 8.0;
        }
        let mut rx = x + w;
        for (i, b) in right.iter().enumerate().rev() {
            let bw = if b.s.is_empty() { 34.0 } else { self.btn_w(b) };
            rx -= bw;
            if self.btn(k ^ id("foot", (left.len() + i) as i64), r(rx, y, bw, 34.0), *b) {
                out = Some(left.len() + i);
            }
            rx -= 8.0;
        }
        out
    }

    fn chips(&mut self, name: &str, x: f32, y: f32, w: f32, items: &[(String, bool, bool)]) -> (Option<usize>, f32) {
        let (mut cx, mut cy, mut out) = (x, y, None);
        for (i, (s, on, off)) in items.iter().enumerate() {
            let b = btn(s).sm().k(if *on { K::Primary } else { K::Normal }).off(*off);
            let bw = self.btn_w(&b).min(w);
            if cx > x && cx + bw > x + w {
                cx = x;
                cy += 34.0;
            }
            if self.btn(sid("chip", name) ^ id("c", i as i64), r(cx, cy, bw, 28.0), b) {
                out = Some(i);
            }
            cx += bw + 6.0;
        }
        (out, cy + 28.0 - y)
    }

    fn list_h(&self, content: f32, h: f32) -> f32 {
        content.min((h * 0.6).min(540.0).min(h - 330.0)).max(60.0)
    }

    fn list_note(&mut self, s: &str, x: f32, y: f32, w: f32) -> f32 {
        if s.is_empty() {
            self.spinner(x + w / 2.0, y + 37.0, 16.0, 2.0);
            return y + 74.0;
        }
        let c = self.th.muted;
        y + 28.0 + self.g.para(s, x + 20.0, y + 28.0, w - 40.0, t(12.5, W::Norm, c).center(), 18.0, 0) + 28.0
    }

    fn line_box(&mut self, x: f32, y: f32, w: f32, h: f32) -> R {
        let q = r(x, y, w, h);
        let (bg, ln) = (self.th.bg2, self.th.line);
        self.g.boxed(q, 11.0, bg, ln);
        q
    }

    fn chosen(&self, who: i64) -> Vec<i64> {
        let v = self.picked();
        if v.is_empty() && who > 0 { vec![who] } else { v }
    }

    pub fn modal(&mut self, m: &mut Open, w: f32, h: f32) -> bool {
        if matches!(m.m, M::Settings) {
            return self.settings(w, h);
        }
        let wide = matches!(m.m, M::Privacy(_) | M::History | M::Servers { .. } | M::Friends(_) | M::Playtime(_) | M::Flags);
        let hk = id("modal", m.key as i64);
        let bh = self.heights.get(&hk).copied().unwrap_or(200.0);
        let q = self.sheet(if wide { 560.0 } else { 460.0 }, bh, w, h);
        let (x, y, iw) = (q.x + 21.0, q.y + 21.0, q.w - 42.0);
        let (open, end) = match &mut m.m {
            M::Confirm { title, html, ok, danger, act } => {
                let (title, html, ok, danger, act) = (title.clone(), html.clone(), ok.clone(), *danger, act.clone());
                let y = self.head(x, y, iw, &title, &html) + 4.0;
                let hit = self.foot(hk, x, y, iw, &[], &[btn("Cancel").k(K::Ghost), btn(&ok).k(if danger { K::Solid } else { K::Primary })]);
                let yes = hit == Some(1) || self.ev.enter == u64::MAX;
                if yes {
                    act(self);
                }
                (hit.is_none() && !yes, y + 34.0)
            }
            M::Paste => self.m_paste(hk, x, y, iw),
            M::Edit(a, clear) => self.m_edit(hk, *a, clear, x, y, iw),
            M::Rename(a) => self.m_rename(hk, *a, x, y, iw),
            M::Password(a, what) => self.m_password(hk, *a, *what, x, y, iw),
            M::Privacy(ids) => {
                let ids = ids.clone();
                self.m_privacy(hk, &ids, x, y, iw, h)
            }
            M::Fps(ids) => {
                let ids = ids.clone();
                self.m_fps(hk, &ids, x, y, iw)
            }
            M::Chrome(l) => self.m_chrome(hk, *l, x, y, iw),
            M::Group(ids) => {
                let ids = ids.clone();
                self.m_group(hk, &ids, x, y, iw)
            }
            M::History => self.m_history(hk, x, y, iw, h),
            M::Servers { mode, region, hide } => self.m_servers(hk, mode, region, hide, x, y, iw, h),
            M::Friends(who) => self.m_friends(hk, *who, x, y, iw, h),
            M::Playtime(who) => self.m_playtime(hk, *who, x, y, iw, h),
            M::Flags => self.m_flags(hk, x, y, iw, h),
            M::PasteFlags(bad) => self.m_paste_flags(hk, bad, x, y, iw),
            M::Update => self.m_update(hk, x, y, iw),
            M::Settings => (true, y),
        };
        let nh = (end + 21.0 - q.y).round();
        if self.heights.insert(hk, nh).is_some_and(|o| (o - nh).abs() > 0.5) {
            self.moving = true;
        }
        open
    }

    fn m_paste(&mut self, k: u64, x: f32, y: f32, w: f32) -> (bool, f32) {
        let y = self.head(x, y, w, "Paste cookies", &format!("One {} cookie per line. Lines that aren't valid cookies are skipped.", b(".ROBLOSECURITY")));
        self.field(F1, r(x, y, w, 170.0), edit::F { lines: true, ..fld("", "_|WARNING:-DO-NOT-SHARE-THIS.--Sharing-this-will-allow-someone-to-log-in…", 0) });
        let y = y + 188.0;
        let mut open = true;
        match self.foot(k, x, y, w, &[], &[btn("Cancel").k(K::Ghost), btn("Import").icon("plus").k(K::Primary)]) {
            Some(0) => open = false,
            Some(_) => {
                let s = self.field_text(F1);
                if s.trim().is_empty() {
                    self.focus_on(F1, false);
                } else {
                    self.toast('i', "Importing cookies…");
                    bg(move || {
                        accounts::import_lines(&s, "pasted text");
                        accounts::fetch_details();
                    });
                    open = false;
                }
            }
            None => {}
        }
        if !open {
            self.set_field(F1, "");
        }
        (open, y + 34.0)
    }

    fn m_edit(&mut self, k: u64, a: i64, clear: &mut bool, x: f32, y: f32, w: f32) -> (bool, f32) {
        let Some(u) = self.row(a) else { return (false, y + 100.0) };
        let t0 = self.th;
        let name = if self.p.anon { "account".to_string() } else { u.user.clone() };
        let y = self.head(x, y, w, &format!("Edit {name}"), "The alias is shown instead of the username. Passwords are stored encrypted on this PC.");
        self.label("Alias", x, y);
        let e1 = self.field(F1, r(x, y + 21.0, w, 34.0), fld("user", &name, 40));
        self.label("Password", x, y + 69.0);
        let ph = if u.pw { "Saved (leave empty to keep it)" } else { "Not saved" };
        let e2 = self.field(F2, r(x, y + 90.0, w, 34.0), edit::F { secret: true, ..fld("key", ph, 200) });
        let mut y = y + 124.0;
        if u.pw {
            y += 10.0;
            let ck = id("clearpw", 0);
            if self.check(ck, x, y + 10.0, *clear as u8 as f32, false, "") | self.press(ck ^ 9, r(x + 24.0, y, 200.0, 20.0), Cur::Hand, "").click {
                *clear = !*clear;
            }
            self.g.text("Remove the saved password", r(x + 26.0, y, w - 26.0, 20.0), t(13.5, W::Norm, t0.muted));
            y += 20.0;
        }
        y += 18.0;
        let hit = self.foot(k, x, y, w, &[], &[btn("Cancel").k(K::Ghost), btn("Save").k(K::Primary)]);
        let save = hit == Some(1) || e1.enter || e2.enter || self.ev.enter == u64::MAX;
        if save {
            let (al, pw) = (self.field_text(F1).trim().to_string(), self.field_text(F2));
            let pw = if !pw.is_empty() { Some(pw) } else { clear.then(String::new) };
            accounts::edit(a, Some(&al), pw.as_deref());
        }
        if save || hit.is_some() {
            self.set_field(F2, "");
        }
        (hit.is_none() && !save, y + 34.0)
    }

    pub fn ask_rename(&mut self, a: i64) {
        let n = self.s.saved.iter().find(|p| p.id == a).map(|p| p.name.clone()).unwrap_or_default();
        self.set_field(F1, &n);
        self.open(M::Rename(a));
        self.focus_on(F1, true);
    }

    pub fn ask_password(&mut self, a: i64, what: u8) {
        self.set_field(F1, "");
        self.open(M::Password(a, what));
        self.focus_on(F1, true);
    }

    fn m_password(&mut self, k: u64, a: i64, what: u8, x: f32, y: f32, w: f32) -> (bool, f32) {
        let name = self.row(a).map(|r| self.shown(&r)).unwrap_or_default();
        let y = self.head(x, y, w, "Save this password", &format!("Velstrap has no password for {} yet. Type it once and it stays encrypted on this PC.", b(&name)));
        let e = self.field(F1, r(x, y, w, 34.0), edit::F { secret: true, ..fld("key", "Password", 200) });
        let y = y + 52.0;
        let v = self.field_text(F1);
        let hit = self.foot(k, x, y, w, &[], &[btn("Cancel").k(K::Ghost), btn("Save and copy").k(K::Primary).off(v.is_empty())]);
        let save = !v.is_empty() && (hit == Some(1) || e.enter);
        if hit == Some(0) {
            self.set_field(F1, "");
        }
        if save {
            accounts::edit(a, None, Some(&v));
            self.set_field(F1, "");
            self.copy_from(a, what);
        }
        (hit.is_none() && !save, y + 34.0)
    }

    fn m_rename(&mut self, k: u64, a: i64, x: f32, y: f32, w: f32) -> (bool, f32) {
        let y = self.head(x, y, w, "Rename place", &format!("Place {}", b(&a.to_string())));
        let e = self.field(F1, r(x, y, w, 34.0), fld("pencil", "Place name", 60));
        let y = y + 52.0;
        let hit = self.foot(k, x, y, w, &[], &[btn("Cancel").k(K::Ghost), btn("Save").k(K::Primary)]);
        let save = hit == Some(1) || e.enter;
        if save {
            let n = self.field_text(F1).trim().to_string();
            if !n.is_empty() {
                places::save_place(a, &n);
            }
        }
        (hit.is_none() && !save, y + 34.0)
    }

    fn m_fps(&mut self, k: u64, ids: &[i64], x: f32, y: f32, w: f32) -> (bool, f32) {
        let n = ids.len();
        let cur = if n == 1 { self.row(ids[0]).map(|a| a.fps).unwrap_or(0) } else { -1 };
        let (a, z) = if n == 1 { ("this account".to_string(), "it is") } else { (format!("these {n} accounts"), "they are") };
        let y = self.head(x, y, w, "FPS limit", &format!("Caps the frame rate {a} launch with, so background alts use less of your PC. It takes effect the next time {z} launched."));
        const P: [i32; 7] = [0, 15, 30, 60, 120, 144, 240];
        let items = P.map(|p| (if p == 0 { "Default".into() } else { p.to_string() }, p == cur, false));
        let (hit, ch) = self.chips("fps", x, y, w, &items);
        let mut y = y + ch + 14.0;
        self.label("Custom", x, y);
        y += 21.0;
        let sb = btn("Set").k(K::Primary);
        let sw = self.btn_w(&sb);
        let e = self.field(F1, r(x, y, w - sw - 8.0, 34.0), edit::F { digits: true, ..fld("gauge", "5 – 1000", 4) });
        let mut cap = hit.map(|i| P[i]);
        if self.btn(id("fpsset", 0), r(x + w - sw, y, sw, 34.0), sb) || e.enter {
            match self.field_text(F1).parse::<i32>() {
                Ok(v) if (5..=1000).contains(&v) => cap = Some(v),
                _ => self.focus_on(F1, true),
            }
        }
        y += 52.0;
        let close = self.foot(k, x, y, w, &[], &[btn("Close").k(K::Ghost)]).is_some();
        if let Some(c) = cap {
            extras::set_fps(ids, c);
        }
        (!close && cap.is_none(), y + 34.0)
    }

    fn m_group(&mut self, k: u64, ids: &[i64], x: f32, y: f32, w: f32) -> (bool, f32) {
        let n = ids.len();
        let gs = self.groups();
        let cur = if n == 1 { self.row(ids[0]).map(|a| a.group).unwrap_or_default() } else { String::new() };
        let title = if n == 1 { "Set group".into() } else { format!("Group {n} accounts") };
        let mut y = self.head(x, y, w, &title, &format!("Put {} into a group to filter and launch them together.", if n == 1 { "this account" } else { "these accounts" }));
        let mut pick = None;
        if !gs.is_empty() {
            self.label("Existing groups", x, y);
            let items: Vec<_> = gs.iter().map(|g| (g.0.clone(), g.0 == cur, false)).collect();
            let (hit, ch) = self.chips("grp", x, y + 21.0, w, &items);
            pick = hit.map(|i| gs[i].0.clone());
            y += 35.0 + ch;
        }
        self.label("New group", x, y);
        y += 21.0;
        let ab = btn("Add").k(K::Primary);
        let aw = self.btn_w(&ab);
        let e = self.field(F1, r(x, y, w - aw - 8.0, 34.0), fld("folderPlus", "Group name", 30));
        if self.btn(id("grpadd", 0), r(x + w - aw, y, aw, 34.0), ab) || e.enter {
            let s = self.field_text(F1).trim().to_string();
            if s.is_empty() {
                self.focus_on(F1, false);
            } else {
                pick = Some(s);
            }
        }
        y += 52.0;
        let hit = self.foot(k, x, y, w, &[], &[btn("Remove from group").k(K::GhostDanger), btn("Close").k(K::Ghost)]);
        if hit == Some(0) {
            pick = Some(String::new());
        }
        if let Some(g) = &pick {
            accounts::set_group(ids, g);
        }
        (hit.is_none() && pick.is_none(), y + 34.0)
    }

    fn badge(&mut self, icon: &'static str, title: &str, text: &str, err: bool, bob: bool, x: f32, y: f32, w: f32) -> f32 {
        let t0 = self.th;
        let q = r(x + w / 2.0 - 26.0, y + 6.0, 52.0, 52.0);
        self.g.boxed(q, 15.0, if err { t0.bad_bg } else { t0.good_bg }, if err { t0.bad_line } else { t0.good_line });
        let mut i = q.mid(24.0, 24.0);
        if bob {
            self.slow = true;
            i.y += 1.5 - 1.5 * (self.now as f32 * std::f32::consts::TAU / 1.1).cos();
        }
        self.g.icon(icon, i, if err { t0.red } else { t0.green });
        self.g.text(title, r(x, y + 72.0, w, 24.0), t(17.0, W::Head, t0.text).center());
        y + 102.0 + self.g.para(text, x + w / 2.0 - 170.0, y + 102.0, 340.0, t(13.5, W::Norm, t0.muted).center(), 20.25, 0)
    }

    fn pair(&mut self, k: u64, x: f32, y: f32, w: f32, bs: [B; 2]) -> Option<usize> {
        let ws = bs.map(|b| self.btn_w(&b).max(120.0));
        let mut bx = x + (w - ws[0] - ws[1] - 8.0) / 2.0;
        let mut out = None;
        for (i, b) in bs.into_iter().enumerate() {
            if self.btn(k ^ id("pair", i as i64), r(bx, y, ws[i], 34.0), b) {
                out = Some(i);
            }
            bx += ws[i] + 8.0;
        }
        out
    }

    fn m_chrome(&mut self, k: u64, login: bool, x: f32, y: f32, w: f32) -> (bool, f32) {
        let s = if login {
            "Browser login opens a Chrome window for you to sign in to Roblox, and Chrome isn't installed on this PC. You can install it, or add the account by pasting its cookie instead."
        } else {
            "Opening an account in the browser uses Chrome, and Chrome isn't installed on this PC."
        };
        let y = self.badge("globe", "Google Chrome is needed", s, true, false, x, y, w) + 18.0;
        let hit = self.pair(k, x, y, w, [btn(if login { "Paste cookie instead" } else { "Close" }).k(K::Ghost), btn("Get Chrome").k(K::Primary)]);
        match hit {
            Some(0) if login => self.ask_paste(),
            Some(1) => win::open_url("https://www.google.com/chrome/"),
            _ => {}
        }
        (hit.is_none(), y + 34.0)
    }

    fn m_update(&mut self, k: u64, x: f32, y: f32, w: f32) -> (bool, f32) {
        use update::Stage::*;
        let s = update::STATE.lock().unwrap().clone();
        if matches!(s.stage, Current | Idle) {
            return (false, y + 200.0);
        }
        if s.stage != Available {
            self.update_auto = false;
        }
        let t0 = self.th;
        let get = matches!(s.stage, Downloading | Checking) || self.update_auto;
        if get || s.stage == Ready {
            let y = if get {
                self.badge("download", "Updating…", "Downloading the new build. Your accounts and settings carry over.", false, true, x, y, w)
            } else {
                self.badge("ok", "Update installed", "Restarting with the new build…", false, false, x, y, w)
            };
            let v = if get { s.progress } else { 1.0 };
            self.progress(id("updbar", 0), r(x + 6.0, y + 18.0, w - 12.0, 8.0), v);
            let p = if get { format!("{}%", (v * 100.0) as i32) } else { "Done".into() };
            self.g.text(&p, r(x, y + 34.0, w, 16.0), t(11.0, W::Norm, t0.dim).tnum().center());
            return (true, y + 50.0);
        }
        if s.stage == Error {
            let y = self.badge("alert", "Update failed", &s.text, true, false, x, y, w) + 18.0;
            let hit = self.pair(k, x, y, w, [btn("Close").k(K::Ghost), btn("Try again").k(K::Primary)]);
            if hit == Some(1) {
                bg(update::check);
            }
            return (hit != Some(0), y + 34.0);
        }
        let y = self.badge("download", "Update available", "This copy of Velstrap is out of date. Would you like to update now? It takes a few seconds and reopens right where you are.", false, false, x, y, w) + 18.0;
        let hit = self.pair(k, x, y, w, [btn("Not now").k(K::Ghost), btn("Update now").k(K::Primary)]);
        if hit == Some(1) {
            self.run_update();
        }
        let y = y + 46.0;
        let st = t(11.5, W::Norm, t0.dim);
        let nw = self.g.width("Do not show this again", st);
        let q = r(x + (w - nw) / 2.0 - 8.0, y, nw + 16.0, 24.0);
        let p = self.press(id("updnever", 0), q, Cur::Hand, "");
        self.g.text("Do not show this again", q, T { c: t0.dim.mix(t0.text, p.hov), ..st }.center());
        if p.click {
            update::set(false, update::AUTO.load(Relaxed));
            self.toast('i', "Update reminders are off. Turn them back on in Settings.");
        }
        (hit != Some(0) && !p.click, y + 24.0)
    }

    fn m_history(&mut self, k: u64, x: f32, y: f32, w: f32, h: f32) -> (bool, f32) {
        let t0 = self.th;
        let list = playtime::HISTORY.lock().unwrap().clone();
        let y = self.head(x, y, w, "Server history", &format!("Servers your accounts joined, newest first. {} sends the selected accounts in, or the account that was there if none are selected. A server that has since shut down can't be rejoined.", b("Rejoin")));
        let mut close = false;
        let content = if list.is_empty() { 74.0 } else { list.len() as f32 * 60.0 - 6.0 };
        let lh = self.list_h(content, h);
        let v = r(x - 6.0, y, w + 12.0, lh);
        let y0 = self.scroll(ML, v);
        if list.is_empty() {
            self.list_note("No servers yet. They show up here a little after an account joins a game.", x, y0, w);
        }
        for (i, e) in list.iter().enumerate() {
            let ry = y0 + i as f32 * 60.0;
            if ry > v.bottom() || ry + 54.0 < v.y {
                continue;
            }
            let q = self.line_box(x, ry, w, 54.0);
            let who = self.row(e.user).map(|a| self.shown(&a)).unwrap_or("removed account".into());
            let kind = if e.code.is_empty() { format!("Server {}", e.game.get(..8).unwrap_or(&e.game)) } else { "Private server".into() };
            let jb = btn("Rejoin").icon("play").sm().k(K::Good);
            let jw = self.btn_w(&jb);
            let bx = q.right() - 11.0 - 76.0 - jw;
            self.g.text(&e.name, r(x + 11.0, ry + 9.0, bx - x - 21.0, 19.0), t(13.0, W::Bold, t0.text));
            self.g.text(&format!("{kind} · {who} · {}", ago(e.time)), r(x + 11.0, ry + 28.0, bx - x - 21.0, 16.0), t(11.0, W::Norm, t0.muted));
            let n = i as i64;
            if self.btn(id("hj", n), r(bx, ry + 13.0, jw, 28.0), jb) {
                playtime::join_visit(&e.game, &self.picked());
                close = true;
            }
            if self.btn(id("hc", n), r(q.right() - 77.0, ry + 13.0, 28.0, 28.0), btn("").icon("clipboard").sm().k(K::Ghost).tip("Copy server ID")) && win::copy(&e.game) {
                self.toast('v', "Server ID copied.");
            }
            if self.btn(id("hx", n), r(q.right() - 39.0, ry + 13.0, 28.0, 28.0), btn("").icon("x").sm().k(K::Ghost).tip("Remove from history")) {
                playtime::remove_visit(&e.game);
            }
        }
        self.scroll_end(ML, content, x + w - 1.0);
        let y = y + lh + 18.0;
        match self.foot(k, x, y, w, &[], &[btn("Clear history").k(K::GhostDanger).off(list.is_empty()), btn("Done").k(K::Primary)]) {
            Some(0) => playtime::clear_history(),
            Some(_) => close = true,
            None => {}
        }
        (!close && self.ev.enter != u64::MAX, y + 34.0)
    }

    #[allow(clippy::too_many_arguments)]
    fn m_servers(&mut self, k: u64, mode: &mut usize, region: &mut String, hide: &mut bool, x: f32, y: f32, w: f32, h: f32) -> (bool, f32) {
        let t0 = self.th;
        let sv = social::SERVERS.lock().unwrap().clone();
        let place = self.s.place.as_ref().filter(|p| p.loaded).map(|p| p.name.clone()).unwrap_or("this place".into());
        let mut y = self.head(x, y, w, "Servers", &format!("Public servers for {place}. Join sends the selected accounts, or the top one."));
        let fw = 62.0 + self.g.width("Hide full", t(12.0, W::Btn, WHITE));
        let sw = w - 132.0 - fw - 34.0 - 24.0;
        if let Some(i) = self.seg("svmode", r(x, y, sw, 34.0), &["Biggest", "Smallest", "Best ping"], Some(*mode), 12.0) {
            let again = (i == 1) != (*mode == 1);
            *mode = i;
            self.scroll_to(ML, 0.0);
            if again {
                self.load_servers(i == 1);
            }
        }
        let rq = r(x + sw + 8.0, y, 132.0, 34.0);
        let rk = id("svregion", 0);
        if self.picker(rk, rq, if region.is_empty() { "All regions" } else { region }, "", false, "") {
            let mut c = std::collections::BTreeMap::<&str, usize>::new();
            for s in sv.rows.iter().filter(|s| !s.region.is_empty()) {
                *c.entry(&s.region).or_default() += 1;
            }
            let pick = |v: String| {
                move |a: &mut App| {
                    let v = v.clone();
                    a.top_modal(|m| {
                        if let M::Servers { region, .. } = m {
                            *region = v;
                        }
                    });
                    a.scroll_to(ML, 0.0);
                }
            };
            let mut items = vec![Item::new("globe", "All regions", pick(String::new())).active(region.is_empty())];
            if !c.is_empty() {
                items.push(Item::sep());
            }
            items.extend(c.iter().map(|(n, k)| Item::new("target", *n, pick(n.to_string())).meta(k.to_string()).active(n == region)));
            self.menu(rq, rk, items, 260.0, false);
        }
        if self.toggle_btn(id("svfull", 0), r(rq.right() + 8.0, y, fw, 34.0), "Hide full", *hide, false, "Leave out servers with no free slot") {
            *hide = !*hide;
        }
        if self.btn(id("svre", 0), r(x + w - 34.0, y, 34.0, 34.0), btn("").icon("refresh").sm().tip("Refresh")) {
            self.load_servers(*mode == 1);
        }
        y += 44.0;
        let mut rows: Vec<&social::Server> = sv.rows.iter().filter(|s| (!*hide || s.playing < s.max) && (region.is_empty() || s.region == *region)).collect();
        if *mode == 2 {
            rows.sort_by_key(|s| s.ping);
        }
        let note = if sv.loading { Some("") } else if !sv.error.is_empty() { Some(sv.error.as_str()) } else if rows.is_empty() { Some("No servers match these filters.") } else { None };
        let content = if note.is_some() { 74.0 } else { rows.len() as f32 * 60.0 - 6.0 };
        let lh = self.list_h(content, h);
        let v = r(x - 6.0, y, w + 12.0, lh);
        let y0 = self.scroll(ML, v);
        let mut close = false;
        if let Some(n) = note {
            self.list_note(n, x, y0, w);
        } else {
            for (i, s) in rows.iter().enumerate() {
                let ry = y0 + i as f32 * 60.0;
                if ry > v.bottom() || ry + 54.0 < v.y {
                    continue;
                }
                let q = self.line_box(x, ry, w, 54.0);
                self.runs(x + 11.0, ry + 10.0, 20.0, &[(&s.playing.to_string(), t(14.0, W::Bold, t0.text).tnum()), (&format!("/{}", s.max), t(11.5, W::Norm, t0.muted).tnum())]);
                let bq = r(x + 11.0, ry + 36.0, 64.0, 3.0);
                self.g.fill(bq, 1.5, t0.line2);
                self.g.fill(r(bq.x, bq.y, 64.0 * (s.playing as f32 / s.max.max(1) as f32).min(1.0), 3.0), 1.5, t0.accent);
                let jb = btn("Join").icon("play").sm().k(K::Good);
                let jw = self.btn_w(&jb);
                let bx = q.right() - 11.0 - 38.0 - jw;
                let (name, st) = if !s.region.is_empty() {
                    (s.region.as_str(), t(13.0, W::Bold, t0.text))
                } else if s.tried {
                    ("Unknown region", t(13.0, W::Bold, t0.text))
                } else {
                    ("Finding region…", t(13.0, W::Norm, t0.muted))
                };
                self.g.text(name, r(x + 85.0, ry + 9.0, bx - x - 95.0, 19.0), st);
                self.g.text(&format!("{} ms avg ping · {} fps · {}", s.ping, s.fps, s.id.get(..8).unwrap_or("")), r(x + 85.0, ry + 28.0, bx - x - 95.0, 16.0), t(11.0, W::Norm, t0.muted).tnum());
                if self.btn(id("sj", i as i64), r(bx, ry + 13.0, jw, 28.0), jb) {
                    launch::join_server(&self.picked(), sv.place, &s.id);
                    close = true;
                }
                if self.btn(id("sc", i as i64), r(q.right() - 39.0, ry + 13.0, 28.0, 28.0), btn("").icon("clipboard").sm().k(K::Ghost).tip("Copy server ID")) && win::copy(&s.id) {
                    self.toast('v', "Server ID copied.");
                }
            }
        }
        self.scroll_end(ML, content, x + w - 1.0);
        let y = y + lh + 18.0;
        if !sv.loading {
            let known = sv.rows.iter().filter(|s| !s.region.is_empty()).count();
            self.note("info", &format!("{} servers loaded · {known} regions found", sv.rows.len()), x, y + 9.0, w - 100.0);
        }
        if self.foot(k, x, y, w, &[], &[btn("Done").k(K::Primary)]).is_some() || self.ev.enter == u64::MAX {
            close = true;
        }
        if close {
            social::stop_servers();
        }
        (!close, y + 34.0)
    }

    fn who_picker(&mut self, k: u64, q: R, who: i64, all: bool) {
        let label = match self.row(who) {
            Some(a) => self.shown(&a),
            None if all => "All accounts".into(),
            None => "Pick an account".into(),
        };
        if !self.picker(k, q, &label, "", false, "") {
            return;
        }
        let set = |id: i64| {
            move |a: &mut App| {
                let mut load = false;
                a.top_modal(|m| match m {
                    M::Friends(w) => {
                        *w = id;
                        load = true;
                    }
                    M::Playtime(w) => *w = id,
                    _ => {}
                });
                if load {
                    a.load_friends(id);
                }
            }
        };
        let mut items = Vec::new();
        if all {
            items.push(Item::new("users", "All accounts", set(0)).active(who == 0));
            items.push(Item::sep());
        }
        for a in &self.s.accs {
            items.push(Item::new("user", self.shown(a), set(a.id)).who(a.id).active(a.id == who));
        }
        self.menu(q, k, items, 300.0, false);
    }

    fn m_friends(&mut self, k: u64, who: i64, x: f32, y: f32, w: f32, h: f32) -> (bool, f32) {
        let t0 = self.th;
        let fr = social::FRIENDS.lock().unwrap().clone();
        let mut y = self.head(x, y, w, "Friends in game", "Friends of the chosen account who are playing right now. Join sends the selected accounts, or that account, into the same server.");
        self.who_picker(id("frwho", 0), r(x, y, w - 42.0, 34.0), who, false);
        if self.btn(id("frre", 0), r(x + w - 34.0, y, 34.0, 34.0), btn("").icon("refresh").sm().tip("Refresh")) {
            self.load_friends(who);
        }
        y += 44.0;
        let busy = fr.user != who || fr.loading;
        let note = if busy { Some("") } else if !fr.error.is_empty() { Some(fr.error.as_str()) } else if fr.rows.is_empty() { Some("None of this account's friends are in a game right now.") } else { None };
        let content = if note.is_some() { 74.0 } else { fr.rows.len() as f32 * 60.0 - 6.0 };
        let lh = self.list_h(content, h);
        let v = r(x - 6.0, y, w + 12.0, lh);
        let y0 = self.scroll(ML, v);
        let mut close = false;
        if let Some(n) = note {
            self.list_note(n, x, y0, w);
        } else {
            for (i, f) in fr.rows.iter().enumerate() {
                let ry = y0 + i as f32 * 60.0;
                if ry > v.bottom() || ry + 54.0 < v.y {
                    continue;
                }
                let q = self.line_box(x, ry, w, 54.0);
                let name = if f.display.is_empty() { &f.name } else { &f.display };
                self.avatar(r(x + 11.0, ry + 10.0, 34.0, 34.0), f.avatar.as_ref(), name, false);
                let ns = t(13.0, W::Bold, t0.text);
                let nw = self.g.width(name, ns).min(200.0);
                self.g.text(name, r(x + 55.0, ry + 9.0, nw + 1.0, 19.0), ns);
                if *name != f.name {
                    self.g.text(&format!("@{}", f.name), r(x + 60.0 + nw, ry + 9.0, w - nw - 160.0, 19.0), t(11.5, W::Norm, t0.muted));
                }
                self.g.text(if f.game.is_empty() { "In a game" } else { &f.game }, r(x + 55.0, ry + 28.0, w - 160.0, 16.0), t(11.0, W::Norm, t0.muted));
                if f.game_id.is_empty() {
                    let dq = r(q.right() - 80.0, ry, 64.0, 54.0);
                    self.press(id("foff", i as i64), dq, Cur::Arrow, "This friend doesn't let others join their game");
                    self.g.text("Joins off", dq, t(11.5, W::Norm, t0.dim).right());
                } else {
                    let jb = btn("Join").icon("play").sm().k(K::Good);
                    let jw = self.btn_w(&jb);
                    if self.btn(id("fj", i as i64), r(q.right() - 11.0 - jw, ry + 13.0, jw, 28.0), jb) {
                        launch::join_server(&self.chosen(who), f.place, &f.game_id);
                        close = true;
                    }
                }
            }
        }
        self.scroll_end(ML, content, x + w - 1.0);
        let y = y + lh + 18.0;
        if !busy && fr.error.is_empty() {
            self.note("info", &format!("{} in game · {} online · {} friends", fr.rows.len(), fr.online, fr.total), x, y + 9.0, w - 100.0);
        }
        let done = self.foot(k, x, y, w, &[], &[btn("Done").k(K::Primary)]).is_some() || self.ev.enter == u64::MAX;
        (!close && !done, y + 34.0)
    }

    fn m_playtime(&mut self, k: u64, who: i64, x: f32, y: f32, w: f32, h: f32) -> (bool, f32) {
        let t0 = self.th;
        struct G {
            uni: i64,
            secs: i64,
            last: i64,
            name: String,
            icon: String,
            live: bool,
        }
        let (rows, any) = {
            let bk = playtime::BOOK.lock().unwrap();
            let live = bk.playing(who);
            let mut m = HashMap::<i64, G>::new();
            for e in bk.entries.iter().filter(|e| who == 0 || e.user == who) {
                let g = m.entry(e.universe).or_insert_with(|| {
                    let i = bk.games.get(&e.universe);
                    G {
                        uni: e.universe,
                        secs: 0,
                        last: 0,
                        name: i.map(|i| i.name.clone()).filter(|n| !n.is_empty()).unwrap_or(format!("Game {}", e.universe)),
                        icon: i.map(|i| i.icon.clone()).unwrap_or_default(),
                        live: live.contains(&e.universe),
                    }
                });
                g.secs += e.secs;
                g.last = g.last.max(e.last);
            }
            let mut v: Vec<G> = m.into_values().collect();
            v.sort_by_key(|g| (-g.secs, g.uni));
            (v, !bk.entries.is_empty())
        };
        let mut y = self.head(x, y, w, "Playtime", "Time your accounts have had a game open, counted while the client is running. Sub-places count towards their main game.");
        self.who_picker(id("ptwho", 0), r(x, y, w, 34.0), who, true);
        y += 44.0;
        let mono = |z: f32| t(z, W::Btn, t0.text).fam(Fam::Mono);
        if !rows.is_empty() {
            let cw = (w - 16.0) / 3.0;
            let total: i64 = rows.iter().map(|g| g.secs).sum();
            let cells = [(play_time(total / 60), "Total played"), (rows.len().to_string(), if rows.len() == 1 { "Game" } else { "Games" }), (rows[0].name.clone(), "Most played")];
            for (i, (a, z)) in cells.into_iter().enumerate() {
                let q = self.line_box(x + i as f32 * (cw + 8.0), y, cw, 62.0);
                self.g.text(&a, r(q.x + 14.0, q.y + 10.0, cw - 26.0, 24.0), if i == 2 { t(14.0, W::Bold, t0.text) } else { mono(17.0) });
                self.g.text(&z.to_uppercase(), r(q.x + 14.0, q.y + 36.0, cw - 26.0, 15.0), t(10.5, W::Norm, t0.muted).track(0.07));
            }
            y += 72.0;
        }
        let content = if rows.is_empty() { 74.0 } else { rows.len() as f32 * 76.0 - 6.0 };
        let lh = self.list_h(content, h - if rows.is_empty() { 0.0 } else { 72.0 });
        let v = r(x - 6.0, y, w + 12.0, lh);
        let y0 = self.scroll(ML, v);
        if rows.is_empty() {
            self.list_note("Nothing yet. Time is counted from the next game you launch from here.", x, y0, w);
        }
        let top = rows.first().map(|g| g.secs).unwrap_or(1).max(1);
        for (i, g) in rows.iter().enumerate() {
            let ry = y0 + i as f32 * 76.0;
            if ry > v.bottom() || ry + 70.0 < v.y {
                continue;
            }
            let q = self.line_box(x, ry, w, 70.0);
            self.g.text(&(i + 1).to_string(), r(x + 11.0, ry, 16.0, 70.0), t(11.5, W::Btn, t0.dim).fam(Fam::Mono).center());
            let iq = r(x + 39.0, ry + 12.0, 46.0, 46.0);
            let art = self.icon_for(&g.icon);
            if !art.is_some_and(|d| self.g.image(&d, iq, 10.0)) {
                self.g.fill(iq, 10.0, t0.panel2);
                self.g.icon("gamepad", iq.mid(18.0, 18.0), t0.dim);
            }
            let (tx, tr) = (iq.right() + 12.0, q.right() - 15.0);
            let ts = play_time(g.secs / 60);
            let tw = self.g.width(&ts, mono(13.5));
            self.g.text(&ts, r(tr - tw, ry + 10.0, tw + 1.0, 19.0), mono(13.5));
            let ns = t(13.0, W::Bold, t0.text);
            let ps = t(10.0, W::Btn, t0.green);
            let pw = if g.live { self.g.width("Playing now", ps) + 26.0 } else { 0.0 };
            let nw = self.g.width(&g.name, ns).min(tr - tx - tw - pw - 20.0);
            self.g.text(&g.name, r(tx, ry + 10.0, nw + 1.0, 19.0), ns);
            if g.live {
                let pq = r(tx + nw + 8.0, ry + 11.0, pw, 17.0);
                self.g.boxed(pq, 5.0, t0.good_bg, t0.good_line);
                self.g.dot(pq.x + 9.5, pq.cy(), 2.5, t0.green);
                self.g.text("Playing now", r(pq.x + 18.0, pq.y, pw - 20.0, 17.0), ps);
            }
            let bq = r(tx, ry + 35.0, tr - tx, 4.0);
            self.g.fill(bq, 2.0, t0.line2);
            self.g.fill(r(bq.x, bq.y, bq.w * (g.secs as f32 / top as f32).max(0.02), 4.0), 2.0, t0.accent);
            if g.last > 0 {
                self.g.text(&format!("Last played {}", ago(g.last)), r(tx, ry + 44.0, tr - tx, 16.0), t(11.0, W::Norm, t0.muted));
            }
        }
        self.scroll_end(ML, content, x + w - 1.0);
        let y = y + lh + 18.0;
        let hit = self.foot(k, x, y, w, &[], &[btn("Reset playtime").k(K::GhostDanger).off(!any), btn("Done").k(K::Primary)]);
        if hit == Some(0) {
            self.confirm("Reset playtime?", "All recorded playtime for every account and game is erased.", "Reset", true, |_| playtime::clear());
        }
        (hit != Some(1) && self.ev.enter != u64::MAX, y + 34.0)
    }

    fn m_privacy(&mut self, k: u64, ids: &[i64], x: f32, y: f32, w: f32, h: f32) -> (bool, f32) {
        let t0 = self.th;
        let pv = social::PRIVACY.lock().unwrap().clone();
        let (who, n) = (ids[0], ids.len());
        let mine = pv.user == who;
        let src = if self.p.anon {
            "a hidden account".into()
        } else if mine && !pv.source.is_empty() {
            pv.source.clone()
        } else {
            self.row(who).map(|a| a.name).unwrap_or_default()
        };
        let intro = if n == 1 {
            format!("Roblox privacy for {}. Changes save straight away.", b(&src))
        } else {
            format!("Settings across the {n} selected accounts. {} means they differ. Clicking an option sets it on all {n}. Changes save straight away.", b("Mixed"))
        };
        let mut y = self.head(x, y, w, "Privacy settings", &intro);
        if mine && !pv.note.is_empty() && pv.error.is_empty() {
            y += self.g.para(&format!("Skipped: {}.", pv.note), x, y - 12.0, w, t(13.5, W::Norm, t0.amber), 19.6, 0);
        }
        let hk = id("pvh", 0);
        let content = self.heights.get(&hk).copied().unwrap_or(74.0);
        let lh = self.list_h(content, h);
        let v = r(x - 6.0, y, w + 12.0, lh);
        let y0 = self.scroll(ML, v);
        let mut cy = y0;
        let shown: Vec<_> = PRIVACY.iter().filter_map(|p| pv.settings.iter().find(|s| s.key == p.0).map(|s| (p, s))).collect();
        if !mine || pv.loading {
            cy = self.list_note("", x, cy, w);
        } else if !pv.error.is_empty() {
            cy = self.list_note(&pv.error, x, cy, w);
        } else if shown.is_empty() {
            cy = self.list_note("Roblox returned no privacy settings for this account.", x, cy, w);
        } else {
            for (p, s) in shown {
                cy += 10.0;
                let st = t(13.5, W::Bold, t0.text);
                self.g.text(p.1, r(x + 2.0, cy, w, 20.0), st);
                let mut lx = x + 10.0 + self.g.width(p.1, st);
                let locked = s.options.is_empty();
                if s.value.is_empty() {
                    self.g.text("Mixed", r(lx, cy, 60.0, 20.0), t(11.0, W::Norm, t0.amber));
                    lx += 44.0;
                }
                if locked {
                    self.press(sid("pvl", p.0), r(lx, cy, 60.0, 20.0), Cur::Arrow, "Roblox doesn't let this account change it");
                    self.g.icon("lock", r(lx, cy + 4.0, 12.0, 12.0), t0.dim);
                    self.g.text("Locked", r(lx + 17.0, cy, 60.0, 20.0), t(11.0, W::Norm, t0.dim));
                }
                cy += 26.0;
                let opts: Vec<String> = if locked { vec![if s.value.is_empty() { "—".into() } else { s.value.clone() }] } else { s.options.clone() };
                let items: Vec<_> = opts.iter().map(|o| (privacy_word(o).to_string(), *o == s.value, locked)).collect();
                let (hit, ch) = self.chips(p.0, x + 2.0, cy, w - 8.0, &items);
                if let Some(i) = hit.filter(|i| opts[*i] != s.value) {
                    let (ids, key, val) = (ids.to_vec(), s.key.clone(), opts[i].clone());
                    if let Some(e) = social::PRIVACY.lock().unwrap().settings.iter_mut().find(|e| e.key == key) {
                        e.value = val.clone();
                    }
                    bg(move || social::set_privacy(ids, key, val));
                }
                cy += ch + 6.0;
                self.g.text(p.2, r(x + 2.0, cy, w, 16.0), t(11.0, W::Norm, t0.dim));
                cy += 26.0;
                self.g.fill(r(x, cy, w, self.g.hair()), 0.0, t0.line);
                cy += 1.0;
            }
        }
        if self.heights.insert(hk, cy - y0).is_some_and(|o| (o - cy + y0).abs() > 0.5) {
            self.moving = true;
        }
        self.scroll_end(ML, cy - y0, x + w - 1.0);
        let y = y + lh + 18.0;
        if pv.saving > 0 {
            self.spinner(x + 8.0, y + 17.0, 13.0, 2.0);
            self.g.text("Saving…", r(x + 22.0, y, 100.0, 34.0), t(11.0, W::Norm, t0.dim));
        }
        let hit = self.foot(k, x, y, w, &[], &[btn("").icon("refresh").tip("Reload"), btn("Done").k(K::Primary)]);
        if hit == Some(0) {
            let ids = ids.to_vec();
            bg(move || social::load_privacy(ids));
        }
        (hit != Some(1) && self.ev.enter != u64::MAX, y + 34.0)
    }

    fn m_flags(&mut self, k: u64, x: f32, y: f32, w: f32, h: f32) -> (bool, f32) {
        let t0 = self.th;
        let set = extras::FLAGS.lock().unwrap().clone();
        let y = self.head(x, y, w, "Fast flags", &format!("These are the only flags Roblox still accepts from your PC. Leave one on {} to let Roblox decide. Changes apply the next time a client starts.", b("Default")));
        let content: f32 = 18.0 * 48.0 + 24.0 + 2.0 * 34.0;
        let lh = content.min((h * 0.56).min(520.0).min(h - 300.0));
        let v = r(x - 6.0, y, w + 12.0, lh);
        let y0 = self.scroll(ML, v);
        let mut cy = y0;
        for (gi, (group, flags)) in FLAGS.iter().enumerate() {
            cy += if gi == 0 { 2.0 } else { 14.0 };
            self.label(group, x + 8.0, cy);
            cy += 20.0;
            for (name, label, hint) in flags.iter() {
                let q = r(x, cy, w, 46.0);
                cy += 48.0;
                if q.bottom() < v.y || q.y > v.bottom() {
                    continue;
                }
                let val = set.get(*name).cloned().unwrap_or_default();
                let fk = sid("flag", name);
                let p = self.press(fk ^ 3, q, Cur::Arrow, "");
                let on = if val.is_empty() { p.hov } else { 1.0 };
                self.g.fill(q, 9.0, NONE.mix(t0.bg2, on));
                self.g.text(label, r(x + 8.0, q.y + 7.0, w - 200.0, 17.0), t(12.5, W::Bold, t0.text));
                self.g.text(name, r(x + 8.0, q.y + 25.0, w - 200.0, 14.0), t(10.5, W::Norm, t0.dim));
                let cq = r(q.right() - 176.0, q.cy() - 15.0, 168.0, 30.0);
                let mut new = None;
                if name.trim_start_matches('D').starts_with("FInt") {
                    if self.focus != fk {
                        self.set_field(fk, &val);
                    }
                    let ph = if hint.is_empty() { "Default".into() } else { format!("Default ({hint})") };
                    let e = self.field(fk, cq, edit::F { digits: true, right: true, ..fld("", &ph, 9) });
                    if e.enter || e.blur {
                        let s = self.field_text(fk);
                        if s != val && (s.is_empty() || s.parse::<i64>().is_ok()) {
                            new = Some(s);
                        } else {
                            self.set_field(fk, &val);
                        }
                        if e.enter {
                            self.focus = 0;
                        }
                    }
                } else {
                    let cur = ["", "true", "false"].iter().position(|v| v.eq_ignore_ascii_case(&val));
                    if let Some(i) = self.seg(name, cq, &["Default", "On", "Off"], cur, 11.5) {
                        new = Some(["", "true", "false"][i].to_string());
                    }
                }
                if let Some(v) = new {
                    extras::set_flags(&[(*name, v)]);
                }
            }
        }
        self.scroll_end(ML, cy - y0, x + w - 1.0);
        let y = y + lh + 18.0;
        let hit = self.foot(
            k,
            x,
            y,
            w,
            &[btn("Reset all").k(K::GhostDanger).off(set.is_empty())],
            &[
                btn("Paste").icon("clipboard").tip("Paste a JSON table of flags"),
                btn("Import").icon("download").tip("Load flags from a ClientAppSettings.json file"),
                btn("Export").icon("external").tip("Save your flags as a ClientAppSettings.json file"),
                btn("Done").k(K::Primary),
            ],
        );
        match hit {
            Some(0) => self.confirm("Reset all fast flags?", "Every flag goes back to Roblox’s default.", "Reset", true, |_| extras::reset_flags()),
            Some(1) => {
                self.set_field(F1, "");
                self.open(M::PasteFlags(false));
                self.focus_on(F1, false);
            }
            Some(2) => self.dialogs.push(Dialog::FlagsIn),
            Some(3) => self.dialogs.push(Dialog::FlagsOut),
            _ => {}
        }
        (hit != Some(4) && self.ev.enter != u64::MAX, y + 34.0)
    }

    fn m_paste_flags(&mut self, k: u64, bad: &mut bool, x: f32, y: f32, w: f32) -> (bool, f32) {
        let mut y = self.head(x, y, w, "Paste fast flags", &format!("Paste a JSON table of flags, like the contents of a {}. Flags Roblox no longer accepts are skipped.", b("ClientAppSettings.json")));
        self.field(F1, r(x, y, w, 170.0), edit::F { lines: true, ..fld("", "{\n  \"FFlagDebugGraphicsPreferVulkan\": true,\n  \"DFIntTextureQualityOverride\": 3\n}", 0) });
        y += 170.0;
        if *bad {
            y += 9.0 + self.note("alert", "That isn’t a JSON table. It should look like { \"FlagName\": value }.", x, y + 9.0, w);
        }
        y += 18.0;
        let hit = self.foot(k, x, y, w, &[], &[btn("Cancel").k(K::Ghost), btn("Import").k(K::Primary)]);
        let mut open = hit != Some(0);
        if hit == Some(1) {
            let s = self.field_text(F1);
            if extras::read_flags(&s).is_none() {
                *bad = true;
                self.focus_on(F1, false);
            } else {
                extras::import_flags(&s);
                open = false;
            }
        }
        (open, y + 34.0)
    }
}
