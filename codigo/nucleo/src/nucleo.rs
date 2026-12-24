//! Port literal de workers/nucleo.js (modo «fiel»), operación por operación, para dar el mismo resultado bit a bit
//! que V8. Reglas: mismo orden de operaciones en coma flotante, Float32Array → f32 al guardar, orden de inserción
//! de Map/Set conservado, Array.prototype.sort de V8 (jssort) donde el comparador puede no ser coherente.
#![allow(clippy::too_many_arguments, clippy::needless_range_loop)]
use crate::jsm::{self, abs, floor, ceil, max, min, pow, round, sqrt};
use std::collections::HashMap;

pub type Lab3 = [f64; 3];
pub type Planes = [Vec<f32>; 3];
#[inline] fn sq(x: f64) -> f64 { x * x }  // x ** 2 en V8 = x * x

// ---------- color ----------
pub struct Tables { lin: [f32; 256] }
thread_local! { static LIN: [f32; 256] = { let mut t = [0f32; 256]; for i in 0..256 { let v = i as f64 / 255.0; t[i] = (if v <= 0.04045 { v / 12.92 } else { pow((v + 0.055) / 1.055, 2.4) }) as f32; } t }; }
pub fn lin_table() -> [f32; 256] { LIN.with(|t| *t) }

/// oklab(r, g, b) con índices de Float32Array: un índice que no es entero 0..255 da undefined → NaN
pub fn oklab_t(lin: &[f32; 256], r: f64, g: f64, b: f64) -> Lab3 {
    let at = |v: f64| -> f64 { if v >= 0.0 && v <= 255.0 && v.fract() == 0.0 { lin[v as usize] as f64 } else { f64::NAN } };
    let (rr, gg, bb) = (at(r), at(g), at(b));
    let l = jsm::cbrt(0.4122214708 * rr + 0.5363325363 * gg + 0.0514459929 * bb);
    let m = jsm::cbrt(0.2119034982 * rr + 0.6806995451 * gg + 0.1073969566 * bb);
    let s = jsm::cbrt(0.0883024619 * rr + 0.2817188376 * gg + 0.6299787005 * bb);
    [100.0 * (0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s), 100.0 * (1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s), 100.0 * (0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s)]
}
pub fn oklab(r: f64, g: f64, b: f64) -> Lab3 { LIN.with(|t| oklab_t(t, r, g, b)) }

pub fn to_srgb(l0: f64, a0: f64, b0: f64) -> Lab3 {
    let ll = l0 / 100.0; let a = a0 / 100.0; let b = b0 / 100.0;
    let l = pow(ll + 0.3963377774 * a + 0.2158037573 * b, 3.0); let m = pow(ll - 0.1055613458 * a - 0.0638541728 * b, 3.0); let s = pow(ll - 0.0894841775 * a - 1.2914855480 * b, 3.0);
    let f = |v: f64| { let v = max(0.0, min(1.0, v)); 255.0 * (if v <= 0.0031308 { 12.92 * v } else { 1.055 * pow(v, 1.0 / 2.4) - 0.055 }) };
    [f(4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s), f(-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s), f(-0.0041960863 * l - 0.7034186168 * m + 1.7076147010 * s)]
}
#[inline] pub fn to_srgb3(c: &Lab3) -> Lab3 { to_srgb(c[0], c[1], c[2]) }

pub fn hex(c: &Lab3) -> String {
    let mut s = String::from("#");
    for &v in c { let v = max(0.0, min(255.0, round(v))) as i64; s.push_str(&format!("{:02x}", v)); }
    s
}

pub fn srgbf2lab(r: f64, g: f64, b: f64) -> Lab3 {
    let f = |v: f64| { let v = max(0.0, min(255.0, v)) / 255.0; if v <= 0.04045 { v / 12.92 } else { pow((v + 0.055) / 1.055, 2.4) } };
    let (rr, gg, bb) = (f(r), f(g), f(b));
    let x = (0.4124564 * rr + 0.3575761 * gg + 0.1804375 * bb) / 0.95047; let y = 0.2126729 * rr + 0.7151522 * gg + 0.0721750 * bb; let z = (0.0193339 * rr + 0.1191920 * gg + 0.9503041 * bb) / 1.08883;
    let t = |v: f64| if v > 216.0 / 24389.0 { jsm::cbrt(v) } else { (24389.0 / 27.0 * v + 16.0) / 116.0 };
    let (fx, fy, fz) = (t(x), t(y), t(z));
    [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
}
#[inline] pub fn ok_to_lab(c: &Lab3) -> Lab3 { let s = to_srgb(c[0], c[1], c[2]); srgbf2lab(s[0], s[1], s[2]) }

pub fn de2000(l1: &Lab3, l2: &Lab3) -> f64 {
    let (ll1, a1, b1) = (l1[0], l1[1], l1[2]); let (ll2, a2, b2) = (l2[0], l2[1], l2[2]); let rad = std::f64::consts::PI / 180.0;
    let c1 = jsm::hypot2(a1, b1); let c2 = jsm::hypot2(a2, b2); let cm = (c1 + c2) / 2.0;
    let p25 = pow(25.0, 7.0);
    let g = 0.5 * (1.0 - sqrt(pow(cm, 7.0) / (pow(cm, 7.0) + p25)));
    let a1p = (1.0 + g) * a1; let a2p = (1.0 + g) * a2; let c1p = jsm::hypot2(a1p, b1); let c2p = jsm::hypot2(a2p, b2);
    let h = |a: f64, b: f64| { if a == 0.0 && b == 0.0 { return 0.0; } let v = jsm::atan2(b, a) / rad; if v < 0.0 { v + 360.0 } else { v } };
    let h1p = h(a1p, b1); let h2p = h(a2p, b2); let dlp = ll2 - ll1; let dcp = c2p - c1p;
    let mut dhp = 0.0; if c1p * c2p != 0.0 { dhp = h2p - h1p; if dhp > 180.0 { dhp -= 360.0; } else if dhp < -180.0 { dhp += 360.0; } }
    let dhh = 2.0 * sqrt(c1p * c2p) * jsm::sin(dhp * rad / 2.0); let lpm = (ll1 + ll2) / 2.0; let cpm = (c1p + c2p) / 2.0;
    let mut hpm = h1p + h2p;
    if c1p * c2p != 0.0 { if abs(h1p - h2p) > 180.0 { hpm = if h1p + h2p < 360.0 { (h1p + h2p + 360.0) / 2.0 } else { (h1p + h2p - 360.0) / 2.0 }; } else { hpm = (h1p + h2p) / 2.0; } }
    let t = 1.0 - 0.17 * jsm::cos((hpm - 30.0) * rad) + 0.24 * jsm::cos(2.0 * hpm * rad) + 0.32 * jsm::cos((3.0 * hpm + 6.0) * rad) - 0.20 * jsm::cos((4.0 * hpm - 63.0) * rad);
    let dth = 30.0 * jsm::exp(-sq((hpm - 275.0) / 25.0)); let rc = 2.0 * sqrt(pow(cpm, 7.0) / (pow(cpm, 7.0) + p25));
    let sl = 1.0 + 0.015 * sq(lpm - 50.0) / sqrt(20.0 + sq(lpm - 50.0)); let sc = 1.0 + 0.045 * cpm; let sh = 1.0 + 0.015 * cpm * t; let rt = -jsm::sin(2.0 * dth * rad) * rc;
    sqrt(sq(dlp / sl) + sq(dcp / sc) + sq(dhh / sh) + rt * (dcp / sc) * (dhh / sh))
}

#[inline] fn cmpf(a: f64, b: f64) -> std::cmp::Ordering { a.partial_cmp(&b).unwrap_or(std::cmp::Ordering::Equal) }

// ---------- 1. ruido ----------
pub fn noise_of(c: &Planes, w: usize, h: usize) -> f64 {
    let n = w * h; let step = (n / 400000).max(1);
    let mut rng: Vec<f64> = Vec::new(); let mut res: Vec<[f64; 3]> = Vec::new();
    let mut i = w + 1;
    while (i as isize) < n as isize - w as isize - 1 {
        let x = i % w;
        if x != 0 && x != w - 1 {
            let (mut mn, mut mx) = (1e9f64, -1e9f64); let mut s = [0f64; 3];
            for dy in [-(w as isize), 0, w as isize] { for dx in -1isize..=1 { let j = (i as isize + dy + dx) as usize; let v = c[0][j] as f64; if v < mn { mn = v; } if v > mx { mx = v; } for cc in 0..3 { s[cc] += c[cc][j] as f64; } } }
            rng.push(mx - mn); res.push([c[0][i] as f64 - s[0] / 9.0, c[1][i] as f64 - s[1] / 9.0, c[2][i] as f64 - s[2] / 9.0]);
        }
        i += step;
    }
    if rng.is_empty() { return 0.0; }
    let mut ord: Vec<usize> = (0..rng.len()).collect(); ord.sort_by(|&p, &q| cmpf(rng[p], rng[q]));
    let nf = (50usize.max((ord.len() as f64 * 0.4).floor() as usize)).min(ord.len()); let flat = &ord[..nf];
    let mut sig2 = 0.0;
    for cc in 0..3 {
        let mut v: Vec<f64> = flat.iter().map(|&i| abs(res[i][cc])).collect(); v.sort_by(|a, b| cmpf(*a, *b));
        let mad = v[v.len() >> 1];
        sig2 += sq(1.4826 * mad / sqrt(1.0 - 1.0 / 9.0));
    }
    sqrt(sig2)
}

pub fn noise_near(c: &Planes, w: usize, h: usize) -> f64 {
    let n = w * h; let mut g = vec![0u8; n];
    for y in 1..h.saturating_sub(1) { for x in 1..w - 1 { let i = y * w + x; let mut mx = 0f64;
        for j in [i - 1, i + 1, i - w, i + w] { let d = abs(c[0][j] as f64 - c[0][i] as f64) + abs(c[1][j] as f64 - c[1][i] as f64) + abs(c[2][j] as f64 - c[2][i] as f64); if d > mx { mx = d; } }
        g[i] = if mx > 20.0 { 1 } else { 0 }; } }
    let mut d = vec![9u8; n]; for i in 0..n { if g[i] != 0 { d[i] = 0; } }
    for r in 1..=3u8 { for y in 1..h.saturating_sub(1) { for x in 1..w - 1 { let i = y * w + x; if d[i] < 9 { continue; }
        for j in [i - 1, i + 1, i - w, i + w, i - w - 1, i - w + 1, i + w - 1, i + w + 1] { if d[j] == r - 1 { d[i] = r; break; } } } } }
    let mut res: [Vec<f64>; 3] = [vec![], vec![], vec![]]; let step = (n / 600000).max(1);
    let mut i = w + 1;
    while (i as isize) < n as isize - w as isize - 1 {
        if !(d[i] < 2 || d[i] > 3) {
            for cc in 0..3 { let mut m = 0f64; for j in [i - w - 1, i - w, i - w + 1, i - 1, i, i + 1, i + w - 1, i + w, i + w + 1] { m += c[cc][j] as f64; } res[cc].push(abs(c[cc][i] as f64 - m / 9.0)); }
        }
        i += step;
    }
    if res[0].len() < 200 { return 0.0; }
    let mut s2 = 0.0; for r in res.iter_mut() { r.sort_by(|a, b| cmpf(*a, *b)); s2 += sq(1.4826 * r[r.len() >> 1] / sqrt(1.0 - 1.0 / 9.0)); }
    sqrt(s2)
}

// ---------- 2. suavizado bilateral ----------
pub fn bilateral(c: &Planes, w: usize, h: usize, sr: f64) -> Planes {
    let rr = 2isize; let ss = 1.2f64; let mut out: Planes = [vec![0f32; w * h], vec![0f32; w * h], vec![0f32; w * h]];
    let mut ws: Vec<(isize, isize, f64)> = vec![];
    for dy in -rr..=rr { for dx in -rr..=rr { ws.push((dx, dy, jsm::exp(-((dx * dx + dy * dy) as f64) / (2.0 * ss * ss)))); } }
    let k = -1.0 / (2.0 * sr * sr);
    for y in 0..h { for x in 0..w {
        let i = y * w + x; let (l0, a0, b0) = (c[0][i] as f64, c[1][i] as f64, c[2][i] as f64); let (mut t, mut s0, mut s1, mut s2) = (0f64, 0f64, 0f64, 0f64);
        for &(dx, dy, g) in &ws { let xx = x as isize + dx; let yy = y as isize + dy; if xx < 0 || yy < 0 || xx >= w as isize || yy >= h as isize { continue; }
            let j = yy as usize * w + xx as usize; let (c0, c1, c2) = (c[0][j] as f64, c[1][j] as f64, c[2][j] as f64); let d0 = c0 - l0; let d1 = c1 - a0; let d2 = c2 - b0;
            let wt = g * jsm::exp((d0 * d0 + d1 * d1 + d2 * d2) * k); t += wt; s0 += wt * c0; s1 += wt * c1; s2 += wt * c2; }
        out[0][i] = (s0 / t) as f32; out[1][i] = (s1 / t) as f32; out[2][i] = (s2 / t) as f32;
    } }
    out
}

pub fn mix3(c: &Lab3, a: &Lab3, b: &Lab3, cc: &Lab3) -> Option<(f64, f64, f64, Lab3)> {
    let u = [a[0] - cc[0], a[1] - cc[1], a[2] - cc[2]]; let v = [b[0] - cc[0], b[1] - cc[1], b[2] - cc[2]]; let r = [c[0] - cc[0], c[1] - cc[1], c[2] - cc[2]];
    let uu = u[0] * u[0] + u[1] * u[1] + u[2] * u[2]; let vv = v[0] * v[0] + v[1] * v[1] + v[2] * v[2]; let uv = u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
    let ur = u[0] * r[0] + u[1] * r[1] + u[2] * r[2]; let vr = v[0] * r[0] + v[1] * r[1] + v[2] * r[2]; let det = uu * vv - uv * uv;
    if abs(det) < 1e-6 { return None; }
    let aa = (ur * vv - vr * uv) / det; let bb = (vr * uu - ur * uv) / det; let cw = 1.0 - aa - bb;
    if aa < 0.02 || bb < 0.02 || cw < 0.02 { return None; }
    Some((aa, bb, cw, [cc[0] + aa * u[0] + bb * v[0], cc[1] + aa * u[1] + bb * v[1], cc[2] + aa * u[2] + bb * v[2]]))
}

pub fn mix_realizable(c: &Planes, w: usize, h: usize, i: usize, a: &Lab3, b: &Lab3, t: f64, strict: bool) -> bool {
    let e0 = b[0] - a[0]; let e1 = b[1] - a[1]; let e2 = b[2] - a[2]; let ee = e0 * e0 + e1 * e1 + e2 * e2; if ee < 1.0 { return false; }
    let x = i % w; let y = (i - x) / w; let (mut mn, mut mx) = (1f64, 0f64);
    for dy in -1isize..=1 { for dx in -1isize..=1 {
        if dx == 0 && dy == 0 { continue; } let xx = x as isize + dx; let yy = y as isize + dy; if xx < 0 || yy < 0 || xx >= w as isize || yy >= h as isize { continue; }
        let j = yy as usize * w + xx as usize; let cc = to_srgb(c[0][j] as f64, c[1][j] as f64, c[2][j] as f64);
        let tn = max(0.0, min(1.0, ((cc[0] - a[0]) * e0 + (cc[1] - a[1]) * e1 + (cc[2] - a[2]) * e2) / ee));
        if tn < mn { mn = tn; } if tn > mx { mx = tn; }
    } }
    if strict { mx >= 0.8 && mn <= 0.2 } else { (mx - t >= 0.25 || mx >= 0.95) && (t - mn >= 0.25 || mn <= 0.05) }
}

pub fn cerca_borde(c: &Planes, w: usize, h: usize, rad: u8) -> Vec<u8> {
    let n = w * h; let mut g = vec![0u8; n]; let mut dn = vec![0u8; n];
    for y in 1..h.saturating_sub(1) { for x in 1..w - 1 { let i = y * w + x; let mut mx = 0f64;
        for j in [i - 1, i + 1, i - w, i + w] { let d = abs(c[0][j] as f64 - c[0][i] as f64) + abs(c[1][j] as f64 - c[1][i] as f64) + abs(c[2][j] as f64 - c[2][i] as f64); if d > mx { mx = d; } }
        g[i] = if mx > 20.0 { 1 } else { 0 }; } }
    let mut d = vec![255u8; n]; for i in 0..n { if g[i] != 0 { d[i] = 0; } }
    for r in 1..=rad { for y in 0..h { for x in 0..w { let i = y * w + x; if d[i] != 255 { continue; } let mut hit = false;
        'o: for dy in -1isize..=1 { for dx in -1isize..=1 { let xx = x as isize + dx; let yy = y as isize + dy; if xx >= 0 && yy >= 0 && xx < w as isize && yy < h as isize && d[yy as usize * w + xx as usize] == r - 1 { hit = true; break 'o; } } }
        if hit { d[i] = r; } } } }
    for i in 0..n { dn[i] = if d[i] <= rad { 1 } else { 0 }; }
    dn
}

// ---------- Map/Set con orden de inserción ----------
pub struct OMap<V> { idx: HashMap<i64, usize>, pub keys: Vec<i64>, pub vals: Vec<V> }
impl<V> OMap<V> {
    pub fn new() -> Self { OMap { idx: HashMap::new(), keys: vec![], vals: vec![] } }
    pub fn get_mut_or(&mut self, k: i64, f: impl FnOnce() -> V) -> &mut V { let n = self.keys.len(); let i = *self.idx.entry(k).or_insert(n); if i == n { self.keys.push(k); self.vals.push(f()); } &mut self.vals[i] }
    pub fn get(&self, k: i64) -> Option<&V> { self.idx.get(&k).map(|&i| &self.vals[i]) }
    pub fn len(&self) -> usize { self.keys.len() }
}
/// Set pequeño con orden de inserción
#[derive(Clone, Default)] pub struct OSet(pub Vec<i64>);
impl OSet { #[inline] pub fn add(&mut self, v: i64) { if !self.0.contains(&v) { self.0.push(v); } } #[inline] pub fn has(&self, v: i64) -> bool { self.0.contains(&v) } #[inline] pub fn size(&self) -> usize { self.0.len() } }

#[derive(Clone, Debug)] pub struct Ink { pub lab: Lab3, pub n: f64 }
#[derive(Clone, Debug)] #[derive(serde::Serialize)]
pub struct Disc { pub lab: Lab3, pub n: f64, pub why: Option<&'static str> }
impl<'de> serde::Deserialize<'de> for Disc {
fn deserialize<D:serde::Deserializer<'de>>(de:D)->Result<Self,D::Error>{
    #[derive(serde::Deserialize)]
    struct Tinta {lab: Lab3, n:f64, why:Option<String>}
    let Tinta{lab,n,why}=Tinta::deserialize(de)?;
    const MOTIVO:&str="las demás tintas reproducen sus píxeles sin diferencia perceptible";
    let why=match why.as_deref(){
        None=>None,Some(MOTIVO)=>Some(MOTIVO),_=>return Err(serde::de::Error::custom("Motivo desconocido.")),
    };
    Ok(Self{lab,n,why})
}
}
pub struct Palette { pub inks: Vec<Ink>, pub discarded: Vec<Disc>, pub added: usize }
#[derive(Clone, Copy)] pub struct Ruido { pub s: f64, pub e: f64, pub c: bool }

#[inline] fn d2(p: &Lab3, q: &Lab3) -> f64 { sq(p[0] - q[0]) + sq(p[1] - q[1]) + sq(p[2] - q[2]) }
#[inline] fn px3(c: &Planes, i: usize) -> Lab3 { [c[0][i] as f64, c[1][i] as f64, c[2][i] as f64] }

pub fn bin_key(l: f64, a: f64, b: f64, q: f64) -> i64 { ((round(l / q) + 512.0) * 1048576.0 + (round(a / q) + 512.0) * 1024.0 + (round(b / q) + 512.0)) as i64 }

fn color_cells(c: &Planes, n: usize) -> (Vec<i32>, Vec<Lab3>) {
    let q = 0.5; let mut cell_of = vec![0i32; n]; let mut cmap: OMap<usize> = OMap::new(); let mut cacc: Vec<[f64; 4]> = vec![];
    for i in 0..n {
        let k = bin_key(c[0][i] as f64, c[1][i] as f64, c[2][i] as f64, q);
        let len = cacc.len(); let ci = *cmap.get_mut_or(k, || len); if ci == len { cacc.push([0.0; 4]); }
        let a = &mut cacc[ci]; a[0] += c[0][i] as f64; a[1] += c[1][i] as f64; a[2] += c[2][i] as f64; a[3] += 1.0; cell_of[i] = ci as i32;
    }
    (cell_of, cacc.iter().map(|a| [a[0] / a[3], a[1] / a[3], a[2] / a[3]]).collect())
}

pub fn complete(c: &Planes, flat: &[u8], w: usize, h: usize, p: &Palette, ruido: Ruido, tau: f64, min_pix: f64) -> Palette {
    let n = w * h; let tt = 2.0f64; let mut inks = p.inks.clone(); let mut added = 0usize;
    let (cell_of, cc) = color_cells(c, n); let ccl: Vec<Lab3> = cc.iter().map(ok_to_lab).collect();
    let zona = if ruido.c { Some(cerca_borde(c, w, h, 8)) } else { None };
    for _round in 0..8 {
        let labs: Vec<Lab3> = inks.iter().map(|k| k.lab).collect(); let rgbs: Vec<Lab3> = labs.iter().map(to_srgb3).collect(); let labs_l: Vec<Lab3> = labs.iter().map(ok_to_lab).collect();
        let mut near = vec![0i32; cc.len()]; let mut dist = vec![0f32; cc.len()];
        for ci in 0..cc.len() {
            let mut top: [(f64, i64); 3] = [(1e18, -1); 3];
            for k in 0..labs.len() { let d = d2(&cc[ci], &labs[k]); if d < top[2].0 { top[2] = (d, k as i64); let mut v = top.to_vec(); v.sort_by(|x, y| cmpf(x.0, y.0)); top = [v[0], v[1], v[2]]; } }
            let mut bi = top[0].1; let mut bd = f64::INFINITY;
            for &(_, k) in &top { if k >= 0 { let e = de2000(&ccl[ci], &labs_l[k as usize]); if e < bd { bd = e; bi = k; } } }
            near[ci] = bi as i32; dist[ci] = bd as f32;
        }
        let mut unc: OMap<f64> = OMap::new();
        for i in 0..n {
            let ci = cell_of[i] as usize; if dist[ci] as f64 <= tt { continue; }
            if let Some(z) = &zona { if z[i] != 0 { continue; } }
            if flat[i] == 0 {
                if ruido.c { continue; }
                let x = i % w; let y = (i - x) / w; let mut loc = OSet::default();
                for dy in -2isize..=2 { for dx in -2isize..=2 { let xx = x as isize + dx; let yy = y as isize + dy; if xx < 0 || yy < 0 || xx >= w as isize || yy >= h as isize { continue; } let j = yy as usize * w + xx as usize; let cj = cell_of[j] as usize; if dist[cj] as f64 <= tt { loc.add(near[cj] as i64); } } }
                let l = &loc.0; let px = to_srgb(c[0][i] as f64, c[1][i] as f64, c[2][i] as f64); let mut ok = false;
                let mut u = 0; while u < l.len() && !ok { let mut v = u + 1; while v < l.len() && !ok {
                    let a = &rgbs[l[u] as usize]; let b = &rgbs[l[v] as usize]; let e3 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]]; let ee = sq(e3[0]) + sq(e3[1]) + sq(e3[2]);
                    if ee >= 1.0 {
                        let t = max(0.0, min(1.0, ((px[0] - a[0]) * e3[0] + (px[1] - a[1]) * e3[1] + (px[2] - a[2]) * e3[2]) / ee));
                        if de2000(&srgbf2lab(a[0] + t * e3[0], a[1] + t * e3[1], a[2] + t * e3[2]), &ccl[ci]) <= tt && mix_realizable(c, w, h, i, a, b, t, !ruido.c) { ok = true; }
                    }
                    v += 1; } u += 1; }
                if ok { continue; }
            }
            *unc.get_mut_or(ci as i64, || 0.0) += 1.0;
        }
        if unc.len() == 0 { break; }
        let mut uu: Vec<(Lab3, f64)> = unc.keys.iter().zip(unc.vals.iter()).map(|(&ci, &k)| (cc[ci as usize], k)).collect();
        uu.sort_by(|a, b| cmpf(b.1, a.1));
        let t2 = tau * tau; let mut seeds: Vec<(Lab3, [f64; 4])> = vec![];
        for u in &uu { if !seeds.iter().any(|sd| d2(&sd.0, &u.0) < t2) { seeds.push((u.0, [0.0; 4])); } }
        for u in &uu { let (mut bi, mut bd) = (0usize, 1e18f64); for (k, sd) in seeds.iter().enumerate() { let d = d2(&sd.0, &u.0); if d < bd { bd = d; bi = k; } } let a = &mut seeds[bi].1; a[0] += u.0[0] * u.1; a[1] += u.0[1] * u.1; a[2] += u.0[2] * u.1; a[3] += u.1; }
        let nuevas: Vec<Ink> = seeds.iter().filter(|sd| sd.1[3] >= min_pix).map(|sd| Ink { lab: [sd.1[0] / sd.1[3], sd.1[1] / sd.1[3], sd.1[2] / sd.1[3]], n: sd.1[3] }).collect();
        if nuevas.is_empty() { break; }
        added += nuevas.len(); inks.extend(nuevas);
    }
    Palette { inks, discarded: p.discarded.clone(), added }
}

pub fn prune_fid(c: &Planes, flat: &[u8], w: usize, h: usize, p: &Palette, ruido: Ruido, bg_lab: &Lab3) -> Palette {
    let n = w * h; let jpg = ruido.c; let tt = 2.0f64;
    let mut inks = p.inks.clone(); let mut discarded = p.discarded.clone();
    let (cell_of, cells) = color_cells(c, n); let nc = cells.len(); let cells_l: Vec<Lab3> = cells.iter().map(ok_to_lab).collect();
    let mut rounds = 0;
    while rounds < 60 && inks.len() > 2 {
        let kk = inks.len(); let labs: Vec<Lab3> = inks.iter().map(|k| k.lab).collect(); let rgbs: Vec<Lab3> = labs.iter().map(to_srgb3).collect(); let labs_l: Vec<Lab3> = labs.iter().map(ok_to_lab).collect();
        use rayon::prelude::*;
        let nn: Vec<(i32, i32)> = (0..nc).into_par_iter().map(|ci| { let (mut a, mut b, mut da, mut db) = (-1i32, -1i32, 1e18f64, 1e18f64); for k in 0..kk { let d = d2(&cells[ci], &labs[k]); if d < da { b = a; db = da; a = k as i32; da = d; } else if d < db { b = k as i32; db = d; } } let _ = db; (a, b) }).collect();
        let n1: Vec<i32> = nn.iter().map(|v| v.0).collect(); let n2: Vec<i32> = nn.iter().map(|v| v.1).collect();
        let mut lab = vec![0i32; n]; let mut cnt = vec![0f64; kk];
        for i in 0..n { lab[i] = n1[cell_of[i] as usize]; cnt[lab[i] as usize] += 1.0; }
        let mut bg_i = 0usize; { let mut bd = 1e18; for (k, cl) in labs.iter().enumerate() { let d = d2(bg_lab, cl); if d < bd { bd = d; bg_i = k; } } }
        let mut lists: Vec<Vec<usize>> = vec![vec![]; kk]; for i in 0..n { lists[lab[i] as usize].push(i); }
        struct Cand { k: usize, frac: f64, into: i64, n: f64 }
        // cada tinta se mira por separado: en todos los hilos, y las candidatas salen en el orden de las tintas
        let cand: Vec<Cand> = (0..kk).into_par_iter().filter_map(|k| -> Option<Cand> {
            if k == bg_i || cnt[k] == 0.0 { if cnt[k] == 0.0 && k != bg_i { return Some(Cand { k, frac: 0.0, into: -1, n: f64::NAN }); } return None; }
            let lk = &lists[k]; let step = ((lk.len() as f64 / 3000.0).floor() as usize).max(1); let (mut bad, mut tot) = (0f64, 0f64); let mut into_c: OMap<f64> = OMap::new();
            let mut li = 0;
            while li < lk.len() {
                let i = lk[li]; let ci = cell_of[i] as usize; let alt = if n1[ci] as usize == k { n2[ci] } else { n1[ci] }; tot += 1.0;
                let pl = cells_l[ci]; let mut e = de2000(&pl, &labs_l[alt as usize]); let mut via = alt as i64;
                if e > tt && flat[i] == 0 {
                    let x = i % w; let y = (i - x) / w; let mut loc = OSet::default();
                    for dy in -2isize..=2 { for dx in -2isize..=2 { let xx = x as isize + dx; let yy = y as isize + dy; if xx < 0 || yy < 0 || xx >= w as isize || yy >= h as isize { continue; } let l = lab[yy as usize * w + xx as usize]; if l as usize != k { loc.add(l as i64); } } }
                    let ll = &loc.0; let px = to_srgb(c[0][i] as f64, c[1][i] as f64, c[2][i] as f64);
                    let mut u = 0; while u < ll.len() && e > tt { let mut v = u + 1; while v < ll.len() && e > tt {
                        let a = &rgbs[ll[u] as usize]; let b = &rgbs[ll[v] as usize]; let la = &labs[ll[u] as usize]; let lb = &labs[ll[v] as usize];
                        let err;
                        if jpg && abs(lb[0] - la[0]) >= 5.0 {
                            let t = max(0.0, min(1.0, (c[0][i] as f64 - la[0]) / (lb[0] - la[0]))); let ml = srgbf2lab(a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1]), a[2] + t * (b[2] - a[2]));
                            err = de2000(&[ml[0], pl[1], pl[2]], &pl) + 0.35 * de2000(&[pl[0], ml[1], ml[2]], &pl);
                        } else {
                            let e3 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]]; let ee = sq(e3[0]) + sq(e3[1]) + sq(e3[2]); if ee < 1.0 { v += 1; continue; }
                            let t = max(0.0, min(1.0, ((px[0] - a[0]) * e3[0] + (px[1] - a[1]) * e3[1] + (px[2] - a[2]) * e3[2]) / ee));
                            err = if mix_realizable(c, w, h, i, a, b, t, !ruido.c) { de2000(&srgbf2lab(a[0] + t * e3[0], a[1] + t * e3[1], a[2] + t * e3[2]), &pl) } else { f64::INFINITY };
                        }
                        if err < e { e = err; via = ll[u]; }
                        v += 1; } u += 1; }
                }
                if e > tt { bad += 1.0; } else { *into_c.get_mut_or(via, || 0.0) += 1.0; }
                li += step;
            }
            let frac = if tot != 0.0 { bad / tot } else { 0.0 };
            if frac <= (if jpg { 0.03 } else { 0.01 }) { let (mut into, mut best) = (-1i64, -1f64); for (j, &kk2) in into_c.keys.iter().enumerate() { let v = into_c.vals[j]; if v > best { best = v; into = kk2; } } return Some(Cand { k, frac, into, n: cnt[k] }); }
            None
        }).collect();
        if cand.is_empty() { break; }
        // a.frac - b.frac || a.n - b.n  (0 y NaN son «falsos» en JS)
        let mut idx: Vec<usize> = (0..cand.len()).collect();
        crate::jssort::sort_by(&mut idx, |&a, &b| { let d = cand[a].frac - cand[b].frac; if d != 0.0 && !d.is_nan() { d } else { cand[a].n - cand[b].n } });
        let cs: Vec<&Cand> = idx.iter().map(|&i| &cand[i]).collect();
        let mut going: Vec<i64> = vec![];
        for cd in &cs {
            if !going.contains(&cd.into) && !going.iter().any(|&g| cs.iter().any(|o| o.k as i64 == g && o.into == cd.k as i64)) { if !going.contains(&(cd.k as i64)) { going.push(cd.k as i64); } }
        }
        for &k in &going { discarded.push(Disc { lab: inks[k as usize].lab, n: cnt[k as usize], why: Some("las demás tintas reproducen sus píxeles sin diferencia perceptible") }); }
        inks = inks.into_iter().enumerate().filter(|(k, _)| !going.contains(&(*k as i64))).map(|(_, c)| c).collect();
        rounds += 1;
    }
    Palette { inks, discarded, added: p.added }
}

pub struct Assign { pub ia: Vec<u16>, pub ib: Vec<u16>, pub al: Vec<f32> }

pub fn assign(c: &Planes, flat: &[u8], w: usize, h: usize, inks: &[Ink], ruido: Ruido, bg_lab: Option<&Lab3>, sample: Option<&[u8]>, c0: Option<&Planes>) -> Assign {
    let sigma = ruido.s; let rough = ruido.c || sigma >= 0.15;
    let n = w * h; let kk = inks.len(); let lab: Vec<Lab3> = inks.iter().map(|k| k.lab).collect(); let rgb: Vec<Lab3> = lab.iter().map(to_srgb3).collect();
    let nearest = |l: f64, a: f64, b: f64| -> (usize, f64) { let (mut bi, mut bd) = (0usize, 1e18f64); for k in 0..kk { let cl = &lab[k]; let d = sq(cl[0] - l) + sq(cl[1] - a) + sq(cl[2] - b); if d < bd { bd = d; bi = k; } } (bi, sqrt(bd)) };
    let mut bg_k: i64 = -1; if let Some(bl) = bg_lab { let mut bd = 1e18; for (k, cl) in lab.iter().enumerate() { let d = sq(cl[0] - bl[0]) + sq(cl[1] - bl[1]) + sq(cl[2] - bl[2]); if d < bd { bd = d; bg_k = k as i64; } } }
    let kn_ = kk.min(6);
    let near_k = |l: f64, a: f64, b: f64| -> Vec<usize> { if kk <= 6 { return (0..kk).collect(); } let mut d: Vec<(f64, usize)> = lab.iter().enumerate().map(|(k, cl)| (sq(cl[0] - l) + sq(cl[1] - a) + sq(cl[2] - b), k)).collect(); d.sort_by(|p, q| cmpf(p.0, q.0)); d[..kn_].iter().map(|v| v.1).collect() };
    let mut ia = vec![0u16; n]; let mut ib = vec![0u16; n]; let mut al = vec![0f32; n]; let mut pure = vec![-1i32; n];
    for i in 0..n { if flat[i] != 0 { let (k, _) = nearest(c[0][i] as f64, c[1][i] as f64, c[2][i] as f64); pure[i] = k as i32; ia[i] = k as u16; ib[i] = k as u16; al[i] = 1.0; } }
    let tol_mix = max(2.5, 3.0 * sigma); let pen = max(1.5, 2.0 * sigma);
    let mut thin_near = vec![0u8; n]; let thin_d = max(10.0, 6.0 * sigma);
    if let Some(sample) = sample { for y in 0..h { for x in 0..w {
        let i = y * w + x; if sample[i] == 0 || flat[i] != 0 { continue; }
        let mut dmin = f64::INFINITY;
        for dy in -2isize..=2 { for dx in -2isize..=2 { let xx = x as isize + dx; let yy = y as isize + dy; if xx < 0 || yy < 0 || xx >= w as isize || yy >= h as isize { continue; } let p = pure[yy as usize * w + xx as usize]; if p < 0 { continue; } let cl = &lab[p as usize]; let d = jsm::hypot3(cl[0] - c[0][i] as f64, cl[1] - c[1][i] as f64, cl[2] - c[2][i] as f64); if d < dmin { dmin = d; } } }
        if dmin < thin_d { continue; }
        for dy in -1isize..=1 { for dx in -1isize..=1 { let xx = x as isize + dx; let yy = y as isize + dy; if xx >= 0 && yy >= 0 && xx < w as isize && yy < h as isize { thin_near[yy as usize * w + xx as usize] = 1; } } }
    } } }
    let lin = lin_table();
    let okr = |v: [f64; 3]| oklab_t(&lin, round(v[0]), round(v[1]), round(v[2]));
    {
    use rayon::prelude::*;
    ia.par_chunks_mut(w).zip(ib.par_chunks_mut(w)).zip(al.par_chunks_mut(w)).enumerate().for_each(|(y, ((ia_r, ib_r), al_r))| { for x in 0..w {
        let i = y * w + x; if flat[i] != 0 { continue; }
        let (ci0, ci1, ci2) = (c[0][i] as f64, c[1][i] as f64, c[2][i] as f64);
        let mut cand = OSet::default(); let mut local = OSet::default();
        for dy in -2isize..=2 { for dx in -2isize..=2 { let xx = x as isize + dx; let yy = y as isize + dy; if xx < 0 || yy < 0 || xx >= w as isize || yy >= h as isize { continue; } let p = pure[yy as usize * w + xx as usize]; if p >= 0 { cand.add(p as i64); local.add(p as i64); } } }
        let (kn, dn) = nearest(ci0, ci1, ci2);
        for k in near_k(ci0, ci1, ci2) { cand.add(k as i64); }
        if bg_k >= 0 { cand.add(bg_k); }
        let cpx = to_srgb(ci0, ci1, ci2); let cs = cand.0.clone();
        let only_local = ruido.c && thin_near[i] == 0 && local.size() >= 1;
        let (mut kp, mut dp) = (kn as i64, dn);
        if only_local && !local.has(kn as i64) { dp = f64::INFINITY; for &k in &local.0 { let cl = &lab[k as usize]; let d = jsm::hypot3(cl[0] - ci0, cl[1] - ci1, cl[2] - ci2); if d < dp { dp = d; kp = k; } } }
        let (mut ba, mut bb, mut bal, mut berr, mut braw) = (kp, kp, 1.0f64, dp, dp);
        let thin_c = thin_near[i] != 0; let bg_ok = local.has(bg_k) || thin_c || local.size() == 0;
        for u in 0..cs.len() { for v in 0..cs.len() {
            if u == v { continue; }
            if local.size() > 0 && !thin_c && !local.has(cs[u]) && !local.has(cs[v]) { continue; }
            if only_local && local.size() >= 2 && !(local.has(cs[u]) && local.has(cs[v])) { continue; }
            if !bg_ok && (cs[u] == bg_k || cs[v] == bg_k) { continue; }
            let a = &rgb[cs[u] as usize]; let bc = &rgb[cs[v] as usize]; let e0 = bc[0] - a[0]; let e1 = bc[1] - a[1]; let e2 = bc[2] - a[2]; let ee = e0 * e0 + e1 * e1 + e2 * e2; if ee < 1.0 { continue; }
            let mut t = ((cpx[0] - a[0]) * e0 + (cpx[1] - a[1]) * e1 + (cpx[2] - a[2]) * e2) / ee; t = max(0.0, min(1.0, t));
            let raw;
            let la = &lab[cs[u] as usize]; let lb = &lab[cs[v] as usize];
            if rough && abs(lb[0] - la[0]) >= 5.0 {
                let tl = max(0.0, min(1.0, (ci0 - la[0]) / (lb[0] - la[0])));
                let ca = la[1] + tl * (lb[1] - la[1]); let cb = la[2] + tl * (lb[2] - la[2]);
                let mm = [a[0] + tl * (bc[0] - a[0]), a[1] + tl * (bc[1] - a[1]), a[2] + tl * (bc[2] - a[2])]; let mll = okr(mm);
                let mut tt = tl;
                if abs(mll[0] - ci0) > 0.5 { let (mut lo, mut hi) = (0f64, 1f64); for _ in 0..18 { let md = (lo + hi) / 2.0; let q = okr([a[0] + md * (bc[0] - a[0]), a[1] + md * (bc[1] - a[1]), a[2] + md * (bc[2] - a[2])]); if (q[0] - ci0) * (lb[0] - la[0]) > 0.0 { hi = md; } else { lo = md; } } tt = (lo + hi) / 2.0; }
                t = tt; raw = abs(okr([a[0] + t * (bc[0] - a[0]), a[1] + t * (bc[1] - a[1]), a[2] + t * (bc[2] - a[2])])[0] - ci0) + 0.35 * jsm::hypot2(ca - ci1, cb - ci2);
            } else {
                let m = [a[0] + t * e0, a[1] + t * e1, a[2] + t * e2]; let ml = okr(m);
                raw = jsm::hypot3(ml[0] - ci0, ml[1] - ci1, ml[2] - ci2);
            }
            if !thin_c && t > 0.02 && t < 0.98 && !mix_realizable(c, w, h, i, a, bc, t, !ruido.c) { continue; }
            let err = raw + (if local.has(cs[u]) { 0.0 } else { pen }) + (if local.has(cs[v]) { 0.0 } else { pen });
            if err < berr - 1e-9 { ba = cs[u]; bb = cs[v]; bal = t; berr = err; braw = raw; }
        } }
        if braw > 0.5 * tol_mix && cs.len() >= 3 && cs.len() <= 8 { for u in 0..cs.len() { for v in u + 1..cs.len() { for q in v + 1..cs.len() {
            let tri = [cs[u], cs[v], cs[q]]; if !tri.contains(&bg_k) || tri.iter().any(|&k| k != bg_k && !local.has(k)) { continue; }
            let r3 = match mix3(&cpx, &rgb[cs[u] as usize], &rgb[cs[v] as usize], &rgb[cs[q] as usize]) { Some(r) => r, None => continue };
            let ml = oklab_t(&lin, max(0.0, min(255.0, round(r3.3[0]))), max(0.0, min(255.0, round(r3.3[1]))), max(0.0, min(255.0, round(r3.3[2]))));
            let raw = jsm::hypot3(ml[0] - ci0, ml[1] - ci1, ml[2] - ci2);
            let mut sumpen = 0.0; for &k in &tri { sumpen = sumpen + (if local.has(k) || k == bg_k { 0.0 } else { pen }); }
            let err = raw + 0.3 * pen + sumpen;
            if err < berr - 1e-9 { let mut w3 = vec![(r3.0, cs[u]), (r3.1, cs[v]), (r3.2, cs[q])]; w3.sort_by(|p1, p2| cmpf(p2.0, p1.0)); ba = w3[1].1; bb = w3[0].1; bal = w3[0].0 / (w3[0].0 + w3[1].0); berr = err; braw = raw; }
        } } } }
        if ba != bb && braw <= tol_mix { ia_r[x] = ba as u16; ib_r[x] = bb as u16; al_r[x] = bal as f32; }
        else if ba == bb { ia_r[x] = ba as u16; ib_r[x] = ba as u16; al_r[x] = 1.0; }
        else { ia_r[x] = kp as u16; ib_r[x] = kp as u16; al_r[x] = 1.0; }
    } });
    }
    if let Some(c0) = c0 { if !ruido.c {
        let t2 = max(2.3, 3.0 * sigma); let tm = max(2.0, 3.0 * sigma); let lab_l: Vec<Lab3> = lab.iter().map(ok_to_lab).collect();
        use rayon::prelude::*;
        ia.par_iter_mut().zip(ib.par_iter_mut()).zip(al.par_iter_mut()).enumerate().for_each(|(i, ((iai, ibi), ali))| {
            let o = ok_to_lab(&px3(c0, i)); let a = *iai as usize; let b = *ibi as usize;
            let e = if a == b { de2000(&o, &lab_l[a]) } else { let aa = &rgb[a]; let bb2 = &rgb[b]; let t = *ali as f64; de2000(&o, &srgbf2lab(aa[0] + t * (bb2[0] - aa[0]), aa[1] + t * (bb2[1] - aa[1]), aa[2] + t * (bb2[2] - aa[2]))) };
            if e <= tm { return; }
            let (mut bk, mut be) = (-1i64, e);
            for k in near_k(c0[0][i] as f64, c0[1][i] as f64, c0[2][i] as f64) { let d = de2000(&o, &lab_l[k]); if d < be { be = d; bk = k as i64; } }
            if bk >= 0 && be <= t2 && be < e - 0.1 { *iai = bk as u16; *ibi = bk as u16; *ali = 1.0; }
        });
    } }
    Assign { ia, ib, al }
}

// ---------- 5. contornos ----------
pub type Pt = [f64; 2];
pub type Loop = Vec<Pt>;

#[inline] fn addf(acc: &mut [f32], k: usize, v: f64) { acc[k] = (acc[k] as f64 + v) as f32; }

/// Cobertura exacta (Float32Array). bbs: cajas guardadas de los lazos (L._bb), solo se usan si ox || oy
/// Índice de los lados de un lazo por franjas de 16 filas: para una ventana se visitan solo los lados que pueden
/// tocarla, en el mismo orden que el recorrido completo, así que la suma (y el resultado) es idéntica.
pub struct Bandas { b0: i64, franjas: Vec<Vec<u32>> }
pub fn bandas(l: &Loop) -> Bandas {
    let n = l.len(); let fb = |y: f64| floor(y / 16.0) as i64;
    let (mut lo, mut hi) = (i64::MAX, i64::MIN); for p in l { let b = fb(p[1]); lo = lo.min(b); hi = hi.max(b); }
    if n == 0 { return Bandas { b0: 0, franjas: vec![] }; }
    let mut franjas = vec![Vec::new(); (hi - lo + 1) as usize];
    for i in 0..n { let p = l[i]; let q = l[(i + 1) % n]; let (a, b) = (fb(p[1].min(q[1])), fb(p[1].max(q[1]))); for k in a..=b { franjas[(k - lo) as usize].push(i as u32); } }
    Bandas { b0: lo, franjas }
}
pub fn raster(loops: &[&Loop], bbs: Option<&[[f64; 4]]>, ww: usize, hh: usize, ox: f64, oy: f64) -> Vec<f32> { raster_i(loops, bbs, None, ww, hh, ox, oy) }
pub fn raster_i(loops: &[&Loop], bbs: Option<&[[f64; 4]]>, idx: Option<&[Bandas]>, ww: usize, hh: usize, ox: f64, oy: f64) -> Vec<f32> {
    let wp = ww + 2; let mut acc = vec![0f32; wp * hh + 2]; let wf = ww as f64; let hf = hh as f64;
    let mut line = |mut x0: f64, mut y0: f64, mut x1: f64, mut y1: f64, acc: &mut Vec<f32>| {
        if abs(y0 - y1) < 1e-9 { return; }
        let mut dir = 1.0; if y0 > y1 { dir = -1.0; std::mem::swap(&mut x0, &mut x1); std::mem::swap(&mut y0, &mut y1); }
        let dxdy = (x1 - x0) / (y1 - y0); let mut x = x0;
        let mut ys = max(0.0, floor(y0)); if y0 < 0.0 { x -= y0 * dxdy; }
        let ye = min(hf, ceil(y1));
        if ys > floor(y0) && y0 >= 0.0 { ys = floor(y0); }
        let mut yv = ys;
        while yv < ye {
            let y = yv as usize; let ls = y * wp; let dy = min(yv + 1.0, y1) - max(yv, y0); let xn = x + dxdy * dy; let d = dy * dir;
            let xa = max(0.0, min(wf, min(x, xn))); let xb = max(0.0, min(wf, max(x, xn)));
            let x0f = floor(xa); let x0i = x0f as usize; let x1c = ceil(xb); let x1i = x1c as usize;
            if x1i <= x0i + 1 { let xmf = 0.5 * (xa + xb) - x0f; addf(acc, ls + x0i, d - d * xmf); addf(acc, ls + x0i + 1, d * xmf); }
            else {
                let s_inv = 1.0 / (xb - xa); let xf0 = xa - x0f; let a0 = 0.5 * s_inv * (1.0 - xf0) * (1.0 - xf0); let xf1 = xb - x1c + 1.0; let am = 0.5 * s_inv * xf1 * xf1;
                addf(acc, ls + x0i, d * a0);
                if x1i == x0i + 2 { addf(acc, ls + x0i + 1, d * (1.0 - a0 - am)); }
                else { let a1 = s_inv * (1.5 - xf0); addf(acc, ls + x0i + 1, d * (a1 - a0)); for xi in x0i + 2..x1i - 1 { addf(acc, ls + xi, d * s_inv); } let a2 = a1 + ((x1i - x0i - 3) as f64) * s_inv; addf(acc, ls + x1i - 1, d * (1.0 - a2 - am)); }
                addf(acc, ls + x1i, d * am);
            }
            x = xn; yv += 1.0;
        }
    };
    let xx1 = ox + wf; let yy1 = oy + hf;
    for (li, l) in loops.iter().enumerate() {
        if ox != 0.0 || oy != 0.0 { let b = match bbs { Some(bb) => bb[li], None => bbox(l) }; if b[2] <= ox || b[0] >= xx1 || b[3] <= oy || b[1] >= yy1 { continue; } }
        let n = l.len();
        let mut lado = |i: usize, acc: &mut Vec<f32>| { let p = l[i]; let q = l[(i + 1) % n];
            if (p[1] <= oy && q[1] <= oy) || (p[1] >= yy1 && q[1] >= yy1) || (p[0] >= xx1 && q[0] >= xx1) { return; }
            line(p[0] - ox, p[1] - oy, q[0] - ox, q[1] - oy, acc); };
        match idx {
            Some(ix) if !ix[li].franjas.is_empty() => {
                let bd = &ix[li]; let a = (floor(oy / 16.0) as i64 - bd.b0).max(0); let b = (floor(yy1 / 16.0) as i64 - bd.b0).min(bd.franjas.len() as i64 - 1);
                if a > b { continue; }
                let mut v: Vec<u32> = Vec::new(); for k in a..=b { v.extend_from_slice(&bd.franjas[k as usize]); }
                if a < b { v.sort_unstable(); v.dedup(); }
                for i in v { lado(i as usize, &mut acc); }
            }
            _ => for i in 0..n { lado(i, &mut acc); },
        }
    }
    let mut cov = vec![0f32; ww * hh];
    for y in 0..hh { let mut s = 0f64; for x in 0..ww { s += acc[y * wp + x] as f64; cov[y * ww + x] = min(1.0, abs(s)) as f32; } }
    cov
}

pub fn iso_loops(hf: &[f32], ww: usize, hh: usize) -> Vec<Loop> {
    let (wi, hi) = (ww as i64, hh as i64);
    let v = |x: i64, y: i64| -> f64 { if x < 0 || y < 0 || x >= wi || y >= hi { 0.0 } else { hf[(y * wi + x) as usize] as f64 } };
    let edge_id = |x: i64, y: i64, horiz: bool| -> usize { (((y + 1) * (wi + 3) + (x + 1)) * 2 + if horiz { 0 } else { 1 }) as usize };
    let size = (((hi + 1) * (wi + 3) + (wi + 1)) * 2 + 2) as usize;
    let mut pts: Vec<Pt> = vec![[f64::NAN; 2]; size]; let mut has = vec![false; size];
    let mut next: Vec<i64> = vec![-1; size]; let mut order: Vec<usize> = vec![];
    let pt_on = |x0: i64, y0: i64, x1: i64, y1: i64| -> Pt { let a = v(x0, y0) - 0.5; let b = v(x1, y1) - 0.5; let t = a / (a - b); [x0 as f64 + 0.5 + t * ((x1 - x0) as f64), y0 as f64 + 0.5 + t * ((y1 - y0) as f64)] };
    let mut get_pt = |x: i64, y: i64, horiz: bool, pts: &mut Vec<Pt>, has: &mut Vec<bool>| -> usize { let id = edge_id(x, y, horiz); if !has[id] { has[id] = true; pts[id] = if horiz { pt_on(x, y, x + 1, y) } else { pt_on(x, y, x, y + 1) }; } id };
    for y in -1..hi { for x in -1..wi {
        let a = v(x, y) >= 0.5; let b = v(x + 1, y) >= 0.5; let c = v(x + 1, y + 1) >= 0.5; let e = v(x, y + 1) >= 0.5;
        let code = (if a { 8 } else { 0 }) | (if b { 4 } else { 0 }) | (if c { 2 } else { 0 }) | (if e { 1 } else { 0 });
        if code == 0 || code == 15 { continue; }
        // T = (x,y,h)  R = (x+1,y,v)  Bt = (x,y+1,h)  Lf = (x,y,v)
        let spec = |s: u8| -> (i64, i64, bool) { match s { 0 => (x, y, true), 1 => (x + 1, y, false), 2 => (x, y + 1, true), _ => (x, y, false) } };
        let mut add = |p: u8, q: u8, pts: &mut Vec<Pt>, has: &mut Vec<bool>, next: &mut Vec<i64>, order: &mut Vec<usize>| {
            let (px, py, ph) = spec(p); let pi = get_pt(px, py, ph, pts, has); let (qx, qy, qh) = spec(q); let qi = get_pt(qx, qy, qh, pts, has);
            if next[pi] < 0 { order.push(pi); } next[pi] = qi as i64;
        };
        const T: u8 = 0; const R: u8 = 1; const BT: u8 = 2; const LF: u8 = 3;
        let mut ad = |p: u8, q: u8| add(p, q, &mut pts, &mut has, &mut next, &mut order);
        match code {
            1 => ad(BT, LF), 2 => ad(R, BT), 3 => ad(R, LF), 4 => ad(T, R), 6 => ad(T, BT), 7 => ad(T, LF), 8 => ad(LF, T), 9 => ad(BT, T),
            11 => ad(R, T), 12 => ad(LF, R), 13 => ad(BT, R), 14 => ad(LF, BT),
            5 | 10 => {
                let cen = (v(x, y) + v(x + 1, y) + v(x + 1, y + 1) + v(x, y + 1)) / 4.0 >= 0.5;
                if code == 5 { if cen { ad(T, LF); ad(BT, R); } else { ad(T, R); ad(BT, LF); } }
                else if cen { ad(LF, BT); ad(R, T); } else { ad(LF, T); ad(R, BT); }
            }
            _ => {}
        }
    } }
    let mut loops = vec![]; let mut seen = vec![false; size];
    for &s0 in &order {
        if seen[s0] { continue; }
        let mut l: Loop = vec![]; let mut s = s0 as i64;
        while s >= 0 && !seen[s as usize] { seen[s as usize] = true; l.push(pts[s as usize]); s = next[s as usize]; }
        if l.len() >= 3 { loops.push(l); }
    }
    loops
}

/// Sutherland–Hodgman: un lazo recortado a un rectángulo (clipRing de workers/nucleo.js, mismas operaciones)
pub fn clip_ring(l: &Loop, x0: f64, y0: f64, x1: f64, y1: f64) -> Loop {
    let mut p = l.clone();
    for e in 0..4u8 {
        if p.is_empty() { break; }
        let inside = |q: &Pt| match e { 0 => q[0] >= x0, 1 => q[0] <= x1, 2 => q[1] >= y0, _ => q[1] <= y1 };
        let cut = |a: &Pt, b: &Pt| -> Pt { match e {
            0 => { let t = (x0 - a[0]) / (b[0] - a[0]); [x0, a[1] + t * (b[1] - a[1])] }
            1 => { let t = (x1 - a[0]) / (b[0] - a[0]); [x1, a[1] + t * (b[1] - a[1])] }
            2 => { let t = (y0 - a[1]) / (b[1] - a[1]); [a[0] + t * (b[0] - a[0]), y0] }
            _ => { let t = (y1 - a[1]) / (b[1] - a[1]); [a[0] + t * (b[0] - a[0]), y1] } } };
        let n = p.len(); let mut out = Vec::with_capacity(n + 4);
        for i in 0..n { let a = p[i]; let b = p[(i + 1) % n]; let ia = inside(&a); let ib = inside(&b); if ia { out.push(a); } if ia != ib { out.push(cut(&a, &b)); } }
        p = out;
    }
    p
}

pub fn resample(l: &Loop) -> Loop {
    let mut out: Loop = vec![]; let n = l.len();
    for i in 0..n {
        let p = l[i]; let q = l[(i + 1) % n]; let d = jsm::hypot2(q[0] - p[0], q[1] - p[1]);
        if let Some(last) = out.last() { if jsm::hypot2(p[0] - last[0], p[1] - last[1]) < 0.15 { continue; } }
        out.push(p);
        let k = floor(d / 0.7) as usize; for j in 1..=k { let t = j as f64 / (k + 1) as f64; out.push([p[0] + t * (q[0] - p[0]), p[1] + t * (q[1] - p[1])]); }
    }
    out
}

pub struct Zona { pub x0: usize, pub y0: usize, pub x1: usize, pub y1: usize, pub id: i32 }
pub fn zonas(f: &[f32], ww: usize, hh: usize, thr: f64) -> (Vec<Zona>, Vec<i32>) {
    let mut lab = vec![-1i32; ww * hh]; let mut out = vec![]; let mut st: Vec<usize> = vec![];
    for s in 0..ww * hh {
        if lab[s] >= 0 || !(f[s] as f64 > thr) { continue; }
        let id = out.len() as i32; let (mut x0, mut y0, mut x1, mut y1) = (ww as i64, hh as i64, -1i64, -1i64);
        lab[s] = id; st.push(s);
        while let Some(i) = st.pop() {
            let x = (i % ww) as i64; let y = ((i - i % ww) / ww) as i64;
            if x < x0 { x0 = x; } if x > x1 { x1 = x; } if y < y0 { y0 = y; } if y > y1 { y1 = y; }
            for dy in -1i64..=1 { let yy = y + dy; if yy < 0 || yy >= hh as i64 { continue; } for dx in -1i64..=1 { let xx = x + dx; if xx < 0 || xx >= ww as i64 { continue; } let j = yy as usize * ww + xx as usize; if lab[j] < 0 && f[j] as f64 > thr { lab[j] = id; st.push(j); } } }
        }
        out.push(Zona { x0: x0 as usize, y0: y0 as usize, x1: x1 as usize, y1: y1 as usize, id });
    }
    (out, lab)
}

pub fn contours(f: &[f32], ww: usize, hh: usize, ox: f64, oy: f64, amin: f64, iters: usize, lienzo: (usize, usize)) -> Vec<Loop> {
    let (wi, hi) = (ww as i64, hh as i64);
    let mut hfv = vec![0f32; ww * hh];
    let at = |x: i64, y: i64| -> f64 { if x < 0 || y < 0 || x >= wi || y >= hi { 0.0 } else { f[(y * wi + x) as usize] as f64 } };
    let at1 = |x: i64, y: i64| -> f64 { if x < 0 || y < 0 || x >= wi || y >= hi { 1.0 } else { f[(y * wi + x) as usize] as f64 } };
    const DIRS: [(i64, i64); 4] = [(1, 0), (0, 1), (1, 1), (1, -1)];
    for y in 0..hi { for x in 0..wi {
        let i = (y * wi + x) as usize; let v = f[i] as f64; let mut h = v;
        if v >= amin && v < 0.5 { for &(dx, dy) in &DIRS {
            let a = at(x - dx, y - dy); let b = at(x + dx, y + dy);
            if !(v >= max(a, b) - 0.02 && v - min(a, b) >= amin) { continue; }
            if max(at(x - dy, y + dx), at(x + dy, y - dx)) >= max(amin, 0.5 * v) { h = 0.75; break; }
        } }
        else if v > 0.5 && v <= 1.0 - amin { for &(dx, dy) in &DIRS {
            let a = at1(x - dx, y - dy); let b = at1(x + dx, y + dy);
            if !(v <= min(a, b) + 0.02 && max(a, b) - v >= amin) { continue; }
            if min(at1(x - dy, y + dx), at1(x + dy, y - dx)) <= 1.0 - max(amin, 0.5 * (1.0 - v)) { h = 0.25; break; }
        } }
        hfv[i] = h as f32;
    } }
    let mut loops: Vec<Loop> = iso_loops(&hfv, ww, hh).iter().map(resample).collect();
    let mut e = vec![0f32; ww * hh];
    let ni = if iters == 0 { 48 } else { iters }; let nb = crate::pintado::nb();
    let mut it = 0usize;
    while it < ni + nb {
        let cov = if it >= ni { crate::pintado::raster_browser(&loops, ww, hh, lienzo.0, lienzo.1) } else { let refs: Vec<&Loop> = loops.iter().collect(); raster(&refs, None, ww, hh, 0.0, 0.0) };
        let mut tot = 0f64; for i in 0..ww * hh { e[i] = (f[i] as f64 - cov[i] as f64) as f32; tot += abs(e[i] as f64); }
        if tot / ((ww * hh) as f64) < 1e-5 && it < ni { it = ni - 1; }
        let damp = if it < 4 { 0.5 } else { 0.35 };
        let ate = |x: f64, y: f64| -> f64 { let xx = floor(x); let yy = floor(y); if xx < 0.0 || yy < 0.0 || xx >= ww as f64 || yy >= hh as f64 { 0.0 } else { e[yy as usize * ww + xx as usize] as f64 } };
        loops = loops.iter().map(|l| {
            let n = l.len(); let mut out = Vec::with_capacity(n);
            for i in 0..n {
                let p = l[(i + n - 1) % n]; let c = l[i]; let q = l[(i + 1) % n];
                let mut tx = q[0] - p[0]; let mut ty = q[1] - p[1]; let mut tl = jsm::hypot2(tx, ty); if tl == 0.0 || tl.is_nan() { tl = 1.0; } tx /= tl; ty /= tl;
                let nx = -ty; let ny = tx;
                let go = ate(c[0] + 0.001 * nx, c[1] + 0.001 * ny); let gi = ate(c[0] - 0.001 * nx, c[1] - 0.001 * ny);
                let ev = if go > 0.0 && go >= -gi { go } else if gi < 0.0 { gi } else { 0.0 };
                let mv = max(-0.25, min(0.25, damp * ev));
                out.push([c[0] + mv * nx, c[1] + mv * ny]);
            }
            out
        }).collect();
        it += 1;
    }
    loops.into_iter().map(|l| l.into_iter().map(|p| [p[0] + ox, p[1] + oy]).collect()).collect()
}

pub fn simplify_loop(l: &Loop, tol: f64) -> Loop {
    let n = l.len(); if n <= 8 { return l.clone(); }
    let (mut far, mut fd) = (0usize, -1f64); for i in 1..n { let d = sq(l[i][0] - l[0][0]) + sq(l[i][1] - l[0][1]); if d > fd { fd = d; far = i; } }
    let mut keep = vec![0u8; n]; keep[0] = 1; keep[far] = 1;
    let mut seg = |a: usize, b: usize, keep: &mut Vec<u8>| {
        let mut st = vec![(a, b)];
        while let Some((i0, i1)) = st.pop() {
            let aa = l[i0 % n]; let bb = l[i1 % n]; let dx = bb[0] - aa[0]; let dy = bb[1] - aa[1]; let mut ll = jsm::hypot2(dx, dy); if ll == 0.0 || ll.is_nan() { ll = 1e-12; }
            let (mut md, mut mi) = (-1f64, -1i64);
            for i in i0 + 1..i1 { let p = l[i % n]; let d = abs((p[0] - aa[0]) * dy - (p[1] - aa[1]) * dx) / ll; if d > md { md = d; mi = i as i64; } }
            if md > tol { let mi = mi as usize; keep[mi % n] = 1; st.push((i0, mi)); st.push((mi, i1)); }
        }
    };
    seg(0, far, &mut keep); seg(far, n, &mut keep);
    (0..n).filter(|&i| keep[i] != 0).map(|i| l[i]).collect()
}

pub fn area2(l: &Loop) -> f64 { let mut s = 0.0; let n = l.len(); for i in 0..n { let p = l[i]; let q = l[(i + 1) % n]; s += p[0] * q[1] - q[0] * p[1]; } s / 2.0 }
pub fn bbox(l: &Loop) -> [f64; 4] { let (mut a, mut b, mut c, mut d) = (1e9f64, 1e9f64, -1e9f64, -1e9f64); for p in l { if p[0] < a { a = p[0]; } if p[1] < b { b = p[1]; } if p[0] > c { c = p[0]; } if p[1] > d { d = p[1]; } } [a, b, c, d] }
pub fn in_bb(o: &[f64; 4], p: &[f64; 4]) -> bool { o[0] >= p[0] - 1e-6 && o[1] >= p[1] - 1e-6 && o[2] <= p[2] + 1e-6 && o[3] <= p[3] + 1e-6 }
pub fn in_poly(pt: &Pt, l: &Loop) -> bool { let mut c = false; let n = l.len(); let mut j = n - 1; for i in 0..n { let a = l[i]; let b = l[j]; if (a[1] > pt[1]) != (b[1] > pt[1]) && pt[0] < (b[0] - a[0]) * (pt[1] - a[1]) / (b[1] - a[1]) + a[0] { c = !c; } j = i; } c }

// ---------- preparación ----------
pub fn to_lab(data: &[u8], n: usize) -> Planes {
    let lin = lin_table(); let mut c: Planes = [vec![0f32; n], vec![0f32; n], vec![0f32; n]];
    let mut memo: HashMap<u32, Lab3> = HashMap::new();
    for i in 0..n { let j = i * 4; let key = (data[j] as u32) << 16 | (data[j + 1] as u32) << 8 | data[j + 2] as u32;
        let v = *memo.entry(key).or_insert_with(|| oklab_t(&lin, data[j] as f64, data[j + 1] as f64, data[j + 2] as f64));
        c[0][i] = v[0] as f32; c[1][i] = v[1] as f32; c[2][i] = v[2] as f32; }
    c
}
pub struct Prep { pub w: usize, pub h: usize, pub c: Planes, pub c0: Option<Planes>, pub flat: Vec<u8>, pub sample: Vec<u8> }
impl Prep { pub fn c0(&self) -> &Planes { self.c0.as_ref().unwrap_or(&self.c) } }

pub fn prep(data: &[u8], w: usize, h: usize, sigma: f64) -> Prep {
    let n = w * h; let c0 = to_lab(data, n); let sg = sigma;
    let (c, c0o) = if sg > 0.35 { (bilateral(&c0, w, h, 2.5 * sg), Some(c0)) } else { (c0, None) };
    let thr = max(1.2, 4.0 * sg);
    let mut flat = vec![0u8; n]; let thr_c = max(0.6, 2.0 * sg); let thr_j = max(6.0, 6.0 * sg);
    for y in 0..h { for x in 0..w {
        let i = y * w + x; let (mut mx, mut m0, mut m1, mut m2, mut k) = (0f64, 0f64, 0f64, 0f64, 0f64);
        let (ci0, ci1, ci2) = (c[0][i] as f64, c[1][i] as f64, c[2][i] as f64);
        for dy in -1isize..=1 { for dx in -1isize..=1 { let xx = x as isize + dx; let yy = y as isize + dy; if xx < 0 || yy < 0 || xx >= w as isize || yy >= h as isize { continue; } let j = yy as usize * w + xx as usize;
            let (cj0, cj1, cj2) = (c[0][j] as f64, c[1][j] as f64, c[2][j] as f64); m0 += cj0; m1 += cj1; m2 += cj2; k += 1.0; let dd = jsm::hypot3(cj0 - ci0, cj1 - ci1, cj2 - ci2); if dd > mx { mx = dd; } } }
        let curv = jsm::hypot3(ci0 - m0 / k, ci1 - m1 / k, ci2 - m2 / k);
        flat[i] = if mx <= thr || (curv <= thr_c && mx <= thr_j) { 1 } else { 0 };
    } }
    let mut sample = flat.clone();
    for y in 1..h.saturating_sub(1) { for x in 1..w.saturating_sub(1) {
        let i = y * w + x; if flat[i] != 0 { continue; }
        for cc in 0..3 { let v = c[cc][i] as f64; let (mut lo, mut hi, mut rg) = (true, true, 0f64);
            for dy in -1isize..=1 { for dx in -1isize..=1 { if dx == 0 && dy == 0 { continue; } let u = c[cc][(i as isize + dy * w as isize + dx) as usize] as f64; if u < v { lo = false; } if u > v { hi = false; } rg = max(rg, abs(u - v)); } }
            if (lo || hi) && rg > thr { sample[i] = 1; break; } }
    } }
    Prep { w, h, c, c0: c0o, flat, sample }
}

pub fn add_bins(p: &Prep, bins: &mut OMap<[f64; 4]>, q: f64, core: [usize; 4]) {
    let [x0, y0, x1, y1] = core;
    for y in y0..y1 { for x in x0..x1 { let i = y * p.w + x; if p.sample[i] == 0 { continue; }
        let (a, b, c) = (p.c[0][i] as f64, p.c[1][i] as f64, p.c[2][i] as f64); let k = bin_key(a, b, c, q);
        let e = bins.get_mut_or(k, || [0.0; 4]); e[0] += a; e[1] += b; e[2] += c; e[3] += 1.0; } }
}

pub fn cluster(bins: &OMap<[f64; 4]>, tau: f64, min_pix: f64) -> Palette {
    let mut bb: Vec<(Lab3, f64)> = bins.vals.iter().map(|e| ([e[0] / e[3], e[1] / e[3], e[2] / e[3]], e[3])).collect();
    bb.sort_by(|p, q| cmpf(q.1, p.1));
    let t2 = tau * tau; let mut cen: Vec<Lab3> = vec![];
    for b in &bb { if !cen.iter().any(|c| d2(c, &b.0) < t2) { cen.push(b.0); } }
    for _ in 0..6 {
        let mut acc = vec![[0f64; 4]; cen.len()];
        for b in &bb { let (mut bi, mut bd) = (0usize, 1e18f64); for k in 0..cen.len() { let d = d2(&cen[k], &b.0); if d < bd { bd = d; bi = k; } } let a = &mut acc[bi]; a[0] += b.0[0] * b.1; a[1] += b.0[1] * b.1; a[2] += b.0[2] * b.1; a[3] += b.1; }
        cen = acc.iter().filter(|a| a[3] != 0.0).map(|a| [a[0] / a[3], a[1] / a[3], a[2] / a[3]]).collect();
    }
    let mut cnt = vec![0f64; cen.len()];
    for b in &bb { let (mut bi, mut bd) = (0usize, 1e18f64); for k in 0..cen.len() { let d = d2(&cen[k], &b.0); if d < bd { bd = d; bi = k; } } cnt[bi] += b.1; }
    let (mut inks, mut discarded) = (vec![], vec![]);
    for (k, c) in cen.iter().enumerate() { if cnt[k] >= min_pix { inks.push(Ink { lab: *c, n: cnt[k] }); } else { discarded.push(Disc { lab: *c, n: cnt[k], why: None }); } }
    Palette { inks, discarded, added: 0 }
}
pub fn nearest_ink(inks: &[Ink], c: &Lab3) -> usize { let (mut bi, mut bd) = (0usize, 1e18f64); for (i, k) in inks.iter().enumerate() { let d = sq(k.lab[0] - c[0]) + sq(k.lab[1] - c[1]) + sq(k.lab[2] - c[2]); if d < bd { bd = d; bi = i; } } bi }

// ---------- escena ----------
#[derive(Clone, Debug)] #[derive(serde::Serialize, serde::Deserialize)]
pub struct Node { pub x: f64, pub y: f64, pub ix: f64, pub iy: f64, pub ox: f64, pub oy: f64 }
#[derive(Clone, Debug)] #[derive(serde::Serialize, serde::Deserialize)]
pub struct Element { pub ink: usize, pub loops: Vec<Loop>, pub paths: Vec<Vec<Node>>, pub tile: usize, pub fill: String }
pub struct Recon { pub elements: Vec<Element>, pub tol: f64, pub islas: usize }

pub struct Job { pieza: usize, fc: Vec<f32>, wc: usize, hc: usize, ox: f64, oy: f64, lienzo: (usize, usize) }
pub struct Fase1 { jobs: Vec<Job>, pieces: Vec<(usize, Vec<Loop>)>, tol_fit: f64, amin: f64, pub lienzo: (usize, usize) }

pub fn reconstruct(p: &Prep, inks: &[Ink], z: &[i32], bg_k: usize, ruido: Ruido, off: [f64; 2], tol_poli: f64, core: Option<[f64; 4]>, lienzo: &mut (usize, usize)) -> Recon {
    let f = reconstruct_a(p, inks, z, bg_k, ruido, off); let base = *lienzo;
    *lienzo = (base.0.max(f.lienzo.0), base.1.max(f.lienzo.1));
    reconstruct_b(p, f, inks, z, bg_k, ruido, off, tol_poli, core, base)
}

/// Primera mitad de reconstruct: asignación de tintas y zonas de cada capa. El lienzo de cada zona se cuenta desde (1, 1);
/// la segunda mitad le suma el de las teselas anteriores (el máximo es asociativo), así varias teselas pueden prepararse a la vez.
pub fn reconstruct_a(p: &Prep, inks: &[Ink], z: &[i32], bg_k: usize, ruido: Ruido, off: [f64; 2]) -> Fase1 {
    let sigma = ruido.s; let rough = ruido.c || sigma >= 0.15;
    let (w, h) = (p.w, p.h); let n = w * h; let kk = inks.len(); let cs = &p.c; let _flat = &p.flat;
    let tt = std::time::Instant::now(); let tiempos = std::env::var("RECREAR_TIEMPOS").is_ok();
    let marca = |n: &str| if tiempos { eprintln!("    rec {:>8} ms  {}  [{} MB]", tt.elapsed().as_millis(), n, crate::nucleo::pico_mb()); };
    let m = assign(cs, &p.flat, w, h, inks, ruido, Some(&inks[bg_k].lab), Some(&p.sample), Some(p.c0())); marca("assign");
    let mut order: Vec<usize> = (0..kk).collect(); order.sort_by(|&a, &b| z[a].cmp(&z[b]));
    let tol_fit = max(0.05, min(0.5, 0.05 + 0.02 * sigma)); let amin = max(0.06, min(0.4, 3.0 * sigma / 60.0));
    let mut pieces: Vec<(usize, Vec<Loop>)> = vec![];
    let mut bbk = vec![[w as i64, h as i64, -1i64, -1i64]; kk];
    for i in 0..n { let x = (i % w) as i64; let y = ((i - i % w) / w) as i64; let (a, b, al) = (m.ia[i] as usize, m.ib[i] as usize, m.al[i]);
        let list: &[usize] = if a == b { &[b] } else if (al as f64) < 1.0 { &[a, b] } else { &[b] };
        for &k in list { let bx = &mut bbk[k]; if x < bx[0] { bx[0] = x; } if x > bx[2] { bx[2] = x; } if y < bx[1] { bx[1] = y; } if y > bx[3] { bx[3] = y; } } }
    let mut jobs: Vec<Job> = vec![]; let (mut lw, mut lh) = (1usize, 1usize);
    for oi in 1..order.len() {
        let k = order[oi];
        let [mut x0, mut y0, mut x1, mut y1] = bbk[k];
        if x1 < 0 { continue; }
        x0 = (x0 - 3).max(0); y0 = (y0 - 3).max(0); x1 = (bbk[k][2] + 3).min(w as i64 - 1); y1 = (bbk[k][3] + 3).min(h as i64 - 1);
        let (x0, y0, x1, y1) = (x0 as usize, y0 as usize, x1 as usize, y1 as usize);
        let ww = x1 - x0 + 1; let hh = y1 - y0 + 1; let mut own = vec![0f32; ww * hh]; let mut up = vec![0f32; ww * hh];
        for y in 0..hh { for x in 0..ww {
            let i = (y + y0) * w + x + x0; let (a, b, al) = (m.ia[i] as usize, m.ib[i] as usize, m.al[i] as f64);
            own[y * ww + x] = (if a == b { if a == k { 1.0 } else { 0.0 } } else { (if a == k { 1.0 - al } else { 0.0 }) + (if b == k { al } else { 0.0 }) }) as f32;
            let inv = a == k || b == k; let all_up = (a == k || z[a] > z[k]) && (b == k || z[b] > z[k]);
            up[y * ww + x] = (if all_up { if inv { if a == b { 0.0 } else if a != k { 1.0 - al } else { al } } else { 1.0 } } else { 0.0 }) as f32;
        } }
        let mut near = vec![0u8; ww * hh];
        for y in 0..hh { for x in 0..ww { if own[y * ww + x] as f64 > 0.015 { for dy in -2isize..=2 { for dx in -2isize..=2 { let xx = x as isize + dx; let yy = y as isize + dy; if xx >= 0 && yy >= 0 && xx < ww as isize && yy < hh as isize { near[yy as usize * ww + xx as usize] = 1; } } } } } }
        let mut f = vec![0f32; ww * hh];
        for i in 0..ww * hh { f[i] = min(1.0, own[i] as f64 + (if near[i] != 0 { up[i] as f64 } else { 0.0 })) as f32; }
        let (zs, lab) = zonas(&f, ww, hh, 0.01);
        for zn in &zs {
            let ax = zn.x0.saturating_sub(2); let ay = zn.y0.saturating_sub(2); let bx = (zn.x1 + 2).min(ww - 1); let by = (zn.y1 + 2).min(hh - 1); let wc = bx - ax + 1; let hc = by - ay + 1;
            let mut fc = vec![0f32; wc * hc]; let mut top = 0f64;
            for y in 0..hc { for x in 0..wc { let j = (y + ay) * ww + x + ax; if lab[j] == zn.id { let v = f[j]; fc[y * wc + x] = v; if v as f64 > top { top = v as f64; } } } }
            if top < amin { continue; }
            // el lienzo del navegador en esta llamada: el máximo de lo pedido hasta aquí, en el orden del núcleo
            lw = lw.max(wc); lh = lh.max(hc);
            jobs.push(Job { pieza: pieces.len(), fc, wc, hc, ox: (x0 + ax) as f64 + off[0], oy: (y0 + ay) as f64 + off[1], lienzo: (lw, lh) });
        }
        pieces.push((k, vec![]));
    }
    marca("zonas");
    Fase1 { jobs, pieces, tol_fit, amin, lienzo: (lw, lh) }
}

pub fn reconstruct_b(p: &Prep, f1: Fase1, inks: &[Ink], z: &[i32], bg_k: usize, ruido: Ruido, off: [f64; 2], tol_poli: f64, core: Option<[f64; 4]>, base: (usize, usize)) -> Recon {
    let sigma = ruido.s; let rough = ruido.c || sigma >= 0.15; let _ = sigma;
    let (w, h) = (p.w, p.h); let cs = &p.c;
    let tt = std::time::Instant::now(); let tiempos = std::env::var("RECREAR_TIEMPOS").is_ok();
    let marca = |n: &str| if tiempos { eprintln!("    rec {:>8} ms  {}  [{} MB]", tt.elapsed().as_millis(), n, crate::nucleo::pico_mb()); };
    let Fase1 { jobs, mut pieces, tol_fit, amin, .. } = f1;
    // los contornos de todas las zonas, repartidos entre los hilos; el resultado no depende del reparto
    {
        use rayon::prelude::*;
        let res: Vec<Vec<Loop>> = jobs.par_iter().map(|j| contours(&j.fc, j.wc, j.hc, j.ox, j.oy, amin, 48, (base.0.max(j.lienzo.0), base.1.max(j.lienzo.1)))).collect();
        for (j, l) in jobs.iter().zip(res) { pieces[j.pieza].1.extend(l); }
        // el recorte deja lados rectos largos: se vuelven a repartir los nodos (≤ 0,7 px)
        if let Some(c) = core { pieces.par_iter_mut().for_each(|pc| { pc.1 = pc.1.iter().map(|l| clip_ring(l, c[0], c[1], c[2], c[3])).filter(|l| l.len() >= 3 && abs(area2(l)) > 1e-6).map(|l| resample(&l)).collect(); }); }
    }
    marca("contornos");
    // de lazos a piezas
    // los lazos se mueven (no se copian) de las zonas a las piezas: misma salida con un tercio de la memoria
    drop(jobs);
    let mut elements: Vec<Element> = vec![];
    for (ink, ploops) in std::mem::take(&mut pieces) {
        struct Info { l: Loop, a: f64, bb: [f64; 4], depth: i64, el: Option<usize> }
        let mut info: Vec<Info> = ploops.into_iter().map(|l| Info { a: area2(&l), bb: bbox(&l), l, depth: 0, el: None }).collect();
        info.sort_by(|p, q| cmpf(abs(q.a), abs(p.a)));
        let mut outs: Vec<usize> = vec![];
        let mut grupos: Vec<Vec<usize>> = vec![];
        for oi in 0..info.len() {
            let mut par: Option<usize> = None;
            for j in (0..outs.len()).rev() { let pi = outs[j]; if in_bb(&info[oi].bb, &info[pi].bb) && in_poly(&info[oi].l[0], &info[pi].l) { par = Some(pi); break; } }
            info[oi].depth = match par { Some(pi) => info[pi].depth + 1, None => 0 }; outs.push(oi);
            if info[oi].depth % 2 == 0 { grupos.push(vec![oi]); info[oi].el = Some(grupos.len() - 1); }
            else { let pe = info[par.unwrap()].el.unwrap(); grupos[pe].push(oi); }
        }
        let mut lazos: Vec<Option<Loop>> = info.into_iter().map(|i| Some(i.l)).collect();
        for g in grupos { elements.push(Element { ink, loops: g.into_iter().map(|i| lazos[i].take().unwrap()).collect(), paths: vec![], tile: 0, fill: String::new() }); }
    }
    marca("piezas");
    let mut quitadas = 0usize;
    if rough && elements.len() > 1 {
        let (ox, oy) = (off[0], off[1]); let rgbk: Vec<Lab3> = inks.iter().map(|k| to_srgb3(&k.lab)).collect(); let bgc = rgbk[bg_k];
        let area_of = |e: &Element| { let mut t = 0.0; for l in &e.loops { t += area2(l); } t };
        struct Ord_ { e: usize, idx: usize, bb: [f64; 4], a: f64 }
        let mut ordered: Vec<Ord_> = elements.iter().enumerate().map(|(idx, e)| Ord_ { e: idx, idx, bb: bbox(&e.loops[0]), a: abs(area_of(e)) }).collect();
        ordered.sort_by(|p1, p2| { let d = z[elements[p1.e].ink] - z[elements[p2.e].ink]; if d != 0 { d.cmp(&0) } else { p1.idx.cmp(&p2.idx) } });
        // L._bb: la caja de cada lazo se guarda la primera vez que raster la necesita
        let loop_bbs: Vec<Vec<[f64; 4]>> = elements.iter().map(|e| e.loops.iter().map(bbox).collect()).collect();
        let loop_idx: Vec<Vec<Bandas>> = { use rayon::prelude::*; elements.par_iter().map(|e| e.loops.iter().map(bandas).collect()).collect() };
        let mut cell: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        for (oi, o) in ordered.iter().enumerate() { for cy in (floor(o.bb[1] / 32.0) as i64)..=(floor(o.bb[3] / 32.0) as i64) { for cx in (floor(o.bb[0] / 32.0) as i64)..=(floor(o.bb[2] / 32.0) as i64) { cell.entry((cx, cy)).or_default().push(oi); } } }
        // el color original en sRGB de cada píxel de la tesela, calculado una vez (los mismos valores que pixel a pixel)
        let orig_tab: Vec<Lab3> = { use rayon::prelude::*; (0..w * h).into_par_iter().map(|i| to_srgb(cs[0][i] as f64, cs[1][i] as f64, cs[2][i] as f64)).collect() };
        let orig = |xx: i64, yy: i64| -> Lab3 { let i = ((yy as f64 - oy) as usize) * w + (xx as f64 - ox) as usize; orig_tab[i] };
        let mut gone = vec![false; ordered.len()];
        // cada pieza pequeña mira las vecinas que la tocan; su cobertura en la ventana no cambia aunque se quiten otras,
        // así que se pinta una vez para todas (en todos los hilos) y luego, en orden, se decide con las que siguen vivas
        struct Vent { near: Vec<usize>, covs: Vec<Vec<f32>>, x0: f64, y0: f64, w2u: usize, h2u: usize }
        // vecinas y ventana de cada candidata (sin pintar todavía): sirve para saber cuánta memoria pedirá
        let vecinas = |oi: usize| -> Option<(Vec<usize>, f64, f64, usize, usize)> {
            let o = &ordered[oi];
            let x0 = max(ox, floor(o.bb[0]) - 3.0); let y0 = max(oy, floor(o.bb[1]) - 3.0); let x1 = min(ox + w as f64, ceil(o.bb[2]) + 3.0); let y1 = min(oy + h as f64, ceil(o.bb[3]) + 3.0);
            let w2 = x1 - x0; let h2 = y1 - y0; if w2 <= 0.0 || h2 <= 0.0 { return None; }
            let mut near: Vec<usize> = vec![];
            for cy in (floor(y0 / 32.0) as i64)..=(floor(y1 / 32.0) as i64) { for cx in (floor(x0 / 32.0) as i64)..=(floor(x1 / 32.0) as i64) { if let Some(v) = cell.get(&(cx, cy)) { for &qi in v { let q = &ordered[qi]; if q.bb[0] < x1 && q.bb[2] > x0 && q.bb[1] < y1 && q.bb[3] > y0 && !near.contains(&qi) { near.push(qi); } } } } }
            near.sort_by(|&a, &b| { let d = z[elements[ordered[a].e].ink] - z[elements[ordered[b].e].ink]; if d != 0 { d.cmp(&0) } else { ordered[a].idx.cmp(&ordered[b].idx) } });
            Some((near, x0, y0, w2 as usize, h2 as usize))
        };
        let ventana = |nv: &(Vec<usize>, f64, f64, usize, usize)| -> Vent {
            let (near, x0, y0, w2u, h2u) = (nv.0.clone(), nv.1, nv.2, nv.3, nv.4);
            let covs: Vec<Vec<f32>> = near.iter().map(|&qi| { let e = &elements[ordered[qi].e]; let refs: Vec<&Loop> = e.loops.iter().collect(); raster_i(&refs, Some(&loop_bbs[ordered[qi].e]), Some(&loop_idx[ordered[qi].e]), w2u, h2u, x0, y0) }).collect();
            Vent { near, covs, x0, y0, w2u, h2u }
        };
        let err_with = |v: &Vent, gone: &[bool], skip: Option<usize>| -> f64 { let mut err = 0f64; for y in 0..v.h2u { for x in 0..v.w2u { let (mut r, mut g, mut b) = (bgc[0], bgc[1], bgc[2]);
            for k in 0..v.near.len() { let qk = v.near[k]; if gone[qk] || Some(qk) == skip { continue; } let cv = v.covs[k][y * v.w2u + x] as f64; if cv <= 0.0 { continue; } let col = rgbk[elements[ordered[qk].e].ink]; r += (col[0] - r) * cv; g += (col[1] - g) * cv; b += (col[2] - b) * cv; }
            let q = orig(v.x0 as i64 + x as i64, v.y0 as i64 + y as i64); err += abs(r - q[0]) + abs(g - q[1]) + abs(b - q[2]); } } err };
        let cand: Vec<usize> = (0..ordered.len()).filter(|&oi| ordered[oi].a < 48.0).collect();
        let none = vec![false; ordered.len()];
        // ventanas y decisión como si no se hubiera quitado ninguna, en todos los hilos, por tandas que caben en la memoria
        // del equipo; dentro de cada tanda se decide en orden, como una a una (el reparto en tandas no cambia el resultado)
        // las vecinas se buscan por bloques de candidatas (una foto puede tener millones), no todas de una vez
        let (mut tandas, mut px_tot) = (0usize, 0usize);
        const BLOQUE: usize = 1 << 16;
        let mut b0 = 0usize;
        while b0 < cand.len() {
        let b1 = (b0 + BLOQUE).min(cand.len());
        let nvs: Vec<Option<(Vec<usize>, f64, f64, usize, usize)>> = { use rayon::prelude::*; cand[b0..b1].par_iter().map(|&oi| vecinas(oi)).collect() };
        let presu = crate::equipo::presupuesto_bytes();
        let mut i0 = b0;
        while i0 < b1 {
            let (mut i1, mut tot) = (i0, 0usize);
            while i1 < b1 { let c = nvs[i1 - b0].as_ref().map(|v| v.0.len() * v.3 * v.4 * 4).unwrap_or(0); if i1 > i0 && tot + c > presu { break; } tot += c; i1 += 1; }
            tandas += 1; px_tot += tot / 4;
            let spec: Vec<Option<(Vent, bool)>> = { use rayon::prelude::*; (i0..i1).into_par_iter().map(|ci| nvs[ci - b0].as_ref().map(|nv| { let v = ventana(nv); let oi = cand[ci]; let d = err_with(&v, &none, Some(oi)) <= err_with(&v, &none, None) + 1e-6; (v, d) })).collect() };
            for (k, ci) in (i0..i1).enumerate() { let oi = cand[ci];
                if let Some((v, d)) = &spec[k] {
                    // si una vecina ya se quitó, se vuelve a decidir sin ella (misma suma, en el mismo orden, que una a una)
                    let sobra = if v.near.iter().any(|&q| gone[q]) { err_with(v, &gone, Some(oi)) <= err_with(v, &gone, None) + 1e-6 } else { *d };
                    if sobra { gone[oi] = true; quitadas += 1; }
                }
            }
            i0 = i1;
        }
        b0 = b1;
        }
        marca("validacion: ventanas"); if tiempos { eprintln!("    candidatas {} tandas {} px {}", cand.len(), tandas, px_tot); }
        if quitadas > 0 { let g2: Vec<usize> = (0..ordered.len()).filter(|&i| gone[i]).map(|i| ordered[i].e).collect(); let mut keep = vec![true; elements.len()]; for e in g2 { keep[e] = false; } let mut i = 0; elements.retain(|_| { let r = keep[i]; i += 1; r }); }
    }
    marca("validacion");
    { use rayon::prelude::*; elements.par_iter_mut().for_each(|e| {
        e.loops.retain(|l| l.len() >= 3 && abs(area2(l)) > 1e-4);
        e.paths = e.loops.iter().map(|l| simplify_loop(l, tol_poli).into_iter().map(|p| Node { x: p[0], y: p[1], ix: p[0], iy: p[1], ox: p[0], oy: p[1] }).collect::<Vec<Node>>())
            .filter(|nd| nd.len() >= 3 && nd.iter().all(|q| q.x.is_finite() && q.y.is_finite())).collect();
    }); }
    marca("simplificar");
    elements.retain(|e| !e.paths.is_empty());
    Recon { elements, tol: tol_fit, islas: quitadas }
}

/// planas: el motor «Tintas planas» de la app (una forma plana por color: tau = máx(8, 6σ) en vez de máx(1,5, 3σ))
pub struct Opts { pub jpeg: bool, pub tol_poli: f64, pub nb: usize, pub planas: bool }
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Result_ { pub w: usize, pub h: usize, pub background: String, pub inks: Vec<String>, pub order: Vec<usize>, pub elements: Vec<Element>, pub sigma: f64, pub tau: f64, pub tintas: usize, pub descartadas: Vec<Disc>, pub added: usize, pub tol: f64 }

/// Una sola tesela (imágenes ≤ tile): el mismo camino que analyzeTiled con tiles.length === 1
pub fn analyze_single(data: &[u8], ww: usize, hh: usize, opts: &Opts) -> Result_ {
    crate::pintado::empezar(opts.nb);
    let tt = std::time::Instant::now(); let tiempos = std::env::var("RECREAR_TIEMPOS").is_ok();
    let marca = |n: &str| if tiempos { eprintln!("{:>8} ms  {}  [{} MB]", tt.elapsed().as_millis(), n, crate::nucleo::pico_mb()); };
    let c = to_lab(data, ww * hh);
    let sg_far = noise_of(&c, ww, hh); let sg_near = noise_near(&c, ww, hh); drop(c); marca("ruido");
    let sigma = sg_far; let ruido = Ruido { s: sg_far, e: max(sg_far, sg_near), c: opts.jpeg };
    let tau = if opts.planas { max(8.0, 6.0 * sigma) } else { max(1.5, 3.0 * sigma) }; let min_pix = max(3.0, round(4.0 + 2.0 * sigma)); let q = max(0.4, tau / 3.0);
    let mut bins: OMap<[f64; 4]> = OMap::new(); let mut border: [Vec<f64>; 3] = [vec![], vec![], vec![]];
    let p = prep(data, ww, hh, sigma);
    add_bins(&p, &mut bins, q, [0, 0, ww, hh]); marca("prep+bins");
    let st = (round(max(ww as f64, hh as f64) / 1024.0) as usize).max(1);
    let mut take = |x: usize, y: usize| { let i = y * p.w + x; for cc in 0..3 { border[cc].push(p.c[cc][i] as f64); } };
    let mut x = 0; while x < ww { take(x, 0); take(x, hh - 1); x += st; }
    let mut y = 0; while y < hh { take(0, y); take(ww - 1, y); y += st; }
    let bg_lab: Lab3 = { let mut r = [0f64; 3]; for cc in 0..3 { let mut a = border[cc].clone(); a.sort_by(|p, q| cmpf(*p, *q)); r[cc] = a[a.len() >> 1]; } r };
    let p0 = cluster(&bins, tau, min_pix); marca("cluster");
    let p1 = complete(&p.c, &p.flat, p.w, p.h, &p0, ruido, tau, min_pix); marca("complete");
    let pp = prune_fid(&p.c, &p.flat, p.w, p.h, &p1, ruido, &bg_lab); let inks = pp.inks.clone(); let kk = inks.len(); marca("prune"); if kk == 0 { std::panic::panic_any(SinTintas); }
    let mut area = vec![0f64; kk];
    for e in &bins.vals { area[nearest_ink(&inks, &[e[0] / e[3], e[1] / e[3], e[2] / e[3]])] += e[3]; }
    let bg_k = nearest_ink(&inks, &bg_lab);
    let mut rest: Vec<usize> = (0..kk).filter(|&k| k != bg_k).collect(); rest.sort_by(|&p, &q| cmpf(area[q], area[p]));
    let mut order = vec![bg_k]; order.extend(rest); let mut z = vec![0i32; kk]; for (i, &k) in order.iter().enumerate() { z[k] = i as i32; }
    let r = reconstruct(&p, &inks, &z, bg_k, ruido, [0.0, 0.0], opts.tol_poli, None, &mut (1, 1)); marca("reconstruct");
    let tol = r.tol; let mut elements = r.elements; elements.sort_by(|a, b| z[a.ink].cmp(&z[b.ink]).then(a.tile.cmp(&b.tile)));
    let hx: Vec<String> = inks.iter().map(|k| hex(&to_srgb3(&k.lab))).collect();
    for e in elements.iter_mut() { e.fill = hx[e.ink].clone(); }
    Result_ { w: ww, h: hh, background: hx[bg_k].clone(), inks: hx, order, elements, sigma, tau, tintas: kk, descartadas: pp.discarded, added: p1.added, tol }
}

fn recorte(data: &[u8], ww: usize, r: [usize; 4]) -> Vec<u8> {
    let [x, y, w, h] = r; let mut out = vec![0u8; w * h * 4];
    for k in 0..h { let s = ((y + k) * ww + x) * 4; out[k * w * 4..(k + 1) * w * 4].copy_from_slice(&data[s..s + w * 4]); }
    out
}

/// analyzeTiled de workers/nucleo.js: teselas de `tile` px con 16 px de margen y paleta global. Con una sola tesela es analyze_single.
/// Las teselas se preparan en paralelo, pero todo lo que depende del orden (celdas de color, borde, lienzo del navegador) se suma
/// en el orden del navegador: el resultado no depende del número de hilos.
pub fn analyze_tiled(data: &[u8], ww: usize, hh: usize, opts: &Opts, tile: usize) -> Result_ {
    use rayon::prelude::*;
    let t = tile; let mg = 16usize; let mut tiles: Vec<[usize; 4]> = vec![];
    let mut y = 0; while y < hh { let mut x = 0; while x < ww { tiles.push([x, y, t.min(ww - x), t.min(hh - y)]); x += t; } y += t; }
    if tiles.len() == 1 { return analyze_single(data, ww, hh, opts); }
    crate::pintado::empezar(opts.nb);
    let tt = std::time::Instant::now(); let tiempos = std::env::var("RECREAR_TIEMPOS").is_ok();
    let marca = |n: &str| if tiempos { eprintln!("{:>8} ms  {}  [{} MB]", tt.elapsed().as_millis(), n, crate::nucleo::pico_mb()); };
    let win = |t: &[usize; 4]| -> [usize; 4] { let x0 = t[0].saturating_sub(mg); let y0 = t[1].saturating_sub(mg); let x1 = (t[0] + t[2] + mg).min(ww); let y1 = (t[1] + t[3] + mg).min(hh); [x0, y0, x1 - x0, y1 - y0] };
    let pick = |k: usize| -> Vec<[usize; 4]> { if tiles.len() <= k { return tiles.clone(); } (0..k).map(|i| tiles[floor((i as f64 + 0.5) * tiles.len() as f64 / k as f64) as usize]).collect() };
    // 1. ruido: mediana de varias teselas repartidas
    let area_max = (tile + 2 * mg).pow(2);
    let mut sg = Vec::new();
    for grupo in pick(5).chunks(crate::equipo::preprocesar(area_max, 24)) {
        sg.extend(grupo.par_iter().map(|t| { let d = recorte(data, ww, *t); let c = to_lab(&d, t[2] * t[3]); (noise_of(&c, t[2], t[3]), noise_near(&c, t[2], t[3])) }).collect::<Vec<_>>());    }
    let med = |mut a: Vec<f64>| -> f64 { a.sort_by(|p, q| cmpf(*p, *q)); a[a.len() >> 1] };
    let sg_far = med(sg.iter().map(|v| v.0).collect()); let sg_near = med(sg.iter().map(|v| v.1).collect());
    let sigma = sg_far; let ruido = Ruido { s: sg_far, e: max(sg_far, sg_near), c: opts.jpeg }; marca("ruido");
    let tau = if opts.planas { max(8.0, 6.0 * sigma) } else { max(1.5, 3.0 * sigma) }; let min_pix = max(3.0, round(4.0 + 2.0 * sigma)); let q = max(0.4, tau / 3.0);
    // 2. muestras de color de toda la imagen y color del borde, en el orden de las teselas
    let mut bins: OMap<[f64; 4]> = OMap::new(); let mut border: [Vec<f64>; 3] = [vec![], vec![], vec![]];
    let st = (round(max(ww as f64, hh as f64) / 1024.0) as usize).max(1);
    let mut pendientes = &tiles[..];
    while !pendientes.is_empty() {
        // Las imágenes ruidosas conservan tanto Lab original como filtrado.
        let lote = crate::equipo::preprocesar(area_max, if sigma > 0.35 { 56 } else { 32 });
        let (grupo, resto) = pendientes.split_at(lote.min(pendientes.len()));
        pendientes = resto;
        let preps: Vec<Prep> = grupo.par_iter().map(|t| { let r = win(t); prep(&recorte(data, ww, r), r[2], r[3], sigma) }).collect();
        for (t, p) in grupo.iter().zip(preps.iter()) {
            let r = win(t);
            add_bins(p, &mut bins, q, [t[0] - r[0], t[1] - r[1], t[0] - r[0] + t[2], t[1] - r[1] + t[3]]);
            let mut take = |x: usize, y: usize| { let i = (y - r[1]) * p.w + (x - r[0]); for cc in 0..3 { border[cc].push(p.c[cc][i] as f64); } };
            let mut x = t[0]; while x < t[0] + t[2] { if t[1] == 0 { take(x, 0); } if t[1] + t[3] == hh { take(x, hh - 1); } x += st; }
            let mut y = t[1]; while y < t[1] + t[3] { if t[0] == 0 { take(0, y); } if t[0] + t[2] == ww { take(ww - 1, y); } y += st; }
        }
    }
    marca("prep+bins");
    let bg_lab: Lab3 = { let mut r = [0f64; 3]; for cc in 0..3 { let mut a = border[cc].clone(); a.sort_by(|p, q| cmpf(*p, *q)); r[cc] = a[a.len() >> 1]; } r };
    // 3. paleta y poda sobre un mosaico de recortes de 1024 px repartidos por la imagen
    let p0 = cluster(&bins, tau, min_pix); marca("cluster");
    let pm = {
        let s = 1024usize;
        let crops: Vec<[usize; 4]> = pick(9).iter().map(|t| [t[0] + (t[2].saturating_sub(s) >> 1), t[1] + (t[3].saturating_sub(s) >> 1), s.min(t[2]), s.min(t[3])]).collect();
        let mw: usize = crops.iter().map(|c| c[2]).sum(); let mh = crops.iter().map(|c| c[3]).max().unwrap();
        let mut md = vec![255u8; mw * mh * 4]; let mut ox = 0;
        for c in &crops { let d = recorte(data, ww, *c); for y in 0..c[3] { md[(y * mw + ox) * 4..(y * mw + ox + c[2]) * 4].copy_from_slice(&d[y * c[2] * 4..(y + 1) * c[2] * 4]); } ox += c[2]; }
        prep(&md, mw, mh, sigma)
    };
    let p1 = complete(&pm.c, &pm.flat, pm.w, pm.h, &p0, ruido, tau, min_pix); marca("complete");
    let pp = prune_fid(&pm.c, &pm.flat, pm.w, pm.h, &p1, ruido, &bg_lab); let inks = pp.inks.clone(); let kk = inks.len(); marca("prune"); if kk == 0 { std::panic::panic_any(SinTintas); } drop(pm);
    // 4. orden: el fondo primero; las demás de mayor a menor superficie
    let mut area = vec![0f64; kk];
    for e in &bins.vals { area[nearest_ink(&inks, &[e[0] / e[3], e[1] / e[3], e[2] / e[3]])] += e[3]; }
    let bg_k = nearest_ink(&inks, &bg_lab);
    let mut rest: Vec<usize> = (0..kk).filter(|&k| k != bg_k).collect(); rest.sort_by(|&p, &q| cmpf(area[q], area[p]));
    let mut order = vec![bg_k]; order.extend(rest); let mut z = vec![0i32; kk]; for (i, &k) in order.iter().enumerate() { z[k] = i as i32; }
    // 5. reconstrucción por teselas, cada una recortada a su zona con 0,5 px de solape a la derecha y abajo
    // las teselas de cada grupo se preparan a la vez (asignación y zonas); el lienzo del navegador se acumula en su orden y
    // después cada tesela termina sus contornos con el lienzo que le toca. Mismo resultado que una tras otra.
    let mut elements: Vec<Element> = vec![]; let mut tol = 0f64; let mut lienzo = (1usize, 1usize);
    let ids: Vec<usize> = (0..tiles.len()).collect();
    // cuántas teselas a la vez se decide antes de cada grupo con la memoria libre de ese momento (las piezas ya hechas ocupan)
    let mut g0 = 0usize;
    while g0 < ids.len() {
        let lote_r = crate::equipo::teselas_a_la_vez((tile + 2 * mg) * (tile + 2 * mg), if ruido.c || sigma >= 0.15 { 1600 } else { 900 }).min(ids.len()-g0); crate::equipo::fijar_concurrentes(lote_r);
        let grupo = &ids[g0..(g0 + lote_r).min(ids.len())]; g0 += grupo.len();
        marca(&format!("grupo de {} teselas", grupo.len()));
        let fase: Vec<(Prep, Fase1)> = grupo.par_iter().map(|&ti| { let t = &tiles[ti]; let r = win(t); let p = prep(&recorte(data, ww, r), r[2], r[3], sigma); let f = reconstruct_a(&p, &inks, &z, bg_k, ruido, [r[0] as f64, r[1] as f64]); (p, f) }).collect();
        let mut bases = vec![];
        for (_, f) in &fase { bases.push(lienzo); lienzo = (lienzo.0.max(f.lienzo.0), lienzo.1.max(f.lienzo.1)); }
        let res: Vec<Recon> = fase.into_par_iter().zip(grupo.par_iter()).zip(bases.into_par_iter()).map(|(((p, f), &ti), base)| {
            let t = &tiles[ti]; let r = win(t);
            let core = [t[0] as f64, t[1] as f64, (t[0] + t[2]) as f64 + if t[0] + t[2] < ww { 0.5 } else { 0.0 }, (t[1] + t[3]) as f64 + if t[1] + t[3] < hh { 0.5 } else { 0.0 }];
            reconstruct_b(&p, f, &inks, &z, bg_k, ruido, [r[0] as f64, r[1] as f64], opts.tol_poli, Some(core), base)
        }).collect();
        for (rr, &ti) in res.into_iter().zip(grupo.iter()) { if ti == tiles.len() - 1 { tol = rr.tol; } for mut e in rr.elements { e.tile = ti; e.loops = vec![]; elements.push(e); } }
        marca(&format!("teselas {}/{}", grupo[grupo.len() - 1] + 1, tiles.len()));
    }
    crate::equipo::fijar_concurrentes(1);
    elements.sort_by(|a, b| z[a.ink].cmp(&z[b.ink]).then(a.tile.cmp(&b.tile)));
    let hx: Vec<String> = inks.iter().map(|k| hex(&to_srgb3(&k.lab))).collect();
    for e in elements.iter_mut() { e.fill = hx[e.ink].clone(); }
    Result_ { w: ww, h: hh, background: hx[bg_k].clone(), inks: hx, order, elements, sigma, tau, tintas: kk, descartadas: pp.discarded, added: p1.added, tol }
}

/// Lo que hace la app: teselas de 2048 px
pub fn analyze(data: &[u8], ww: usize, hh: usize, opts: &Opts) -> Result_ { analyze_tiled(data, ww, hh, opts, 2048) }

/// Volcado exacto (números como Number.prototype.toString) para comparar con V8
pub fn dump(r: &Result_) -> String {
    let mut s = format!("{} {} {}\n", r.w, r.h, r.background);
    for e in &r.elements { s.push_str(&e.fill); for p in &e.paths { s.push('|'); for (i, nd) in p.iter().enumerate() { if i > 0 { s.push(';'); } s.push_str(&jsm::num_str(nd.x)); s.push(','); s.push_str(&jsm::num_str(nd.y)); } } s.push('\n'); }
    s
}

/// Pico de memoria del proceso (VmHWM), solo para los diagnósticos de RECREAR_TIEMPOS.
pub fn pico_mb() -> u64 { std::fs::read_to_string("/proc/self/status").ok().and_then(|t| t.lines().find(|l| l.starts_with("VmHWM")).and_then(|l| l.split_whitespace().nth(1)).and_then(|v| v.parse::<u64>().ok())).map(|k| k / 1024).unwrap_or(0) }

/// La imagen no deja ninguna tinta (diminuta o sin colores que separar). La app web falla aquí con un error de JavaScript;
/// la versión de escritorio lo convierte en un mensaje claro (entrada::recrear).
pub struct SinTintas;
