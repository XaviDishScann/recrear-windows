//! Un CanvasRenderingContext2D como el de Chrome 153 (Blink), sobre Skia: los mismos pasos de float que
//! CanvasPath (line_builder_, arc_builder_ y la «arc paint op»), PathBuilder::AddEllipse, AffineTransform en double,
//! la pila de estados que transforma el trazado al hacer save/restore y DrawPathInternal (drawLine, drawArc, drawPath).
//! Así un dibujo hecho con las mismas llamadas que la app web da los mismos píxeles.
use crate::jsm;
use skia_safe::{surfaces, AlphaType, BlendMode, Color, ColorType, ImageInfo, Matrix, Paint, PaintCap, PaintJoin, PaintStyle, Path, PathBuilder, PathFillType, Point, Rect, Surface};

pub const K_PI_F: f32 = std::f64::consts::PI as f32;
pub const K_TWO_PI_F: f32 = K_PI_F * 2.0;

/// ClampTo<float>(double) de Blink: satura al mayor float finito; NaN pasa.
#[inline] pub fn clamp_f(x: f64) -> f32 { if x >= f32::MAX as f64 { f32::MAX } else if x <= f32::MIN as f64 { f32::MIN } else { x as f32 } }
#[inline] fn nz(x: f32) -> f32 { if x.is_finite() { x } else { 0.0 } }
#[inline] fn nearly_eq(a: f32, b: f32) -> bool { (nz(a) - nz(b)).abs() <= 1.0 / 4096.0 }
#[inline] fn cosf(x: f32) -> f32 { jsm::cos(x as f64) as f32 }
#[inline] fn sinf(x: f32) -> f32 { jsm::sin(x as f64) as f32 }

/// blink::AffineTransform: a b c d e f en double.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Afin(pub [f64; 6]);
impl Afin {
    pub const ID: Afin = Afin([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    pub fn is_ident_or_tr(&self) -> bool { let t = &self.0; t[0] == 1.0 && t[1] == 0.0 && t[2] == 0.0 && t[3] == 1.0 }
    pub fn is_ident(&self) -> bool { self.is_ident_or_tr() && self.0[4] == 0.0 && self.0[5] == 0.0 }
    pub fn det(&self) -> f64 { let t = &self.0; t[0] * t[3] - t[1] * t[2] }
    pub fn invertible(&self) -> bool { self.det().is_normal() }
    pub fn inverse(&self) -> Afin {
        let t = &self.0; let mut r = Afin::ID;
        if self.is_ident_or_tr() { r.0[4] = -t[4]; r.0[5] = -t[5]; return r; }
        let d = self.det(); if !d.is_normal() { return r; }
        r.0 = [t[3] / d, -t[1] / d, -t[2] / d, t[0] / d, (t[2] * t[5] - t[3] * t[4]) / d, (t[1] * t[4] - t[0] * t[5]) / d];
        r
    }
    /// DoMultiply(self, o)
    pub fn mul(&self, o: &Afin) -> Afin {
        let (a, b) = (&self.0, &o.0);
        if self.is_ident_or_tr() { return Afin([b[0], b[1], b[2], b[3], a[4] + b[4], a[5] + b[5]]); }
        Afin([a[0] * b[0] + a[2] * b[1], a[1] * b[0] + a[3] * b[1], a[0] * b[2] + a[2] * b[3], a[1] * b[2] + a[3] * b[3],
              a[0] * b[4] + a[2] * b[5] + a[4], a[1] * b[4] + a[3] * b[5] + a[5]])
    }
    pub fn translate(mut self, tx: f64, ty: f64) -> Afin { let t = &mut self.0; t[4] += tx * t[0] + ty * t[2]; t[5] += tx * t[1] + ty * t[3]; self }
    pub fn scale(mut self, sx: f64, sy: f64) -> Afin { let t = &mut self.0; t[0] *= sx; t[1] *= sx; t[2] *= sy; t[3] *= sy; self }
    pub fn rotate_rad(self, a: f64) -> Afin { let (c, s) = (jsm::cos(a), jsm::sin(a)); self.mul(&Afin([c, s, -s, c, 0.0, 0.0])) }
    pub fn to_sk(&self) -> Matrix { let t = &self.0; Matrix::new_all(clamp_f(t[0]), clamp_f(t[2]), clamp_f(t[4]), clamp_f(t[1]), clamp_f(t[3]), clamp_f(t[5]), 0.0, 0.0, 1.0) }
}

#[derive(Clone, Copy, Default)]
struct LineB { st: u8, s: (f32, f32), e: (f32, f32) }
#[derive(Clone, Copy, Default)]
struct ArcB { st: u8, x: f32, y: f32, r: f32, a0: f32, sw: f32 }

/// blink::CanvasPath con path_builder_ de Skia.
pub struct CPath { line: LineB, arc: ArcB, pb: PathBuilder }

/// PathBuilder::AddEllipse(p, rx, ry, start, end) sin giro.
pub fn add_ellipse(pb: &mut PathBuilder, px: f32, py: f32, rx: f32, ry: f32, a0: f32, a1: f32) {
    let oval = Rect::from_ltrb(px - rx, py - ry, px + rx, py + ry);
    let k = 180.0f32 / K_PI_F;
    let sd = a0 * k; let sw = (a1 - a0) * k;
    if nearly_eq(sw.abs(), 360.0) {
        let s180 = 180.0f32.copysign(sw);
        pb.arc_to(oval, sd, s180, false); pb.arc_to(oval, sd + s180, s180, false);
    } else { pb.arc_to(oval, sd, sw, false); }
}

fn canonicalize(a0: &mut f32, a1: &mut f32) {
    let mut n = *a0 % K_TWO_PI_F;
    if n < 0.0 { n += K_TWO_PI_F; if n >= K_TWO_PI_F { n -= K_TWO_PI_F; } }
    let d = n - *a0; *a0 = n; *a1 += d;
}
fn adjust_end(a0: f32, a1: f32, anti: bool) -> f32 {
    if !anti && a1 - a0 >= K_TWO_PI_F { a0 + K_TWO_PI_F }
    else if anti && a0 - a1 >= K_TWO_PI_F { a0 - K_TWO_PI_F }
    else if !anti && a0 > a1 { a0 + (K_TWO_PI_F - (a0 - a1) % K_TWO_PI_F) }
    else if anti && a0 < a1 { a0 - (K_TWO_PI_F - (a1 - a0) % K_TWO_PI_F) }
    else { a1 }
}

impl Default for CPath { fn default() -> Self { CPath { line: LineB::default(), arc: ArcB::default(), pb: PathBuilder::new() } } }
impl CPath {
    pub fn is_empty(&self) -> bool { self.line.st == 0 && self.arc.st == 0 && self.pb.is_empty() }
    pub fn is_line(&self) -> bool { self.line.st == 2 }
    pub fn is_arc(&self) -> bool { self.arc.st != 0 }
    pub fn clear(&mut self) { self.line.st = 0; self.arc.st = 0; self.pb.reset(); }
    fn update(&mut self) {
        if !((self.line.st != 0 || self.arc.st != 0) && self.pb.is_empty()) { return; }
        if self.line.st != 0 { self.pb.move_to(self.line.s); if self.line.st == 2 { self.pb.line_to(self.line.e); } }
        else { let a = self.arc; add_ellipse(&mut self.pb, a.x, a.y, a.r, a.r, a.a0, a.a0 + a.sw); if a.st == 2 { self.pb.close(); } }
    }
    fn mutate(&mut self) { self.update(); self.line.st = 0; self.arc.st = 0; }
    pub fn transform(&mut self, m: &Afin) { self.mutate(); self.pb.transform(&m.to_sk()); }
    fn pb_bounds(&self) -> Rect { self.pb.compute_bounds() }
    pub fn bounds(&self) -> Rect {
        if self.line.st != 0 { let (s, e) = (self.line.s, if self.line.st == 2 { self.line.e } else { self.line.s }); return Rect::from_ltrb(s.0.min(e.0), s.1.min(e.1), s.0.max(e.0), s.1.max(e.1)); }
        if self.is_arc() { let a = self.arc; return Rect::from_ltrb(a.x - a.r, a.y - a.r, a.x + a.r, a.y + a.r); }
        self.pb_bounds()
    }
    pub fn close_path(&mut self) {
        if self.is_empty() { return; }
        let pbb = self.pb_bounds();
        let lz = self.is_line() && self.line.s == self.line.e;
        if pbb.height() == 0.0 && pbb.width() == 0.0 && lz {
            let p = self.pb.get_last_pt(); self.clear();
            if let Some(p) = p { self.move_to(p.x as f64, p.y as f64); }
            return;
        }
        if self.is_arc() { if self.arc.st != 2 { self.pb.reset(); self.arc.st = 2; } }
        else { self.mutate(); self.pb.close(); }
    }
    pub fn move_to(&mut self, x: f64, y: f64) {
        let (x, y) = (x as f32, y as f32); if !x.is_finite() || !y.is_finite() { return; }
        if self.is_empty() { self.line.st = 1; self.line.s = (x, y); } else { self.mutate(); self.pb.move_to((x, y)); }
    }
    pub fn line_to(&mut self, x: f64, y: f64) {
        let (x, y) = (x as f32, y as f32); if !x.is_finite() || !y.is_finite() { return; }
        if self.is_empty() { self.line.st = 1; self.line.s = (x, y); }
        if self.line.st == 1 { self.pb.reset(); self.line.st = 2; self.line.e = (x, y); return; }
        self.mutate(); self.pb.line_to((x, y));
    }
    /// arc(); devuelve false si el radio es negativo (la web lanza IndexSizeError).
    pub fn arc(&mut self, x: f64, y: f64, r: f64, a0: f64, a1: f64, anti: bool) -> bool {
        let (x, y, r, mut a0, mut a1) = (x as f32, y as f32, r as f32, a0 as f32, a1 as f32);
        if !x.is_finite() || !y.is_finite() || !r.is_finite() || !a0.is_finite() || !a1.is_finite() { return true; }
        if r < 0.0 { return false; }
        self.mutate();
        if r == 0.0 || a0 == a1 { self.line_to((x + r * cosf(a0)) as f64, (y + r * sinf(a0)) as f64); return true; }
        canonicalize(&mut a0, &mut a1);
        a1 = adjust_end(a0, a1, anti);
        if self.is_empty() && r >= 1.0 { self.arc = ArcB { st: 1, x, y, r, a0, sw: a1 - a0 }; return true; }
        add_ellipse(&mut self.pb, x, y, r, r, a0, a1);
        true
    }
    pub fn sk_path(&mut self, ft: PathFillType) -> Path { self.update(); let mut p = self.pb.snapshot(); p.set_fill_type(ft); p }
}

#[derive(Clone)]
struct Est { t: Afin, fill: Color, stroke: Color, lw: f32, cap: PaintCap, join: PaintJoin }

pub fn hex_color(h: &str) -> Color {
    let b = h.as_bytes(); let v = |i: usize| u8::from_str_radix(std::str::from_utf8(&b[i..i + 2]).unwrap_or("00"), 16).unwrap_or(0);
    if b.len() == 4 { let w = |i: usize| { let c = u8::from_str_radix(std::str::from_utf8(&b[i..i + 1]).unwrap_or("0"), 16).unwrap_or(0); c * 17 }; return Color::from_rgb(w(1), w(2), w(3)); }
    Color::from_rgb(v(1), v(3), v(5))
}

/// Un lienzo 2D por software (getContext('2d', {willReadFrequently: true})).
pub struct Ctx2d { pub surf: Surface, pub w: i32, pub h: i32, st: Vec<Est>, pub path: CPath }
impl Ctx2d {
    pub fn new(w: i32, h: i32) -> Ctx2d {
        let surf = surfaces::raster_n32_premul((w.max(1), h.max(1))).expect("lienzo");
        Ctx2d { surf, w, h, st: vec![Est { t: Afin::ID, fill: Color::BLACK, stroke: Color::BLACK, lw: 1.0, cap: PaintCap::Butt, join: PaintJoin::Miter }], path: CPath::default() }
    }
    fn cur(&mut self) -> &mut Est { self.st.last_mut().unwrap() }
    fn t(&self) -> Afin { self.st.last().unwrap().t }
    pub fn set_fill(&mut self, c: Color) { self.cur().fill = c; }
    pub fn set_stroke(&mut self, c: Color) { self.cur().stroke = c; }
    pub fn set_line_width(&mut self, w: f64) { if !w.is_finite() || w <= 0.0 { return; } self.cur().lw = clamp_f(w); }
    pub fn set_cap(&mut self, c: PaintCap) { self.cur().cap = c; }
    pub fn set_join(&mut self, j: PaintJoin) { self.cur().join = j; }
    fn invertible(&self) -> bool { self.t().invertible() }
    pub fn save(&mut self) { let e = self.st.last().unwrap().clone(); self.st.push(e); self.surf.canvas().save(); }
    pub fn restore(&mut self) {
        if self.st.len() <= 1 { return; }
        let t = self.t(); if t.invertible() && !t.is_ident() { self.path.transform(&t); }
        self.st.pop(); self.surf.canvas().restore();
        let t = self.t(); if t.invertible() && !t.is_ident() { self.path.transform(&t.inverse()); }
    }
    pub fn reset_transform(&mut self) {
        let ctm = self.t(); let inv = ctm.invertible();
        if ctm.is_ident() && inv { return; }
        self.cur().t = Afin::ID; self.surf.canvas().reset_matrix();
        if inv { self.path.transform(&ctm); }
    }
    pub fn transform(&mut self, m11: f64, m12: f64, m21: f64, m22: f64, dx: f64, dy: f64) {
        if ![m11, m12, m21, m22, dx, dy].iter().all(|v| v.is_finite()) { return; }
        let f = [clamp_f(m11), clamp_f(m12), clamp_f(m21), clamp_f(m22), clamp_f(dx), clamp_f(dy)];
        let tr = Afin([f[0] as f64, f[1] as f64, f[2] as f64, f[3] as f64, f[4] as f64, f[5] as f64]);
        let nt = self.t().mul(&tr); if nt == self.t() { return; }
        self.cur().t = nt; self.surf.canvas().concat(&Matrix::new_all(f[0], f[2], f[4], f[1], f[3], f[5], 0.0, 0.0, 1.0));
        if nt.invertible() { self.path.transform(&tr.inverse()); }
    }
    pub fn set_transform(&mut self, a: f64, b: f64, c: f64, d: f64, e: f64, f: f64) { self.reset_transform(); self.transform(a, b, c, d, e, f); }
    pub fn translate(&mut self, tx: f64, ty: f64) {
        if !self.invertible() || !tx.is_finite() || !ty.is_finite() { return; }
        let (fx, fy) = (clamp_f(tx), clamp_f(ty)); let nt = self.t().translate(fx as f64, fy as f64); if nt == self.t() { return; }
        self.cur().t = nt; self.surf.canvas().translate((fx, fy));
        if nt.invertible() { self.path.transform(&Afin::ID.translate((-fx) as f64, (-fy) as f64)); }
    }
    pub fn scale(&mut self, sx: f64, sy: f64) {
        if !sx.is_finite() || !sy.is_finite() { return; }
        let (fx, fy) = (clamp_f(sx), clamp_f(sy)); let nt = self.t().scale(fx as f64, fy as f64); if nt == self.t() { return; }
        self.cur().t = nt; self.surf.canvas().scale((fx, fy));
        if nt.invertible() { self.path.transform(&Afin::ID.scale(1.0 / fx as f64, 1.0 / fy as f64)); }
    }
    pub fn rotate(&mut self, a: f64) {
        if !a.is_finite() { return; }
        let nt = self.t().rotate_rad(a); if nt == self.t() { return; }
        self.cur().t = nt; self.surf.canvas().rotate(clamp_f(a * (180.0 / K_PI_F as f64)), None);
        if nt.invertible() { self.path.transform(&Afin::ID.rotate_rad(-a)); }
    }
    pub fn begin_path(&mut self) { self.path.clear(); }
    pub fn move_to(&mut self, x: f64, y: f64) { self.path.move_to(x, y); }
    pub fn line_to(&mut self, x: f64, y: f64) { self.path.line_to(x, y); }
    pub fn arc(&mut self, x: f64, y: f64, r: f64, a0: f64, a1: f64, anti: bool) -> bool { if !self.invertible() { return true; } self.path.arc(x, y, r, a0, a1, anti) }
    pub fn close_path(&mut self) { self.path.close_path(); }
    fn paint(&self, stroke: bool) -> Paint {
        let e = self.st.last().unwrap(); let mut p = Paint::default(); p.set_anti_alias(true);
        if stroke { p.set_style(PaintStyle::Stroke); p.set_color(e.stroke); p.set_stroke_width(e.lw); p.set_stroke_cap(e.cap); p.set_stroke_join(e.join); p.set_stroke_miter(10.0); }
        else { p.set_style(PaintStyle::Fill); p.set_color(e.fill); }
        p
    }
    fn draw(&mut self, stroke: bool, ft: PathFillType) {
        if self.path.is_empty() { return; }
        let b = self.path.bounds();
        if b.left.is_nan() || b.top.is_nan() || b.width().is_nan() || b.height().is_nan() { return; }
        if stroke && b.width() == 0.0 && b.height() == 0.0 { return; }
        let paint = self.paint(stroke);
        if self.path.is_line() {
            if !stroke { return; }
            let l = self.path.line; self.surf.canvas().draw_line(Point::new(l.s.0, l.s.1), Point::new(l.e.0, l.e.1), &paint); return;
        }
        if self.path.is_arc() {
            let a = self.path.arc;
            let oval = Rect::from_ltrb(a.x - a.r, a.y - a.r, a.x + a.r, a.y + a.r);
            let sd = nz(a.a0 * 180.0 / K_PI_F); let sw = nz(a.sw * 180.0 / K_PI_F);
            let cv = self.surf.canvas();
            if a.st != 2 { cv.draw_arc(oval, sd, sw, false, &paint); }
            else if nearly_eq(sw.abs(), 360.0) { cv.draw_oval(oval, &paint); }
            else { let mut pb = PathBuilder::new(); pb.arc_to(oval, sd, sw, false); pb.close(); cv.draw_path(&pb.detach(), &paint); }
            return;
        }
        let p = self.path.sk_path(ft);
        self.surf.canvas().draw_path(&p, &paint);
    }
    pub fn fill(&mut self, evenodd: bool) { self.draw(false, if evenodd { PathFillType::EvenOdd } else { PathFillType::Winding }); }
    pub fn stroke(&mut self) { self.draw(true, PathFillType::Winding); }
    pub fn fill_rect(&mut self, x: f64, y: f64, w: f64, h: f64) {
        let p = self.paint(false); self.surf.canvas().draw_rect(Rect::from_xywh(x as f32, y as f32, w as f32, h as f32), &p);
    }
    pub fn clear_rect(&mut self, x: f64, y: f64, w: f64, h: f64) {
        let mut p = Paint::default(); p.set_blend_mode(BlendMode::Clear);
        self.surf.canvas().draw_rect(Rect::from_xywh(x as f32, y as f32, w as f32, h as f32), &p);
    }
    /// getImageData(x, y, w, h) sin premultiplicar.
    pub fn image_data(&mut self, x: i32, y: i32, w: usize, h: usize) -> Vec<u8> {
        let info = ImageInfo::new((w as i32, h as i32), ColorType::RGBA8888, AlphaType::Unpremul, None);
        let mut buf = vec![0u8; w * h * 4];
        if w > 0 && h > 0 { let _ = self.surf.read_pixels(&info, &mut buf, w * 4, (x, y)); }
        buf
    }
}
