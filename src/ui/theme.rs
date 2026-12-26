use super::gfx::{BLACK, C, WHITE, hex};
use crate::engine::util;
use std::collections::BTreeMap;

pub const THEMES: [(&str, &str, u32, [u32; 13]); 7] = [
    ("graphite", "Graphite", 0x15171b, [0x0b0c0e, 0x0f1013, 0x131418, 0x181a1f, 0x1e2026, 0x212329, 0x2c2f37, 0xf2f4f7, 0xd3d7de, 0xa6acb8, 0x7c8290, 0x0e0f12, 0x1c1e23]),
    ("obsidian", "Obsidian", 0x050506, [0x050506, 0x0a0a0c, 0x0d0e10, 0x131417, 0x191a1e, 0x1c1d21, 0x26272d, 0xf2f4f7, 0xd3d7de, 0xa2a8b4, 0x787e8b, 0x070708, 0x17181c]),
    ("midnight", "Midnight", 0x0b1020, [0x0a0d17, 0x0d111d, 0x121727, 0x171d31, 0x1d2540, 0x1f273c, 0x2b3550, 0xeef1fc, 0xcbd2e8, 0x9aa4c2, 0x727ea0, 0x0c101d, 0x1a2138]),
    ("storm", "Storm", 0x161a22, [0x0f1218, 0x141821, 0x191e28, 0x1f2532, 0x262d3c, 0x272e3b, 0x333c4c, 0xf1f4f9, 0xd2d8e2, 0xa3abbb, 0x79808f, 0x12151d, 0x212836]),
    ("slate", "Slate", 0x1b1f26, [0x14171c, 0x191d23, 0x1e232b, 0x252b34, 0x2d3540, 0x2c333d, 0x3a424f, 0xf3f5f9, 0xd5dbe4, 0xa6aeba, 0x7d8490, 0x171b21, 0x262d38]),
    ("latte", "Latte", 0xf3f1ec, [0xeceae4, 0xf4f2ee, 0xfaf9f6, 0xf0eee9, 0xe6e3dc, 0xdcd8d0, 0xcbc6bc, 0x22252b, 0x4a4f59, 0x6f7480, 0x9a9ea8, 0xf6f4f0, 0xe4e1d9]),
    ("christmas", "Christmas", 0x234a86, [0x0a1226, 0x0c1630, 0x101c3a, 0x182748, 0x21335a, 0x223459, 0x304670, 0xf6f8ff, 0xdbe4f6, 0xb3c1de, 0x8fa0c4, 0x0a1124, 0x1a2a4c]),
];

pub const ACCENTS: [(u32, &str); 9] = [
    (0xeef0f4, "Silver"),
    (0x7cc4ff, "Sky"),
    (0x8b9dff, "Indigo"),
    (0xb79bff, "Violet"),
    (0xff8fc7, "Pink"),
    (0xff7a7a, "Coral"),
    (0xf2b552, "Amber"),
    (0x43d18f, "Mint"),
    (0x4fd6d0, "Teal"),
];

pub const FONTS: [&[&str]; 6] = [
    &[
        "Inter", "Montserrat", "Poppins", "Nunito", "Rubik", "Outfit", "Manrope", "DM Sans", "Plus Jakarta Sans", "Figtree", "Urbanist", "Lexend", "Sora", "Work Sans",
        "Raleway", "Josefin Sans", "Space Grotesk",
    ],
    &["Quicksand", "Comfortaa", "Fredoka", "Baloo 2", "Varela Round", "M PLUS Rounded 1c"],
    &["Short Stack", "Patrick Hand", "Comic Neue", "Kalam", "Caveat", "Gochi Hand", "Indie Flower", "Schoolbell", "Architects Daughter", "Gloria Hallelujah"],
    &["Orbitron", "Oxanium", "Exo 2", "Rajdhani", "Chakra Petch", "Audiowide", "Michroma"],
    &["JetBrains Mono", "Fira Code", "Space Mono", "IBM Plex Mono", "Pixelify Sans", "Silkscreen", "VT323", "Press Start 2P"],
    &["Lora", "Playfair Display", "Merriweather", "Bitter"],
];

pub fn font_names() -> Vec<&'static str> {
    FONTS.iter().flat_map(|g| g.iter().copied()).collect()
}

#[derive(Clone, Copy, PartialEq)]
pub enum Radius {
    Sharp,
    Default,
    Round,
}

#[derive(Clone)]
pub struct Prefs {
    pub font: String,
    pub soft: bool,
    pub theme: String,
    pub accent: u32,
    pub custom: u32,
    pub radius: Radius,
    pub compact: bool,
    pub glow: bool,
    pub motion: bool,
    pub anon: bool,
    pub confirm_kill: bool,
    pub season: String,
    pub before: String,
}

const SEASON: &str = "christmas-2026";

impl Default for Prefs {
    fn default() -> Self {
        Prefs {
            font: "Inter".into(),
            soft: true,
            theme: "christmas".into(),
            accent: 0xeef0f4,
            custom: 0x141824,
            radius: Radius::Default,
            compact: false,
            glow: true,
            motion: true,
            anon: false,
            confirm_kill: true,
            season: String::new(),
            before: String::new(),
        }
    }
}

pub fn parse_hex(s: &str) -> Option<u32> {
    let s = s.trim().trim_start_matches('#');
    match s.len() {
        6 => u32::from_str_radix(s, 16).ok(),
        3 => u32::from_str_radix(&s.chars().flat_map(|c| [c, c]).collect::<String>(), 16).ok(),
        _ => None,
    }
}

impl Prefs {
    pub fn parse(text: &str) -> Prefs {
        let m: BTreeMap<&str, &str> = text.lines().filter_map(|l| l.split_once('=')).map(|(a, b)| (a.trim(), b.trim())).collect();
        let d = Prefs::default();
        let get = |k: &str| m.get(k).copied();
        let on = |k: &str, d: bool| get(k).map(|v| v == "on").unwrap_or(d);
        Prefs {
            font: get("font").filter(|f| *f == "system" || font_names().contains(f)).map(str::to_string).unwrap_or(d.font),
            soft: get("smooth") != Some("sharp"),
            theme: get("theme").filter(|t| *t == "custom" || THEMES.iter().any(|x| x.0 == *t)).map(str::to_string).unwrap_or(d.theme),
            accent: get("accent").and_then(parse_hex).unwrap_or(d.accent),
            custom: get("custom").and_then(parse_hex).unwrap_or(d.custom),
            radius: match get("radius") {
                Some("sharp") => Radius::Sharp,
                Some("round") => Radius::Round,
                _ => Radius::Default,
            },
            compact: get("density") == Some("compact"),
            glow: on("glow", true),
            motion: on("motion", true),
            anon: on("anon", false),
            confirm_kill: on("confirmKill", true),
            season: get("season").unwrap_or_default().into(),
            before: get("before").unwrap_or_default().into(),
        }
    }

    pub fn format(&self) -> String {
        let o = |v: bool| if v { "on" } else { "off" };
        format!(
            "font={}\nsmooth={}\ntheme={}\naccent=#{:06x}\ncustom=#{:06x}\nradius={}\ndensity={}\nglow={}\nmotion={}\nanon={}\nconfirmKill={}\nseason={}\nbefore={}\n",
            self.font,
            if self.soft { "soft" } else { "sharp" },
            self.theme,
            self.accent,
            self.custom,
            match self.radius {
                Radius::Sharp => "sharp",
                Radius::Default => "default",
                Radius::Round => "round",
            },
            if self.compact { "compact" } else { "comfortable" },
            o(self.glow),
            o(self.motion),
            o(self.anon),
            o(self.confirm_kill),
            self.season,
            self.before
        )
    }

    pub fn load() -> Prefs {
        if let Some(t) = util::read_text("appearance.dat") {
            let mut p = Prefs::parse(&t);
            if p.festive() {
                p.save();
            }
            return p;
        }
        let mut p = crate::engine::oldprefs::find().map(|t| Prefs::parse(&t)).unwrap_or_default();
        p.festive();
        p.save();
        p
    }

    fn festive(&mut self) -> bool {
        if self.season == SEASON {
            return false;
        }
        self.season = SEASON.into();
        self.before = std::mem::replace(&mut self.theme, "christmas".into());
        true
    }

    pub fn save(&self) {
        util::save("appearance.dat", self.format());
    }
}

#[derive(Clone, Copy)]
pub struct Theme {
    pub bg: C,
    pub bg2: C,
    pub panel: C,
    pub panel2: C,
    pub hover: C,
    pub line: C,
    pub line2: C,
    pub text: C,
    pub soft: C,
    pub muted: C,
    pub dim: C,
    pub top: C,
    pub sk: C,
    pub accent: C,
    pub accent2: C,
    pub ink: C,
    pub green: C,
    pub red: C,
    pub amber: C,
    pub blue: C,
    pub edge: C,
    pub focus: C,
    pub row: C,
    pub picked: C,
    pub track: C,
    pub knob: C,
    pub pop: C,
    pub mi: C,
    pub mi_hover: C,
    pub good_bg: C,
    pub good_line: C,
    pub bad_bg: C,
    pub bad_line: C,
    pub warn_bg: C,
    pub warn_line: C,
    pub glow: C,
    pub light: bool,
    pub card: C,
    pub xmas: bool,
}

impl Theme {
    pub fn new(p: &Prefs) -> Theme {
        let v: [C; 13] = if p.theme == "custom" {
            let c = hex(p.custom);
            let dark = c.luma() < 0.55;
            let (up, down) = if dark { (WHITE, BLACK) } else { (BLACK, WHITE) };
            let k = |a: f32, b: f32| if dark { a } else { b };
            [
                c.mix(down, 0.34),
                c.mix(down, 0.2),
                c.mix(up, 0.04),
                c.mix(up, 0.1),
                c.mix(up, 0.17),
                c.mix(up, 0.12),
                c.mix(up, 0.21),
                c.mix(up, k(0.92, 0.9)),
                c.mix(up, k(0.7, 0.68)),
                c.mix(up, k(0.46, 0.5)),
                c.mix(up, k(0.3, 0.36)),
                c.mix(down, 0.27),
                c.mix(up, 0.13),
            ]
        } else {
            THEMES.iter().find(|t| t.0 == p.theme).unwrap_or(&THEMES[0]).3.map(hex)
        };
        let light = v[2].luma() >= 0.55;
        let graphite = p.theme == "graphite";
        let accent = hex(p.accent);
        let xmas = p.theme == "christmas";
        let accent = if xmas && p.accent == 0xeef0f4 { hex(0xffd27a) } else { accent };
        let accent = if light && accent.luma() > 0.8 { v[7] } else { accent };
        let (green, red, amber) = if light { (hex(0x1f9d63), hex(0xd64545), hex(0xb97a10)) } else { (hex(0x43d18f), hex(0xf06b6b), hex(0xf2b552)) };
        let pick = |dark: u32, l: C| if graphite { hex(dark) } else { l };
        let tint = |dark: u32, c: C, k: f32| if light { v[2].mix(c, k) } else { hex(dark) };
        let out = Theme {
            bg: v[0],
            bg2: v[1],
            panel: v[2],
            panel2: v[3],
            hover: v[4],
            line: v[5],
            line2: v[6],
            text: v[7],
            soft: v[8],
            muted: v[9],
            dim: v[10],
            top: v[11],
            sk: v[12],
            accent,
            accent2: accent.mix(if light { WHITE } else { BLACK }, 0.28),
            ink: if accent.luma() > 0.6 { hex(0x101114) } else { WHITE },
            green,
            red,
            amber,
            blue: hex(0x6fa8ff),
            edge: pick(0x3a3e47, v[6].mix(v[9], 0.25)),
            focus: pick(0x80858f, v[10]),
            row: pick(0x17191e, v[2].mix(v[4], 0.45)),
            picked: pick(0x1c1e24, v[2].mix(v[4], 0.85)),
            track: pick(0x2a2d34, v[6]),
            knob: pick(0x8d929b, if light { WHITE } else { v[9] }),
            pop: pick(0x16181d, v[2].mix(v[3], 0.5)),
            mi: pick(0xd6d9de, v[8]),
            mi_hover: pick(0x22252b, v[4]),
            good_bg: tint(0x0f1d17, green, 0.12),
            good_line: tint(0x1f5a3f, green, 0.45),
            bad_bg: tint(0x231416, red, 0.1),
            bad_line: tint(0x6b2f33, red, 0.45),
            warn_bg: tint(0x211a10, amber, 0.12),
            warn_line: tint(0x5a4520, amber, 0.45),
            glow: if p.glow { accent } else { super::gfx::NONE },
            light,
            card: v[2],
            xmas,
        };
        if !xmas {
            return out;
        }
        let ice = hex(0xcfe0ff);
        Theme {
            card: hex(0x0b1531).a(0.74),
            top: hex(0x080f22).a(0.8),
            bg2: hex(0x050a1a).a(0.34),
            panel2: ice.a(0.075),
            hover: ice.a(0.15),
            line: ice.a(0.14),
            line2: ice.a(0.2),
            edge: ice.a(0.36),
            focus: ice.a(0.6),
            sk: ice.a(0.1),
            row: ice.a(0.07),
            picked: ice.a(0.14),
            track: ice.a(0.22),
            mi_hover: ice.a(0.12),
            good_bg: green.a(0.15),
            good_line: green.a(0.5),
            bad_bg: red.a(0.15),
            bad_line: red.a(0.5),
            warn_bg: amber.a(0.15),
            warn_line: amber.a(0.5),
            ..out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appearance_survives_saving() {
        let p = Prefs { font: "Sora".into(), soft: false, theme: "custom".into(), accent: 0x7cc4ff, custom: 0x204060, radius: Radius::Round, compact: true, glow: false, motion: false, anon: true, confirm_kill: false, season: SEASON.into(), before: "slate".into() };
        assert_eq!(Prefs::parse(&p.format()).format(), p.format());
        assert_eq!(Prefs::parse("theme=nope\nfont=../x\naccent=zz").format(), Prefs::default().format());
    }

    #[test]
    fn christmas_switches_once() {
        let mut p = Prefs::parse("theme=obsidian\naccent=#7cc4ff");
        assert!(p.festive());
        assert_eq!((p.theme.as_str(), p.before.as_str(), p.accent), ("christmas", "obsidian", 0x7cc4ff));
        p.theme = "latte".into();
        let mut p = Prefs::parse(&p.format());
        assert!(!p.festive());
        assert_eq!(p.theme, "latte");
    }

    #[test]
    fn text_stays_readable_in_every_theme() {
        let names = THEMES.iter().map(|t| t.0).chain(["custom"]);
        for n in names {
            for custom in [0x141824, 0xf0e0d0, 0x808080] {
                let t = Theme::new(&Prefs { theme: n.into(), custom, ..Default::default() });
                assert!((t.text.luma() - t.panel.luma()).abs() > 0.4, "{n}");
                assert!((t.muted.luma() - t.panel.luma()).abs() > 0.2, "{n} {custom:x}");
            }
        }
    }
}
