pub mod edit;
pub mod fontload;
pub mod gfx;
pub mod home;
pub mod icons;
pub mod modals;
pub mod settings;
pub mod snow;
pub mod table;
pub mod theme;
pub mod widgets;
pub mod win;

use crate::engine::util::{self, bg};
use crate::engine::*;
use edit::{Field, fld};
use gfx::*;
use modals::M;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;
use theme::{Prefs, Theme};
use widgets::*;
use windows::Win32::Foundation::HWND;

#[derive(Clone, Copy, PartialEq)]
pub enum Cur {
    Arrow,
    Hand,
    Beam,
    No,
    Grab,
}

pub struct Hit {
    pub id: u64,
    pub r: R,
    pub cur: Cur,
    pub tip: Option<Rc<str>>,
}

#[derive(Default, Clone, Copy)]
pub struct Ev {
    pub click: u64,
    pub dbl: u64,
    pub right: u64,
    pub enter: u64,
    pub blur: u64,
    pub changed: u64,
}

#[derive(Default)]
pub struct Scroll {
    pub to: f32,
    pub at: f32,
    pub content: f32,
    pub view: R,
}

pub enum Dialog {
    Cookies,
    Font,
    Mod(usize),
    FlagsIn,
    FlagsOut,
}

pub type Act = Rc<dyn Fn(&mut App)>;

#[derive(Clone)]
pub struct Item {
    pub icon: &'static str,
    pub label: String,
    pub meta: String,
    pub active: bool,
    pub danger: bool,
    pub off: bool,
    pub who: Option<i64>,
    pub font: Option<u8>,
    pub act: Option<Act>,
}

impl Item {
    pub fn new(icon: &'static str, label: impl Into<String>, f: impl Fn(&mut App) + 'static) -> Item {
        Item { icon, label: label.into(), meta: String::new(), active: false, danger: false, off: false, who: None, font: None, act: Some(Rc::new(f)) }
    }
    pub fn sep() -> Item {
        Item { icon: "", label: String::new(), meta: String::new(), active: false, danger: false, off: true, who: None, font: None, act: None }
    }
    pub fn active(mut self, v: bool) -> Item {
        self.active = v;
        self
    }
    pub fn off(mut self, v: bool) -> Item {
        self.off = v;
        self
    }
    pub fn danger(mut self) -> Item {
        self.danger = true;
        self
    }
    pub fn meta(mut self, s: impl Into<String>) -> Item {
        self.meta = s.into();
        self
    }
    pub fn who(mut self, id: i64) -> Item {
        self.who = Some(id);
        self
    }
}

#[derive(Clone)]
pub enum PopKind {
    Menu(Rc<Vec<Item>>),
    Saved,
    SavedPs,
    Client,
    Colour(bool),
}

pub struct Pop {
    pub kind: PopKind,
    pub anchor: R,
    pub from: u64,
    pub width: f32,
    pub right: bool,
    pub born: f64,
    pub gone: Option<f64>,
    pub rect: R,
}

pub struct Open {
    pub m: M,
    pub key: u64,
    pub born: f64,
    pub gone: Option<f64>,
}

pub struct Toast {
    kind: char,
    text: String,
    born: f64,
    gone: Option<f64>,
}

#[derive(Clone, Default)]
pub struct Row {
    pub id: i64,
    pub user: String,
    pub alias: String,
    pub name: String,
    pub group: String,
    pub pri: bool,
    pub avatar: Option<Arc<Vec<u8>>>,
    pub moderated: bool,
    pub pw: bool,
    pub fps: i32,
    pub pid: u32,
    pub since: i64,
}

#[derive(Default)]
pub struct State {
    pub accs: Vec<Row>,
    pub place_id: i64,
    pub place: Option<roblox::PlaceInfo>,
    pub saved: Vec<places::Place>,
    pub ps: Option<places::Private>,
    pub private: Vec<places::Private>,
    pub resolving: bool,
    pub best: bool,
    pub last: Option<(i64, String)>,
    pub build: builds::State,
    pub multi: bool,
    pub alive: i32,
    pub cpu: i32,
    pub login: bool,
    pub windows: usize,
}

pub struct Marquee {
    pub start: (f32, f32),
    pub start_c: f32,
    pub add: bool,
    pub base: HashSet<i64>,
    pub on: bool,
    pub row: Option<i64>,
    pub shift: bool,
}

pub struct Hand {
    title: String,
    text: String,
}

pub struct App {
    pub g: Gfx,
    pub p: Prefs,
    pub th: Theme,
    pub s: Rc<State>,
    pub hwnd: HWND,
    pub hits: Vec<Hit>,
    pub areas: Vec<(u64, R)>,
    pub bars: HashMap<u64, (u64, f32)>,
    pub tabs: Vec<u64>,
    pub mx: f32,
    pub my: f32,
    pub hover: u64,
    pub down: u64,
    pub down_at: (f32, f32, f32),
    pub ev: Ev,
    pub focus: u64,
    pub fields: HashMap<u64, Field>,
    pub caret: Option<(f32, f32, f32)>,
    pub blink: f64,
    pub anims: HashMap<u64, Anim>,
    pub stamps: HashMap<u64, f64>,
    pub scrolls: HashMap<u64, Scroll>,
    pub heights: HashMap<u64, f32>,
    pub fav_rows: usize,
    pub snow: f64,
    pub always: bool,
    pub caps: Vec<(R, f32)>,
    pub lids: Vec<R>,
    pub snowed: f64,
    pub veil: f32,
    pub modals: Vec<Open>,
    pub pop: Option<Pop>,
    pub toasts: Vec<Toast>,
    pub tip: Option<(u64, Rc<str>, R, f64)>,
    pub sel: HashSet<i64>,
    pub last_click: Option<i64>,
    pub group: Option<String>,
    pub drag: Option<(i64, usize, usize)>,
    pub mark: Option<Marquee>,
    pub list: table::Geo,
    pub dialogs: Vec<Dialog>,
    pub hand: Option<Hand>,
    pub elevating: bool,
    pub elevated: bool,
    pub login_hidden: bool,
    pub old_window: isize,
    pub maxed: bool,
    pub active: bool,
    pub moving: bool,
    pub slow: bool,
    pub now: f64,
    pub dt: f32,
    pub tick: u32,
    pub frames: u32,
    pub wake: f64,
    clock: Instant,
    clicked_at: (f64, u64, u8),
    behind: bool,
    pub place_due: Option<f64>,
    pub net_sel: Option<usize>,
    pub tab: usize,
    pub tab_dir: f32,
    pub cookies_busy: Arc<std::sync::atomic::AtomicBool>,
    pub icons: HashMap<String, Arc<Vec<u8>>>,
    pub update_seen: bool,
    pub update_auto: bool,
    pub brand: Arc<Vec<u8>>,
    pub shot: bool,
    pub font_on: bool,
    pub shift: bool,
    high: u16,
    key_n: u64,
    pub hue: f32,
    pub previews: bool,
}

pub const TOP: f32 = 52.0;
pub const PLACE_ID: u64 = id("placeId", 0);
pub const PLACE_NAME: u64 = id("placeName", 0);
pub const SEARCH: u64 = id("search", 0);
pub const PS_LINK: u64 = id("psLink", 0);
pub const HASH: u64 = id("verHash", 0);
pub const LIST: u64 = id("list", 0);
pub const ENTER: u64 = id("enter", 0);
pub const SWAP: u64 = id("swap", 0);
pub const HERO: u64 = id("hero", 0);
const BACK: u64 = id("back", 0);

pub fn compact(n: i64) -> String {
    let f = |v: f64, s: &str| format!("{}{s}", format!("{v:.1}").trim_end_matches(".0"));
    match n {
        n if n < 0 => "–".into(),
        n if n >= 1_000_000_000 => f(n as f64 / 1e9, "B"),
        n if n >= 1_000_000 => f(n as f64 / 1e6, "M"),
        n if n >= 1000 => f(n as f64 / 1e3, "K"),
        n => n.to_string(),
    }
}

pub fn ago(t: i64) -> String {
    let s = (util::now() - t).max(0);
    match s {
        0..60 => "just now".into(),
        60..3600 => format!("{} min ago", s / 60),
        3600..86400 => format!("{} h ago", s / 3600),
        86400..172800 => "yesterday".into(),
        _ => format!("{} days ago", s / 86400),
    }
}

impl App {
    pub fn new(hwnd: HWND, old: isize) -> windows::core::Result<App> {
        let p = Prefs::load();
        let mut a = App {
            g: Gfx::new(hwnd)?,
            th: Theme::new(&p),
            p,
            s: Rc::new(State::default()),
            hwnd,
            hits: Vec::new(),
            areas: Vec::new(),
            bars: HashMap::new(),
            tabs: Vec::new(),
            mx: -999.0,
            my: -999.0,
            hover: 0,
            down: 0,
            down_at: (0.0, 0.0, 0.0),
            ev: Ev::default(),
            focus: 0,
            fields: HashMap::new(),
            caret: None,
            blink: 0.0,
            anims: HashMap::new(),
            stamps: HashMap::new(),
            scrolls: HashMap::new(),
            heights: HashMap::new(),
            fav_rows: 3,
            snow: 40.0,
            always: std::env::var_os("VELS_SNOW").is_some(),
            caps: vec![],
            lids: vec![],
            snowed: 0.0,
            veil: 0.0,
            modals: Vec::new(),
            pop: None,
            toasts: Vec::new(),
            tip: None,
            sel: HashSet::new(),
            last_click: None,
            group: None,
            drag: None,
            mark: None,
            list: table::Geo::default(),
            dialogs: Vec::new(),
            hand: None,
            elevating: false,
            elevated: proc::is_elevated(),
            login_hidden: false,
            old_window: old,
            maxed: false,
            active: true,
            moving: false,
            slow: false,
            now: 1.0,
            dt: 0.016,
            tick: 1,
            frames: 0,
            wake: f64::MAX,
            clock: Instant::now(),
            clicked_at: (0.0, 0, 0),
            behind: true,
            place_due: None,
            net_sel: None,
            tab: 0,
            tab_dir: 1.0,
            cookies_busy: Default::default(),
            icons: HashMap::new(),
            update_seen: false,
            update_auto: false,
            brand: Arc::new(include_bytes!("../../assets/brand.png").to_vec()),
            shot: false,
            font_on: true,
            shift: false,
            high: 0,
            key_n: 0,
            hue: 0.0,
            previews: false,
        };
        a.load_font();
        a.sync();
        let id = a.s.place_id;
        a.set_field(PLACE_ID, &if id > 0 { id.to_string() } else { String::new() });
        a.replay(ENTER);
        Ok(a)
    }

    pub fn load_font(&mut self) {
        let name = self.p.font.clone();
        let files = if name == "Inter" || name == "system" { Vec::new() } else { fontload::cached(&name) };
        if files.is_empty() && name != "Inter" && name != "system" {
            let n = name.clone();
            bg(move || {
                if fontload::fetch(&n) {
                    util::touch();
                } else {
                    util::log(format!("[!] Could not download the {n} font."));
                }
            });
            self.g.set_font("Inter", &[], self.p.soft);
        } else {
            self.g.set_font(&name, &files, self.p.soft);
        }
        self.font_on = name == "Inter" || name == "system" || !files.is_empty();
    }

    pub fn look(&mut self, f: impl FnOnce(&mut Prefs)) {
        let (font, soft) = (self.p.font.clone(), self.p.soft);
        f(&mut self.p);
        self.p.save();
        self.th = Theme::new(&self.p);
        self.g.clear_texts();
        self.behind = true;
        if font != self.p.font || soft != self.p.soft {
            self.load_font();
        }
        self.sync_frame();
    }

    pub fn sync_frame(&self) {
        win::frame_colours(self.hwnd, self.th.top.u32(), self.th.line2.u32(), self.th.text.u32(), self.th.light);
    }

    pub fn sync(&mut self) {
        let pids = launch::TRACK.lock().unwrap().pids.clone();
        let caps = extras::FPS.lock().unwrap().caps.clone();
        let accs: Vec<Row> = accounts::LIST
            .lock()
            .unwrap()
            .iter()
            .map(|a| Row {
                id: a.id,
                user: a.username.clone(),
                alias: a.alias.clone(),
                name: a.label().to_string(),
                group: a.group.clone(),
                pri: a.priority,
                avatar: a.avatar.clone(),
                moderated: a.moderated,
                pw: !a.password.is_empty(),
                fps: caps.get(&a.id).copied().unwrap_or(0),
                pid: pids.get(&a.id).copied().unwrap_or(0),
                since: 0,
            })
            .map(|mut r| {
                if r.pid > 0 {
                    r.since = proc::started_at(r.pid);
                }
                r
            })
            .collect();
        let place_id = places::CURRENT.load(Relaxed);
        let place = roblox::PLACE.lock().unwrap().clone().filter(|p| p.id == place_id);
        if place.as_ref().is_some_and(|p| p.loaded) && !self.s.place.as_ref().is_some_and(|p| p.loaded && p.id == place_id) {
            self.replay(HERO);
        }
        let s = State {
            place_id,
            place,
            saved: places::SAVED.lock().unwrap().clone(),
            ps: places::ACTIVE.lock().unwrap().clone().filter(|p| !p.code.is_empty()),
            private: places::PRIVATE.lock().unwrap().clone(),
            resolving: places::RESOLVING.load(Relaxed),
            best: places::BEST.load(Relaxed),
            last: places::LAST.lock().unwrap().clone().filter(|l| l.0 > 0 && !l.1.is_empty()),
            build: builds::STATE.lock().unwrap().clone(),
            multi: launch::WATCHING.load(Relaxed),
            alive: proc::ALIVE.load(Relaxed),
            cpu: proc::CPU.load(Relaxed),
            login: login::WAITING.load(Relaxed),
            windows: arrange::OPEN.load(Relaxed),
            accs,
        };
        self.sel.retain(|i| s.accs.iter().any(|a| a.id == *i));
        if !s.login {
            self.login_hidden = false;
        }
        if s.place_id != self.s.place_id && self.focus != PLACE_ID && self.place_due.is_none() {
            let v = if s.place_id > 0 { s.place_id.to_string() } else { String::new() };
            self.set_field(PLACE_ID, &v);
        }
        if self.focus != PLACE_NAME && self.place_due.is_none() {
            let v = s.saved.iter().find(|p| p.id == s.place_id).map(|p| p.name.clone()).unwrap_or_default();
            self.set_field(PLACE_NAME, &v);
        }
        self.s = Rc::new(s);
    }

    pub fn refresh(&mut self) {
        for l in util::take_log() {
            let kind = l.chars().nth(1).filter(|_| l.starts_with('[')).unwrap_or('i');
            let text = if l.starts_with('[') { l.split_once("] ").map(|x| x.1.to_string()).unwrap_or(l.clone()) } else { l.clone() };
            self.toast(kind, &text);
        }
        if !self.font_on && !fontload::cached(&self.p.font).is_empty() {
            self.load_font();
        }
        if self.previews && self.pop.is_some() {
            self.load_previews();
        }
        self.sync();
        self.behind = true;
        self.update_prompt();
    }

    pub fn has_log(&self) -> bool {
        false
    }

    pub fn toast(&mut self, kind: char, text: &str) {
        if self.toasts.last().is_some_and(|t| t.text == text && t.gone.is_none()) {
            return;
        }
        self.toasts.push(Toast { kind, text: text.into(), born: self.time(), gone: None });
        if self.toasts.len() > 4 {
            self.toasts.remove(0);
        }
    }

    pub fn handoff(&mut self, title: &str, text: &str, _final: bool) {
        self.hand = Some(Hand { title: title.into(), text: text.into() });
    }

    pub fn row(&self, id: i64) -> Option<Row> {
        self.s.accs.iter().find(|a| a.id == id).cloned()
    }
    pub fn picked(&self) -> Vec<i64> {
        self.s.accs.iter().filter(|a| self.sel.contains(&a.id)).map(|a| a.id).collect()
    }
    pub fn shown(&self, a: &Row) -> String {
        if self.p.anon { "Hidden account".into() } else { a.name.clone() }
    }

    fn top_hit(&self) -> Option<&Hit> {
        self.hits.iter().rev().find(|h| h.r.has(self.mx, self.my))
    }
    pub fn cursor(&self) -> Cur {
        if self.drag.is_some() {
            return Cur::Grab;
        }
        self.top_hit().map(|h| h.cur).unwrap_or(Cur::Arrow)
    }
    pub fn is_caption(&self, x: f32, y: f32) -> bool {
        y < self.top_h() && self.hand.is_none() && !self.hits.iter().rev().find(|h| h.r.has(x, y)).is_some_and(|h| h.id != BACK)
    }
    pub fn top_h(&self) -> f32 {
        if self.p.compact { 44.0 } else { TOP }
    }
    pub fn captured(&self) -> bool {
        self.down != 0 || self.drag.is_some() || self.mark.is_some()
    }
    pub fn wants_second(&self) -> bool {
        !self.toasts.is_empty() || self.place_due.is_some() || self.modals.iter().any(|m| m.gone.is_none() && matches!(m.m, M::Settings) && self.tab == 3)
    }
    pub fn quiet(&self) -> bool {
        !self.moving && !self.slow && self.pop.is_none()
    }
    pub fn resized(&mut self) {
        self.behind = true;
        self.close_pop();
    }
    pub fn lost_focus(&mut self) {
        self.tip = None;
        self.down = 0;
        self.drag = None;
        self.mark = None;
        self.behind = true;
    }

    pub fn mouse(&mut self, x: f32, y: f32) -> bool {
        let moved = (x - self.mx).abs() + (y - self.my).abs() > 0.0;
        (self.mx, self.my) = (x, y);
        if !moved {
            return false;
        }
        if self.down != 0 && self.fields.contains_key(&self.down) && self.down == self.focus {
            self.field_point(self.down, x, y, true);
            return true;
        }
        if let Some((area, h)) = self.bars.get(&self.down).copied() {
            if let Some(s) = self.scrolls.get_mut(&area) {
                let k = (s.content - s.view.h) / (s.view.h - h).max(1.0);
                s.to = (self.down_at.2 + (y - self.down_at.1) * k).clamp(0.0, (s.content - s.view.h).max(0.0));
                s.at = s.to;
            }
            return true;
        }
        if self.drag.is_some() || self.mark.is_some() {
            return self.list_move();
        }
        if self.down != 0 && self.colour_drag(self.down) {
            return true;
        }
        let h = self.top_hit().map(|h| h.id).unwrap_or(0);
        if h != self.hover {
            self.hover = h;
            self.tip = None;
            return true;
        }
        false
    }

    pub fn time(&self) -> f64 {
        self.clock.elapsed().as_secs_f64() + 1.0
    }
    pub fn tip_wait(&self) -> bool {
        self.tip.is_none() && self.hover != 0 && self.down == 0 && self.top_hit().is_some_and(|h| h.id == self.hover && h.tip.is_some())
    }
    pub fn tip_show(&mut self) -> bool {
        if self.tip.is_some() || self.down != 0 || self.pop.as_ref().is_some_and(|p| p.from == self.hover) {
            return false;
        }
        let v = self.top_hit().filter(|h| h.id == self.hover).and_then(|h| h.tip.clone().map(|t| (h.id, t, h.r)));
        if let Some((i, t, q)) = v {
            self.tip = Some((i, t, q, self.time()));
            return true;
        }
        false
    }

    pub fn mouse_down(&mut self, shift: bool, ctrl: bool) {
        self.tip = None;
        let hit = self.top_hit().map(|h| h.id).unwrap_or(0);
        self.hover = hit;
        self.down = hit;
        self.down_at = (self.mx, self.my, 0.0);
        if self.pop.as_ref().is_some_and(|p| p.gone.is_none() && !p.rect.has(self.mx, self.my) && p.from != hit) {
            self.close_pop();
        }
        if hit != self.focus && self.focus != 0 && !(self.pop.is_some() && !self.fields.contains_key(&hit)) {
            self.ev.blur = self.focus;
            self.focus = 0;
            self.caret = None;
        }
        let now = self.time();
        let n = if self.clicked_at.1 == hit && now - self.clicked_at.0 < 0.4 { self.clicked_at.2 % 3 + 1 } else { 1 };
        self.clicked_at = (now, hit, n);
        if self.tabs.contains(&hit) {
            self.focus_on(hit, false);
            self.field_point(hit, self.mx, self.my, shift);
            if let Some(f) = self.fields.get_mut(&hit) {
                match n {
                    2 => f.word(),
                    3 => f.all(),
                    _ => {}
                }
            }
        } else if let Some((area, _)) = self.bars.get(&hit) {
            self.down_at.2 = self.scrolls.get(area).map(|s| s.at).unwrap_or(0.0);
        } else if self.colour_drag(hit) {
        } else {
            self.list_down(hit, shift, ctrl);
        }
        if let Some(m) = self.modals.last_mut()
            && hit == BACK
            && m.gone.is_none()
            && !matches!(m.m, M::Update)
        {
            m.gone = Some(now);
        }
        if self.ev.blur != 0 {
            self.settle();
        }
    }

    pub fn mouse_up(&mut self, shift: bool) {
        let d = std::mem::take(&mut self.down);
        if self.list_up() {
            self.settle();
            return;
        }
        let hit = self.top_hit().map(|h| h.id).unwrap_or(0);
        self.hover = hit;
        if d != 0 && d == hit {
            self.ev.click = hit;
            if self.clicked_at.2 == 2 {
                self.ev.dbl = hit;
            }
            self.shift = shift;
        }
        self.settle();
    }

    pub fn mouse_right(&mut self) {
        let hit = self.top_hit().map(|h| h.id).unwrap_or(0);
        self.close_pop();
        if self.tabs.contains(&hit) {
            self.focus_on(hit, false);
            self.field_menu(hit, self.mx, self.my);
        } else {
            self.ev.right = hit;
        }
        self.settle();
    }

    pub fn wheel(&mut self, d: f32) -> bool {
        self.tip = None;
        let Some((k, _)) = self.areas.iter().rev().find(|a| a.1.has(self.mx, self.my)).copied() else { return false };
        if let Some(f) = self.fields.get_mut(&k) {
            f.sy = (f.sy - d * 50.0).max(0.0);
            return true;
        }
        if let Some(s) = self.scrolls.get_mut(&k) {
            s.to = (s.to - d * 100.0).clamp(0.0, (s.content - s.view.h).max(0.0));
            if k == LIST || k == id("side", 0) {
                self.close_pop();
            }
        }
        true
    }

    pub fn key(&mut self, vk: u16, ctrl: bool, shift: bool) -> bool {
        self.tip = None;
        if self.hand.is_some() {
            return true;
        }
        if vk == 0x1B {
            if self.pop.as_ref().is_some_and(|p| p.gone.is_none()) {
                self.close_pop();
            } else if let Some(m) = self.modals.iter_mut().rev().find(|m| m.gone.is_none()) {
                if !matches!(m.m, M::Update) {
                    m.gone = Some(self.now);
                }
            } else if self.drag.is_some() || self.mark.is_some() {
                self.lost_focus();
            } else if self.focus != 0 {
                self.ev.blur = self.focus;
                self.focus = 0;
            } else {
                self.sel.clear();
            }
            self.settle();
            return true;
        }
        if vk == 0x09 && !self.tabs.is_empty() {
            let i = self.tabs.iter().position(|t| *t == self.focus);
            let n = self.tabs.len();
            let j = match (i, shift) {
                (Some(i), false) => (i + 1) % n,
                (Some(i), true) => (i + n - 1) % n,
                (None, _) => 0,
            };
            self.focus_on(self.tabs[j], true);
            self.settle();
            return true;
        }
        if ctrl && vk == 0x46 && self.modals.is_empty() {
            self.focus_on(SEARCH, true);
            self.settle();
            return true;
        }
        if self.focus != 0 {
            if self.field_key(vk, ctrl, shift) {
                self.settle();
                return true;
            }
            if vk == 0x0D {
                self.ev.enter = self.focus;
                self.settle();
                return true;
            }
            return false;
        }
        if vk == 0x0D && !self.modals.is_empty() {
            self.ev.enter = u64::MAX;
            self.settle();
            return true;
        }
        if self.modals.is_empty() {
            if ctrl && vk == 0x41 {
                for i in self.visible() {
                    self.sel.insert(self.s.accs[i].id);
                }
                self.settle();
                return true;
            }
            if vk == 0x2E && !self.sel.is_empty() {
                let ids = self.picked();
                self.ask_delete(ids);
                self.settle();
                return true;
            }
        }
        false
    }

    pub fn char(&mut self, c: u16) {
        if self.focus == 0 {
            return;
        }
        let mut buf = vec![c];
        if (0xD800..0xDC00).contains(&c) {
            self.high = c;
            return;
        }
        if (0xDC00..0xE000).contains(&c) {
            buf = vec![std::mem::take(&mut self.high), c];
        }
        self.field_char(&String::from_utf16_lossy(&buf));
        self.settle();
    }

    pub fn settle(&mut self) {
        self.behind = true;
        self.pass(true);
        self.ev = Ev::default();
        self.sync();
        self.pass(true);
        self.hover = self.top_hit().map(|h| h.id).unwrap_or(0);
    }

    pub fn render(&mut self, part: Option<R>) {
        if part.is_none() {
            let t = self.time();
            if self.place_due.is_some_and(|d| t >= d) {
                self.place_due = None;
                let v = self.field_text(PLACE_ID).parse().unwrap_or(0);
                places::set_current(v);
                bg(move || roblox::fetch_place(v));
                self.sync();
            }
            if self.tick < 4 {
                self.pass(true);
                self.pass(true);
            }
        }
        let part = part.filter(|_| !self.th.xmas || self.g.has_base());
        if !self.th.xmas {
            self.g.drop_base();
        }
        if !self.g.begin(part) {
            return;
        }
        self.frames += 1;
        self.g.mute = false;
        self.pass(false);
        if self.th.xmas {
            self.g.base_save();
            self.flakes();
        }
        self.g.end();
    }

    fn pass(&mut self, mute: bool) {
        let t = self.time();
        if !mute {
            self.dt = (t - self.now) as f32;
        }
        self.now = t;
        self.tick = self.tick.wrapping_add(1);
        if mute {
            self.g.begin_mute();
        }
        self.hits.clear();
        self.areas.clear();
        self.bars.clear();
        self.tabs.clear();
        self.moving = false;
        self.slow = false;
        self.wake = self.place_due.unwrap_or(f64::MAX);
        let (w, h) = self.g.wh();
        let full = r(0.0, 0.0, w, h);
        let live = self.modals.iter().rposition(|m| m.gone.is_none());
        let live = live.map(|i| self.modals[i].key);
        self.modals.retain(|m| m.gone.is_none_or(|g| t - g < 0.17));
        if self.modals.iter().all(|m| m.gone.is_some()) && self.pop.is_none() && self.focus != 0 && self.modals.iter().any(|_| true) {
            self.focus = 0;
        }
        let mut fade = None;
        for i in 0..self.modals.len() {
            let (b, g) = (self.modals[i].born, self.modals[i].gone);
            let v = self.life(b, g, 260.0, 170.0);
            fade = Some(v.max(fade.unwrap_or(0.0)));
        }
        let bgc = self.th.bg;
        self.veil = fade.unwrap_or(0.0);
        self.lids.clear();
        match fade {
            None => {
                self.g.drop_backdrop();
                self.g.fill(full, 0.0, bgc);
                self.home(w, h);
            }
            Some(v) => {
                if mute {
                    self.home(w, h);
                } else {
                    let whole = v >= 0.999;
                    self.g.fill(full, 0.0, bgc);
                    if !whole {
                        self.home(w, h);
                    }
                    if !self.g.has_backdrop() || (self.behind && whole) {
                        let (hits, areas, bars, tabs) = (self.hits.len(), self.areas.len(), self.bars.clone(), self.tabs.len());
                        let slow = self.slow;
                        if self.g.backdrop_begin(bgc) {
                            self.home(w, h);
                            self.g.backdrop_end();
                        }
                        self.slow = slow;
                        self.hits.truncate(hits);
                        self.areas.truncate(areas);
                        self.bars = bars;
                        self.tabs.truncate(tabs);
                        self.behind = false;
                    }
                    self.g.alpha = v;
                    self.g.backdrop_draw_at(v);
                    self.g.alpha = 1.0;
                }
                self.g.fill(full, 0.0, if self.th.light { BLACK.a(0.35 * v) } else { hex(0x050607).a(0.6 * v) });
                self.tabs.clear();
                let list = std::mem::take(&mut self.modals);
                let n = list.len();
                let mut kept = Vec::new();
                for (i, mut m) in list.into_iter().enumerate() {
                    if i + 1 == n {
                        self.tabs.clear();
                    }
                    self.hits.push(Hit { id: BACK, r: full, cur: Cur::Arrow, tip: None });
                    self.areas.push((0, full));
                    if i > 0 {
                        self.g.fill(full, 0.0, BLACK.a(0.45 * v));
                    }
                    let k = self.life(m.born, m.gone, 380.0, 170.0);
                    let keep = self.g.alpha;
                    self.g.alpha = k;
                    let moved = k < 0.999;
                    if moved {
                        let (dy, s) = if m.gone.is_some() { (8.0, 0.03) } else { (14.0, 0.04) };
                        let z = 1.0 - s * (1.0 - k);
                        self.g.push(z, z, 0.0, w / 2.0, h / 2.0, 0.0, dy * (1.0 - k));
                    }
                    let ev = self.ev;
                    if Some(m.key) != live {
                        self.ev = Ev::default();
                    }
                    let open = self.modal(&mut m, w, h);
                    self.ev = ev;
                    if moved {
                        self.g.pop();
                    }
                    self.g.alpha = keep;
                    if !open && m.gone.is_none() {
                        m.gone = Some(t);
                    }
                    kept.push(m);
                }
                kept.append(&mut self.modals);
                self.modals = kept;
            }
        }
        self.draw_toasts(w, h);
        self.draw_pop(w, h);
        self.overlays(w, h);
        self.draw_tip(w, h);
        let k = self.tick;
        self.anims.retain(|_, a| k.wrapping_sub(a.used) < 4);
    }

    pub fn life(&mut self, born: f64, gone: Option<f64>, i: f32, o: f32) -> f32 {
        match gone {
            Some(g) => 1.0 - self.rise(g, 0.0, o).powi(2),
            None => ease(Ease::Slow, self.rise(born, 0.0, i)),
        }
    }

    pub fn open(&mut self, m: M) {
        self.close_pop();
        self.focus = 0;
        self.key_n += 1;
        self.modals.push(Open { m, key: self.key_n, born: self.now, gone: None });
    }

    pub fn close_pop(&mut self) {
        let now = self.now;
        if let Some(p) = &mut self.pop
            && p.gone.is_none()
        {
            p.gone = Some(now);
        }
    }

    pub fn popup(&mut self, kind: PopKind, anchor: R, from: u64, width: f32, right: bool) {
        if self.pop.as_ref().is_some_and(|p| p.gone.is_none() && p.from == from && from != id("ctx", 0)) {
            self.close_pop();
            return;
        }
        self.scroll_to(id("pop", 0), 0.0);
        self.heights.remove(&id("pop", 0));
        self.pop = Some(Pop { kind, anchor, from, width, right, born: self.now, gone: None, rect: R::default() });
    }

    pub fn menu(&mut self, anchor: R, from: u64, items: Vec<Item>, width: f32, right: bool) {
        self.popup(PopKind::Menu(Rc::new(items)), anchor, from, width, right);
    }

    fn draw_pop(&mut self, w: f32, h: f32) {
        let Some(mut p) = self.pop.take() else { return };
        if p.gone.is_some_and(|g| self.now - g > 0.13) {
            return;
        }
        let hk = id("pop", 0);
        let content = self.heights.get(&hk).copied().unwrap_or(0.0);
        let ph = content.min(420f32.min(h - 24.0)) + 12.0;
        let x = (if p.right { p.anchor.right() - p.width } else { p.anchor.x }).clamp(8.0, (w - p.width - 8.0).max(8.0));
        let mut y = p.anchor.bottom() + 6.0;
        if y + ph > h - 8.0 {
            y = (p.anchor.y - ph - 6.0).max(8.0);
        }
        let q = r(x, y, p.width, ph);
        p.rect = q;
        let k = self.life(p.born, p.gone, 220.0, 130.0);
        let t0 = self.th;
        self.g.alpha = k;
        let moved = k < 0.999;
        if moved {
            let s = 0.95 + 0.05 * k;
            self.g.push(s, s, 0.0, q.cx(), q.y, 0.0, -6.0 * (1.0 - k));
        }
        let rad = self.rad(12.0, Sh::Pop);
        self.g.shadow(q, rad, 18.0, 40.0, -10.0, BLACK.a(if t0.light { 0.3 } else { 0.85 }));
        self.g.boxed(q, rad, t0.pop, t0.line2);
        self.hits.push(Hit { id: id("popbg", 0), r: q, cur: Cur::Arrow, tip: None });
        self.areas.push((0, q));
        let ev = self.ev;
        if p.gone.is_some() {
            self.ev = Ev::default();
        }
        let v = q.inset(5.0);
        let y0 = self.scroll(hk, r(v.x, v.y, v.w, v.h));
        let kind = p.kind.clone();
        let from = p.from;
        let anchor = p.anchor;
        self.pop = Some(p);
        let end = match kind {
            PopKind::Menu(items) => self.draw_menu(&items, v.x, y0, v.w),
            PopKind::Saved => self.draw_saved(v.x, y0, v.w),
            PopKind::SavedPs => self.draw_saved_ps(v.x, y0, v.w),
            PopKind::Client => self.draw_client(v.x, y0, v.w),
            PopKind::Colour(accent) => self.draw_colour(accent, v.x, y0, v.w),
        };
        self.scroll_end(hk, end - y0, q.right() - 10.0);
        self.heights.insert(hk, end - y0);
        self.ev = ev;
        if moved {
            self.g.pop();
        }
        self.g.alpha = 1.0;
        let _ = (from, anchor);
    }

    pub fn mi(&mut self, k: u64, q: R, on: bool, danger: bool, off: bool) -> (Press, C) {
        let p = self.press(k, q, if off { Cur::Arrow } else { Cur::Hand }, "");
        let t0 = self.th;
        let hov = if off { 0.0 } else { p.hov };
        let bg = if on { t0.picked } else { NONE }.mix(if danger { t0.bad_bg } else { t0.mi_hover }, hov);
        let rad = self.rad(8.0, Sh::Small);
        self.g.fill(q, rad, bg);
        if on {
            self.g.fill(r(q.x, q.y + 8.0, 3.0, q.h - 16.0), 1.5, t0.accent);
        }
        (Press { click: p.click && !off, ..p }, if danger { t0.red } else { t0.mi.mix(t0.text, hov) })
    }

    fn draw_menu(&mut self, items: &[Item], x: f32, mut y: f32, w: f32) -> f32 {
        let t0 = self.th;
        let clip = self.g.clip_rect();
        for (i, it) in items.iter().enumerate() {
            if it.label.is_empty() {
                self.g.fill(r(x + 4.0, y + 5.0, w - 8.0, self.g.hair()), 0.0, t0.line);
                y += 11.0;
                continue;
            }
            let q = r(x, y, w, 32.0);
            y += 32.0;
            if q.bottom() < clip.y || q.y > clip.bottom() {
                continue;
            }
            let (p, fg) = self.mi(id("mi", i as i64), q, it.active, it.danger, it.off);
            let keep = self.g.alpha;
            if it.off {
                self.g.alpha *= 0.38;
            }
            let mut tx = q.x + 10.0;
            if let Some(a) = it.who.and_then(|w| self.row(w)) {
                let anon = self.p.anon;
                self.avatar(r(tx, q.cy() - 11.0, 22.0, 22.0), a.avatar.as_ref(), &a.name, anon);
                tx += 31.0;
            } else {
                self.g.icon(it.icon, r(tx, q.cy() - 7.5, 15.0, 15.0), if it.danger { t0.red } else { t0.muted });
                tx += 24.0;
            }
            let mut right = q.right() - 8.0;
            if !it.meta.is_empty() {
                let st = t(11.5, W::Norm, t0.dim).tnum();
                let mw = self.g.width(&it.meta, st).min(q.w * 0.5);
                self.g.text(&it.meta, r(right - mw, q.y, mw + 1.0, q.h), st);
                right -= mw + 9.0;
            }
            let fam = it.font.map(Fam::Preview).unwrap_or(Fam::Ui);
            self.g.text(&it.label, r(tx, q.y, right - tx, q.h), t(13.5, W::Btn, fg).fam(fam));
            self.g.alpha = keep;
            if p.click {
                self.close_pop();
                if let Some(f) = it.act.clone() {
                    f(self);
                }
            }
        }
        y
    }

    fn pop_form(&mut self, k: u64, x: f32, y: f32, w: f32, ph: &str, on: bool) -> Option<String> {
        let t0 = self.th;
        self.g.fill(r(x + 4.0, y + 5.0, w - 8.0, self.g.hair()), 0.0, t0.line);
        let y = y + 15.0;
        let b = btn("Save").sm().k(K::Good).off(!on);
        let bw = self.btn_w(&b);
        let e = self.field(k, r(x + 4.0, y, w - bw - 14.0, 30.0), edit::F { off: !on, ..fld("plus", ph, 60) });
        let c = self.btn(k ^ 7, r(x + w - bw - 4.0, y + 1.0, bw, 28.0), b);
        (c || e.enter).then(|| {
            let v = self.field_text(k).trim().to_string();
            self.set_field(k, "");
            self.focus = 0;
            self.close_pop();
            v
        })
    }

    fn draw_saved(&mut self, x: f32, y: f32, w: f32) -> f32 {
        let s = self.s.clone();
        let mut list = s.saved.clone();
        list.sort_by_key(|p| !p.fav);
        let t0 = self.th;
        let sk = id("poplist", 0);
        let lh = if list.is_empty() { 40.0 } else { (list.len() as f32 * 32.0).min(260.0) };
        if list.is_empty() {
            self.g.text("No saved places yet", r(x + 10.0, y, w, 40.0), t(13.5, W::Norm, t0.dim));
        } else {
            let mut cy = self.scroll(sk, r(x, y, w, lh));
            let c0 = cy;
            for p in &list {
                let q = r(x, cy, w, 32.0);
                cy += 32.0;
                let (m, fg) = self.mi(id("pl", p.id), q, p.id == s.place_id, false, false);
                let fq = r(q.x + 6.0, q.y + 5.0, 22.0, 22.0);
                let f = self.press(id("plf", p.id), fq, Cur::Hand, if p.fav { "Remove from favourites" } else { "Favourite" });
                self.g.fill(fq, 6.0, t0.track.a(f.hov));
                let c = if p.fav { t0.amber } else { t0.dim.mix(t0.amber, f.hov) };
                self.g.icon_ex("star", fq.mid(14.0, 14.0), c, 2.0, if p.fav { c } else { NONE }, 0.0);
                let (rq, xq) = (r(q.right() - 52.0, q.y + 5.0, 22.0, 22.0), r(q.right() - 28.0, q.y + 5.0, 22.0, 22.0));
                let (rk, xk) = (id("plr", p.id), id("plx", p.id));
                let over = m.over || f.over || self.hover == rk || self.hover == xk;
                let mut right = q.right() - 8.0;
                if over {
                    let a = self.press(rk, rq, Cur::Hand, "Rename");
                    self.g.fill(rq, 6.0, t0.track.a(a.hov));
                    self.g.icon("pencil", rq.mid(13.0, 13.0), t0.dim.mix(t0.text, a.hov));
                    let d = self.press(xk, xq, Cur::Hand, "Remove");
                    self.g.fill(xq, 6.0, t0.bad_bg.a(d.hov));
                    self.g.icon("x", xq.mid(13.0, 13.0), t0.dim.mix(t0.red, d.hov));
                    right = rq.x - 4.0;
                    if a.click {
                        self.ask_rename(p.id);
                    }
                    if d.click {
                        places::remove_place(p.id);
                    }
                } else {
                    let st = t(11.5, W::Norm, t0.dim).tnum();
                    let mw = self.g.width(&p.id.to_string(), st);
                    self.g.text(&p.id.to_string(), r(right - mw, q.y, mw + 1.0, 32.0), st);
                    right -= mw + 9.0;
                }
                let n = if p.name.is_empty() { "(unnamed)" } else { &p.name };
                self.g.text(n, r(q.x + 37.0, q.y, right - q.x - 37.0, 32.0), t(13.5, W::Btn, fg));
                if f.click {
                    places::favourite(p.id, !p.fav, "");
                }
                if m.click {
                    self.go_place(p.id);
                    self.close_pop();
                }
            }
            self.scroll_end(sk, cy - c0, x + w - 8.0);
        }
        let on = s.place_id > 0;
        let ph = if on { format!("Name for place {}", s.place_id) } else { "Set a Place ID first".into() };
        if let Some(v) = self.pop_form(id("savePlace", 0), x, y + lh, w, &ph, on) {
            let name = if v.is_empty() { s.place.as_ref().map(|p| if p.place_name.is_empty() { p.name.clone() } else { p.place_name.clone() }).unwrap_or_default() } else { v };
            places::save_place(s.place_id, &name);
        }
        y + lh + 49.0
    }

    fn draw_saved_ps(&mut self, x: f32, y: f32, w: f32) -> f32 {
        let s = self.s.clone();
        let t0 = self.th;
        let sk = id("poplist", 1);
        let list = &s.private;
        let lh = if list.is_empty() { 40.0 } else { (list.len() as f32 * 32.0).min(260.0) };
        if list.is_empty() {
            self.g.text("No saved private servers", r(x + 10.0, y, w, 40.0), t(13.5, W::Norm, t0.dim));
        } else {
            let mut cy = self.scroll(sk, r(x, y, w, lh));
            let c0 = cy;
            for p in list {
                let q = r(x, cy, w, 32.0);
                cy += 32.0;
                let k = sid("ps", &p.code);
                let on = s.ps.as_ref().is_some_and(|a| a.code == p.code);
                let (m, fg) = self.mi(k, q, on, false, false);
                self.g.icon("shield", r(q.x + 10.0, q.y + 8.5, 15.0, 15.0), t0.muted);
                let xq = r(q.right() - 28.0, q.y + 5.0, 22.0, 22.0);
                let mut right = q.right() - 8.0;
                if m.over || self.hover == k ^ 2 {
                    let d = self.press(k ^ 2, xq, Cur::Hand, "Remove");
                    self.g.fill(xq, 6.0, t0.bad_bg.a(d.hov));
                    self.g.icon("x", xq.mid(13.0, 13.0), t0.dim.mix(t0.red, d.hov));
                    right = xq.x - 4.0;
                    if d.click {
                        places::remove_private(&p.code);
                    }
                } else {
                    let st = t(11.5, W::Norm, t0.dim).tnum();
                    let mw = self.g.width(&p.place.to_string(), st);
                    self.g.text(&p.place.to_string(), r(right - mw, q.y, mw + 1.0, 32.0), st);
                    right -= mw + 9.0;
                }
                let n = if p.name.is_empty() { "(unnamed)" } else { &p.name };
                self.g.text(n, r(q.x + 34.0, q.y, right - q.x - 34.0, 32.0), t(13.5, W::Btn, fg));
                if m.click {
                    places::select_private(&p.code);
                    self.close_pop();
                }
            }
            self.scroll_end(sk, cy - c0, x + w - 8.0);
        }
        let on = s.ps.is_some();
        if let Some(v) = self.pop_form(id("savePs", 0), x, y + lh, w, if on { "Name the current server" } else { "Use a link first to save it" }, on) {
            places::save_private(&v);
        }
        y + lh + 49.0
    }

    fn draw_toasts(&mut self, w: f32, h: f32) {
        let now = self.now;
        for t in &mut self.toasts {
            let life = if t.kind == '!' { 3.0 } else { 1.8 };
            if t.gone.is_none() && now - t.born > life {
                t.gone = Some(now);
            }
            if t.gone.is_none() {
                self.wake = self.wake.min(t.born + life + 0.01);
            }
        }
        self.toasts.retain(|t| t.gone.is_none_or(|g| now - g < 0.22));
        let list: Vec<(char, String, f64, Option<f64>)> = self.toasts.iter().map(|t| (t.kind, t.text.clone(), t.born, t.gone)).collect();
        let t0 = self.th;
        let mut y = h - 20.0;
        for (kind, text, born, gone) in list.into_iter().rev() {
            let st = t(13.5, W::Norm, t0.text).raw();
            let tw = self.g.para_w(&text, 347.0, st, 19.6).min(347.0).ceil() + 1.0;
            let th = self.g.para(&text, 0.0, 0.0, 0.0f32.max(347.0), T { c: NONE, ..st }, 19.6, 0);
            let q = r(w - 20.0 - tw - 53.0, y - th - 22.0, tw + 53.0, th + 22.0);
            self.lids.push(q);
            let k = self.life(born, gone, 400.0, 220.0);
            self.g.alpha = k;
            let q = r(q.x, q.y + (1.0 - k) * 10.0, q.w, q.h);
            let rad = self.rad(11.0, Sh::Pop);
            self.g.shadow(q, rad, 12.0, 30.0, -8.0, BLACK.a(if t0.light { 0.25 } else { 0.8 }));
            self.g.boxed(q, rad, t0.pop.mix(t0.panel2, 0.3), if kind == '!' { t0.bad_line } else { t0.line2 });
            let (ic, c) = match kind {
                'v' => ("ok", t0.green),
                '!' => ("alert", t0.red),
                _ => ("info", t0.blue),
            };
            self.g.icon(ic, r(q.x + 13.0, q.cy() - 8.0, 16.0, 16.0), c);
            self.g.para(&text, q.x + 38.0, q.y + 11.0, 347.0, st, 19.6, 0);
            self.g.alpha = 1.0;
            y = q.y - 8.0;
        }
    }

    fn overlays(&mut self, w: f32, h: f32) {
        let login = self.s.login && !self.login_hidden;
        let v = self.anim(id("wait", 0), login as u8 as f32, 250.0, Ease::Out);
        let t0 = self.th;
        let full = r(0.0, 0.0, w, h);
        if v > 0.0 {
            self.hits.push(Hit { id: id("waitbg", 0), r: full, cur: Cur::Arrow, tip: None });
            self.areas.push((0, full));
            self.g.alpha = v;
            self.g.fill(full, 0.0, t0.bg.a(0.85));
            let q = full.mid(340.0, 222.0);
            self.g.shadow(q, 14.0, 24.0, 60.0, -16.0, BLACK.a(0.8));
            let rad = self.rad(14.0, Sh::Pop);
            self.g.boxed(q, rad, t0.panel, t0.line2);
            self.spinner(q.cx(), q.y + 41.0, 26.0, 2.5);
            self.g.text("Waiting for sign-in", r(q.x, q.y + 70.0, q.w, 22.0), t(15.0, W::Bold, t0.text).center());
            self.g.para("Finish signing in to Roblox in the window that opened. This closes itself once you're in.", q.x + 30.0, q.y + 97.0, 280.0, t(12.5, W::Norm, t0.muted).center(), 18.75, 0);
            let b = btn("Cancel").sm().k(K::Ghost);
            let bw = self.btn_w(&b);
            if self.btn(id("loginCancel", 0), r(q.cx() - bw / 2.0, q.bottom() - 52.0, bw, 28.0), b) {
                self.login_hidden = true;
                bg(login::cancel);
            }
            self.g.alpha = 1.0;
        }
        if let Some((a, b)) = self.hand.as_ref().map(|x| (x.title.clone(), x.text.clone())) {
            self.hits.push(Hit { id: id("handbg", 0), r: full, cur: Cur::Arrow, tip: None });
            self.g.fill(full, 0.0, t0.bg.a(0.85));
            let (ta, tb) = (t(14.0, W::Bold, t0.text), t(12.0, W::Norm, t0.muted));
            let tw = self.g.width(&a, ta).max(self.g.width(&b, tb));
            let q = full.mid(tw + 80.0, 76.0);
            let rad = self.rad(14.0, Sh::Pop);
            self.g.shadow(q, 14.0, 24.0, 60.0, -16.0, BLACK.a(0.8));
            self.g.boxed(q, rad, t0.panel, t0.line2);
            self.spinner(q.x + 33.0, q.cy(), 20.0, 2.5);
            self.g.text(&a, r(q.x + 57.0, q.y + 17.0, tw + 2.0, 21.0), ta);
            self.g.text(&b, r(q.x + 57.0, q.y + 39.0, tw + 2.0, 18.0), tb);
        }
    }

    fn draw_tip(&mut self, w: f32, h: f32) {
        let Some((_, s, a, born)) = self.tip.clone() else { return };
        let t0 = self.th;
        let st = t(11.5, W::Norm, t0.soft).raw();
        let tw = self.g.para_w(&s, 228.0, st, 16.3).min(228.0).ceil() + 1.0;
        let k = ease(Ease::Out, self.rise(born, 0.0, 150.0));
        let th = self.g.para(&s, 0.0, 0.0, 228.0, T { c: NONE, ..st }, 16.3, 0);
        let (bw, bh) = (tw + 22.0, th + 14.0);
        let x = (a.cx() - bw / 2.0).clamp(8.0, (w - bw - 8.0).max(8.0));
        let up = a.bottom() + 8.0 + bh > h - 8.0;
        let y = if up { a.y - bh - 8.0 - (1.0 - k) * 5.0 } else { a.bottom() + 8.0 + (1.0 - k) * 5.0 };
        let q = r(x, y, bw, bh);
        self.g.alpha = k;
        self.g.shadow(q, 8.0, 8.0, 22.0, -6.0, BLACK.a(if t0.light { 0.25 } else { 0.8 }));
        self.lids.push(q);
        self.g.boxed(q, 8.0, if t0.light { t0.panel } else { t0.bg.mix(BLACK, 0.12) }, t0.line2);
        self.g.para(&s, q.x + 11.0, q.y + 7.0, 228.0, st, 16.3, 0);
        self.g.alpha = 1.0;
    }

    pub fn go_place(&mut self, v: i64) {
        self.place_due = None;
        self.focus = 0;
        places::set_current(v);
        self.set_field(PLACE_ID, &v.to_string());
        bg(move || roblox::fetch_place(v));
    }

    pub fn icon_for(&mut self, url: &str) -> Option<Arc<Vec<u8>>> {
        use std::sync::Mutex;
        static GOT: Mutex<Vec<(String, Vec<u8>)>> = Mutex::new(Vec::new());
        for (u, d) in std::mem::take(&mut *GOT.lock().unwrap()) {
            self.icons.insert(u, Arc::new(d));
        }
        if url.is_empty() {
            return None;
        }
        if let Some(d) = self.icons.get(url) {
            return (!d.is_empty()).then(|| d.clone());
        }
        self.icons.insert(url.into(), Arc::default());
        let u = url.to_string();
        bg(move || {
            let d = extras::warm_icon(&u);
            GOT.lock().unwrap().push((u, d));
            util::touch();
        });
        None
    }
}
