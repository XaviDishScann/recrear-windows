//! La medida de la tipografía de un trozo de imagen: el mapa de tinta, el primer encaje de cada familia, el afinado
//! (tamaño, espaciado y sitio) y la elección entre familias y grosores. Es el buscador de tipografía de la app web
//! (inkMap, rough, score, refine, fitText y la medida de tinta y desenfoque de la lectura) llevado a Rust, con las
//! familias medidas en paralelo.
use crate::fuentes::{Cara, Familia};
use crate::lienzo::{recortar_escalar, Img, Tinta};
use rayon::prelude::*;
use std::cell::RefCell;
use std::sync::Arc;

#[inline] pub fn jround(x: f64) -> f64 { (x + 0.5).floor() }
#[inline] fn cdist(p: [f64; 3], q: [f64; 3]) -> f64 { (p[0] - q[0]).abs().max((p[1] - q[1]).abs()).max((p[2] - q[2]).abs()) }
#[inline] fn hyp3(a: f64, b: f64, c: f64) -> f64 { (a * a + b * b + c * c).sqrt() }

/// El mapa de tinta de un rectángulo (0..1), con el fondo y el color del texto.
#[derive(Clone)]
pub struct Mapa { pub ink: Vec<f32>, pub w: usize, pub h: usize, pub bg: [f64; 3], pub fg: [f64; 3], pub caja: Option<[i64; 4]>, pub contraste: f64 }

/// inkMap(src, r, k): el rectángulo a escala k, el fondo (el color más común del borde) y la tinta proyectada hacia el color del texto.
pub fn ink_map(src: &Img, rx: f64, ry: f64, rw: f64, rh: f64, k: f64) -> Mapa {
    let tw = (jround(rw * k) as i64).max(1) as usize; let th = (jround(rh * k) as i64).max(1) as usize;
    let im = if rx == 0.0 && ry == 0.0 && (rw - tw as f64).abs() < 1e-12 && (rh - th as f64).abs() < 1e-12 && src.w == tw && src.h == th { src.clone() } else { recortar_escalar(src, rx, ry, rw, rh, tw, th) };
    ink_map_img(&im)
}
/// La clave de color de la tinta (nativo); RECREAR_SIN_CLAVE la quita (como la web).
pub fn clave_on() -> bool { static C: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); *C.get_or_init(|| std::env::var_os("RECREAR_SIN_CLAVE").is_none()) }
pub fn ink_map_img(im: &Img) -> Mapa {
    let (tw, th) = (im.w, im.h); let p = &im.rgba; let n = tw * th;
    let q = |i: usize| ((p[i] as u32 >> 3) << 10) | ((p[i + 1] as u32 >> 3) << 5) | (p[i + 2] as u32 >> 3);
    // el histograma del borde, en el orden en que aparece cada color (como un Map de JS)
    let mut orden: Vec<u32> = Vec::new(); let mut cuenta = std::collections::HashMap::<u32, usize>::new();
    let mut add = |kk: u32| { let e = cuenta.entry(kk).or_insert(0); if *e == 0 { orden.push(kk); } *e += 1; };
    for x in 0..tw { for y in [0, th - 1] { add(q((y * tw + x) * 4)); } }
    for y in 0..th { for x in [0, tw - 1] { add(q((y * tw + x) * 4)); } }
    let (mut bk, mut bc) = (0u32, -1i64);
    for kk in &orden { let c = cuenta[kk] as i64; if c > bc { bc = c; bk = *kk; } }
    let bgq = [((bk >> 10) * 8 + 4) as f64, (((bk >> 5) & 31) * 8 + 4) as f64, ((bk & 31) * 8 + 4) as f64];
    let (mut bs, mut bn) = ([0f64; 3], 0usize);
    for i in 0..n { let x = i % tw; let y = i / tw; if x != 0 && y != 0 && x < tw - 1 && y < th - 1 { continue; } let j = i * 4;
        if cdist([p[j] as f64, p[j + 1] as f64, p[j + 2] as f64], bgq) <= 12.0 { bs[0] += p[j] as f64; bs[1] += p[j + 1] as f64; bs[2] += p[j + 2] as f64; bn += 1; } }
    let bg = if bn > 0 { [bs[0] / bn as f64, bs[1] / bn as f64, bs[2] / bn as f64] } else { bgq };
    let mut dist = vec![0f32; n];
    for i in 0..n { let j = i * 4; dist[i] = hyp3(p[j] as f64 - bg[0], p[j + 1] as f64 - bg[1], p[j + 2] as f64 - bg[2]) as f32; }
    let mut sorted = dist.clone(); sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let dm = sorted[((n as f64 * 0.995).floor() as usize).min(n - 1)] as f64; let dmax = if dm == 0.0 { 1.0 } else { dm };
    let (mut hr, mut hg, mut hb) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..n { if dist[i] as f64 >= dmax * 0.85 { let j = i * 4; hr.push(p[j]); hg.push(p[j + 1]); hb.push(p[j + 2]); } }
    let md = |a: &mut Vec<u8>| -> f64 { a.sort(); if a.is_empty() { 0.0 } else { a[a.len() >> 1] as f64 } };
    let fg = [md(&mut hr), md(&mut hg), md(&mut hb)];
    let v = [fg[0] - bg[0], fg[1] - bg[1], fg[2] - bg[2]]; let vv0 = v[0] * v[0] + v[1] * v[1] + v[2] * v[2]; let vv = if vv0 == 0.0 { 1.0 } else { vv0 };
    let mut ink = vec![0f32; n];
    let (mut x0, mut y0, mut x1, mut y1) = (tw as i64, th as i64, -1i64, -1i64);
    // nativo: tinta con clave de color. Un píxel lejos de la recta fondo→texto (una hoja verde junto a un texto negro, una foto)
    // no es tinta del texto; la web lo cuenta. RECREAR_SIN_CLAVE vuelve a lo de la web.
    let limpio = std::env::var_os("RECREAR_LIMPIA_INKMAP").is_some() && crate::afinar::fondo_limpio(im, 0, 0, tw, th, fg, bg);
    let clave = vv0 > 0.0 && clave_on() && !limpio; let lv = vv.sqrt(); let (o0, o1) = (0.15 * lv + 8.0, 0.3 * lv + 16.0);
    for i in 0..n { let j = i * 4;
        let d = [p[j] as f64 - bg[0], p[j + 1] as f64 - bg[1], p[j + 2] as f64 - bg[2]];
        let t0 = (d[0] * v[0] + d[1] * v[1] + d[2] * v[2]) / vv; let mut t = t0.clamp(0.0, 1.0);
        if clave && t > 0.0 { let r = [d[0] - t0 * v[0], d[1] - t0 * v[1], d[2] - t0 * v[2]]; let off = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt();
            if off >= o1 { t = 0.0; } else if off > o0 { t *= (o1 - off) / (o1 - o0); } }
        ink[i] = if t < 0.06 { 0.0 } else { t as f32 };
        if t > 0.4 { let x = (i % tw) as i64; let y = (i / tw) as i64; x0 = x0.min(x); x1 = x1.max(x); y0 = y0.min(y); y1 = y1.max(y); } }
    Mapa { ink, w: tw, h: th, bg, fg, caja: if x1 < 0 { None } else { Some([x0, y0, x1 + 1, y1 + 1]) }, contraste: vv.sqrt() }
}

/// inkBox: la caja de la tinta de un dibujo (alfa > 100).
pub fn ink_box(a: &[u8], w: usize, h: usize) -> Option<[i64; 4]> {
    let (mut x0, mut y0, mut x1, mut y1) = (w as i64, h as i64, -1i64, -1i64);
    for y in 0..h { for x in 0..w { if a[y * w + x] > 100 { let (xx, yy) = (x as i64, y as i64); x0 = x0.min(xx); x1 = x1.max(xx); y0 = y0.min(yy); y1 = y1.max(yy); } } }
    if x1 < 0 { None } else { Some([x0, y0, x1 + 1, y1 + 1]) }
}

/// Una familia para probar: la familia del catálogo, sus grosores y de dónde sale ('g' Google, 's' sistema, 'u' del usuario).
#[derive(Clone)]
pub struct Fam { pub f: Arc<Familia>, pub wts: Vec<u16>, pub src: char }
impl Fam { pub fn de(f: &Arc<Familia>) -> Fam { Fam { f: f.clone(), wts: f.pesos.clone(), src: f.src } } }

/// Una candidata: familia, grosor, tamaño, espaciado entre letras y origen de la línea base, con su nota.
#[derive(Clone)]
pub struct Cand { pub fam: Arc<Familia>, pub wt: u16, pub src: char, pub size: f64, pub sp: f64, pub x: f64, pub y: f64, pub sc: f64 }
impl Cand {
    pub fn cara(&self) -> Option<Arc<Cara>> { self.fam.cara(self.wt) }
    pub fn nombre(&self) -> &str { &self.fam.nombre }
    pub fn con_wt(&self, wt: u16) -> Cand { Cand { wt, ..self.clone() } }
}

thread_local! { static TINTA: RefCell<Tinta> = RefCell::new(Tinta::nueva(1, 1)); }

/// renderC: la candidata dibujada en negro en un lienzo de w×h; devuelve el alfa (0..255).
pub fn render(c: &Cand, w: usize, h: usize, text: &str) -> Vec<u8> {
    let Some(cara) = c.cara() else { return vec![0; w * h] };
    let p = cara.trazo(text, c.size, c.sp, c.x, c.y);
    TINTA.with(|t| { let mut t = t.borrow_mut(); t.medida(w, h); t.pintar(&p).to_vec() })
}
/// Igual que render pero sin copiar: llama a f con el alfa.
pub fn con_render<R>(c: &Cand, w: usize, h: usize, text: &str, f: impl FnOnce(&[u8]) -> R) -> R {
    let Some(cara) = c.cara() else { return f(&vec![0; w * h]) };
    let p = cara.trazo(text, c.size, c.sp, c.x, c.y);
    TINTA.with(|t| { let mut t = t.borrow_mut(); t.medida(w, h); f(t.pintar(&p)) })
}

/// score: la superposición suave (Σmin / Σmax) entre la tinta y la prueba dibujada.
pub fn score(c: &Cand, t: &Mapa, text: &str) -> f64 {
    con_render(c, t.w, t.h, text, |p| {
        let (mut mn, mut mx) = (0f64, 0f64);
        for i in 0..t.ink.len() { let a = t.ink[i] as f64; let b = p[i] as f64 / 255.0; if a < b { mn += a; mx += b; } else { mn += b; mx += a; } }
        if mx != 0.0 { mn / mx } else { 0.0 }
    })
}

/// measureText(text).width con la cara de la candidata.
pub fn ancho(c: &Cand, text: &str, size: f64) -> f64 { c.cara().map(|k| k.ancho(text, size, 0.0)).unwrap_or(0.0) }

/// rough: dibuja una vez a 80 px para ver la caja de su tinta y de ahí saca tamaño, espaciado y sitio (dos propuestas).
pub fn rough(fam: &Arc<Familia>, wt: u16, src: char, t: &Mapa, text: &str) -> Option<Cand> {
    let (s0, pad) = (80.0f64, 40.0f64);
    let cara = fam.cara(wt)?;
    let wd = (cara.ancho(text, s0, 0.0).ceil() + pad * 2.0).max(1.0) as usize; let ht = (s0 * 2.0) as usize;
    let c0 = Cand { fam: fam.clone(), wt, src, size: s0, sp: 0.0, x: pad, y: s0 * 1.4, sc: 0.0 };
    let b = con_render(&c0, wd, ht, text, |a| ink_box(a, wd, ht))?;
    let tb = t.caja?;
    let n = text.chars().count() as f64; let th = (tb[3] - tb[1]) as f64; let tw = (tb[2] - tb[0]) as f64;
    let size = s0 * th / (b[3] - b[1]) as f64; let cw = (b[2] - b[0]) as f64 * size / s0;
    let mut sp = if n > 1.0 { (tw - cw) / (n - 1.0) } else { 0.0 }; sp = sp.min(0.5 * size).max(-0.25 * size);
    let place = |sz: f64| (tb[0] as f64 - (b[0] as f64 - pad) * sz / s0, tb[1] as f64 + (s0 * 1.4 - b[1] as f64) * sz / s0);
    let (x1, y1) = place(size); let g1 = Cand { size, sp, x: x1, y: y1, ..c0.clone() };
    let s2 = s0 * tw / (b[2] - b[0]) as f64; let (x2, y2) = place(s2); let g2 = Cand { size: s2, sp: 0.0, x: x2, y: y2, ..c0 };
    Some(if score(&g1, t, text) >= score(&g2, t, text) { g1 } else { g2 })
}

fn r10(v: f64) -> f64 { jround(v * 10.0) / 10.0 }
fn r2(v: f64) -> f64 { jround(v * 2.0) / 2.0 }
/// refine: búsqueda por patrones (cada valor arriba y abajo, luego pasos a la mitad) y, al final, valores redondos si encajan igual.
pub fn refine(c: &Cand, t: &Mapa, text: &str) -> Cand {
    let mut best = c.clone(); best.sc = score(&best, t, text);
    let mut st = [best.size * 0.02, (best.size * 0.01).max(0.2), 0.5, 0.5]; // x, y, size, sp en el orden de JS: size, sp, x, y
    let get = |c: &Cand, k: usize| match k { 0 => c.x, 1 => c.y, 2 => c.size, _ => c.sp };
    let set = |c: &mut Cand, k: usize, v: f64| match k { 0 => c.x = v, 1 => c.y = v, 2 => c.size = v, _ => c.sp = v };
    let stk = |st: &[f64; 4], k: usize| match k { 0 => st[2], 1 => st[3], 2 => st[0], _ => st[1] };
    let try_t = |best: &mut Cand, cand: Cand| -> bool { let s2 = score(&cand, t, text); if s2 > best.sc + 1e-6 { *best = Cand { sc: s2, ..cand }; true } else { false } };
    for _lv in 0..6 {
        let (mut more, mut guard) = (true, 0);
        while more && { guard += 1; guard <= 12 } {
            more = false;
            for k in 0..4 { for g in [1.0, -1.0] { let mut q = best.clone(); set(&mut q, k, get(&best, k) + g * stk(&st, k)); if try_t(&mut best, q) { more = true; } } }
            for gx in [1.0, -1.0] { for gy in [1.0, -1.0] { let mut q = best.clone(); q.x = best.x + gx * st[2]; q.y = best.y + gy * st[3]; if try_t(&mut best, q) { more = true; } } }
        }
        for v in st.iter_mut() { *v /= 2.0; }
    }
    let snap_sp = |v: f64| if v.abs() < 0.15 { 0.0 } else { r10(v) };
    { let mut all = best.clone(); all.sp = snap_sp(best.sp); all.size = r2(best.size); all.x = r2(best.x); all.y = r2(best.y);
      let s2 = score(&all, t, text); if s2 >= best.sc - 0.003 { best = Cand { sc: s2, ..all }; } }
    for k in [3usize, 2, 0, 1] {
        let v = get(&best, k); let nv = match k { 3 => snap_sp(v), _ => r2(v) };
        if nv != v { let mut q = best.clone(); set(&mut q, k, nv); let s2 = score(&q, t, text); if s2 >= best.sc - 0.002 { best = Cand { sc: s2, ..q }; } }
    }
    best
}

fn near(ws: &[u16], w: u16) -> u16 { ws.iter().copied().reduce(|a, b| if (b as i32 - w as i32).abs() < (a as i32 - w as i32).abs() { b } else { a }).unwrap_or(w) }
fn ordenar_sc(v: &mut [Cand]) { v.sort_by(|a, b| b.sc.partial_cmp(&a.sc).unwrap_or(std::cmp::Ordering::Equal)); }

/// Lo que devuelve fitText: el mapa, la escala y las cinco mejores.
pub struct Encaje { pub t: Mapa, pub k: f64, pub list: Vec<Cand> }

/// fitText: todas las familias en un grosor normal y uno grueso; las 8 mejores en todos sus grosores; las 6 mejores, afinadas.
pub fn fit_text(src: &Img, rx: f64, ry: f64, rw: f64, rh: f64, text: &str, fams: &[Fam], wts1: bool) -> Encaje {
    let k = 1f64.min(640.0 / rw).min(180.0 / rh);
    let t = ink_map(src, rx, ry, rw, rh, k);
    if t.caja.is_none() { return Encaje { t, k, list: vec![] }; }
    let mut ph1: Vec<Cand> = fams.par_iter().map(|f| {
        let mut ws: Vec<u16> = if wts1 { f.wts.clone() } else { vec![near(&f.wts, 400), near(&f.wts, 700)] };
        let mut seen = Vec::new(); ws.retain(|w| if seen.contains(w) { false } else { seen.push(*w); true });
        ws.iter().filter_map(|&w| rough(&f.f, w, f.src, &t, text).map(|c| { let sc = score(&c, &t, text); Cand { sc, ..c } })).collect::<Vec<_>>()
    }).flatten().collect();
    ordenar_sc(&mut ph1);
    let mut top_f: Vec<Arc<Familia>> = Vec::new();
    for c in &ph1 { if !top_f.iter().any(|f| Arc::ptr_eq(f, &c.fam)) { top_f.push(c.fam.clone()); if top_f.len() == 8 { break; } } }
    let mut ph2 = ph1.clone();
    let extra: Vec<Cand> = top_f.par_iter().map(|fam| {
        let f = fams.iter().find(|q| Arc::ptr_eq(&q.f, fam)).unwrap();
        f.wts.iter().filter(|&&w| !ph1.iter().any(|c| Arc::ptr_eq(&c.fam, fam) && c.wt == w)).filter_map(|&w| rough(fam, w, f.src, &t, text).map(|c| { let sc = score(&c, &t, text); Cand { sc, ..c } })).collect::<Vec<_>>()
    }).flatten().collect();
    ph2.extend(extra);
    ordenar_sc(&mut ph2);
    let mut out: Vec<Cand> = ph2.iter().take(6).collect::<Vec<_>>().par_iter().map(|c| refine(c, &t, text)).collect();
    ordenar_sc(&mut out);
    let mut uniq: Vec<Cand> = Vec::new();
    for c in out { if !uniq.iter().any(|o| Arc::ptr_eq(&o.fam, &c.fam) && (o.sc - c.sc).abs() < 1e-7) { uniq.push(c); } }
    uniq.truncate(5);
    Encaje { t, k, list: uniq }
}

// ---- la tinta y el desenfoque (ocrInkMass, ocrBlur, ocrRendered, ocrSoft, ocrSigma)
pub struct Masa { pub m: f64, pub fg: [f64; 3], pub t: Vec<f32>, pub frac: f64 }
pub fn ink_mass(im: &Img, t: &Mapa) -> Masa {
    let n = im.w * im.h; let px = &im.rgba; let bg = t.bg;
    let m0: f64 = t.ink.iter().map(|&v| v as f64).sum();
    let dd: Vec<f32> = (0..n).map(|i| { let j = i * 4; hyp3(px[j] as f64 - bg[0], px[j + 1] as f64 - bg[1], px[j + 2] as f64 - bg[2]) as f32 }).collect();
    let frac = (0.2 * m0 / n as f64).min(0.01).max(0.0005);
    let mut so = dd.clone(); so.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let tp = so[((n as f64 * (1.0 - frac)).floor() as usize).min(n - 1)] as f64; let top = if tp == 0.0 { 1.0 } else { tp };
    let (mut acc, mut an) = ([0f64; 3], 0usize);
    for i in 0..n { if dd[i] as f64 >= top * 0.97 { let j = i * 4; acc[0] += px[j] as f64; acc[1] += px[j + 1] as f64; acc[2] += px[j + 2] as f64; an += 1; } }
    if an == 0 { return Masa { m: m0, fg: t.fg, t: t.ink.clone(), frac }; }
    let fg = [acc[0] / an as f64, acc[1] / an as f64, acc[2] / an as f64];
    let v = [fg[0] - bg[0], fg[1] - bg[1], fg[2] - bg[2]]; let v20 = v[0] * v[0] + v[1] * v[1] + v[2] * v[2]; let v2 = if v20 == 0.0 { 1.0 } else { v20 };
    let mut tt = vec![0f32; n]; let mut m = 0f64;
    for i in 0..n { let j = i * 4; let q = ((px[j] as f64 - bg[0]) * v[0] + (px[j + 1] as f64 - bg[1]) * v[1] + (px[j + 2] as f64 - bg[2]) * v[2]) / v2; if q >= 0.02 { tt[i] = q.min(1.0) as f32; m += tt[i] as f64; } }
    Masa { m, fg: [jround(fg[0]), jround(fg[1]), jround(fg[2])], t: tt, frac }
}
pub fn blur(a: &[f32], w: usize, h: usize, sg: f64) -> Vec<f32> {
    if sg < 0.3 { return a.to_vec(); }
    let r = (3.0 * sg).ceil() as i64; let mut k: Vec<f64> = (-r..=r).map(|i| (-(i * i) as f64 / (2.0 * sg * sg)).exp()).collect();
    let ks: f64 = k.iter().sum(); for v in k.iter_mut() { *v /= ks; }
    let mut b = vec![0f32; w * h]; let mut c = vec![0f32; w * h];
    for y in 0..h { for x in 0..w { let mut v = 0f64; for i in -r..=r { let xx = (x as i64 + i).max(0).min(w as i64 - 1) as usize; v += a[y * w + xx] as f64 * k[(i + r) as usize]; } b[y * w + x] = v as f32; } }
    for y in 0..h { for x in 0..w { let mut v = 0f64; for i in -r..=r { let yy = (y as i64 + i).max(0).min(h as i64 - 1) as usize; v += b[yy * w + x] as f64 * k[(i + r) as usize]; } c[y * w + x] = v as f32; } }
    c
}
pub fn rendered(c: &Cand, t: &Mapa, text: &str, sg: f64, frac: f64) -> (Vec<f32>, f64) {
    let n = t.w * t.h;
    let a0: Vec<f32> = con_render(c, t.w, t.h, text, |p| p.iter().map(|&v| v as f32 / 255.0).collect());
    let a = blur(&a0, t.w, t.h, sg);
    let mut so = a.clone(); so.sort_by(|x, y| x.partial_cmp(y).unwrap());
    let tp = so[((n as f64 * (1.0 - frac)).floor() as usize).min(n - 1)] as f64; let top = if tp == 0.0 { 1.0 } else { tp };
    let (mut s, mut k) = (0f64, 0usize); for &v in &a { if v as f64 >= top * 0.97 { s += v as f64; k += 1; } }
    let nm = if k > 0 { s / k as f64 } else { 1.0 };
    (a.iter().map(|&v| { let q = v as f64 / nm; if q >= 0.02 { q.min(1.0) as f32 } else { 0.0 } }).collect(), nm)
}
pub fn mass(c: &Cand, t: &Mapa, text: &str, sg: f64, frac: f64) -> f64 { rendered(c, t, text, sg, frac).0.iter().map(|&v| v as f64).sum() }
pub fn soft(a: &[f32], t: &[f32]) -> f64 {
    let (mut mn, mut mx) = (0f64, 0f64);
    for i in 0..a.len() { let u = t[i] as f64; let v = a[i] as f64; if u < v { mn += u; mx += v; } else { mn += v; mx += u; } }
    if mx != 0.0 { mn / mx } else { 0.0 }
}
pub fn sigma(c: &Cand, t: &Mapa, text: &str, im: &Masa) -> f64 {
    let (mut best, mut bs) = (0.0, -1.0);
    for sg in [0.0, 0.6, 1.2, 1.9, 2.8, 4.0] { let sc = soft(&rendered(c, t, text, sg, im.frac).0, &im.t); if sc > bs + 0.002 { bs = sc; best = sg; } }
    best
}
/// ocrCharX: dónde empieza y acaba la letra i (en px del mapa).
pub fn char_x(c: &Cand, text: &str, i: usize) -> (f64, f64) {
    let ch: Vec<char> = text.chars().collect();
    let a: String = ch[..i.min(ch.len())].iter().collect(); let b: String = ch[..(i + 1).min(ch.len())].iter().collect();
    (c.x + ancho(c, &a, c.size) + i as f64 * c.sp, c.x + ancho(c, &b, c.size) + i as f64 * c.sp)
}
/// ocrLocal: la superposición solo en las columnas [x0, x1).
pub fn local(c: &Cand, t: &Mapa, text: &str, x0: f64, x1: f64) -> f64 {
    con_render(c, t.w, t.h, text, |p| {
        let a = x0.floor().max(0.0) as usize; let b = (x1.ceil() as i64).min(t.w as i64).max(0) as usize; let (mut mn, mut mx) = (0f64, 0f64);
        for y in 0..t.h { for x in a..b { let i = y * t.w + x; let u = t.ink[i] as f64; let v = p[i] as f64 / 255.0; if u < v { mn += u; mx += v; } else { mn += v; mx += u; } } }
        if mx != 0.0 { mn / mx } else { 0.0 }
    })
}
pub fn hex(c: [f64; 3]) -> String { format!("#{:02X}{:02X}{:02X}", jround(c[0]).clamp(0.0, 255.0) as u8, jround(c[1]).clamp(0.0, 255.0) as u8, jround(c[2]).clamp(0.0, 255.0) as u8) }
