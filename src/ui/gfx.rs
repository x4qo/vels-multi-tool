use super::icons::{Seg, segments};
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use windows::Win32::Foundation::{D2DERR_RECREATE_TARGET, HWND};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::core::{Interface, PCWSTR, Result};
use windows_numerics::{Matrix3x2, Vector2};

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct R {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub const fn r(x: f32, y: f32, w: f32, h: f32) -> R {
    R { x, y, w, h }
}

impl R {
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn cx(&self) -> f32 {
        self.x + self.w / 2.0
    }
    pub fn cy(&self) -> f32 {
        self.y + self.h / 2.0
    }
    pub fn inset(&self, d: f32) -> R {
        r(self.x + d, self.y + d, (self.w - 2.0 * d).max(0.0), (self.h - 2.0 * d).max(0.0))
    }
    pub fn has(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
    pub fn cut(&self, o: &R) -> R {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        r(x, y, (self.right().min(o.right()) - x).max(0.0), (self.bottom().min(o.bottom()) - y).max(0.0))
    }
    pub fn mid(&self, w: f32, h: f32) -> R {
        r(self.cx() - w / 2.0, self.cy() - h / 2.0, w, h)
    }
    fn d2d(&self) -> D2D_RECT_F {
        D2D_RECT_F { left: self.x, top: self.y, right: self.right(), bottom: self.bottom() }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct C {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

pub const fn hex(v: u32) -> C {
    C { r: ((v >> 16) & 255) as f32 / 255.0, g: ((v >> 8) & 255) as f32 / 255.0, b: (v & 255) as f32 / 255.0, a: 1.0 }
}
pub const WHITE: C = hex(0xffffff);
pub const BLACK: C = hex(0);
pub const NONE: C = C { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };

impl C {
    pub fn a(self, a: f32) -> C {
        C { a: self.a * a, ..self }
    }
    pub fn mix(self, o: C, t: f32) -> C {
        let l = |a: f32, b: f32| a + (b - a) * t;
        if self.a == 0.0 {
            return C { a: l(0.0, o.a), ..o };
        }
        if o.a == 0.0 {
            return C { a: l(self.a, 0.0), ..self };
        }
        C { r: l(self.r, o.r), g: l(self.g, o.g), b: l(self.b, o.b), a: l(self.a, o.a) }
    }
    pub fn luma(self) -> f32 {
        0.299 * self.r + 0.587 * self.g + 0.114 * self.b
    }
    pub fn u32(self) -> u32 {
        let v = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u32;
        v(self.r) << 16 | v(self.g) << 8 | v(self.b)
    }
    fn d2d(self, k: f32) -> D2D1_COLOR_F {
        D2D1_COLOR_F { r: self.r, g: self.g, b: self.b, a: self.a * k }
    }
}

#[derive(Clone, Copy, PartialEq, Hash)]
pub enum W {
    Norm,
    Btn,
    Bold,
    Name,
    Head,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Al {
    L,
    C,
    R,
}

#[derive(Clone, Copy, PartialEq, Hash)]
pub enum Fam {
    Ui,
    Mono,
    Preview(u8),
}

#[derive(Clone, Copy)]
pub struct T {
    pub size: f32,
    pub w: W,
    pub c: C,
    pub al: Al,
    pub fam: Fam,
    pub track: f32,
    pub tnum: bool,
    pub strong: C,
    pub raw: bool,
}

pub fn t(size: f32, w: W, c: C) -> T {
    T { size, w, c, al: Al::L, fam: Fam::Ui, track: 0.0, tnum: false, strong: c, raw: false }
}

impl T {
    pub fn center(mut self) -> T {
        self.al = Al::C;
        self
    }
    pub fn right(mut self) -> T {
        self.al = Al::R;
        self
    }
    pub fn track(mut self, v: f32) -> T {
        self.track = v;
        self
    }
    pub fn tnum(mut self) -> T {
        self.tnum = true;
        self
    }
    pub fn fam(mut self, f: Fam) -> T {
        self.fam = f;
        self
    }
    pub fn strong(mut self, c: C) -> T {
        self.strong = c;
        self
    }
    pub fn raw(mut self) -> T {
        self.raw = true;
        self
    }
}

pub fn b(s: &str) -> String {
    format!("\u{1}{s}\u{2}")
}

struct Text {
    layout: IDWriteTextLayout,
    w: f32,
    h: f32,
    lines: u32,
    used: u32,
}

pub struct Faces {
    pub custom: bool,
    pub soft: bool,
    pub ui: (Vec<u16>, Option<IDWriteFontCollection1>),
    pub mono: Vec<u16>,
    pub previews: HashMap<u8, (Vec<u16>, IDWriteFontCollection1)>,
    metrics: (f32, f32),
    heaviest: i32,
}

fn heaviest(c: &IDWriteFontCollection1) -> i32 {
    unsafe {
        let Ok(f) = c.GetFontFamily(0) else { return 900 };
        (0..f.GetFontCount()).filter_map(|i| f.GetFont(i).ok()).filter(|x| x.GetSimulations() == DWRITE_FONT_SIMULATIONS_NONE).map(|x| x.GetWeight().0).max().unwrap_or(900)
    }
}

pub struct Gfx {
    d2d: ID2D1Factory,
    pub dw: IDWriteFactory5,
    loader: IDWriteInMemoryFontFileLoader,
    wic: IWICImagingFactory,
    hwnd: HWND,
    win: Option<ID2D1HwndRenderTarget>,
    rt: Option<ID2D1RenderTarget>,
    brush: Option<ID2D1SolidColorBrush>,
    round: ID2D1StrokeStyle,
    texts: HashMap<u64, Text>,
    icons: HashMap<&'static str, ID2D1PathGeometry>,
    images: HashMap<(usize, u32), (Option<ID2D1BitmapBrush>, u32, Option<Arc<Vec<u8>>>)>,
    shadows: HashMap<(u32, u32, u32), ID2D1Bitmap>,
    backdrop: Option<(ID2D1BitmapRenderTarget, ID2D1BitmapRenderTarget)>,
    scene: Option<ID2D1Bitmap>,
    base: Option<ID2D1Bitmap>,
    softs: HashMap<u32, ID2D1RadialGradientBrush>,
    pub faces: Faces,
    pub scale: f32,
    pub size: (u32, u32),
    pub alpha: f32,
    pub mute: bool,
    frame: u32,
    clips: Vec<R>,
    pub dirty: Option<R>,
    xf: Vec<Matrix3x2>,
    kept: Option<(Vec<R>, Option<R>, ID2D1RenderTarget)>,
}

fn m_identity() -> Matrix3x2 {
    Matrix3x2 { m11: 1.0, m12: 0.0, m21: 0.0, m22: 1.0, m31: 0.0, m32: 0.0 }
}
fn m_mul(a: &Matrix3x2, b: &Matrix3x2) -> Matrix3x2 {
    Matrix3x2 {
        m11: a.m11 * b.m11 + a.m12 * b.m21,
        m12: a.m11 * b.m12 + a.m12 * b.m22,
        m21: a.m21 * b.m11 + a.m22 * b.m21,
        m22: a.m21 * b.m12 + a.m22 * b.m22,
        m31: a.m31 * b.m11 + a.m32 * b.m21 + b.m31,
        m32: a.m31 * b.m12 + a.m32 * b.m22 + b.m32,
    }
}

fn wz(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

const INTER: &[u8] = include_bytes!("../../assets/Inter-Variable.ttf");

impl Gfx {
    pub fn new(hwnd: HWND) -> Result<Gfx> {
        unsafe {
            let d2d: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dw: IDWriteFactory5 = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let loader = dw.CreateInMemoryFontFileLoader()?;
            dw.RegisterFontFileLoader(&loader)?;
            let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let round = d2d.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES {
                    startCap: D2D1_CAP_STYLE_ROUND,
                    endCap: D2D1_CAP_STYLE_ROUND,
                    dashCap: D2D1_CAP_STYLE_ROUND,
                    lineJoin: D2D1_LINE_JOIN_ROUND,
                    miterLimit: 10.0,
                    dashStyle: D2D1_DASH_STYLE_SOLID,
                    dashOffset: 0.0,
                },
                None,
            )?;
            let mut g = Gfx {
                d2d,
                dw,
                loader,
                wic,
                hwnd,
                win: None,
                rt: None,
                brush: None,
                round,
                texts: HashMap::new(),
                icons: HashMap::new(),
                images: HashMap::new(),
                shadows: HashMap::new(),
                backdrop: None,
                scene: None,
                base: None,
                softs: HashMap::new(),
                faces: Faces { custom: false, soft: true, ui: (wz("Segoe UI"), None), mono: wz("Consolas"), previews: HashMap::new(), metrics: (1.079, 0.251), heaviest: 900 },
                scale: 1.0,
                size: (1, 1),
                alpha: 1.0,
                mute: false,
                frame: 0,
                clips: Vec::new(),
                dirty: None,
                xf: vec![m_identity()],
                kept: None,
            };
            if g.system_has("Cascadia Mono") {
                g.faces.mono = wz("Cascadia Mono");
            }
            Ok(g)
        }
    }

    fn system_has(&self, name: &str) -> bool {
        unsafe {
            let mut c = None;
            let _ = self.dw.cast::<IDWriteFactory>().map(|f| f.GetSystemFontCollection(&mut c, false));
            let (mut i, mut ok) = (0, windows::core::BOOL(0));
            let n = wz(name);
            c.is_some_and(|c| c.FindFamilyName(PCWSTR(n.as_ptr()), &mut i, &mut ok).is_ok() && ok.as_bool())
        }
    }

    fn collection(&self, files: &[IDWriteFontFile]) -> Result<(Vec<u16>, IDWriteFontCollection1)> {
        unsafe {
            let b = self.dw.CreateFontSetBuilder()?;
            for f in files {
                b.AddFontFile(f)?;
            }
            let c = self.dw.CreateFontCollectionFromFontSet(&b.CreateFontSet()?)?;
            let names = c.GetFontFamily(0)?.GetFamilyNames()?;
            let mut buf = vec![0u16; names.GetStringLength(0)? as usize + 1];
            names.GetString(0, &mut buf)?;
            Ok((buf, c))
        }
    }

    fn memory(&self, data: &[u8]) -> Result<IDWriteFontFile> {
        unsafe {
            let f: IDWriteFactory = self.dw.cast()?;
            self.loader.CreateInMemoryFontFileReference(&f, data.as_ptr() as *const _, data.len() as u32, None::<&windows::core::IUnknown>)
        }
    }

    pub fn set_font(&mut self, name: &str, files: &[Vec<u8>], soft: bool) -> bool {
        self.texts.clear();
        self.faces.soft = soft;
        let loaded = if name == "Inter" {
            self.memory(INTER).and_then(|f| self.collection(&[f]))
        } else if files.is_empty() {
            Err(windows::core::Error::empty())
        } else {
            files.iter().map(|d| self.memory(d)).collect::<Result<Vec<_>>>().and_then(|f| self.collection(&f))
        };
        let ok = loaded.is_ok();
        self.faces.custom = ok;
        self.faces.ui = match loaded {
            Ok((n, c)) => (n, Some(c)),
            Err(_) if self.system_has("Segoe UI Variable Text") => (wz("Segoe UI Variable Text"), None),
            Err(_) => (wz("Segoe UI"), None),
        };
        self.faces.heaviest = self.faces.ui.1.as_ref().map_or(900, heaviest);
        if let Some(c) = &self.faces.ui.1 {
            unsafe {
                if let Ok(f) = c.GetFontFamily(0).and_then(|f| f.GetFirstMatchingFont(DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL)) {
                    let mut m = DWRITE_FONT_METRICS::default();
                    f.GetMetrics(&mut m);
                    let k = m.designUnitsPerEm.max(1) as f32;
                    self.faces.metrics = (m.ascent as f32 / k, m.descent as f32 / k);
                }
            }
        } else {
            self.faces.metrics = (1.079, 0.251);
        }
        ok
    }

    pub fn add_preview(&mut self, i: u8, data: &[u8]) {
        if let Ok(v) = self.memory(data).and_then(|f| self.collection(&[f])) {
            self.faces.previews.insert(i, v);
        }
    }

    fn weight(&self, w: W) -> i32 {
        match (w, self.faces.soft, self.faces.custom) {
            (W::Norm, false, true) => 400,
            (W::Norm, _, _) => 500,
            (W::Btn, false, true) => 500,
            (W::Btn, _, _) | (W::Bold, _, _) => 600,
            (W::Name, true, _) => 700,
            (W::Name, false, _) => 600,
            (W::Head, _, _) => 700,
        }
    }

    pub fn drop_target(&mut self) {
        self.brush = None;
        self.images.clear();
        self.shadows.clear();
        self.texts.clear();
        self.backdrop = None;
        self.scene = None;
        self.base = None;
        self.softs.clear();
        self.rt = None;
        self.win = None;
    }

    pub fn clear_texts(&mut self) {
        self.texts.clear();
    }

    pub fn resize(&mut self, w: u32, h: u32, scale: f32) {
        let (w, h) = (w.max(1), h.max(1));
        if self.scale != scale {
            self.scale = scale;
            self.images.clear();
            self.shadows.clear();
        } else if self.size == (w, h) {
            return;
        }
        self.size = (w, h);
        self.backdrop = None;
        if let Some(rt) = &self.win {
            unsafe {
                rt.SetDpi(96.0 * scale, 96.0 * scale);
                if rt.Resize(&D2D_SIZE_U { width: w, height: h }).is_err() {
                    self.drop_target();
                }
            }
        }
    }

    pub fn wh(&self) -> (f32, f32) {
        (self.size.0 as f32 / self.scale, self.size.1 as f32 / self.scale)
    }

    fn target(&mut self) -> Result<ID2D1HwndRenderTarget> {
        if let Some(t) = &self.win {
            return Ok(t.clone());
        }
        unsafe {
            let props = D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE },
                dpiX: 96.0 * self.scale,
                dpiY: 96.0 * self.scale,
                ..Default::default()
            };
            let h = D2D1_HWND_RENDER_TARGET_PROPERTIES {
                hwnd: self.hwnd,
                pixelSize: D2D_SIZE_U { width: self.size.0, height: self.size.1 },
                presentOptions: D2D1_PRESENT_OPTIONS_IMMEDIATELY | D2D1_PRESENT_OPTIONS_RETAIN_CONTENTS,
            };
            let w = self.d2d.CreateHwndRenderTarget(&props, &h)?;
            self.brush = Some(w.CreateSolidColorBrush(&BLACK.d2d(1.0), None)?);
            self.rt = Some(w.cast()?);
            self.win = Some(w.clone());
            Ok(w)
        }
    }

    pub fn begin(&mut self, dirty: Option<R>) -> bool {
        self.frame = self.frame.wrapping_add(1);
        self.clips.clear();
        self.xf = vec![m_identity()];
        self.alpha = 1.0;
        let fresh = self.win.is_none();
        let Ok(w) = self.target() else { return false };
        self.dirty = if fresh { None } else { dirty };
        unsafe {
            w.BeginDraw();
            w.SetTransform(&m_identity());
            self.text_mode();
        }
        if self.dirty.is_some() {
            self.base_draw();
        }
        if let Some(d) = self.dirty {
            self.clip(d);
        }
        true
    }

    fn text_mode(&self) {
        if let Some(rt) = &self.rt {
            unsafe { rt.SetTextAntialiasMode(if self.faces.soft { D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE } else { D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE }) }
        }
    }

    pub fn begin_mute(&mut self) {
        self.mute = true;
        self.clips.clear();
        self.xf = vec![m_identity()];
        self.alpha = 1.0;
    }

    pub fn end(&mut self) -> bool {
        while !self.clips.is_empty() {
            self.unclip();
        }
        let Some(w) = self.win.clone() else { return false };
        let res = unsafe { w.EndDraw(None, None) };
        if let Err(e) = res {
            if e.code() == D2DERR_RECREATE_TARGET {
                self.drop_target();
            }
            return false;
        }
        let f = self.frame;
        if self.texts.len() > 900 {
            self.texts.retain(|_, v| f.wrapping_sub(v.used) < 240);
        }
        if self.images.len() > 64 {
            self.images.retain(|_, v| f.wrapping_sub(v.1) < 240);
        }
        true
    }

    pub fn backdrop_begin(&mut self, bg: C) -> bool {
        let (w, h) = self.wh();
        let Some(main) = self.rt.clone() else { return false };
        unsafe {
            if self.backdrop.is_none() {
                let make = |k: f32| {
                    let px = D2D_SIZE_U { width: (w / k).ceil().max(1.0) as u32, height: (h / k).ceil().max(1.0) as u32 };
                    main.CreateCompatibleRenderTarget(Some(&D2D_SIZE_F { width: w, height: h }), Some(&px), None, D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE)
                };
                self.backdrop = make(4.0).ok().zip(make(4.0).ok());
            }
            let Some((a, _)) = self.backdrop.clone() else { return false };
            self.kept = Some((std::mem::take(&mut self.clips), self.dirty.take(), main));
            self.rt = a.cast().ok();
            a.BeginDraw();
            a.Clear(Some(&bg.d2d(1.0)));
            self.text_mode();
        }
        true
    }

    pub fn backdrop_end(&mut self) {
        while !self.clips.is_empty() {
            self.unclip();
        }
        let (Some((a, z)), Some((clips, dirty, main))) = (self.backdrop.clone(), self.kept.take()) else { return };
        let (w, h) = self.wh();
        let full = r(0.0, 0.0, w, h).d2d();
        unsafe {
            let _ = a.EndDraw(None, None);
            let draws = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)];
            for (from, to, o) in [(&a, &z, 2.0), (&z, &a, 4.0), (&a, &z, 4.0), (&z, &a, 3.2)] {
                if let Ok(bmp) = from.GetBitmap() {
                    to.BeginDraw();
                    to.DrawBitmap(&bmp, Some(&full), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
                    for (i, (x, y)) in draws.into_iter().enumerate() {
                        let q = r(x * o, y * o, w, h).d2d();
                        to.DrawBitmap(&bmp, Some(&q), 1.0 / (i + 1) as f32, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
                    }
                    let _ = to.EndDraw(None, None);
                }
            }
        }
        self.rt = Some(main);
        self.clips = clips;
        self.dirty = dirty;
    }

    pub fn backdrop_draw_at(&self, k: f32) {
        let (w, h) = self.wh();
        if !self.mute
            && let (Some(rt), Some(bmp)) = (&self.rt, self.backdrop.as_ref().and_then(|b| unsafe { b.0.GetBitmap().ok() }))
        {
            unsafe { rt.DrawBitmap(&bmp, Some(&r(0.0, 0.0, w, h).d2d()), k, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None) }
        }
    }

    pub fn has_backdrop(&self) -> bool {
        self.backdrop.is_some()
    }

    pub fn drop_backdrop(&mut self) {
        self.backdrop = None;
    }

    pub fn px(&self, v: f32) -> f32 {
        (v * self.scale).round() / self.scale
    }
    pub fn hair(&self) -> f32 {
        self.scale.floor().max(1.0) / self.scale
    }
    fn snap(&self, q: R) -> R {
        if self.xf.len() > 1 {
            return q;
        }
        let (x, y) = (self.px(q.x), self.px(q.y));
        r(x, y, self.px(q.right()) - x, self.px(q.bottom()) - y)
    }

    fn hidden(&self, q: &R) -> bool {
        if self.mute || self.alpha <= 0.003 {
            return true;
        }
        if self.xf.len() > 1 {
            return false;
        }
        let c = self.clip_rect();
        q.right() < c.x || q.x > c.right() || q.bottom() < c.y || q.y > c.bottom()
    }

    pub fn clip_rect(&self) -> R {
        self.clips.last().copied().unwrap_or(r(-1e5, -1e5, 2e5, 2e5))
    }

    pub fn clip(&mut self, q: R) {
        let q = self.snap(q).cut(&self.clip_rect());
        self.clips.push(q);
        if !self.mute
            && let Some(rt) = &self.rt
        {
            unsafe { rt.PushAxisAlignedClip(&q.d2d(), D2D1_ANTIALIAS_MODE_ALIASED) }
        }
    }

    pub fn unclip(&mut self) {
        if self.clips.pop().is_some()
            && !self.mute
            && let Some(rt) = &self.rt
        {
            unsafe { rt.PopAxisAlignedClip() }
        }
    }

    pub fn push(&mut self, sx: f32, sy: f32, rot: f32, ox: f32, oy: f32, dx: f32, dy: f32) {
        let (s, c) = rot.to_radians().sin_cos();
        let m = Matrix3x2 { m11: sx * c, m12: sx * s, m21: -sy * s, m22: sy * c, m31: 0.0, m32: 0.0 };
        let m = Matrix3x2 { m31: ox + dx - ox * m.m11 - oy * m.m21, m32: oy + dy - ox * m.m12 - oy * m.m22, ..m };
        let m = m_mul(&m, self.xf.last().unwrap());
        self.xf.push(m);
        self.apply();
    }
    pub fn pop(&mut self) {
        if self.xf.len() > 1 {
            self.xf.pop();
        }
        self.apply();
    }
    fn apply(&self) {
        if !self.mute
            && let Some(rt) = &self.rt
        {
            unsafe { rt.SetTransform(self.xf.last().unwrap()) }
        }
    }

    fn ink(&self, c: C) -> Option<(&ID2D1RenderTarget, &ID2D1SolidColorBrush)> {
        let (rt, b) = (self.rt.as_ref()?, self.brush.as_ref()?);
        unsafe { b.SetColor(&c.d2d(self.alpha)) };
        Some((rt, b))
    }

    pub fn fill(&self, q: R, rad: f32, c: C) {
        if c.a <= 0.0 || self.hidden(&q) {
            return;
        }
        let q = self.snap(q);
        if let Some((rt, b)) = self.ink(c) {
            unsafe {
                if rad <= 0.0 {
                    rt.FillRectangle(&q.d2d(), b);
                } else {
                    let rad = rad.min(q.w / 2.0).min(q.h / 2.0);
                    rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: q.d2d(), radiusX: rad, radiusY: rad }, b);
                }
            }
        }
    }

    pub fn stroke(&self, q: R, rad: f32, c: C, w: f32) {
        if c.a <= 0.0 || self.hidden(&q) {
            return;
        }
        let q = self.snap(q).inset(w / 2.0);
        if let Some((rt, b)) = self.ink(c) {
            let rad = (rad - w / 2.0).max(0.0).min(q.w / 2.0).min(q.h / 2.0);
            unsafe { rt.DrawRoundedRectangle(&D2D1_ROUNDED_RECT { rect: q.d2d(), radiusX: rad, radiusY: rad }, b, w, None) }
        }
    }

    pub fn boxed(&self, q: R, rad: f32, bg: C, line: C) {
        self.fill(if line.a > 0.9 { self.snap(q).inset(self.hair() * 0.4) } else { q }, rad, bg);
        self.stroke(q, rad, line, self.hair());
    }

    pub fn dot(&self, x: f32, y: f32, rad: f32, c: C) {
        if self.hidden(&r(x - rad, y - rad, rad * 2.0, rad * 2.0)) {
            return;
        }
        if let Some((rt, b)) = self.ink(c) {
            unsafe { rt.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { x: x, y: y }, radiusX: rad, radiusY: rad }, b) }
        }
    }

    pub fn ring(&self, x: f32, y: f32, rad: f32, c: C, w: f32) {
        if self.hidden(&r(x - rad, y - rad, rad * 2.0, rad * 2.0)) {
            return;
        }
        if let Some((rt, b)) = self.ink(c) {
            unsafe { rt.DrawEllipse(&D2D1_ELLIPSE { point: Vector2 { x: x, y: y }, radiusX: rad, radiusY: rad }, b, w, None) }
        }
    }

    pub fn grad(&self, q: R, rad: f32, a: C, z: C, vertical: bool) {
        if self.hidden(&q) {
            return;
        }
        let Some(rt) = &self.rt else { return };
        unsafe {
            let stops = [D2D1_GRADIENT_STOP { position: 0.0, color: a.d2d(self.alpha) }, D2D1_GRADIENT_STOP { position: 1.0, color: z.d2d(self.alpha) }];
            let Ok(s) = rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else { return };
            let end = if vertical { Vector2 { x: q.x, y: q.bottom() } } else { Vector2 { x: q.right(), y: q.y } };
            let p = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2 { x: q.x, y: q.y }, endPoint: end };
            if let Ok(b) = rt.CreateLinearGradientBrush(&p, None, &s) {
                rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: self.snap(q).d2d(), radiusX: rad, radiusY: rad }, &b);
            }
        }
    }

    fn path(&self, p: &[(f32, f32)], closed: bool) -> Option<ID2D1PathGeometry> {
        unsafe {
            let g = self.d2d.CreatePathGeometry().ok()?;
            let s = g.Open().ok()?;
            let v: Vec<Vector2> = p.iter().map(|p| Vector2 { x: p.0, y: p.1 }).collect();
            s.BeginFigure(*v.first()?, if closed { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW });
            s.AddLines(&v[1..]);
            s.EndFigure(if closed { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN });
            s.Close().ok()?;
            Some(g)
        }
    }

    pub fn poly(&self, p: &[(f32, f32)], a: C, z: C, y0: f32, y1: f32) {
        let (Some(g), Some(rt)) = (self.path(p, true), &self.rt) else { return };
        unsafe {
            let stops = [D2D1_GRADIENT_STOP { position: 0.0, color: a.d2d(self.alpha) }, D2D1_GRADIENT_STOP { position: 1.0, color: z.d2d(self.alpha) }];
            let Ok(s) = rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else { return };
            let b = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: Vector2 { x: 0.0, y: y0 }, endPoint: Vector2 { x: 0.0, y: y1 } };
            if let Ok(b) = rt.CreateLinearGradientBrush(&b, None, &s) {
                rt.FillGeometry(&g, &b, None);
            }
        }
    }

    pub fn line(&self, p: &[(f32, f32)], c: C, w: f32) {
        if let (Some(g), Some((rt, b))) = (self.path(p, false), self.ink(c)) {
            unsafe { rt.DrawGeometry(&g, b, w, &self.round) }
        }
    }

    pub fn oval(&self, x: f32, y: f32, rx: f32, ry: f32, c: C) {
        if let Some((rt, b)) = self.ink(c) {
            unsafe { rt.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { x, y }, radiusX: rx, radiusY: ry }, b) }
        }
    }

    pub fn glow(&mut self, x: f32, y: f32, rx: f32, ry: f32, c: C) {
        if c.a <= 0.0 || self.hidden(&r(x - rx, y - ry, rx * 2.0, ry * 2.0)) {
            return;
        }
        let Some(rt) = self.rt.clone() else { return };
        let k = c.u32();
        unsafe {
            if !self.softs.contains_key(&k) {
                let stops = [(0.0, 1.0), (0.25, 0.62), (0.5, 0.27), (0.75, 0.07), (1.0, 0.0)].map(|(p, a)| D2D1_GRADIENT_STOP { position: p, color: D2D1_COLOR_F { r: c.r, g: c.g, b: c.b, a } });
                let Ok(s) = rt.CreateGradientStopCollection(&stops, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP) else { return };
                let Ok(b) = rt.CreateRadialGradientBrush(&D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES { radiusX: 1.0, radiusY: 1.0, ..Default::default() }, None, &s) else { return };
                self.softs.insert(k, b);
            }
            let b = &self.softs[&k];
            b.SetCenter(Vector2 { x, y });
            b.SetRadiusX(rx);
            b.SetRadiusY(ry);
            b.SetOpacity(c.a * self.alpha);
            rt.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { x, y }, radiusX: rx, radiusY: ry }, b);
        }
    }

    pub fn has_base(&self) -> bool {
        self.base.as_ref().is_some_and(|b| {
            let s = unsafe { b.GetPixelSize() };
            (s.width, s.height) == self.size
        })
    }

    pub fn drop_base(&mut self) {
        self.base = None;
        self.scene = None;
    }

    pub fn base_draw(&self) {
        let (w, h) = self.wh();
        if let (Some(rt), Some(b)) = (&self.rt, &self.base) {
            unsafe { rt.DrawBitmap(b, Some(&r(0.0, 0.0, w, h).d2d()), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None) }
        }
    }

    pub fn base_save(&mut self) {
        while !self.clips.is_empty() {
            self.unclip();
        }
        self.dirty = None;
        let Some(rt) = self.rt.clone() else { return };
        unsafe {
            if !self.has_base() {
                let p = D2D1_BITMAP_PROPERTIES {
                    pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE },
                    dpiX: 96.0 * self.scale,
                    dpiY: 96.0 * self.scale,
                };
                self.base = rt.CreateBitmap(D2D_SIZE_U { width: self.size.0, height: self.size.1 }, None, 0, &p).ok();
            }
            if self.base.as_ref().is_some_and(|b| b.CopyFromRenderTarget(None, &rt, None).is_err()) {
                self.base = None;
            }
        }
    }

    pub fn scene(&mut self, f: impl FnOnce(&mut Gfx)) {
        let (w, h) = self.wh();
        let Some(main) = self.rt.clone() else { return };
        unsafe {
            let fits = self.scene.as_ref().is_some_and(|b| {
                let s = b.GetPixelSize();
                (s.width, s.height) == self.size
            });
            if !fits {
                let px = D2D_SIZE_U { width: self.size.0, height: self.size.1 };
                let Ok(t) = main.CreateCompatibleRenderTarget(Some(&D2D_SIZE_F { width: w, height: h }), Some(&px), None, D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE) else { return };
                let (clips, dirty, alpha) = (std::mem::take(&mut self.clips), self.dirty.take(), std::mem::replace(&mut self.alpha, 1.0));
                let xf = std::mem::replace(&mut self.xf, vec![m_identity()]);
                self.rt = t.cast().ok();
                t.BeginDraw();
                f(self);
                let _ = t.EndDraw(None, None);
                self.scene = t.GetBitmap().ok();
                self.rt = Some(main.clone());
                (self.clips, self.dirty, self.alpha, self.xf) = (clips, dirty, alpha, xf);
            }
            if let Some(b) = &self.scene {
                main.DrawBitmap(b, Some(&r(0.0, 0.0, w, h).d2d()), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None);
            }
        }
    }

    fn geometry(&mut self, name: &'static str) -> Option<ID2D1PathGeometry> {
        if let Some(g) = self.icons.get(name) {
            return Some(g.clone());
        }
        unsafe {
            let g = self.d2d.CreatePathGeometry().ok()?;
            let s = g.Open().ok()?;
            s.SetFillMode(D2D1_FILL_MODE_WINDING);
            let mut open = false;
            let mut start = Vector2 { x: 0.0, y: 0.0 };
            let segs = if name == "spin" {
                vec![Seg::Move(4.93, 4.93), Seg::Arc { rx: 10.0, ry: 10.0, rot: 0.0, large: false, sweep: true, x: 19.07, y: 4.93 }]
            } else {
                segments(name)
            };
            for q in segs {
                if !open && !matches!(q, Seg::Move(..) | Seg::Close) {
                    s.BeginFigure(start, D2D1_FIGURE_BEGIN_FILLED);
                    open = true;
                }
                match q {
                    Seg::Move(x, y) => {
                        if open {
                            s.EndFigure(D2D1_FIGURE_END_OPEN);
                        }
                        start = Vector2 { x: x, y: y };
                        s.BeginFigure(start, D2D1_FIGURE_BEGIN_FILLED);
                        open = true;
                    }
                    Seg::Line(x, y) => s.AddLine(Vector2 { x: x, y: y }),
                    Seg::Cubic(c) => s.AddBezier(&D2D1_BEZIER_SEGMENT {
                        point1: Vector2 { x: c[0], y: c[1] },
                        point2: Vector2 { x: c[2], y: c[3] },
                        point3: Vector2 { x: c[4], y: c[5] },
                    }),
                    Seg::Arc { rx, ry, rot, large, sweep, x, y } => s.AddArc(&D2D1_ARC_SEGMENT {
                        point: Vector2 { x: x, y: y },
                        size: D2D_SIZE_F { width: rx, height: ry },
                        rotationAngle: rot,
                        sweepDirection: if sweep { D2D1_SWEEP_DIRECTION_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE },
                        arcSize: if large { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL },
                    }),
                    Seg::Close => {
                        if open {
                            s.EndFigure(D2D1_FIGURE_END_CLOSED);
                            open = false;
                        }
                    }
                }
            }
            if open {
                s.EndFigure(D2D1_FIGURE_END_OPEN);
            }
            s.Close().ok()?;
            self.icons.insert(name, g.clone());
            Some(g)
        }
    }

    pub fn icon(&mut self, name: &'static str, q: R, c: C) {
        self.icon_ex(name, q, c, 2.0, NONE, 0.0);
    }

    pub fn icon_ex(&mut self, name: &'static str, q: R, c: C, width: f32, fill: C, rot: f32) {
        if self.hidden(&q) {
            return;
        }
        let Some(g) = self.geometry(name) else { return };
        let q = if rot == 0.0 { r(self.px(q.x), self.px(q.y), q.w, q.h) } else { q };
        let k = q.w / 24.0;
        let (sn, cs) = rot.to_radians().sin_cos();
        let m = Matrix3x2 {
            m11: k * cs,
            m12: k * sn,
            m21: -k * sn,
            m22: k * cs,
            m31: q.cx() - 12.0 * k * (cs - sn),
            m32: q.cy() - 12.0 * k * (sn + cs),
        };
        self.xf.push(m_mul(&m, self.xf.last().unwrap()));
        self.apply();
        unsafe {
            if fill.a > 0.0
                && let Some((rt, b)) = self.ink(fill)
            {
                rt.FillGeometry(&g, b, None);
            }
            if let Some((rt, b)) = self.ink(c) {
                rt.DrawGeometry(&g, b, width, &self.round);
            }
        }
        self.pop();
    }

    pub fn image(&mut self, data: &Arc<Vec<u8>>, q: R, rad: f32) -> bool {
        if self.hidden(&q) {
            return true;
        }
        let q = self.snap(q);
        let px = (q.w * self.scale).round().max(1.0) as u32;
        let key = (Arc::as_ptr(data) as usize, px);
        let f = self.frame;
        if !self.images.contains_key(&key) {
            let b = self.decode(data, px).ok();
            self.images.insert(key, (b, f, Some(data.clone())));
        }
        let e = self.images.get_mut(&key).unwrap();
        e.1 = f;
        let (Some(brush), Some(rt)) = (e.0.clone(), &self.rt) else { return false };
        unsafe {
            brush.SetTransform(&Matrix3x2 { m11: 1.0, m12: 0.0, m21: 0.0, m22: 1.0, m31: q.x, m32: q.y });
            brush.SetOpacity(self.alpha);
            let rad = rad.min(q.w / 2.0);
            rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: q.d2d(), radiusX: rad, radiusY: rad }, &brush);
        }
        true
    }

    fn decode(&self, data: &[u8], px: u32) -> Result<ID2D1BitmapBrush> {
        unsafe {
            let s = self.wic.CreateStream()?;
            s.InitializeFromMemory(data)?;
            let d = self.wic.CreateDecoderFromStream(&s, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?;
            let fr = d.GetFrame(0)?;
            let c = self.wic.CreateFormatConverter()?;
            c.Initialize(&fr, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
            let sc = self.wic.CreateBitmapScaler()?;
            sc.Initialize(&c, px, px, WICBitmapInterpolationModeFant)?;
            let mut buf = vec![0u8; (px * px * 4) as usize];
            sc.CopyPixels(std::ptr::null(), px * 4, &mut buf)?;
            self.brush_from(&buf, px, px)
        }
    }

    fn brush_from(&self, buf: &[u8], w: u32, h: u32) -> Result<ID2D1BitmapBrush> {
        unsafe {
            let rt = self.rt.as_ref().ok_or_else(windows::core::Error::empty)?;
            let bmp = self.bitmap(buf, w, h, self.scale)?;
            rt.CreateBitmapBrush(&bmp, None, None)
        }
    }

    fn bitmap(&self, buf: &[u8], w: u32, h: u32, k: f32) -> Result<ID2D1Bitmap> {
        unsafe {
            let rt = self.rt.as_ref().ok_or_else(windows::core::Error::empty)?;
            let p = D2D1_BITMAP_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                dpiX: 96.0 * k,
                dpiY: 96.0 * k,
            };
            rt.CreateBitmap(D2D_SIZE_U { width: w, height: h }, Some(buf.as_ptr() as *const _), w * 4, &p)
        }
    }

    pub fn shadow(&mut self, q: R, rad: f32, dy: f32, blur: f32, spread: f32, c: C) {
        let s = r(q.x - spread, q.y - spread + dy, q.w + 2.0 * spread, q.h + 2.0 * spread);
        let out = s.inset(-blur);
        if c.a <= 0.0 || s.w < 2.0 || s.h < 2.0 || self.hidden(&out) {
            return;
        }
        let rad = (rad + spread).max(1.0);
        let key = (rad.to_bits(), blur.to_bits(), c.u32() | (((c.a * 255.0) as u32) << 24));
        let core = rad.max(blur).ceil() + 1.0;
        let side = 2.0 * (blur.ceil() + core) + 2.0;
        if !self.shadows.contains_key(&key) {
            let n = side as usize;
            let sigma = (blur / 2.0).max(0.5);
            let (lo, hi) = (blur.ceil(), side - blur.ceil());
            let mut a = vec![0f32; n * n];
            for y in 0..n {
                for x in 0..n {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    let dx = (lo + rad - px).max(px - (hi - rad)).max(0.0);
                    let dy = (lo + rad - py).max(py - (hi - rad)).max(0.0);
                    a[y * n + x] = (rad - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0);
                }
            }
            let reach = (sigma * 3.0).ceil() as i32;
            let kern: Vec<f32> = (-reach..=reach).map(|i| (-(i * i) as f32 / (2.0 * sigma * sigma)).exp()).collect();
            let total: f32 = kern.iter().sum();
            for pass in 0..2 {
                let src = a.clone();
                for y in 0..n {
                    for x in 0..n {
                        let mut v = 0.0;
                        for (i, k) in kern.iter().enumerate() {
                            let o = i as i32 - reach;
                            let (sx, sy) = if pass == 0 { (x as i32 + o, y as i32) } else { (x as i32, y as i32 + o) };
                            if sx >= 0 && sy >= 0 && sx < n as i32 && sy < n as i32 {
                                v += src[sy as usize * n + sx as usize] * k;
                            }
                        }
                        a[y * n + x] = v / total;
                    }
                }
            }
            let mut buf = Vec::with_capacity(n * n * 4);
            for v in a {
                let al = v * c.a;
                for ch in [c.b, c.g, c.r, 1.0] {
                    buf.push((ch * al * 255.0).round() as u8);
                }
            }
            match self.bitmap(&buf, n as u32, n as u32, 1.0) {
                Ok(b) => self.shadows.insert(key, b),
                Err(_) => return,
            };
        }
        let bmp = self.shadows[&key].clone();
        let Some(rt) = &self.rt else { return };
        let e = (blur.ceil() + core).min(out.w / 2.0).min(out.h / 2.0).floor();
        let o = r(self.px(out.x), self.px(out.y), self.px(out.w), self.px(out.h));
        let xs = [(o.x, e, 0.0, e), (o.x + e, o.w - 2.0 * e, side / 2.0 - 0.5, 1.0), (o.right() - e, e, side - e, e)];
        let ys = [(o.y, e, 0.0, e), (o.y + e, o.h - 2.0 * e, side / 2.0 - 0.5, 1.0), (o.bottom() - e, e, side - e, e)];
        for (i, y) in ys.iter().enumerate() {
            for (j, x) in xs.iter().enumerate() {
                if x.1 <= 0.0 || y.1 <= 0.0 {
                    continue;
                }
                let mut dst = r(x.0, y.0, x.1, y.1);
                if i == 1 && j == 1 {
                    let hole = q.inset(rad.min(12.0));
                    if hole.x <= dst.x && hole.y <= dst.y && hole.right() >= dst.right() && hole.bottom() >= dst.bottom() {
                        continue;
                    }
                }
                dst = r(self.px(dst.x), self.px(dst.y), self.px(dst.right()) - self.px(dst.x), self.px(dst.bottom()) - self.px(dst.y));
                unsafe {
                    rt.DrawBitmap(&bmp, Some(&dst.d2d()), self.alpha, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, Some(&r(x.2, y.2, x.3, y.3).d2d()));
                }
            }
        }
    }

    fn make(&self, s: &str, st: &T, width: f32, line: f32, one: bool, clamp: u32) -> Result<Text> {
        unsafe {
            let mut plain: Vec<u16> = Vec::new();
            let mut spans: Vec<(u32, u32)> = Vec::new();
            for ch in s.chars() {
                match ch {
                    '\u{1}' if !st.raw => spans.push((plain.len() as u32, plain.len() as u32)),
                    '\u{2}' if !st.raw => {
                        if let Some(l) = spans.last_mut() {
                            l.1 = plain.len() as u32;
                        }
                    }
                    c => plain.extend(c.encode_utf16(&mut [0; 2]).iter()),
                }
            }
            let most = match st.fam {
                Fam::Mono => 900,
                Fam::Preview(i) if self.faces.previews.contains_key(&i) => heaviest(&self.faces.previews[&i].1),
                _ => self.faces.heaviest,
            };
            let (name, coll): (&Vec<u16>, Option<IDWriteFontCollection>) = match st.fam {
                Fam::Mono => (&self.faces.mono, None),
                Fam::Preview(i) if self.faces.previews.contains_key(&i) => {
                    let p = &self.faces.previews[&i];
                    (&p.0, p.1.cast().ok())
                }
                _ => (&self.faces.ui.0, self.faces.ui.1.as_ref().and_then(|c| c.cast().ok())),
            };
            let f: IDWriteFactory = self.dw.cast()?;
            let fmt = f.CreateTextFormat(
                PCWSTR(name.as_ptr()),
                coll.as_ref(),
                DWRITE_FONT_WEIGHT(self.weight(st.w).min(most)),
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                st.size,
                windows::core::w!("en-us"),
            )?;
            let l = f.CreateTextLayout(&plain, &fmt, width, 10000.0)?;
            let all = DWRITE_TEXT_RANGE { startPosition: 0, length: plain.len() as u32 };
            l.SetWordWrapping(if one { DWRITE_WORD_WRAPPING_NO_WRAP } else { DWRITE_WORD_WRAPPING_WRAP })?;
            if one && width < 9000.0 {
                let sign = f.CreateEllipsisTrimmingSign(&fmt)?;
                l.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 }, &sign)?;
            }
            if st.al != Al::L {
                l.SetTextAlignment(if st.al == Al::C { DWRITE_TEXT_ALIGNMENT_CENTER } else { DWRITE_TEXT_ALIGNMENT_TRAILING })?;
            }
            if line > 0.0 {
                let (a, d) = self.faces.metrics;
                l.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, line, (line - (a + d) * st.size) / 2.0 + a * st.size)?;
            }
            if st.track != 0.0 {
                l.cast::<IDWriteTextLayout1>()?.SetCharacterSpacing(0.0, st.track * st.size, 0.0, all)?;
            }
            if st.tnum {
                let ty = f.CreateTypography()?;
                ty.AddFontFeature(DWRITE_FONT_FEATURE { nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES, parameter: 1 })?;
                l.SetTypography(&ty, all)?;
            }
            for (a, z) in spans {
                let rg = DWRITE_TEXT_RANGE { startPosition: a, length: z.saturating_sub(a) };
                l.SetFontWeight(DWRITE_FONT_WEIGHT(600.min(most)), rg)?;
                if st.strong != st.c
                    && let Some(rt) = &self.rt
                {
                    let b = rt.CreateSolidColorBrush(&st.strong.d2d(1.0), None)?;
                    l.SetDrawingEffect(&b, rg)?;
                }
            }
            let mut m = DWRITE_TEXT_METRICS::default();
            l.GetMetrics(&mut m)?;
            let mut h = m.height;
            if clamp > 0 && m.lineCount > clamp && line > 0.0 {
                h = line * clamp as f32;
                let sign = f.CreateEllipsisTrimmingSign(&fmt)?;
                l.SetMaxHeight(h)?;
                l.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 }, &sign)?;
            }
            Ok(Text { layout: l, w: m.widthIncludingTrailingWhitespace, h, lines: m.lineCount, used: self.frame })
        }
    }

    fn cached(&mut self, s: &str, st: &T, width: f32, line: f32, one: bool, clamp: u32) -> Option<(&IDWriteTextLayout, f32, f32, u32)> {
        let mut h = DefaultHasher::new();
        (s, st.size.to_bits(), st.w, st.al as u8, st.fam, st.track.to_bits(), st.tnum, st.raw).hash(&mut h);
        (width.to_bits(), line.to_bits(), one, clamp).hash(&mut h);
        if st.strong != st.c {
            (st.strong.u32(), self.rt.is_some()).hash(&mut h);
        }
        let k = h.finish();
        if !self.texts.contains_key(&k) {
            let v = self.make(s, st, width, line, one, clamp).ok()?;
            self.texts.insert(k, v);
        }
        let e = self.texts.get_mut(&k)?;
        e.used = self.frame;
        Some((&e.layout, e.w, e.h, e.lines))
    }

    fn put(&self, l: &IDWriteTextLayout, x: f32, y: f32, c: C) {
        if let Some((rt, b)) = self.ink(c) {
            unsafe { rt.DrawTextLayout(Vector2 { x: x, y: y }, l, b, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT) }
        }
    }

    pub fn width(&mut self, s: &str, st: T) -> f32 {
        let st = T { al: Al::L, strong: st.c, ..st };
        self.cached(s, &st, 10000.0, 0.0, true, 0).map(|v| v.1).unwrap_or(0.0)
    }

    pub fn text(&mut self, s: &str, q: R, st: T) {
        if s.is_empty() || q.w <= 0.0 || self.hidden(&q) {
            return;
        }
        let w = self.width(s, st);
        let k = self.px(q.w.ceil());
        let (x, st) = match st.al {
            Al::L => (q.x, st),
            _ if w <= q.w => (if st.al == Al::C { q.x + (q.w - w) / 2.0 } else { q.right() - w }, T { al: Al::L, ..st }),
            _ => (q.x, st),
        };
        let max = if w <= q.w + 0.5 { 9999.0 } else { k };
        if let Some((l, _, h, _)) = self.cached(s, &st, max, 0.0, true, 0) {
            let l = l.clone();
            let y = q.y + (q.h - h) / 2.0;
            self.put(&l, x, self.px(y), st.c);
        }
    }

    pub fn para(&mut self, s: &str, x: f32, y: f32, w: f32, st: T, line: f32, clamp: u32) -> f32 {
        let Some((l, _, h, _)) = self.cached(s, &st, w, line, false, clamp) else { return 0.0 };
        let l = l.clone();
        if !self.hidden(&r(x, y, w, h)) {
            self.put(&l, x, self.px(y), st.c);
        }
        h
    }

    pub fn para_w(&mut self, s: &str, w: f32, st: T, line: f32) -> f32 {
        self.cached(s, &st, w, line, false, 0).map(|v| v.1).unwrap_or(0.0)
    }

    pub fn edit_layout(&mut self, s: &str, st: T, w: f32, line: f32) -> Option<IDWriteTextLayout> {
        let one = line == 0.0;
        self.cached(s, &st.raw(), if one { 9999.0 } else { w }, line, one, 0).map(|v| v.0.clone())
    }

    pub fn draw_layout(&self, l: &IDWriteTextLayout, x: f32, y: f32, c: C) {
        if !self.mute {
            self.put(l, x, self.px(y), c);
        }
    }

    pub fn spinner(&mut self, cx: f32, cy: f32, size: f32, width: f32, c: C, phase: f32) {
        let rad = size / 2.0 - width / 2.0;
        self.ring(cx, cy, rad, c.a(0.13), width);
        let q = r(cx, cy, 0.0, 0.0).mid(rad * 2.4, rad * 2.4);
        self.icon_ex("spin", q, c, width * 24.0 / q.w, NONE, phase * 360.0);
    }
}
