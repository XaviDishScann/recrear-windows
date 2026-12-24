//! La escena del motor anterior de index.html: buildScene (camino sin limpieza), sceneUp, validateScene, liveEls,
//! elPath/paintScene/paintRec con escena, measureEls y los ajustes (fitCircle, fitEllipse, fitRect, fitArc, fitStroke),
//! con la aritmética de JavaScript y el lienzo de Chrome (lienzo.rs).
use crate::jsm;
use crate::jssort;
use crate::lienzo::{hex_color, Ctx2d};
use crate::teselas::Px;
use crate::trazado::{gblur, Lazo, Nota, Rgb, Ventana};
use skia_safe::{Color, PaintCap, PaintJoin};

const PI: f64 = std::f64::consts::PI;

#[derive(Clone, Copy, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Tipo { Path, Circle, Ring, Ellipse, Rect, Arc, Stroke }
impl Tipo { pub fn nombre(&self) -> &'static str { match self { Tipo::Path => "path", Tipo::Circle => "circle", Tipo::Ring => "ring", Tipo::Ellipse => "ellipse", Tipo::Rect => "rect", Tipo::Arc => "arc", Tipo::Stroke => "stroke" } } }

#[derive(Clone, Copy, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Fit { pub mean: f64, pub max: f64, pub p95: Option<f64> }
#[derive(Clone, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Meas { pub hex: String, pub de: f64, pub px: usize, pub inside: bool }

#[derive(Clone, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Elem {
    pub id: String, pub li: usize, pub z: f64, pub tipo: Tipo, pub fill: String,
    #[serde(deserialize_with="leer_parametros")]
    pub params: Option<Vec<(&'static str, f64)>>,
    pub loops: Option<Vec<Lazo>>, pub loops0: Option<Vec<Lazo>>,
    pub line: Option<Vec<[f64; 2]>>, pub fit: Fit, pub bb: [f64; 4], pub group: Option<String>, pub meas: Option<Meas>,
}
fn leer_parametros<'de,D:serde::Deserializer<'de>>(de:D)->Result<Option<Vec<(&'static str,f64)>>,D::Error>{
    const CLAVES:&[&str]=&["cx","cy","r","rx","ry","rot","w","h","r_in","r_out","a0","a1"];
    let pares=<Option<Vec<(String,f64)>> as serde::Deserialize>::deserialize(de)?;
    pares.map(|v|v.into_iter().map(|(k,x)|CLAVES.iter().copied().find(|&n|n==k).map(|n|(n,x))
        .ok_or_else(||serde::de::Error::custom("Parámetro de forma desconocido."))).collect()).transpose()
}
impl Elem {
    pub fn p(&self, k: &str) -> f64 { self.params.as_ref().and_then(|v| v.iter().find(|q| q.0 == k)).map(|q| q.1).unwrap_or(f64::NAN) }
    fn set(&mut self, k: &'static str, v: f64) { if let Some(ps) = self.params.as_mut() { if let Some(q) = ps.iter_mut().find(|q| q.0 == k) { q.1 = v; } else { ps.push((k, v)); } } }
}
#[derive(Clone, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Restr { pub id: String, pub center: [f64; 2], pub members: Vec<String> }
#[derive(Clone, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Escena {
    pub canvas: (f64, f64), pub window: Ventana, pub background: String, pub palette: Vec<String>,
    pub elements: Vec<Elem>, pub constraints: Vec<Restr>, pub problems: Vec<(String, String)>,
    pub score: Option<(f64, f64, f64)>,
}

pub fn hex(c: &Rgb) -> String {
    let mut s = String::from("#");
    for v in c { let r = jsm::round(*v); let t = if r < 0.0 { format!("-{:x}", (-r) as i64) } else { format!("{:x}", r as i64) }; if t.len() < 2 { s.push('0'); } s.push_str(&t); }
    s.to_uppercase()
}
fn hex_rgb(h: &str) -> Rgb { let b = h.as_bytes(); let v = |i: usize| u8::from_str_radix(std::str::from_utf8(&b[i..i + 2]).unwrap_or("00"), 16).map(|x| x as f64).unwrap_or(f64::NAN); [v(1), v(3), v(5)] }

// ---------- geometría ----------
pub fn poly_area(l: &Lazo) -> f64 { let n = l.len(); let mut a = 0.0; let mut j = n.wrapping_sub(1); for i in 0..n { a += (l[j][0] + l[i][0]) * (l[j][1] - l[i][1]); j = i; } a / 2.0 }
pub fn bb_of<'a, I: IntoIterator<Item = &'a Lazo>>(ls: I) -> [f64; 4] {
    let (mut x0, mut y0, mut x1, mut y1) = (1e18f64, 1e18f64, -1e18f64, -1e18f64);
    for l in ls { for p in l { let (x, y) = (p[0], p[1]); if x < x0 { x0 = x; } if y < y0 { y0 = y; } if x > x1 { x1 = x; } if y > y1 { y1 = y; } } }
    [x0, y0, x1 - x0, y1 - y0]
}
pub fn in_poly(pt: [f64; 2], l: &Lazo) -> bool {
    let n = l.len(); let mut c = false; let mut j = n.wrapping_sub(1);
    for i in 0..n { let (xi, yi, xj, yj) = (l[i][0], l[i][1], l[j][0], l[j][1]); if (yi > pt[1]) != (yj > pt[1]) && pt[0] < (xj - xi) * (pt[1] - yi) / (yj - yi) + xi { c = !c; } j = i; }
    c
}
pub fn dense(l: &Lazo, st: f64) -> Lazo {
    let mut out = vec![]; let n0 = l.len();
    for i in 0..n0 {
        let (a, b) = (l[i], l[(i + 1) % n0]); let d = jsm::hypot2(b[0] - a[0], b[1] - a[1]); let n = jsm::max(1.0, jsm::ceil(d / st));
        let mut k = 0.0; while k < n { out.push([a[0] + (b[0] - a[0]) * k / n, a[1] + (b[1] - a[1]) * k / n]); k += 1.0; }
    }
    out
}
fn solve3(m: [[f64; 3]; 3], v: [f64; 3]) -> Option<[f64; 3]> {
    let mut a = [[m[0][0], m[0][1], m[0][2], v[0]], [m[1][0], m[1][1], m[1][2], v[1]], [m[2][0], m[2][1], m[2][2], v[2]]];
    for c in 0..3 {
        let mut p = c; for r in c + 1..3 { if a[r][c].abs() > a[p][c].abs() { p = r; } }
        a.swap(c, p); if a[c][c].abs() < 1e-12 { return None; }
        for r in 0..3 { if r != c { let f = a[r][c] / a[c][c]; for k in c..4 { a[r][k] -= f * a[c][k]; } } }
    }
    Some([a[0][3] / a[0][0], a[1][3] / a[1][1], a[2][3] / a[2][2]])
}
fn sorted(v: &[f64]) -> Vec<f64> { let mut s = v.to_vec(); jssort::sort_by(&mut s, |p, q| p - q); s }
fn resid(ds: &[f64]) -> Fit {
    let ab: Vec<f64> = ds.iter().map(|v| v.abs()).collect(); let (mut s, mut m) = (0.0, 0.0);
    for &a in &ab { s += a; if a > m { m = a; } }
    let ab = sorted(&ab); let i = (ab.len() as f64 * 0.95).floor() as usize;
    let p = ab.get(i).copied().unwrap_or(0.0); let p = if p.is_nan() { 0.0 } else { p };
    Fit { mean: s / ds.len() as f64, max: m, p95: Some(p) }
}
#[derive(Clone, Copy, Debug)]
pub struct Circ { pub cx: f64, pub cy: f64, pub r: f64, pub f: Fit }
pub fn fit_circle(p: &[[f64; 2]], c0: Option<(f64, f64)>) -> Option<Circ> {
    let (cx, cy) = match c0 { Some(c) => c, None => {
        let (mut sx, mut sy, mut sxx, mut syy, mut sxy, mut sz, mut sxz, mut syz) = (0.0f64, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0); let n = p.len() as f64;
        for q in p { let (x, y) = (q[0], q[1]); let z = x * x + y * y; sx += x; sy += y; sxx += x * x; syy += y * y; sxy += x * y; sz += z; sxz += x * z; syz += y * z; }
        let s = solve3([[sxx, sxy, sx], [sxy, syy, sy], [sx, sy, n]], [-sxz, -syz, -sz])?;
        (-s[0] / 2.0, -s[1] / 2.0)
    } };
    let mut r = 0.0; for q in p { r += jsm::hypot2(q[0] - cx, q[1] - cy); } r /= p.len() as f64;
    let ds: Vec<f64> = p.iter().map(|q| jsm::hypot2(q[0] - cx, q[1] - cy) - r).collect();
    Some(Circ { cx, cy, r, f: resid(&ds) })
}
struct Mom { cx: f64, cy: f64, xx: f64, yy: f64, xy: f64, th: f64 }
fn moments(l: &Lazo) -> Mom {
    let (mut a, mut cx, mut cy, mut xx, mut yy, mut xy) = (0.0f64, 0.0, 0.0, 0.0, 0.0, 0.0); let n = l.len();
    for i in 0..n { let (x0, y0) = (l[i][0], l[i][1]); let (x1, y1) = (l[(i + 1) % n][0], l[(i + 1) % n][1]); let c = x0 * y1 - x1 * y0;
        a += c; cx += (x0 + x1) * c; cy += (y0 + y1) * c; xx += (x0 * x0 + x0 * x1 + x1 * x1) * c; yy += (y0 * y0 + y0 * y1 + y1 * y1) * c; xy += (x0 * y1 + 2.0 * x0 * y0 + 2.0 * x1 * y1 + x1 * y0) * c; }
    a /= 2.0; cx /= 6.0 * a; cy /= 6.0 * a; xx = xx / 12.0 / a - cx * cx; yy = yy / 12.0 / a - cy * cy; xy = xy / 24.0 / a - cx * cy;
    Mom { cx, cy, xx, yy, xy, th: 0.5 * jsm::atan2(2.0 * xy, xx - yy) }
}
#[derive(Clone, Copy, Debug)]
pub struct Elip { pub cx: f64, pub cy: f64, pub rx: f64, pub ry: f64, pub rot: f64, pub f: Fit }
fn pw2(x: f64) -> f64 { jsm::pow(x, 2.0) }
pub fn fit_ellipse(l: &Lazo, p: &[[f64; 2]]) -> Option<Elip> {
    let m = moments(l); let tr = m.xx + m.yy; let dt = jsm::sqrt(jsm::max(0.0, pw2(m.xx - m.yy) / 4.0 + m.xy * m.xy)); let l1 = tr / 2.0 + dt; let l2 = tr / 2.0 - dt;
    if !(l2 > 0.0) { return None; }
    let (rx, ry) = (2.0 * jsm::sqrt(l1), 2.0 * jsm::sqrt(l2)); let (c, s) = (jsm::cos(-m.th), jsm::sin(-m.th));
    let ds: Vec<f64> = p.iter().map(|q| { let (x, y) = (q[0], q[1]); let u = (x - m.cx) * c - (y - m.cy) * s; let v = (x - m.cx) * s + (y - m.cy) * c;
        let f = pw2(u / rx) + pw2(v / ry) - 1.0; let g = 2.0 * jsm::hypot2(u / (rx * rx), v / (ry * ry)); let g = if g == 0.0 || g.is_nan() { 1.0 } else { g }; f / g }).collect();
    Some(Elip { cx: m.cx, cy: m.cy, rx, ry, rot: m.th * 180.0 / PI, f: resid(&ds) })
}
#[derive(Clone, Copy, Debug)]
pub struct Rct { pub cx: f64, pub cy: f64, pub w: f64, pub h: f64, pub rot: f64, pub f: Fit }
pub fn fit_rect(l: &Lazo, p: &[[f64; 2]], th: Option<f64>) -> Option<Rct> {
    let mut m = moments(l); if let Some(t) = th { m.th = t; }
    let (c, s) = (jsm::cos(-m.th), jsm::sin(-m.th));
    let q: Vec<[f64; 2]> = p.iter().map(|q| [(q[0] - m.cx) * c - (q[1] - m.cy) * s, (q[0] - m.cx) * s + (q[1] - m.cy) * c]).collect();
    let (mut u0, mut u1, mut v0, mut v1) = (1e18f64, -1e18f64, 1e18f64, -1e18f64);
    for &[u, v] in &q { u0 = jsm::min(u0, u); u1 = jsm::max(u1, u); v0 = jsm::min(v0, v); v1 = jsm::max(v1, v); }
    let mut sides: [Vec<f64>; 4] = [vec![], vec![], vec![], vec![]];
    for &[u, v] in &q {
        let d = [(u - u0).abs(), (u - u1).abs(), (v - v0).abs(), (v - v1).abs()];
        let mn = jsm::min(jsm::min(jsm::min(d[0], d[1]), d[2]), d[3]);
        let k = d.iter().position(|x| *x == mn)?; // indexOf(NaN) = -1: la web fallaría aquí
        sides[k].push(if k < 2 { u } else { v });
    }
    let mean = |a: &Vec<f64>, f: f64| if a.is_empty() { f } else { let mut t = 0.0; for x in a { t += x; } t / a.len() as f64 };
    u0 = mean(&sides[0], u0); u1 = mean(&sides[1], u1); v0 = mean(&sides[2], v0); v1 = mean(&sides[3], v1);
    let ds: Vec<f64> = q.iter().map(|&[u, v]| { let dx = jsm::max(jsm::max(u0 - u, 0.0), u - u1); let dy = jsm::max(jsm::max(v0 - v, 0.0), v - v1);
        let t = |x: f64| x != 0.0 && !x.is_nan(); if t(dx) || t(dy) { jsm::hypot2(dx, dy) } else { -jsm::min(jsm::min(jsm::min(u - u0, u1 - u), v - v0), v1 - v) } }).collect();
    let (uc, vc, cc, ss) = ((u0 + u1) / 2.0, (v0 + v1) / 2.0, jsm::cos(m.th), jsm::sin(m.th));
    let (mut rot, mut w, mut h) = (m.th * 180.0 / PI, u1 - u0, v1 - v0);
    if rot > 45.0 { rot -= 90.0; std::mem::swap(&mut w, &mut h); } else if rot < -45.0 { rot += 90.0; std::mem::swap(&mut w, &mut h); }
    Some(Rct { cx: m.cx + uc * cc - vc * ss, cy: m.cy + uc * ss + vc * cc, w, h, rot, f: resid(&ds) })
}
fn ang_of(x: f64, y: f64, cx: f64, cy: f64) -> f64 { jsm::atan2(y - cy, x - cx) * 180.0 / PI }
fn in_span(a: f64, a0: f64, a1: f64) -> bool { let mut d = a - a0; while d < 0.0 { d += 360.0; } while d >= 360.0 { d -= 360.0; } d <= a1 - a0 }
#[derive(Clone, Copy, Debug)]
pub struct Arco { pub cx: f64, pub cy: f64, pub r_in: f64, pub r_out: f64, pub a0: f64, pub a1: f64, pub f: Fit }
fn sector_dist(x: f64, y: f64, p: &Arco) -> f64 {
    let d = jsm::hypot2(x - p.cx, y - p.cy); let a = ang_of(x, y, p.cx, p.cy);
    let seg = |ax: f64, ay: f64, bx: f64, by: f64| { let (vx, vy) = (bx - ax, by - ay); let dd = vx * vx + vy * vy; let dd = if dd == 0.0 || dd.is_nan() { 1.0 } else { dd };
        let t = jsm::max(0.0, jsm::min(1.0, ((x - ax) * vx + (y - ay) * vy) / dd)); jsm::hypot2(x - ax - t * vx, y - ay - t * vy) };
    let pp = |r: f64, t: f64| [p.cx + r * jsm::cos(t * PI / 180.0), p.cy + r * jsm::sin(t * PI / 180.0)];
    let mut m = f64::INFINITY;
    for r in [p.r_in, p.r_out] {
        let v = if in_span(a, p.a0, p.a1) { (d - r).abs() } else { let q0 = pp(r, p.a0); let q1 = pp(r, p.a1); jsm::min(jsm::hypot2(x - q0[0], y - q0[1]), jsm::hypot2(x - q1[0], y - q1[1])) };
        m = jsm::min(m, v);
    }
    for t in [p.a0, p.a1] { let a_ = pp(p.r_in, t); let b_ = pp(p.r_out, t); m = jsm::min(m, seg(a_[0], a_[1], b_[0], b_[1])); }
    m
}
pub fn fit_arc(_l: &Lazo, p: &[[f64; 2]], _u: f64) -> Option<Arco> {
    if p.len() < 30 { return None; }
    let c = fit_circle(p, None)?; if !(c.r > 0.0) { return None; }
    let (mut cx, mut cy, mut rin, mut rout) = (c.cx, c.cy, 0.0, 0.0);
    for _ in 0..4 {
        let ds: Vec<f64> = p.iter().map(|q| jsm::hypot2(q[0] - cx, q[1] - cy)).collect(); let srt = sorted(&ds); let n = srt.len() as f64;
        let mid = (srt[(n * 0.1).floor() as usize] + srt[(n * 0.9).floor() as usize]) / 2.0;
        let i_: Vec<[f64; 2]> = p.iter().zip(&ds).filter(|(_, d)| **d < mid).map(|(q, _)| *q).collect();
        let o_: Vec<[f64; 2]> = p.iter().zip(&ds).filter(|(_, d)| **d >= mid).map(|(q, _)| *q).collect();
        if i_.len() < 8 || o_.len() < 8 { return None; }
        let ci = fit_circle(&i_, None)?; let co = fit_circle(&o_, None)?;
        let (wi, wo) = (i_.len() as f64, o_.len() as f64); cx = (ci.cx * wi + co.cx * wo) / (wi + wo); cy = (ci.cy * wi + co.cy * wo) / (wi + wo);
        rin = fit_circle(&i_, Some((cx, cy)))?.r; rout = fit_circle(&o_, Some((cx, cy)))?.r;
    }
    if !(rout > rin && rin > 0.0) || rout - rin > 0.8 * rout { return None; }
    let an = sorted(&p.iter().map(|q| (ang_of(q[0], q[1], cx, cy) + 360.0) % 360.0).collect::<Vec<_>>());
    let (mut gap, mut gi) = (0.0, 0usize);
    for i in 0..an.len() { let g = if i > 0 { an[i] - an[i - 1] } else { an[0] + 360.0 - an[an.len() - 1] }; if g > gap { gap = g; gi = i; } }
    if gap < 8.0 { return None; }
    let (mut a0, mut a1) = (an[gi], an[gi] + 360.0 - gap); if a0 > 180.0 { a0 -= 360.0; a1 -= 360.0; }
    let mut ar = Arco { cx, cy, r_in: rin, r_out: rout, a0, a1, f: Fit::default() };
    let ds: Vec<f64> = p.iter().map(|q| sector_dist(q[0], q[1], &ar)).collect(); ar.f = resid(&ds);
    Some(ar)
}
fn dp_open(l: Vec<[f64; 2]>, eps: f64) -> Vec<[f64; 2]> {
    if l.len() < 3 { return l; }
    let mut keep = vec![0u8; l.len()]; let mut st = vec![(0usize, l.len() - 1)]; let e2 = eps * eps; keep[0] = 1; let n1 = l.len() - 1; keep[n1] = 1;
    while let Some((i, j)) = st.pop() {
        if j <= i + 1 { continue; }
        let ([x1, y1], [x2, y2]) = (l[i], l[j]); let (dx, dy) = (x2 - x1, y2 - y1); let dd = dx * dx + dy * dy; let (mut bi, mut bd) = (usize::MAX, e2);
        for k in i + 1..j { let [x, y] = l[k]; let c = dx * (y - y1) - dy * (x - x1); let d = if dd < 1e-12 { pw2(x - x1) + pw2(y - y1) } else { c * c / dd }; if d > bd { bd = d; bi = k; } }
        if bi != usize::MAX { keep[bi] = 1; st.push((i, bi)); st.push((bi, j)); }
    }
    l.into_iter().enumerate().filter(|(i, _)| keep[*i] == 1).map(|(_, q)| q).collect()
}
fn loop_len(l: &Lazo) -> f64 { let n = l.len(); let mut t = 0.0; for i in 0..n { t += jsm::hypot2(l[(i + 1) % n][0] - l[i][0], l[(i + 1) % n][1] - l[i][1]); } t }
pub struct Trazo { pub line: Vec<[f64; 2]>, pub w: f64, pub xor: f64, pub f: Fit }
pub fn fit_stroke(loops: &[Lazo], u: f64, a0: f64) -> Option<Trazo> {
    let [bx, by, bw, bh] = bb_of(loops.iter()); let mut per = 0.0; for l in loops { per += loop_len(l); } let wd = 2.0 * a0 / per * 2.0;
    if !(wd > 0.0) || per / 2.0 < 6.0 * wd { return None; }
    let k = jsm::min(8.0 / wd, 3000.0 / jsm::max(bw, bh)); let pad = 3.0;
    let ww = jsm::ceil(bw * k) + 2.0 * pad; let hh = jsm::ceil(bh * k) + 2.0 * pad; if ww * hh > 9e6 { return None; }
    let (wu, hu) = (ww as usize, hh as usize); let (wi, hi) = (ww as i32, hh as i32);
    let mut g = Ctx2d::new(wi, hi); g.set_fill(Color::BLACK); g.begin_path();
    for l in loops { g.move_to((l[0][0] - bx) * k + pad, (l[0][1] - by) * k + pad); for q in l { g.line_to((q[0] - bx) * k + pad, (q[1] - by) * k + pad); } g.close_path(); }
    g.fill(true);
    let id = g.image_data(0, 0, wu, hu); let n = wu * hu; let mut m = vec![0u8; n]; let mut area = 0usize;
    for i in 0..n { if id[i * 4 + 3] >= 128 { m[i] = 1; area += 1; } }
    let mut sk = m.clone(); let w = wu;
    let mut ch = true; let mut it = 0;
    while ch && it < 200 {
        ch = false;
        for st in [0, 1] {
            let mut del = vec![];
            for y in 1..hu.saturating_sub(1) { for x in 1..wu.saturating_sub(1) {
                let i = y * w + x; if sk[i] == 0 { continue; }
                let nb = [sk[i - w], sk[i - w + 1], sk[i + 1], sk[i + w + 1], sk[i + w], sk[i + w - 1], sk[i - 1], sk[i - w - 1]];
                let b: u32 = nb.iter().map(|v| *v as u32).sum(); if b < 2 || b > 6 { continue; }
                let mut a = 0; for j in 0..8 { if nb[j] == 0 && nb[(j + 1) % 8] != 0 { a += 1; } } if a != 1 { continue; }
                let c = if st == 0 { (nb[0] * nb[2] * nb[4]) != 0 || (nb[2] * nb[4] * nb[6]) != 0 } else { (nb[0] * nb[2] * nb[6]) != 0 || (nb[0] * nb[4] * nb[6]) != 0 };
                if c { continue; } del.push(i);
            } }
            if !del.is_empty() { ch = true; for i in del { sk[i] = 0; } }
        }
        it += 1;
    }
    let pts: Vec<usize> = (0..n).filter(|&i| sk[i] != 0).collect(); if pts.len() < 6 { return None; }
    let wi_ = w as isize;
    let bfs = |s: usize| -> (usize, Vec<i64>) {
        let mut dist = vec![-1i64; n]; let mut prev = vec![-1i64; n]; let mut q = vec![s]; dist[s] = 0; let mut far = s; let mut h = 0;
        while h < q.len() { let i = q[h]; h += 1; if dist[i] > dist[far] { far = i; }
            for o in [-wi_ - 1, -wi_, -wi_ + 1, -1, 1, wi_ - 1, wi_, wi_ + 1] { let j = i as isize + o; if j < 0 || j as usize >= n { continue; } let j = j as usize; if sk[j] != 0 && dist[j] < 0 { dist[j] = dist[i] + 1; prev[j] = i as i64; q.push(j); } } }
        (far, prev)
    };
    let e1 = bfs(pts[0]).0; let (far, prev) = bfs(e1);
    let mut path: Vec<[f64; 2]> = vec![]; let mut i = far as i64; while i >= 0 { let iu = i as usize; path.push([(iu % w) as f64, ((iu - iu % w) / w) as f64]); i = prev[iu]; }
    if (path.len() as f64) < 0.6 * pts.len() as f64 { return None; }
    let pl = path.len();
    let sm: Vec<[f64; 2]> = (0..pl).map(|i| { let (mut sx, mut sy, mut c) = (0.0, 0.0, 0.0); let lo = if i >= 4 { i - 4 } else { 0 }; let hi_ = (pl - 1).min(i + 4); for j in lo..=hi_ { sx += path[j][0]; sy += path[j][1]; c += 1.0; } [sx / c, sy / c] }).collect();
    let mut line = dp_open(sm.iter().map(|&[x, y]| [(x - pad + 0.5) / k + bx, (y - pad + 0.5) / k + by]).collect(), 0.25 * u);
    let ll = |line: &Vec<[f64; 2]>| { let mut t = 0.0; for i in 1..line.len() { t += jsm::hypot2(line[i][0] - line[i - 1][0], line[i][1] - line[i - 1][1]); } t };
    let len = ll(&line);
    let w0 = area as f64 / (k * k) / (len + 1e-9);
    let ext = |a: [f64; 2], b: [f64; 2]| { let d = jsm::hypot2(a[0] - b[0], a[1] - b[1]); let d = if d == 0.0 || d.is_nan() { 1.0 } else { d }; [a[0] + (a[0] - b[0]) / d * w0 / 2.0, a[1] + (a[1] - b[1]) / d * w0 / 2.0] };
    if line.len() >= 2 { let n_ = line.len(); line[0] = ext(line[0], line[1]); line[n_ - 1] = ext(line[n_ - 1], line[n_ - 2]); }
    let len = ll(&line); let wv = a0 / len;
    g.clear_rect(0.0, 0.0, ww, hh); g.set_stroke(Color::BLACK); g.set_line_width(wv * k); g.set_cap(PaintCap::Butt); g.set_join(PaintJoin::Round); g.begin_path();
    for (i, &[x, y]) in line.iter().enumerate() { if i > 0 { g.line_to((x - bx) * k + pad, (y - by) * k + pad); } else { g.move_to((x - bx) * k + pad, (y - by) * k + pad); } }
    g.stroke();
    let id2 = g.image_data(0, 0, wu, hu); let mut xo = 0usize; for i in 0..n { if (id2[i * 4 + 3] >= 128) != (m[i] != 0) { xo += 1; } }
    let p: Vec<[f64; 2]> = loops.iter().flat_map(|l| dense(l, 0.75 * u)).collect();
    let seg_d = |x: f64, y: f64| { let mut b = f64::INFINITY; for i in 1..line.len() { let ([ax, ay], [cx2, cy2]) = (line[i - 1], line[i]); let (vx, vy) = (cx2 - ax, cy2 - ay); let dd = vx * vx + vy * vy; let dd = if dd == 0.0 || dd.is_nan() { 1.0 } else { dd };
        let t = jsm::max(0.0, jsm::min(1.0, ((x - ax) * vx + (y - ay) * vy) / dd)); b = jsm::min(b, jsm::hypot2(x - ax - t * vx, y - ay - t * vy)); } b };
    let ds: Vec<f64> = p.iter().map(|q| seg_d(q[0], q[1]) - wv / 2.0).collect();
    Some(Trazo { xor: xo as f64 / jsm::max(1.0, area as f64), f: resid(&ds), line, w: wv })
}

pub fn el_box(e: &Elem) -> [f64; 4] {
    match e.tipo {
        Tipo::Circle => { let (cx, cy, r) = (e.p("cx"), e.p("cy"), e.p("r")); [cx - r, cy - r, 2.0 * r, 2.0 * r] }
        Tipo::Ring => { let (cx, cy, r) = (e.p("cx"), e.p("cy"), e.p("r_out")); [cx - r, cy - r, 2.0 * r, 2.0 * r] }
        Tipo::Ellipse | Tipo::Rect => {
            let t = e.p("rot") * PI / 180.0; let (c, s) = (jsm::cos(t).abs(), jsm::sin(t).abs()); let rc = e.tipo == Tipo::Rect;
            let (a, b) = if rc { (e.p("w") / 2.0, e.p("h") / 2.0) } else { (e.p("rx"), e.p("ry")) };
            let hw = if rc { a * c + b * s } else { jsm::sqrt(pw2(a * c) + pw2(b * s)) }; let hh = if rc { a * s + b * c } else { jsm::sqrt(pw2(a * s) + pw2(b * c)) };
            [e.p("cx") - hw, e.p("cy") - hh, 2.0 * hw, 2.0 * hh]
        }
        Tipo::Arc => { let mut pp = vec![]; let (a0, a1, cx, cy) = (e.p("a0"), e.p("a1"), e.p("cx"), e.p("cy"));
            for i in 0..=64 { let t = (a0 + (a1 - a0) * i as f64 / 64.0) * PI / 180.0; for r in [e.p("r_in"), e.p("r_out")] { pp.push([cx + r * jsm::cos(t), cy + r * jsm::sin(t)]); } }
            bb_of([&pp]) }
        Tipo::Stroke => { let [x, y, w, h] = bb_of([e.line.as_ref().unwrap()]); let d = e.p("w") / 2.0; [x - d, y - d, w + 2.0 * d, h + 2.0 * d] }
        Tipo::Path => match &e.loops { Some(ls) => bb_of(ls.iter()), None => bb_of([&vec![[0.0, 0.0]]]) },
    }
}

pub fn validate(sc: &Escena) -> Vec<(String, String)> {
    let mut bad = vec![]; let diag = jsm::hypot2(sc.canvas.0, sc.canvas.1);
    let is_hex = |s: &str| s.len() == 7 && s.as_bytes()[0] == b'#' && s.as_bytes()[1..].iter().all(|c| c.is_ascii_hexdigit());
    if !is_hex(&sc.background) { bad.push(("-".into(), "fondo sin color HEX".into())); }
    for e in &sc.elements {
        let mut why: Vec<String> = vec![]; let fin = |v: f64| v.is_finite();
        if !is_hex(&e.fill) { why.push("color no HEX".into()); }
        if let Some(ps) = &e.params { for (k, v) in ps { if !fin(*v) { why.push(format!("{k} no es un número")); } } }
        let p = |k: &str| e.p(k);
        match e.tipo {
            Tipo::Circle => if !(p("r") > 0.0 && p("r") < diag) { why.push("radio imposible".into()); },
            Tipo::Ring => if !(p("r_in") > 0.0 && p("r_out") > p("r_in") && p("r_out") < diag) { why.push("anillo imposible".into()); },
            Tipo::Ellipse => if !(p("rx") > 0.0 && p("ry") > 0.0 && jsm::max(p("rx"), p("ry")) < diag) { why.push("elipse imposible".into()); },
            Tipo::Rect => if !(p("w") > 0.0 && p("h") > 0.0 && jsm::max(p("w"), p("h")) < 2.0 * diag) { why.push("rectángulo imposible".into()); },
            Tipo::Arc => if !(p("r_in") > 0.0 && p("r_out") > p("r_in") && p("r_out") < diag && p("a1") > p("a0") && p("a1") - p("a0") < 360.0) { why.push("arco imposible".into()); },
            Tipo::Stroke => if !(p("w") > 0.0 && p("w") < diag) || e.line.as_ref().map_or(true, |l| l.len() < 2 || l.iter().any(|q| !fin(q[0]) || !fin(q[1]))) { why.push("trazo roto".into()); },
            Tipo::Path => if e.loops.as_ref().map_or(true, |ls| ls.is_empty() || ls.iter().any(|l| l.len() < 3 || l.iter().any(|q| !fin(q[0]) || !fin(q[1])))) { why.push("contorno roto".into()); },
        }
        if !why.is_empty() { let mut u: Vec<String> = vec![]; for w in why { if !u.contains(&w) { u.push(w); } } bad.push((e.id.clone(), u.join(", "))); }
    }
    bad
}
pub fn live_els(sc: &Escena) -> Vec<usize> {
    let bad: std::collections::HashSet<&str> = sc.problems.iter().map(|b| b.0.as_str()).collect();
    let mut v: Vec<usize> = (0..sc.elements.len()).filter(|&i| !bad.contains(sc.elements[i].id.as_str())).collect();
    jssort::sort_by(&mut v, |&a, &b| { let d = sc.elements[a].z - sc.elements[b].z; if d != 0.0 && !d.is_nan() { d } else { a as f64 - b as f64 } });
    v
}

/// elPath(g, e)
pub fn el_path(g: &mut Ctx2d, e: &Elem) {
    g.begin_path();
    let p = |k: &str| e.p(k);
    match e.tipo {
        Tipo::Circle => { g.arc(p("cx"), p("cy"), p("r"), 0.0, PI * 2.0, false); }
        Tipo::Ring => { g.arc(p("cx"), p("cy"), p("r_out"), 0.0, PI * 2.0, false); g.move_to(p("cx") + p("r_in"), p("cy")); g.arc(p("cx"), p("cy"), p("r_in"), 0.0, PI * 2.0, false); }
        Tipo::Ellipse => { g.save(); g.translate(p("cx"), p("cy")); g.rotate(p("rot") * PI / 180.0); g.scale(p("rx"), p("ry")); g.arc(0.0, 0.0, 1.0, 0.0, PI * 2.0, false); g.restore(); }
        Tipo::Rect => { let t = p("rot") * PI / 180.0; let (c, s) = (jsm::cos(t), jsm::sin(t)); let (hw, hh) = (p("w") / 2.0, p("h") / 2.0);
            for (i, (u, v)) in [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)].into_iter().enumerate() { let (x, y) = (p("cx") + u * c - v * s, p("cy") + u * s + v * c); if i > 0 { g.line_to(x, y) } else { g.move_to(x, y) } }
            g.close_path(); }
        Tipo::Arc => { g.arc(p("cx"), p("cy"), p("r_out"), p("a0") * PI / 180.0, p("a1") * PI / 180.0, false); g.arc(p("cx"), p("cy"), p("r_in"), p("a1") * PI / 180.0, p("a0") * PI / 180.0, true); g.close_path(); }
        Tipo::Stroke => { for (i, q) in e.line.as_ref().unwrap().iter().enumerate() { if i > 0 { g.line_to(q[0], q[1]) } else { g.move_to(q[0], q[1]) } } }
        Tipo::Path => { for l in e.loops.as_ref().unwrap() { g.move_to(l[0][0], l[0][1]); for q in &l[1..] { g.line_to(q[0], q[1]); } g.close_path(); } }
    }
}
pub fn paint_scene(sc: &Escena, g: &mut Ctx2d, kx: f64, ky: f64, ox: f64, oy: f64) {
    for i in live_els(sc) {
        let e = &sc.elements[i];
        g.set_transform(kx, 0.0, 0.0, ky, -ox * kx, -oy * ky);
        el_path(g, e);
        if e.tipo == Tipo::Stroke { g.set_line_width(e.p("w")); g.set_cap(PaintCap::Butt); g.set_join(PaintJoin::Round); g.set_stroke(hex_color(&e.fill)); g.stroke(); }
        else { g.set_fill(hex_color(&e.fill)); g.fill(true); }
    }
    g.set_transform(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
}
/// paintRec(rec, can) con escena: RGBA sin premultiplicar.
pub fn paint_rec_scene(sc: &Escena, w: usize, h: usize) -> Vec<u8> {
    let mut g = Ctx2d::new(w as i32, h as i32); let win = sc.window;
    let (kx, ky) = (w as f64 / win.w, h as f64 / win.h);
    g.set_transform(1.0, 0.0, 0.0, 1.0, 0.0, 0.0); g.set_fill(hex_color(&sc.background)); g.fill_rect(0.0, 0.0, w as f64, h as f64);
    paint_scene(sc, &mut g, kx, ky, win.x, win.y);
    g.image_data(0, 0, w, h)
}
pub fn rec_score(sc: &Escena, r: &Px, sg: f64) -> Nota {
    let px = gblur(&paint_rec_scene(sc, r.w, r.h), r.w, r.h, sg); let n = r.w * r.h; let mut miss = vec![0u8; n]; let mut ok = 0usize;
    for i in 0..n { let j = i * 4; let d = (0..3).map(|c| (px[j + c] as i32 - r.d[j + c] as i32).abs()).max().unwrap(); if d <= 1 { ok += 1; } else { miss[i] = 1; } }
    Nota { p: ok as f64 / n as f64 * 100.0, miss }
}

// ---------- color ----------
fn lin(c: f64) -> f64 { let c = c / 255.0; if c <= 0.04045 { c / 12.92 } else { jsm::pow((c + 0.055) / 1.055, 2.4) } }
pub fn oklab(c: [f64; 3]) -> [f64; 3] {
    let (r, g, b) = (lin(c[0]), lin(c[1]), lin(c[2]));
    let l = jsm::cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b); let m = jsm::cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b); let s = jsm::cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
    [100.0 * (0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s), 100.0 * (1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s), 100.0 * (0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s)]
}
pub fn okrgb(c: [f64; 3]) -> [f64; 3] {
    let (l0, a, b) = (c[0] / 100.0, c[1] / 100.0, c[2] / 100.0);
    let l = jsm::pow(l0 + 0.3963377774 * a + 0.2158037573 * b, 3.0); let m = jsm::pow(l0 - 0.1055613458 * a - 0.0638541728 * b, 3.0); let s = jsm::pow(l0 - 0.0894841775 * a - 1.2914855480 * b, 3.0);
    let f = |v: f64| { let v = jsm::max(0.0, jsm::min(1.0, v)); 255.0 * (if v <= 0.0031308 { 12.92 * v } else { 1.055 * jsm::pow(v, 1.0 / 2.4) - 0.055 }) };
    [jsm::round(f(4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s)), jsm::round(f(-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s)), jsm::round(f(-0.0041960863 * l - 0.7034186168 * m + 1.7076147010 * s))]
}
pub fn lab(c: [f64; 3]) -> [f64; 3] {
    let (r, g, b) = (lin(c[0]), lin(c[1]), lin(c[2]));
    let t = |v: f64| if v > 0.008856 { jsm::cbrt(v) } else { 7.787 * v + 16.0 / 116.0 };
    let x = t((r * 0.4124 + g * 0.3576 + b * 0.1805) / 0.95047); let y = t(r * 0.2126 + g * 0.7152 + b * 0.0722); let z = t((r * 0.0193 + g * 0.1192 + b * 0.9505) / 1.08883);
    [116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z)]
}
pub fn de2000(p: [f64; 3], q: [f64; 3]) -> f64 {
    let [l1, a1, b1] = lab(p); let [l2, a2, b2] = lab(q); let rad = PI / 180.0; let p7 = |x: f64| jsm::pow(x, 7.0); let k7 = jsm::pow(25.0, 7.0);
    let cm = (jsm::hypot2(a1, b1) + jsm::hypot2(a2, b2)) / 2.0; let g = 0.5 * (1.0 - jsm::sqrt(p7(cm) / (p7(cm) + k7)));
    let (a1p, a2p) = (a1 * (1.0 + g), a2 * (1.0 + g)); let (c1, c2) = (jsm::hypot2(a1p, b1), jsm::hypot2(a2p, b2));
    let tr = |x: f64| x != 0.0 && !x.is_nan();
    let hh = |x: f64, y: f64| { if !tr(x) && !tr(y) { return 0.0; } let v = jsm::atan2(y, x) / rad; if v < 0.0 { v + 360.0 } else { v } }; let (h1, h2) = (hh(a1p, b1), hh(a2p, b2));
    let mut dh = 0.0; if tr(c1 * c2) { dh = h2 - h1; if dh > 180.0 { dh -= 360.0; } else if dh < -180.0 { dh += 360.0; } }
    let (dl, dc) = (l2 - l1, c2 - c1); let dhh = 2.0 * jsm::sqrt(c1 * c2) * jsm::sin(dh * rad / 2.0); let (lm, cp) = ((l1 + l2) / 2.0, (c1 + c2) / 2.0);
    let mut hm = h1 + h2; if tr(c1 * c2) { hm = if (h1 - h2).abs() > 180.0 { (h1 + h2 + (if h1 + h2 < 360.0 { 360.0 } else { -360.0 })) / 2.0 } else { (h1 + h2) / 2.0 }; }
    let t = 1.0 - 0.17 * jsm::cos((hm - 30.0) * rad) + 0.24 * jsm::cos(2.0 * hm * rad) + 0.32 * jsm::cos((3.0 * hm + 6.0) * rad) - 0.2 * jsm::cos((4.0 * hm - 63.0) * rad);
    let dt = 30.0 * jsm::exp(-pw2((hm - 275.0) / 25.0)); let rc = 2.0 * jsm::sqrt(p7(cp) / (p7(cp) + k7));
    let sl = 1.0 + 0.015 * pw2(lm - 50.0) / jsm::sqrt(20.0 + pw2(lm - 50.0)); let sc = 1.0 + 0.045 * cp; let sh = 1.0 + 0.015 * cp * t; let rt = -jsm::sin(2.0 * dt * rad) * rc;
    jsm::sqrt(pw2(dl / sl) + pw2(dc / sc) + pw2(dhh / sh) + rt * (dc / sc) * (dhh / sh))
}

pub fn measure_els(sc: &mut Escena, r: &Px, kr: f64) {
    let live: Vec<usize> = live_els(sc).into_iter().take(600).collect();
    let mut g = Ctx2d::new(r.w as i32, r.h as i32); let (wx, wy) = (sc.window.x, sc.window.y);
    for i in live {
        let e = &sc.elements[i]; let [bx, by, bw, bh] = e.bb;
        let x0 = jsm::max(0.0, jsm::floor((bx - wx) * kr) - 2.0); let y0 = jsm::max(0.0, jsm::floor((by - wy) * kr) - 2.0);
        let x1 = jsm::min(r.w as f64, jsm::ceil((bx + bw - wx) * kr) + 2.0); let y1 = jsm::min(r.h as f64, jsm::ceil((by + bh - wy) * kr) + 2.0);
        let (w, h) = (x1 - x0, y1 - y0);
        if w < 3.0 || h < 3.0 { continue; }
        g.set_transform(1.0, 0.0, 0.0, 1.0, 0.0, 0.0); g.clear_rect(0.0, 0.0, w + 2.0, h + 2.0);
        g.set_transform(kr, 0.0, 0.0, kr, -(wx * kr + x0), -(wy * kr + y0)); el_path(&mut g, e); g.set_fill(Color::BLACK); g.fill(true); g.set_transform(1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        let (wu, hu) = (w as usize, h as usize); let m = g.image_data(0, 0, wu, hu);
        let (x0u, y0u) = (x0 as usize, y0 as usize);
        let mut acc = [0.0f64; 3]; let mut n = 0usize; let mut use_er = false;
        for er in [jsm::max(1.0, jsm::round(2.0 * kr)) as usize, 0] {
            if n >= 4 { break; } acc = [0.0; 3]; n = 0; use_er = er > 0;
            if hu < 2 * er || wu < 2 * er { continue; }
            for y in er..hu - er { for x in er..wu - er {
                let a = |yy: usize, xx: usize| m[(yy * wu + xx) * 4 + 3];
                if a(y, x) < 250 || a(y, x - er) < 250 || a(y, x + er) < 250 || a(y - er, x) < 250 || a(y + er, x) < 250 { continue; }
                let j = ((y0u + y) * r.w + x0u + x) * 4; let o = oklab([r.d[j] as f64, r.d[j + 1] as f64, r.d[j + 2] as f64]); acc[0] += o[0]; acc[1] += o[1]; acc[2] += o[2]; n += 1;
            } }
        }
        if n >= 4 {
            let c = okrgb([acc[0] / n as f64, acc[1] / n as f64, acc[2] / n as f64]);
            let de = jsm::round(de2000(lab(c), lab(hex_rgb(&e.fill))) * 10.0) / 10.0;
            let ms = Meas { hex: hex(&c), de, px: n, inside: use_er };
            sc.elements[i].meas = Some(ms);
        }
    }
}

// ---------- buildScene (sin limpieza, sin capas de etiquetas) ----------
pub fn build_scene(layers: &[Vec<Lazo>], pal: &[Rgb], win: Ventana, canvas: (f64, f64), u: f64) -> Escena {
    let tol_a = 0.15 * u + 0.02; let tol_m = 0.6 * u + 0.1;
    let mut els: Vec<Elem> = vec![]; let mut z = 0.0;
    for (li, ls) in layers.iter().enumerate() {
        if li == 0 || ls.is_empty() { continue; }
        struct Info<'a> { l: &'a Lazo, a: f64, bb: [f64; 4], depth: i64, el: usize }
        let mut info: Vec<Info> = ls.iter().map(|l| Info { l, a: poly_area(l), bb: bb_of([l]), depth: 0, el: 0 }).filter(|o| o.a.abs() > 1e-6).collect();
        let mut ord: Vec<usize> = (0..info.len()).collect(); jssort::sort_by(&mut ord, |&p, &q| info[q].a.abs() - info[p].a.abs());
        let mut sorted_info: Vec<Info> = vec![]; let mut tmp: Vec<Option<Info>> = info.drain(..).map(Some).collect(); for i in ord { sorted_info.push(tmp[i].take().unwrap()); }
        let mut info = sorted_info;
        for k in 0..info.len() {
            let mut par: Option<usize> = None;
            for j in (0..k).rev() { let (o, p) = (&info[k], &info[j]); let [x, y, w, h] = p.bb;
                if o.bb[0] >= x - 1e-6 && o.bb[1] >= y - 1e-6 && o.bb[0] + o.bb[2] <= x + w + 1e-6 && o.bb[1] + o.bb[3] <= y + h + 1e-6 && in_poly(o.l[0], p.l) { par = Some(j); break; } }
            info[k].depth = par.map_or(0, |j| info[j].depth + 1);
            if info[k].depth % 2 == 0 {
                els.push(Elem { id: String::new(), li, z, tipo: Tipo::Path, fill: String::new(), params: None, loops: Some(vec![info[k].l.clone()]), loops0: None, line: None, fit: Fit::default(), bb: [0.0; 4], group: None, meas: None });
                z += 1.0; info[k].el = els.len() - 1;
            } else { let e = info[par.unwrap()].el; info[k].el = e; els[e].loops.as_mut().unwrap().push(info[k].l.clone()); }
        }
    }
    for (n, e) in els.iter_mut().enumerate() {
        e.id = format!("e{}", n + 1); e.fill = hex(&pal[e.li]); e.tipo = Tipo::Path;
        let loops = e.loops.as_ref().unwrap(); let outer = loops[0].clone(); let p = dense(&outer, 0.75 * u); let ob = bb_of([&outer]); let size = jsm::max(ob[2], ob[3]);
        e.fit = Fit { mean: 0.0, max: 0.0, p95: None };
        if size < 4.0 * u || p.len() < 12 { continue; }
        let (ta, tm) = (tol_a, tol_m);
        let ok = |f: &Fit| f.mean <= ta && f.max <= tm;
        let nl = loops.len();
        if nl == 1 {
            let c = fit_circle(&p, None);
            if let Some(c) = c { if ok(&c.f) { e.tipo = Tipo::Circle; e.params = Some(vec![("cx", c.cx), ("cy", c.cy), ("r", c.r)]); e.fit = Fit { mean: c.f.mean, max: c.f.max, p95: None }; continue; } }
            let el = fit_ellipse(&outer, &p); let rc = fit_rect(&outer, &p, None);
            let ok_e = el.map_or(false, |el| ok(&el.f) && (el.rx - el.ry).abs() > 0.5 * u); let ok_r = rc.map_or(false, |r| ok(&r.f));
            if ok_e && !(ok_r && rc.unwrap().f.mean <= el.unwrap().f.mean) { let el = el.unwrap(); e.tipo = Tipo::Ellipse; e.params = Some(vec![("cx", el.cx), ("cy", el.cy), ("rx", el.rx), ("ry", el.ry), ("rot", el.rot)]); e.fit = Fit { mean: el.f.mean, max: el.f.max, p95: None }; continue; }
            if ok_r { let r = rc.unwrap(); e.tipo = Tipo::Rect; e.params = Some(vec![("cx", r.cx), ("cy", r.cy), ("w", r.w), ("h", r.h), ("rot", r.rot)]); e.fit = Fit { mean: r.f.mean, max: r.f.max, p95: None }; continue; }
            let ar = fit_arc(&outer, &p, u);
            if let Some(ar) = ar { if ok(&ar.f) && ar.a1 - ar.a0 < 352.0 { e.tipo = Tipo::Arc; e.params = Some(vec![("cx", ar.cx), ("cy", ar.cy), ("r_in", ar.r_in), ("r_out", ar.r_out), ("a0", ar.a0), ("a1", ar.a1)]); e.fit = ar.f; continue; } }
            let st = fit_stroke(loops, u, poly_area(&outer).abs());
            if let Some(st) = st { if st.xor <= 0.14 && st.f.mean <= jsm::max(ta, 0.12 * st.w) && st.f.p95.unwrap() <= jsm::max(tm, 0.35 * st.w) {
                e.tipo = Tipo::Stroke; e.line = Some(st.line); e.params = Some(vec![("w", st.w)]); e.fit = st.f; continue; } }
        } else if nl == 2 {
            let pi = dense(&loops[1], 0.75 * u); let a = fit_circle(&p, None); let b = fit_circle(&pi, None);
            if let (Some(a), Some(b)) = (a, b) { if ok(&a.f) && ok(&b.f) && jsm::hypot2(a.cx - b.cx, a.cy - b.cy) <= 1.2 * u {
                let (wa, wb) = (a.r, b.r); let cx = (a.cx * wa + b.cx * wb) / (wa + wb); let cy = (a.cy * wa + b.cy * wb) / (wa + wb);
                let a2 = fit_circle(&p, Some((cx, cy))); let b2 = fit_circle(&pi, Some((cx, cy)));
                if let (Some(a2), Some(b2)) = (a2, b2) { if ok(&a2.f) && ok(&b2.f) {
                    e.tipo = Tipo::Ring; e.params = Some(vec![("cx", cx), ("cy", cy), ("r_out", a2.r), ("r_in", b2.r)]); e.fit = Fit { mean: jsm::max(a2.f.mean, b2.f.mean), max: jsm::max(a2.f.max, b2.f.max), p95: None }; continue; } }
            } }
        }
        e.fit = Fit { mean: 0.05 * u, max: 0.15 * u, p95: None };
    }
    // centros comunes
    let round: Vec<usize> = (0..els.len()).filter(|&i| matches!(els[i].tipo, Tipo::Circle | Tipo::Ring | Tipo::Arc)).collect();
    let mut cons: Vec<Restr> = vec![]; let mut used = vec![false; els.len()];
    for &ei in &round {
        if used[ei] { continue; }
        let g: Vec<usize> = round.iter().copied().filter(|&f| !used[f] && jsm::hypot2(els[f].p("cx") - els[ei].p("cx"), els[f].p("cy") - els[ei].p("cy")) <= 1.5 * u).collect();
        if g.len() < 2 { continue; }
        if !g.iter().any(|&f| els[f].tipo != Tipo::Arc) { continue; }
        let (mut sw, mut cx, mut cy) = (0.0, 0.0, 0.0);
        for &f in &g { let e = &els[f]; let w = match e.tipo { Tipo::Ring => e.p("r_out") + e.p("r_in"), Tipo::Arc => (e.p("r_out") + e.p("r_in")) * (e.p("a1") - e.p("a0")) / 720.0, _ => e.p("r") }; sw += w; cx += e.p("cx") * w; cy += e.p("cy") * w; }
        cx /= sw; cy /= sw;
        let fits: Vec<Vec<Option<Circ>>> = g.iter().map(|&f| { let e = &els[f]; let ls = e.loops.as_ref().unwrap();
            match e.tipo {
                Tipo::Arc => { let pp = dense(&ls[0], 0.75 * u); let mid = (e.p("r_in") + e.p("r_out")) / 2.0;
                    let sel = |inner: bool| -> Vec<[f64; 2]> { pp.iter().copied().filter(|q| { let d = jsm::hypot2(q[0] - cx, q[1] - cy); (if inner { d < mid } else { d >= mid }) && in_span(ang_of(q[0], q[1], cx, cy), e.p("a0") + 2.0, e.p("a1") - 2.0) }).collect() };
                    let (i_, o_) = (sel(true), sel(false)); if i_.len() < 8 || o_.len() < 8 { vec![None] } else { vec![fit_circle(&o_, Some((cx, cy))), fit_circle(&i_, Some((cx, cy)))] } }
                Tipo::Ring => vec![fit_circle(&dense(&ls[0], 0.75 * u), Some((cx, cy))), fit_circle(&dense(&ls[1], 0.75 * u), Some((cx, cy)))],
                _ => vec![fit_circle(&dense(&ls[0], 0.75 * u), Some((cx, cy)))],
            } }).collect();
        if fits.iter().any(|fs| fs.iter().any(|q| match q { None => true, Some(q) => q.f.max > tol_m * 1.25 || q.f.mean > tol_a * 1.25 })) { continue; }
        let gid = format!("g{}", cons.len() + 1);
        for (k, &f) in g.iter().enumerate() {
            used[f] = true; let e = &mut els[f]; e.set("cx", cx); e.set("cy", cy);
            let fs: Vec<Circ> = fits[k].iter().map(|q| q.unwrap()).collect();
            if matches!(e.tipo, Tipo::Ring | Tipo::Arc) { e.set("r_out", fs[0].r); e.set("r_in", fs[1].r); } else { e.set("r", fs[0].r); }
            e.group = Some(gid.clone());
            let mut mm = f64::NEG_INFINITY; let mut mx = f64::NEG_INFINITY; for q in &fs { mm = jsm::max(mm, q.f.mean); mx = jsm::max(mx, q.f.max); }
            e.fit = Fit { mean: mm, max: mx, p95: None };
        }
        cons.push(Restr { id: gid, center: [cx, cy], members: g.iter().map(|&f| els[f].id.clone()).collect() });
    }
    for e in els.iter_mut() { if e.tipo != Tipo::Path { e.loops0 = e.loops.take(); } e.bb = el_box(e); }
    let mut sc = Escena { canvas, window: win, background: hex(&pal[0]), palette: pal.iter().map(hex).collect(), elements: els, constraints: cons, problems: vec![], score: None };
    sc.problems = validate(&sc);
    sc
}

/// sceneUp(rec, ref, sg, u) sin limpieza. Devuelve la nota final.
pub fn scene_up(sc: &mut Escena, r: &Px, sg: f64, u: f64, kr: f64, sigma: f64) -> Nota {
    let mut nota = rec_score(sc, r, sg);
    let fitted: Vec<usize> = (0..sc.elements.len()).filter(|&i| sc.elements[i].loops0.is_some()).collect();
    if !fitted.is_empty() {
        let keep: Vec<Elem> = fitted.iter().map(|&i| sc.elements[i].clone()).collect();
        for &i in &fitted { let e = &mut sc.elements[i]; e.loops = e.loops0.clone(); e.tipo = Tipo::Path; e.params = None; e.group = None; e.line = None; e.fit = Fit { mean: 0.05 * u, max: 0.15 * u, p95: None }; e.bb = el_box(e); }
        let n2 = rec_score(sc, r, sg);
        if nota.p >= n2.p - 0.05 {
            for (k, &i) in fitted.iter().enumerate() { let e = &mut sc.elements[i]; let q = &keep[k]; e.tipo = q.tipo; e.params = q.params.clone(); e.group = q.group.clone(); e.fit = q.fit; e.bb = q.bb; e.line = q.line.clone(); e.loops = None; }
        } else {
            nota = n2;
            let ids: std::collections::HashSet<String> = sc.elements.iter().filter(|e| matches!(e.tipo, Tipo::Ring | Tipo::Circle)).map(|e| e.id.clone()).collect();
            sc.constraints.retain(|c| c.members.iter().all(|m| ids.contains(m)));
        }
        sc.problems = validate(sc);
    }
    // piezas ocultas exactamente bajo otra de una tinta posterior
    {
        let els = &sc.elements; let tl = 0.6 * u + 0.1;
        let near = |p: &Elem, q: &Elem| p.params.as_ref().unwrap().iter().all(|(k, v)| (v - q.p(k)).abs() <= if *k == "rot" { 0.5 } else { tl });
        let area = |e: &Elem| { let mut s = 0.0; for l in e.loops.as_ref().unwrap() { s += poly_area(l); } s.abs() };
        let same = |e: &Elem, q: &Elem| e.tipo == q.tipo && (if e.params.is_some() { near(e, q) } else { (0..4).all(|i| (e.bb[i] - q.bb[i]).abs() <= tl) && (area(e) - area(q)).abs() <= 0.01 * e.bb[2] * e.bb[3] });
        let rk = |v: f64| jsm::num_str(v);
        let key = |t: Tipo, x: f64, y: f64| format!("{}|{}|{}", t.nombre(), rk(x), rk(y));
        let mut idx: std::collections::HashMap<String, Vec<usize>> = std::collections::HashMap::new();
        for (i, q) in els.iter().enumerate() { idx.entry(key(q.tipo, jsm::round(q.bb[0]), jsm::round(q.bb[1]))).or_default().push(i); }
        let mut hid = vec![false; els.len()]; let mut any = false;
        for (i, e) in els.iter().enumerate() {
            let (x, y) = (jsm::round(e.bb[0]), jsm::round(e.bb[1]));
            'b: for dx in -1..=1 { for dy in -1..=1 { if let Some(a) = idx.get(&key(e.tipo, x + dx as f64, y + dy as f64)) { for &j in a { let q = &els[j];
                if j != i && q.z > e.z && q.fill != e.fill && same(e, q) { hid[i] = true; any = true; break 'b; } } } } }
        }
        if any {
            let old = std::mem::take(&mut sc.elements); let (kept, _): (Vec<(usize, Elem)>, Vec<(usize, Elem)>) = old.clone().into_iter().enumerate().partition(|(i, _)| !hid[*i]);
            sc.elements = kept.into_iter().map(|(_, e)| e).collect();
            let n3 = rec_score(sc, r, sg);
            if n3.p >= nota.p - 0.02 {
                nota = n3; let ids: std::collections::HashSet<String> = sc.elements.iter().map(|e| e.id.clone()).collect();
                sc.constraints = sc.constraints.iter().map(|c| Restr { members: c.members.iter().filter(|m| ids.contains(*m)).cloned().collect(), ..c.clone() }).filter(|c| c.members.len() > 1).collect();
                sc.problems = validate(sc);
            } else { sc.elements = old; }
        }
    }
    measure_els(sc, r, kr);
    sc.score = Some((jsm::round(nota.p * 100.0) / 100.0, 0.0, jsm::round(sigma * 100.0) / 100.0));
    nota
}

/// El resumen que compara con Chrome (lote_escena.js hace el mismo texto).
pub fn resumen(sc: &Escena, p: f64) -> String {
    let n = jsm::num_str; let mut s = String::new();
    for e in &sc.elements {
        s += &format!("E {} {} {} {}", e.id, n(e.z), e.tipo.nombre(), e.fill);
        s += " P "; s += &match &e.params { Some(ps) => ps.iter().map(|(k, v)| format!("{k}={}", n(*v))).collect::<Vec<_>>().join(","), None => "-".into() };
        s += " L "; s += &match &e.line { Some(l) => l.iter().map(|q| format!("{},{}", n(q[0]), n(q[1]))).collect::<Vec<_>>().join(";"), None => "-".into() };
        s += " O "; let ls = e.loops.as_ref().or(e.loops0.as_ref()); s += &match ls { Some(ls) => ls.iter().map(|l| format!("{}:{},{}", l.len(), n(l[0][0]), n(l[0][1]))).collect::<Vec<_>>().join(";"), None => "-".into() };
        s += &format!(" F {},{},{}", n(e.fit.mean), n(e.fit.max), e.fit.p95.map_or("-".into(), n));
        s += &format!(" B {}", e.bb.iter().map(|v| n(*v)).collect::<Vec<_>>().join(","));
        s += &format!(" G {}", e.group.clone().unwrap_or("-".into()));
        s += &format!(" M {}\n", match &e.meas { Some(m) => format!("{},{},{},{}", m.hex, n(m.de), m.px, m.inside), None => "-".into() });
    }
    for c in &sc.constraints { s += &format!("C {} {},{} {}\n", c.id, n(c.center[0]), n(c.center[1]), c.members.join(",")); }
    for b in &sc.problems { s += &format!("X {}:{}\n", b.0, b.1); }
    let sco = sc.score.unwrap_or((f64::NAN, 0.0, 0.0));
    s += &format!("S {} {} {}\n", n(p), n(sco.0), n(sco.2));
    s
}

// ---------- exportes: sceneJSON y sceneSVG ----------
use crate::escena::{texto, J};
fn r3(v: f64) -> f64 { jsm::round(v * 1000.0) / 1000.0 }
fn n2(v: f64) -> String { jsm::num_str(jsm::round(v * 100.0) / 100.0) }

/// sceneJSON(sc) para una escena del motor anterior (formas, sin textos ni QR).
pub fn scene_json(sc: &Escena) -> String {
    let s = |x: &str| J::S(x.to_string());
    let pts = |l: &[[f64; 2]]| J::A(l.iter().flat_map(|q| [J::N(r3(q[0])), J::N(r3(q[1]))]).collect());
    let el = |e: &Elem| {
        let mut o: Vec<(&'static str, J)> = vec![("id", s(&e.id)), ("z", J::N(e.z)), ("layer", J::Null), ("group", e.group.as_ref().map_or(J::Null, |g| s(g))),
            ("type", s(e.tipo.nombre())), ("fill", s(&e.fill)), ("alpha", J::N(1.0)), ("ink", J::S(format!("c{}", e.li)))];
        if let Some(ps) = &e.params { o.push(("params", J::O(ps.iter().map(|(k, v)| (*k, J::N(r3(*v)))).collect()))); }
        if let Some(ls) = &e.loops { o.push(("loops", J::A(ls.iter().map(|l| pts(l)).collect()))); }
        if let Some(l) = &e.line { o.push(("line", pts(l))); }
        o.push(("box", J::A(e.bb.iter().map(|v| J::N(r3(*v))).collect())));
        if let Some(m) = &e.meas { let mut mo = vec![("hex", s(&m.hex)), ("dE", J::N(m.de)), ("px", J::N(m.px as f64))]; if m.inside { mo.push(("inside", J::B(true))); } o.push(("measured", J::O(mo))); }
        o.push(("fit_px", J::O(vec![("mean", J::N(r3(e.fit.mean))), ("max", J::N(r3(e.fit.max)))])));
        J::O(o)
    };
    let w = sc.window;
    let (mp, tol, bl) = sc.score.unwrap_or((f64::NAN, 0.0, 0.0));
    let doc = J::O(vec![
        ("format", s("recrear-diseno/escena")), ("version", J::N(1.0)), ("units", s("px")), ("origin", s("top-left")), ("angles", s("degrees-clockwise")),
        ("canvas", J::O(vec![("w", J::N(sc.canvas.0)), ("h", J::N(sc.canvas.1))])),
        ("window", J::O(vec![("x", J::N(r3(w.x))), ("y", J::N(r3(w.y))), ("w", J::N(r3(w.w))), ("h", J::N(r3(w.h)))])),
        ("background", s(&sc.background)),
        ("palette", J::A(sc.palette.iter().enumerate().map(|(i, h)| J::O(vec![("id", J::S(format!("c{i}"))), ("hex", s(h)), ("role", s(if i > 0 { "ink" } else { "paper" }))])).collect())),
        ("layers", J::A(vec![J::O(vec![("id", J::Null), ("name", s("Recreación"))])])),
        ("node_format", s("paths[].nodes: x, y, entrada x, entrada y, salida x, salida y por nodo")),
        ("constraints", J::A(sc.constraints.iter().map(|c| J::O(vec![("type", s("concentric")), ("id", s(&c.id)), ("center", J::A(vec![J::N(r3(c.center[0])), J::N(r3(c.center[1]))])), ("members", J::A(c.members.iter().map(|m| s(m)).collect()))])).collect())),
        ("elements", J::A(live_els(sc).into_iter().map(|i| el(&sc.elements[i])).collect())),
        ("score", if sc.score.is_some() { J::O(vec![("match_pct", J::N(mp)), ("tolerance", J::N(tol)), ("blur_px", J::N(bl))]) } else { J::Null }),
        ("problems", J::A(sc.problems.iter().map(|(i, w)| J::O(vec![("id", s(i)), ("why", s(w))])).collect())),
    ]);
    texto(&doc)
}

pub fn el_svg(e: &Elem) -> String {
    let p = |k: &str| e.p(k); let n = n2; let f = format!("fill=\"{}\"", e.fill);
    let s = match e.tipo {
        Tipo::Circle => format!("<circle cx=\"{}\" cy=\"{}\" r=\"{}\" {f}/>", n(p("cx")), n(p("cy")), n(p("r"))),
        Tipo::Ring => { let (cx, cy, ro, ri) = (p("cx"), p("cy"), p("r_out"), p("r_in"));
            format!("<path fill-rule=\"evenodd\" {f} d=\"M{} {}a{} {} 0 1 0 {} 0a{} {} 0 1 0 {} 0ZM{} {}a{} {} 0 1 0 {} 0a{} {} 0 1 0 {} 0Z\"/>",
                n(cx - ro), n(cy), n(ro), n(ro), n(2.0 * ro), n(ro), n(ro), n(-2.0 * ro), n(cx - ri), n(cy), n(ri), n(ri), n(2.0 * ri), n(ri), n(ri), n(-2.0 * ri)) }
        Tipo::Ellipse => { let rot = p("rot"); let tr = if rot != 0.0 && !rot.is_nan() { format!(" transform=\"rotate({} {} {})\"", n(rot), n(p("cx")), n(p("cy"))) } else { String::new() };
            format!("<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\"{tr} {f}/>", n(p("cx")), n(p("cy")), n(p("rx")), n(p("ry"))) }
        Tipo::Rect => { let rot = p("rot"); let tr = if rot != 0.0 && !rot.is_nan() { format!(" transform=\"rotate({} {} {})\"", n(rot), n(p("cx")), n(p("cy"))) } else { String::new() };
            format!("<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"{tr} {f}/>", n(p("cx") - p("w") / 2.0), n(p("cy") - p("h") / 2.0), n(p("w")), n(p("h"))) }
        Tipo::Arc => { let q = |r: f64, t: f64| (n(p("cx") + r * jsm::cos(t * PI / 180.0)), n(p("cy") + r * jsm::sin(t * PI / 180.0)));
            let lg = if p("a1") - p("a0") > 180.0 { 1 } else { 0 }; let (a, b, c, d) = (q(p("r_out"), p("a0")), q(p("r_out"), p("a1")), q(p("r_in"), p("a1")), q(p("r_in"), p("a0")));
            format!("<path {f} d=\"M{} {}A{} {} 0 {lg} 1 {} {}L{} {}A{} {} 0 {lg} 0 {} {}Z\"/>", a.0, a.1, n(p("r_out")), n(p("r_out")), b.0, b.1, c.0, c.1, n(p("r_in")), n(p("r_in")), d.0, d.1) }
        Tipo::Stroke => format!("<path fill=\"none\" stroke=\"{}\" stroke-width=\"{}\" stroke-linecap=\"butt\" stroke-linejoin=\"round\" d=\"M{}\"/>", e.fill, n(p("w")),
            e.line.as_ref().unwrap().iter().map(|q| format!("{} {}", n(q[0]), n(q[1]))).collect::<Vec<_>>().join(" ")),
        Tipo::Path => format!("<path fill-rule=\"evenodd\" {f} d=\"{}\"/>", e.loops.as_ref().unwrap().iter().map(|l| format!("M{}Z", l.iter().map(|q| format!("{} {}", n(q[0]), n(q[1]))).collect::<Vec<_>>().join(" "))).collect::<String>()),
    };
    // s.replace(/^<(\w+)/, '<$1 id="…"')
    let k = s[1..].find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).map_or(s.len(), |k| k + 1);
    format!("{} id=\"{}\"{}", &s[..k], e.id, &s[k..])
}
/// sceneSVG(sc, full)
pub fn scene_svg(sc: &Escena, full: bool) -> String {
    let w = sc.window; let (w0, h0) = if full { sc.canvas } else { (w.w, w.h) };
    let vb = if full { format!("0 0 {} {}", jsm::num_str(sc.canvas.0), jsm::num_str(sc.canvas.1)) } else { format!("{} {} {} {}", n2(w.x), n2(w.y), n2(w.w), n2(w.h)) };
    let els: Vec<String> = live_els(sc).into_iter().map(|i| el_svg(&sc.elements[i])).collect();
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"{vb}\">\n<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\"/>\n{}\n</svg>\n",
        n2(w0), n2(h0), n2(w.x), n2(w.y), n2(w.w), n2(w.h), sc.background, els.join("\n"))
}

/// tidyScene para las piezas de contorno: quita puntos repetidos y los que caen en la recta entre sus vecinos.
pub fn tidy(sc: &Escena) -> Escena {
    let mut out = sc.clone(); let h = jsm::hypot2;
    let on_line = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| { let l = h(c[0] - a[0], c[1] - a[1]); if l < 1e-9 { return false; }
        let d = ((c[0] - a[0]) * (b[1] - a[1]) - (c[1] - a[1]) * (b[0] - a[0])).abs() / l; let t = ((b[0] - a[0]) * (c[0] - a[0]) + (b[1] - a[1]) * (c[1] - a[1])) / (l * l); d < 0.01 && t > 0.0 && t < 1.0 };
    for e in out.elements.iter_mut() {
        if let Some(ls) = e.loops.as_mut() {
            let nuevos: Vec<Lazo> = ls.iter().map(|l| {
                let mut o: Lazo = vec![];
                for q in l { if let Some(z) = o.last() { if h(q[0] - z[0], q[1] - z[1]) < 0.01 { continue; } } o.push(*q); }
                if o.len() > 3 { let (a, z) = (o[0], o[o.len() - 1]); if h(a[0] - z[0], a[1] - z[1]) < 0.01 { o.pop(); } }
                let mut i = o.len() as isize - 1;
                while i >= 0 && o.len() > 3 { let m = o.len(); let iu = i as usize; if on_line(o[(iu + m - 1) % m], o[iu], o[(iu + 1) % m]) { o.remove(iu); } i -= 1; }
                o
            }).filter(|l| l.len() > 2).collect();
            *ls = nuevos;
        }
    }
    out
}

/// recreateExact entero (el motor anterior por omisión): trazado, escena, puntos y si parece una foto.
pub struct RecAnt { pub sc: Escena, pub p: f64, pub pts: usize, pub photo: bool, pub sigma: f64 }
pub fn recrear(an: &mut crate::anterior::Anterior) -> RecAnt {
    let win = Ventana { x: 0.0, y: 0.0, w: an.w, h: an.h };
    let e = an.recrear_exacto(win);
    let mut sc = build_scene(&e.layers, &e.pal, win, (an.w, an.h), 1.0);
    let nota = scene_up(&mut sc, &e.r, e.sf, 1.0, e.kr, e.sf / e.kr);
    let pts = e.layers.iter().map(|ls| ls.iter().map(|l| l.len()).sum::<usize>()).sum();
    let edge = nota.miss.iter().filter(|v| **v != 0).count();
    let photo = edge as f64 / nota.miss.len() as f64 > 0.05 && e.pal.len() >= 20;
    RecAnt { sc, p: nota.p, pts, photo, sigma: e.sf / e.kr }
}
