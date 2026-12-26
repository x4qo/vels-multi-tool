use super::App;
use super::gfx::{BLACK, C, Gfx, NONE, WHITE, hex, r};

fn rnd(i: u32, k: u32) -> f32 {
    let mut v = i.wrapping_mul(0x9E37_79B1) ^ k.wrapping_mul(0x85EB_CA77);
    v = (v ^ (v >> 15)).wrapping_mul(0x2C1B_3C6D);
    v = (v ^ (v >> 12)).wrapping_mul(0x297A_2D39);
    ((v ^ (v >> 15)) & 0xffff) as f32 / 65535.0
}

fn wave(x: f32, k: u32) -> f32 {
    let i = x.floor();
    let f = x - i;
    let (a, b) = (rnd(i as i32 as u32, k), rnd((i + 1.0) as i32 as u32, k));
    a + (b - a) * f * f * (3.0 - 2.0 * f)
}

const LIGHTS: [C; 4] = [hex(0xff5a52), hex(0xffc65c), hex(0x4fd08a), hex(0x8fd0ff)];

fn pine(g: &Gfx, x: f32, base: f32, h: f32, k: u32, body: C, snow: C) {
    let w = h * 0.27;
    g.fill(r(x - h * 0.018, base - h * 0.1, h * 0.036, h * 0.05), 0.0, body.mix(BLACK, 0.3));
    let n = 6;
    for t in (0..n).rev() {
        let f = t as f32 / (n - 1) as f32;
        let top = base - h + h * 0.72 * f * 0.92;
        let bot = top + h * (0.17 + 0.09 * f);
        let half = w * (0.2 + 0.8 * f);
        let m = 10;
        let mut p = vec![(x, top)];
        let mut s = vec![(x, top)];
        for i in 0..=m {
            let u = i as f32 / m as f32 * 2.0 - 1.0;
            let jag = if i % 2 == 0 { 0.0 } else { -h * 0.022 } + (rnd(i, k + t as u32 * 31) - 0.5) * h * 0.012;
            p.push((x - u * half, bot + (u.abs() - 0.6) * h * 0.035 + jag));
            let deep = 0.42 + 0.26 * rnd(i, k + 77 + t as u32 * 13);
            s.push((x - u * half * 0.86 - half * 0.05, top + (bot - top) * (deep + 0.2 * u.abs())));
        }
        g.poly(&p, body, body.mix(BLACK, 0.28), top, bot);
        g.poly(&s, snow, snow.a(0.55), top, bot);
    }
}

fn ridge(g: &Gfx, w: f32, h: f32, y: f32, amp: f32, step: f32, k: u32, a: C, z: C) {
    let mut p = vec![(-4.0, h + 4.0)];
    let mut x = -4.0;
    while x <= w + 12.0 {
        p.push((x, y - amp * (wave(x / step, k) * 0.75 + wave(x / step * 2.7, k + 1) * 0.25)));
        x += 6.0;
    }
    p.push((w + 12.0, h + 4.0));
    g.poly(&p, a, z, y - amp, h);
}

fn paint(g: &mut Gfx, w: f32, h: f32) {
    let hz = h - (h * 0.36).clamp(210.0, 360.0);
    g.grad(r(0.0, 0.0, w, hz * 0.55), 0.0, hex(0x050a1a), hex(0x0c1c40), true);
    g.grad(r(0.0, hz * 0.55 - 0.5, w, h - hz * 0.55), 0.0, hex(0x0c1c40), hex(0x3d64a0), true);
    for i in 0..130 {
        let (x, y) = (rnd(i, 1) * w, rnd(i, 2) * hz * 0.95);
        g.dot(x, y, 0.5 + 0.7 * rnd(i, 3), hex(0xdfe9ff).a((0.25 + 0.6 * rnd(i, 4)) * (1.0 - y / hz * 0.7)));
    }
    let (mx, my) = (w * 0.78, h * 0.2);
    g.glow(mx, my, 330.0, 330.0, hex(0x86a8f0).a(0.36));
    ridge(g, w, h, hz + 30.0, 120.0, 210.0, 5, hex(0x36598f), hex(0x223f6e));
    g.grad(r(0.0, hz - 30.0, w, 110.0), 0.0, NONE.mix(hex(0x6f97d2), 0.0), hex(0x6f97d2).a(0.28), true);
    ridge(g, w, h, hz + 70.0, 60.0, 150.0, 9, hex(0x1f3c6c), hex(0x1a3460));
    let n = (w / 17.0) as u32;
    for i in 0..n {
        let x = (i as f32 + rnd(i, 11)) * 17.0;
        pine(g, x, hz + 88.0 + 22.0 * rnd(i, 12), 34.0 + 56.0 * rnd(i, 13), i * 7, hex(0x1b3560), hex(0x55789f).a(0.5));
    }
    g.grad(r(0.0, hz + 30.0, w, 90.0), 0.0, hex(0x7fa5dc).a(0.0), hex(0x7fa5dc).a(0.26), true);
    ridge(g, w, h, hz + 118.0, 26.0, 240.0, 15, hex(0x6286bb), hex(0x35568a));
    let n = (w / 95.0) as u32 + 1;
    for i in 0..n {
        let x = (i as f32 + 0.2 + 0.6 * rnd(i, 21)) * 95.0;
        pine(g, x, h - 84.0 + 30.0 * rnd(i, 22), 84.0 + 96.0 * rnd(i, 23), 900 + i * 7, hex(0x142a4d), hex(0xa9c5ea).a(0.75));
    }
    ridge(g, w, h, h - 52.0, 30.0, 190.0, 33, hex(0x7ea0d2), hex(0x2c4a7c));
}

fn cabin(g: &mut Gfx, x: f32, y: f32) {
    g.glow(x + 24.0, y - 12.0, 70.0, 38.0, hex(0xffb14a).a(0.24));
    g.fill(r(x, y - 24.0, 48.0, 24.0), 0.0, hex(0x2a2738));
    for i in 1..4 {
        g.fill(r(x, y - 24.0 + i as f32 * 6.0, 48.0, 1.0), 0.0, BLACK.a(0.3));
    }
    g.fill(r(x + 34.0, y - 47.0, 7.0, 16.0), 0.0, hex(0x35304a));
    g.fill(r(x + 32.5, y - 49.5, 10.0, 4.0), 2.0, hex(0xe9f1ff));
    g.poly(&[(x - 7.0, y - 22.0), (x + 24.0, y - 44.0), (x + 55.0, y - 22.0)], hex(0x1b1a2c), hex(0x1b1a2c), y - 44.0, y);
    g.poly(
        &[(x - 9.0, y - 22.0), (x + 22.0, y - 46.5), (x + 26.0, y - 46.5), (x + 57.0, y - 22.0), (x + 52.0, y - 20.0), (x + 44.0, y - 24.5), (x + 37.0, y - 27.0), (x + 24.0, y - 37.0), (x + 12.0, y - 28.0), (x + 4.0, y - 24.5), (x - 4.0, y - 20.0)],
        hex(0xf3f7ff),
        hex(0xb4cbef),
        y - 46.0,
        y - 20.0,
    );
    for wx in [6.0, 33.0] {
        g.fill(r(x + wx, y - 17.0, 9.0, 9.0), 1.0, hex(0xffd27a));
        g.fill(r(x + wx + 4.0, y - 17.0, 1.0, 9.0), 0.0, hex(0x5a3a22));
        g.fill(r(x + wx, y - 13.0, 9.0, 1.0), 0.0, hex(0x5a3a22));
    }
    g.fill(r(x + 19.5, y - 16.0, 9.0, 16.0), 1.0, hex(0x6b2c3a));
    g.ring(x + 24.0, y - 10.5, 2.6, hex(0x4fa06a), 1.4);
}

fn mound(g: &Gfx, x: f32, y: f32, half: f32, h: f32) {
    let mut p = vec![(x - half, h + 2.0)];
    for i in 0..=30 {
        let u = i as f32 / 15.0 - 1.0;
        p.push((x + u * half, y + 1.5 + (1.0 - (1.0 - u * u).powi(2)) * (h - y) + 1.6 * wave(u * 3.0, x as u32)));
    }
    p.push((x + half, h + 2.0));
    g.poly(&p, hex(0x86a7d6), hex(0x3f629a), y, h);
}

fn strand(w: f32) -> (i32, f32) {
    let n = (w / 124.0).round().max(4.0);
    (n as i32, w / n)
}

fn sag(u: f32) -> f32 {
    let f = u.fract();
    34.0 * f * (1.0 - f)
}

fn bulbs(w: f32, top: f32) -> impl Iterator<Item = (usize, f32, f32)> {
    let (n, span) = strand(w);
    (0..n * 3).map(move |i| {
        let u = (i as f32 + 0.5) / 3.0;
        (i as usize, u * span, top + 0.5 + sag(u))
    })
}

impl App {
    pub fn winter(&mut self, w: f32, h: f32) {
        self.caps.clear();
        if !self.th.xmas {
            return;
        }
        self.caps.push((r(0.0, 0.0, w, self.top_h()), 0.0));
        if self.g.mute {
            return;
        }
        self.g.scene(|g| {
            paint(g, w, h);
            if h > 720.0 {
                cabin(g, 46.0, h - 28.0);
                mound(g, 70.0, h - 27.0, 150.0, h);
                let (x, y) = (338.0, h - 22.0);
                pine(g, x, y, 60.0, 4242, hex(0x1d4a3a), hex(0xd5e4fa).a(0.8));
                g.glow(x, y - 28.0, 46.0, 40.0, hex(0xffc065).a(0.13));
                mound(g, x, y + 1.0, 120.0, h);
                g.dot(x, y - 60.0, 2.0, hex(0xfff3cf));
            }
        });
    }

    pub fn winter_top(&mut self, w: f32, top: f32) {
        if !self.th.xmas || self.g.mute {
            return;
        }
        let first = self.caps.iter().skip(1).map(|c| c.0.y).fold(f32::MAX, f32::min);
        for (q, rad) in self.caps[1..].to_vec() {
            if q.y > top + 3.0 && rad > 0.0 {
                self.cap(q.x, q.y, q.w, rad, if q.y < first + 2.0 { 1.0 } else { 0.55 });
            }
        }
        let mut wire = vec![];
        let (n, span) = strand(w);
        for i in 0..=(n * 12) {
            let u = i as f32 / 12.0;
            wire.push((u * span, top + 0.5 + sag(u)));
        }
        self.g.line(&wire, hex(0x0a1410), 1.4);
        for (i, x, y) in bulbs(w, top) {
            self.g.fill(r(x - 1.5, y - 0.8, 3.0, 3.0), 0.8, hex(0x1c2a24));
            self.g.oval(x, y + 5.6, 2.9, 4.0, LIGHTS[i % 4].mix(BLACK, 0.2));
        }
    }

    pub fn snowing(&self) -> bool {
        self.th.xmas && self.veil < 0.99 && (self.active || self.always)
    }

    pub fn snow_frame(&mut self) {
        if !self.g.has_base() || !self.g.begin(None) {
            return;
        }
        self.g.mute = false;
        self.g.base_draw();
        self.flakes();
        self.g.end();
    }

    pub fn flakes(&mut self) {
        let t = self.time();
        if self.active || self.always {
            self.snow += (t - self.snowed).clamp(0.0, 0.05);
        }
        self.snowed = t;
        let k = 1.0 - self.veil;
        if k <= 0.01 {
            return;
        }
        let (w, h) = self.g.wh();
        let s = self.snow as f32;
        let mut lids: Vec<_> = self.pop.iter().map(|p| p.rect).collect();
        lids.extend(self.lids.iter().copied());
        let open = |x: f32, y: f32| !lids.iter().any(|q| q.inset(-4.0).has(x, y));
        let top = self.top_h();
        for (i, x, y) in bulbs(w, top) {
            if open(x, y) {
                let v = 0.6 + 0.4 * (s * (0.9 + 0.5 * rnd(i as u32, 71)) + 6.3 * rnd(i as u32, 72)).sin();
                self.g.glow(x, y + 5.4, 16.0, 16.0, LIGHTS[i % 4].a(0.45 * v * k));
                self.g.oval(x - 0.7, y + 4.6, 1.0, 1.7, WHITE.a(0.7 * v * k));
            }
        }
        let (tx, ty) = (338.0, h - 22.0);
        if h > 720.0 && open(tx, ty - 30.0) {
            for i in 0..11u32 {
                let f = (i as f32 + 0.6) / 11.0;
                let x = tx + 60.0 * 0.24 * f * (rnd(i, 51) * 1.7 - 0.85);
                let y = ty - 56.0 + 50.0 * f;
                let v = 0.6 + 0.4 * (s * 1.3 + i as f32 * 2.1).sin();
                let c = LIGHTS[i as usize % 4];
                self.g.glow(x, y, 6.0, 6.0, c.a(0.55 * v * k));
                self.g.dot(x, y, 1.2, c.mix(WHITE, 0.35 * v).a(k));
            }
            self.g.glow(tx, ty - 60.0, 10.0, 10.0, hex(0xffe2a0).a((0.65 + 0.15 * (s * 1.1).sin()) * k));
        }
        for i in 0..190u32 {
            let z = rnd(i, 61);
            let speed = 14.0 + 34.0 * z * z + 6.0 * rnd(i, 62);
            let y = (rnd(i, 63) * (h + 30.0) + s * speed) % (h + 30.0) - 15.0;
            let sway = (s * (0.35 + 0.5 * rnd(i, 64)) + rnd(i, 65) * 6.3).sin() * (5.0 + 13.0 * z);
            let x = (rnd(i, 66) * (w + 60.0) + s * (3.0 + 7.0 * z)) % (w + 60.0) - 30.0 + sway;
            if !open(x, y) {
                continue;
            }
            let big = z > 0.9;
            let rad = if big { 8.0 } else { 0.8 + 1.9 * z };
            let q = r(x - rad, y - rad, rad * 2.0, rad * 2.0);
            let under: f32 = self.caps.iter().map(|c| c.0.cut(&q)).map(|c| c.w.max(0.0) * c.h.max(0.0)).sum();
            let a = (1.0 - 0.76 * (under / (q.w * q.h)).min(1.0)) * k;
            if big {
                self.g.glow(x, y, rad, rad, WHITE.a(0.95 * a));
            } else {
                self.g.dot(x, y, rad, WHITE.a((0.45 + 0.5 * z) * a));
            }
        }
    }

    fn cap(&self, x: f32, y: f32, w: f32, rad: f32, big: f32) {
        let k = (x * 3.0 + w + y * 7.0) as u32;
        let edge = |d: f32| {
            let e = d.min(w - d);
            if e >= rad { 0.0 } else { rad - (rad * rad - (rad - e) * (rad - e)).max(0.0).sqrt() }
        };
        let (mut up, mut lo) = (vec![], vec![]);
        let mut d = 3.0;
        while d <= w - 3.0 {
            let end = ((d - 3.0).min(w - 3.0 - d) / 16.0).clamp(0.0, 1.0).sqrt() * big;
            let v = wave(d / 58.0, k) * 0.7 + wave(d / 19.0, k + 1) * 0.3;
            let thin = ((v - 0.22) / 0.3).clamp(0.0, 1.0);
            let c = y + edge(d);
            up.push((x + d, c - end * thin * (1.6 + 4.2 * v)));
            lo.push((x + d, c + end * thin * (0.8 + 3.4 * wave(d / 11.0, k + 2))));
            d += 3.0;
        }
        let under: Vec<_> = up.iter().copied().chain(lo.iter().rev().map(|p| (p.0, p.1 + 1.0))).collect();
        let face: Vec<_> = up.iter().copied().chain(lo.iter().rev().map(|p| (p.0, p.1 - 0.4))).collect();
        self.g.poly(&under, hex(0x7d9ccc), hex(0x7d9ccc), y, y + 1.0);
        self.g.poly(&face, WHITE, hex(0xcfe0fa), y - 4.0, y + 4.0);
    }
}
