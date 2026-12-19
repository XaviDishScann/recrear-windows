//! La «Tipografía a medida» de index.html (tmRun): cada letra de una línea con su fuente, grosor, cursiva, tamaño y sitio,
//! elegidos por prueba y error contra la tinta del Original hasta encajar (objetivo 97 %). La medida es la de la web: las
//! letras dibujadas, desenfocadas como la imagen y normalizadas igual que su tinta, contra la tinta del Original
//! (superposición suave: Σ mín ÷ Σ máx). Los mismos pasos y en el mismo orden: recorte y tinta local (tmSetup, tmInkLocal),
//! partición de la tinta en letras (tmSegment), desenfoque (tmSigmaImg, tmSigma), lista corta por forma en todo el catálogo
//! (tmShortlist), una sola fuente y la tira entera (tmSingle, tmLineStr) y las pasadas letra a letra (tmLetter).
//! Las letras se dibujan con sus contornos exactos (sin la rejilla de cuartos de píxel del navegador).
use crate::editable::{maquetar, Caja};
use crate::fuentes::{Cara, Catalogo, Familia};
use crate::lienzo::{Img, Tinta};
use crate::ocr::{crop, Prop, Recorte};
use crate::tipografia::{blur, ink_map_img, Mapa};
use skia_safe::{Matrix, Path};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock, Mutex};

// ------------------------------------------------------------------------------------------------ estilos y letras
/// Un estilo: familia, grosor y cursiva.
#[derive(Clone)]
pub struct Estilo { pub fam: Arc<Familia>, pub wt: u16, pub it: bool }
impl Estilo {
    pub fn cara(&self) -> Option<Arc<Cara>> { self.fam.cara_estilo(self.wt, self.it) }
    fn clave(&self) -> (String, u16, bool) { (self.fam.nombre.clone(), self.wt, self.it) }
    fn mismo(&self, o: &Estilo) -> bool { self.fam.nombre == o.fam.nombre && self.wt == o.wt && self.it == o.it }
}
/// La caja de tinta de una letra en el recorte (y su grupo si venía pegada a otras).
#[derive(Clone, Copy, Debug)]
pub struct Tb { pub l: f64, pub r: f64, pub t: f64, pub b: f64, pub grp: Option<usize> }
/// Una letra (o una tira entera, en c) dibujada en el recorte: su estilo, tamaño, línea base y, si la tiene, su matriz.
#[derive(Clone)]
pub struct Letra { pub c: String, pub i: usize, pub st: Estilo, pub size: f64, pub x: f64, pub y: f64, pub tb: Option<Tb>, pub m: Option<[f64; 4]>, pub ls: f64, pub w: f64, pub gap: f64 }
impl Letra { fn con(&self, st: &Estilo) -> Letra { Letra { st: st.clone(), ..self.clone() } } }

// ------------------------------------------------------------------------------------------------ medidas de las letras
type K4 = (String, u16, bool, String);
static GBOX: LazyLock<Mutex<HashMap<K4, Option<GBox>>>> = LazyLock::new(Default::default);
static DESC: LazyLock<Mutex<HashMap<K4, Option<Arc<Desc>>>>> = LazyLock::new(Default::default);
static SBOX: LazyLock<Mutex<HashMap<K4, Option<[f64; 4]>>>> = LazyLock::new(Default::default);
thread_local! { static TINTA: RefCell<Tinta> = RefCell::new(Tinta::nueva(1, 1)); }

/// tmAdv: el avance de un texto en ese estilo
pub fn adv(st: &Estilo, ch: &str, size: f64) -> f64 { st.cara().map(|c| c.ancho(ch, size, 0.0)).unwrap_or(0.0) }
/// tmReal: ¿la fuente dibuja de verdad esa letra?
pub fn real(st: &Estilo, ch: &str) -> bool {
    let Some(c) = st.cara() else { return false; };
    ch.chars().all(|q| c.trozos.iter().any(|t| t.cubre(q as u32) && t.tiene(q as u32)))
}
#[derive(Clone, Copy, Debug)]
pub struct GBox { pub l: f64, pub r: f64, pub t: f64, pub b: f64, pub cx: f64, pub cy: f64 }
fn alfa(p: &Path, w: usize, h: usize) -> Vec<u8> { TINTA.with(|t| { let mut t = t.borrow_mut(); t.medida(w, h); t.pintar(p).to_vec() }) }
/// tmGlyphBox: la caja de tinta (alfa > 90) y el centro de tinta de una letra dibujada a 200 px, en em
pub fn glyph_box(st: &Estilo, ch: &str) -> Option<GBox> {
    let k = (st.fam.nombre.clone(), st.wt, st.it, ch.to_string());
    if let Some(b) = GBOX.lock().unwrap().get(&k) { return *b; }
    let b = (|| { let c = st.cara()?; let (s, w, h) = (200.0, 520usize, 420usize); let p = alfa(&c.trazo(ch, s, 0.0, 160.0, 300.0), w, h);
        let (mut x0, mut y0, mut x1, mut y1, mut m, mut mx, mut my) = (w as i64, h as i64, -1i64, -1i64, 0f64, 0f64, 0f64);
        for y in 0..h { for x in 0..w { let a = p[y * w + x] as f64; if a == 0.0 { continue; } m += a; mx += a * (x as f64 + 0.5); my += a * (y as f64 + 0.5);
            if a > 90.0 { x0 = x0.min(x as i64); x1 = x1.max(x as i64); y0 = y0.min(y as i64); y1 = y1.max(y as i64); } } }
        if x1 < 0 { return None; }
        Some(GBox { l: (x0 as f64 - 160.0) / s, r: (x1 as f64 + 1.0 - 160.0) / s, t: (y0 as f64 - 300.0) / s, b: (y1 as f64 + 1.0 - 300.0) / s, cx: (mx / m - 160.0) / s, cy: (my / m - 300.0) / s }) })();
    GBOX.lock().unwrap().insert(k, b); b
}
/// tmStrBox: la caja de tinta de una tira a 100 px (en em)
fn str_box(st: &Estilo, text: &str) -> Option<[f64; 4]> {
    let k = (st.fam.nombre.clone(), st.wt, st.it, text.to_string());
    if let Some(b) = SBOX.lock().unwrap().get(&k) { return *b; }
    let b = st.cara().and_then(|c| { let r = c.trazo(text, 100.0, 0.0, 0.0, 0.0).compute_tight_bounds(); if r.width() + 0.0 > 1.0 { Some([r.left as f64 / 100.0, r.right as f64 / 100.0, r.top as f64 / 100.0, r.bottom as f64 / 100.0]) } else { None } });
    SBOX.lock().unwrap().insert(k, b); b
}
const TN: usize = 20;
pub struct Desc { v: Vec<f32>, ar: f64 }
fn desc_of(get: &dyn Fn(usize, usize) -> f64, w: usize, h: usize) -> Option<Desc> {
    let (mut x0, mut y0, mut x1, mut y1) = (w as i64, h as i64, -1i64, -1i64);
    for y in 0..h { for x in 0..w { if get(x, y) > 0.4 { x0 = x0.min(x as i64); x1 = x1.max(x as i64); y0 = y0.min(y as i64); y1 = y1.max(y as i64); } } }
    if x1 < 0 { return None; }
    let (bw, bh) = ((x1 - x0 + 1) as f64, (y1 - y0 + 1) as f64); let s = bw.max(bh); let (ox, oy) = (x0 as f64 - (s - bw) / 2.0, y0 as f64 - (s - bh) / 2.0);
    let mut v = vec![0f32; TN * TN];
    for j in 0..TN { for i in 0..TN { let (mut a, mut n) = (0f64, 0f64); for yy in 0..3 { for xx in 0..3 {
        let xq = (ox + (i as f64 + (xx as f64 + 0.5) / 3.0) * s / TN as f64).floor(); let yq = (oy + (j as f64 + (yy as f64 + 0.5) / 3.0) * s / TN as f64).floor();
        if xq >= 0.0 && yq >= 0.0 && xq < w as f64 && yq < h as f64 { a += get(xq as usize, yq as usize); } n += 1.0; } } v[j * TN + i] = (a / n) as f32; } }
    let m: f64 = v.iter().map(|&q| q as f64).sum::<f64>() / v.len() as f64; let mut nn = 0f64;
    for q in v.iter_mut() { *q = (*q as f64 - m) as f32; nn += (*q as f64) * (*q as f64); } let nn = if nn.sqrt() == 0.0 { 1.0 } else { nn.sqrt() };
    for q in v.iter_mut() { *q = (*q as f64 / nn) as f32; }
    Some(Desc { v, ar: bw / bh })
}
fn desc(st: &Estilo, ch: &str) -> Option<Arc<Desc>> {
    let k = (st.fam.nombre.clone(), st.wt, st.it, ch.to_string());
    if let Some(d) = DESC.lock().unwrap().get(&k) { return d.clone(); }
    let d = st.cara().and_then(|c| { let (w, h) = (260usize, 200usize); let p = alfa(&c.trazo(ch, 96.0, 0.0, 70.0, 140.0), w, h); desc_of(&|x, y| p[y * w + x] as f64 / 255.0, w, h).map(Arc::new) });
    DESC.lock().unwrap().insert(k, d.clone()); d
}
fn dist(a: Option<&Desc>, b: Option<&Desc>) -> f64 { let (Some(a), Some(b)) = (a, b) else { return 9.0; }; let s: f64 = a.v.iter().zip(&b.v).map(|(p, q)| *p as f64 * *q as f64).sum(); (1.0 - s) + 0.6 * (a.ar / b.ar).ln().abs() }

// ------------------------------------------------------------------------------------------------ la tinta dibujada
const TM_HB: usize = 4096;
/// tmTop: el nivel por encima del cual queda la fracción frac de los píxeles
fn top(a: &[f32], frac: f64) -> f64 {
    let n = a.len(); let mut mx = 0f64; for &v in a { if v as f64 > mx { mx = v as f64; } } if !(mx > 0.0) { return 1.0; }
    let mut hist = vec![0u32; TM_HB]; let k = (TM_HB - 1) as f64 / mx; for &v in a { hist[((v as f64) * k) as usize] += 1; }
    let want = n as i64 - ((n as i64 - 1).min((n as f64 * (1.0 - frac)).floor() as i64)); let mut c = 0i64;
    for b in (0..TM_HB).rev() { c += hist[b] as i64; if c >= want { return (b as f64 / k).max(1e-9); } }
    1.0
}
fn trazo_letra(l: &Letra, ox: f64, oy: f64, f: f64) -> Option<Path> {
    let c = l.st.cara()?; let p = c.trazo(&l.c, l.size, l.ls, 0.0, 0.0);
    let mut m = Matrix::scale((f as f32, f as f32)); m.pre_translate(((l.x - ox) as f32, (l.y - oy) as f32));
    if let Some(q) = l.m { m.pre_concat(&Matrix::new_all(q[0] as f32, q[2] as f32, 0.0, q[1] as f32, q[3] as f32, 0.0, 0.0, 0.0, 1.0)); }
    Some(p.with_transform(&m))
}
/// tmInk: las letras dibujadas (a F× y promediadas), desenfocadas y normalizadas a su pico
pub fn ink(ls: &[Letra], ox: f64, oy: f64, w: usize, h: usize, sg: f64, frac: f64, f: usize) -> Vec<f32> {
    let (ww, hh) = (w * f, h * f);
    let ps: Vec<Path> = ls.iter().filter(|l| !(l.x + l.w + l.size * 2.0 < ox || l.x - l.size * 2.0 > ox + w as f64)).filter_map(|l| trazo_letra(l, ox, oy, f as f64)).collect();
    let n = w * h; let mut a0 = vec![0f32; n];
    TINTA.with(|t| { let mut t = t.borrow_mut(); t.medida(ww, hh); let p = t.pintar_varios(&ps);
        if f == 1 { for i in 0..n { a0[i] = p[i] as f32 / 255.0; } }
        else { let inv = 1.0 / (255.0 * (f * f) as f64); for y in 0..h { for yy in 0..f { let row = (y * f + yy) * ww; for x in 0..w { let mut s = 0u32; for xx in 0..f { s += p[row + x * f + xx] as u32; } a0[y * w + x] = (a0[y * w + x] as f64 + s as f64 * inv) as f32; } } } } });
    let a = blur(&a0, w, h, sg); let tp = top(&a, frac);
    let (mut s, mut k) = (0f64, 0f64); for &v in &a { if v as f64 >= tp * 0.97 { s += v as f64; k += 1.0; } }
    let nm = if k > 0.0 { s / k } else { 1.0 };
    a.iter().map(|&v| { let q = v as f64 / nm; if q >= 0.02 { q.min(1.0) as f32 } else { 0.0 } }).collect()
}

// ------------------------------------------------------------------------------------------------ la línea medida
/// Lo que se mide de una línea (S en la web).
#[derive(Clone)]
pub struct Linea {
    pub w: usize, pub h: usize, pub t: Vec<f32>, pub frac: f64, pub sg: f64, pub sg_img: Option<f64>, pub f: usize, pub k: f64, pub cxl: f64, pub cyl: f64, pub text: String,
    pub fg: [f64; 3], pub bg: [f64; 3], pub floor: f64, pub l0: Vec<Letra>, t2: Option<(Vec<f32>, usize, usize)>, ext: Option<[f64; 4]>, pub caja: [f64; 4], pub base: f64,
}
#[derive(Clone, Copy)]
pub struct Win { pub sc: f64, pub v: f64 }
/// tmWin: el encaje de una ventana de columnas
pub fn win(s: &Linea, ls: &[Letra], x0: f64, x1: f64, f: Option<usize>) -> Win {
    let x0 = 0i64.max(x0.floor() as i64) as usize; let x1 = (s.w as i64).min(x1.ceil() as i64).max(0) as usize; let w = 1usize.max(x1.saturating_sub(x0));
    let a = ink(ls, x0 as f64, 0.0, w, s.h, s.sg, s.frac, f.unwrap_or(s.f));
    let (mut mn, mut mx, mut ma, mut mt) = (0f64, 0f64, 0f64, 0f64);
    for y in 0..s.h { for x in 0..w { let xx = x0 + x; let u = if xx < s.w { s.t[y * s.w + xx] as f64 } else { 0.0 }; let v = a[y * w + x] as f64; ma += v; mt += u; if u < v { mn += u; mx += v; } else { mn += v; mx += u; } } }
    let sc = if mx > 0.0 { mn / mx } else { 0.0 }; let me = if mt > 1.0 && ma > 1.0 { (ma / mt).ln().abs() } else { 0.0 };
    Win { sc, v: sc - (me - 0.08).max(0.0) * 0.5 }
}
pub fn score(s: &Linea, ls: &[Letra]) -> f64 { win(s, ls, 0.0, s.w as f64, None).sc }
pub fn cols(l: &Letra) -> (f64, f64) {
    match l.tb { Some(tb) => { let m = 3f64.max(0.18 * (tb.b - tb.t)); (tb.l.min(l.x) - m, tb.r.max(l.x + adv(&l.st, &l.c, l.size)) + m) }
        None => { let m = l.size * 0.35; (l.x - m, l.x + adv(&l.st, &l.c, l.size) + m) } }
}
fn win_l(s: &Linea, ls: &[Letra], l: &Letra) -> Win { let (a, b) = cols(l); win(s, ls, a, b, None) }

/// tmBoxBlur: tres pasadas de caja de radio r, en el sitio
fn box_blur(a: &mut [f32], w: usize, h: usize, r: usize) {
    let mut b = vec![0f32; w * h];
    for _ in 0..3 {
        for y in 0..h { let o = y * w; let (mut s, mut n) = (0f64, 0f64); for x in 0..w.min(r) { s += a[o + x] as f64; n += 1.0; }
            for x in 0..w { if x + r < w { s += a[o + x + r] as f64; n += 1.0; } if x >= r + 1 { s -= a[o + x - r - 1] as f64; n -= 1.0; } b[o + x] = (s / n) as f32; } }
        for x in 0..w { let (mut s, mut n) = (0f64, 0f64); for y in 0..h.min(r) { s += b[y * w + x] as f64; n += 1.0; }
            for y in 0..h { if y + r < h { s += b[(y + r) * w + x] as f64; n += 1.0; } if y >= r + 1 { s -= b[(y - r - 1) * w + x] as f64; n -= 1.0; } a[y * w + x] = (s / n) as f32; } }
    }
}
/// tmFixCrop: lo de fuera de la imagen toma el color del píxel de dentro más cercano de su fila; devuelve qué es imagen
fn fix_crop(cr: &mut Recorte, iw: usize, ih: usize) -> Vec<u8> {
    let (w, h) = (cr.w, cr.h); let mut inside = vec![0u8; w * h]; let o = cr.back(0.5, 0.5); let ex = cr.back(1.5, 0.5); let ey = cr.back(0.5, 1.5);
    let (ax, ay, bx, by) = (ex[0] - o[0], ex[1] - o[1], ey[0] - o[0], ey[1] - o[1]); let mut any = false;
    for y in 0..h { let (mut xx, mut yy) = (o[0] + y as f64 * bx, o[1] + y as f64 * by); for x in 0..w { if xx >= 0.0 && yy >= 0.0 && xx < iw as f64 && yy < ih as f64 { inside[y * w + x] = 1; } else { any = true; } xx += ax; yy += ay; } }
    if !any { return inside; }
    let d = &mut cr.cv.rgba; let cp = |d: &mut Vec<u8>, from: usize, to: usize| { for k in 0..3 { d[to * 4 + k] = d[from * 4 + k]; } d[to * 4 + 3] = 255; };
    let (mut first, mut last) = (vec![-1i64; h], vec![-1i64; h]);
    for y in 0..h { for x in 0..w { if inside[y * w + x] != 0 { if first[y] < 0 { first[y] = x as i64; } last[y] = x as i64; } } }
    for y in 0..h { if first[y] < 0 { continue; } let (f, l) = (first[y] as usize, last[y] as usize); for x in 0..f { cp(d, y * w + f, y * w + x); } for x in l + 1..w { cp(d, y * w + l, y * w + x); } for x in f..=l { if inside[y * w + x] == 0 { cp(d, y * w + x - 1, y * w + x); } } }
    for y in 0..h { if first[y] < 0 { let mut yy = -1i64; let mut k = 1; while k < h && yy < 0 { if y >= k && first[y - k] >= 0 { yy = (y - k) as i64; } else if y + k < h && first[y + k] >= 0 { yy = (y + k) as i64; } k += 1; } if yy >= 0 { for x in 0..w { cp(d, yy as usize * w + x, y * w + x); } } } }
    inside
}
struct Local { fg: [f64; 3], t: Vec<f32>, frac: f64 }
/// tmInkLocal: la tinta con el fondo de cada sitio (estimado suave desde lo que no es letra)
fn ink_local(cv: &Img, tm: &Mapa, inside: &[u8], rr: f64, band: Option<[f64; 2]>) -> Local {
    let (w, h) = (cv.w, cv.h); let n = w * h; let p = &cv.rgba; let r = 3usize.max(rr.round() as usize);
    let (mut bg_r, mut bg_g, mut bg_b) = (vec![tm.bg[0] as f32; n], vec![tm.bg[1] as f32; n], vec![tm.bg[2] as f32; n]); let mut fg = tm.fg; let mut t = vec![0f32; n];
    let m0: f64 = tm.ink.iter().map(|&v| v as f64).sum(); let frac = 0.0005f64.max(0.01f64.min(0.2 * m0 / n as f64));
    let fit_bg = |mm: &mut Vec<f32>, bg_r: &mut Vec<f32>, bg_g: &mut Vec<f32>, bg_b: &mut Vec<f32>| -> bool {
        let (mut cr, mut cg, mut cb) = (vec![0f32; n], vec![0f32; n], vec![0f32; n]); let mut nm = 0;
        for i in 0..n { if mm[i] != 0.0 { cr[i] = p[4 * i] as f32; cg[i] = p[4 * i + 1] as f32; cb[i] = p[4 * i + 2] as f32; nm += 1; } }
        if (nm as f64) < n as f64 * 0.03 { return false; }
        box_blur(mm, w, h, r); box_blur(&mut cr, w, h, r); box_blur(&mut cg, w, h, r); box_blur(&mut cb, w, h, r);
        for i in 0..n { if mm[i] as f64 > 1e-3 { bg_r[i] = (cr[i] as f64 / mm[i] as f64) as f32; bg_g[i] = (cg[i] as f64 / mm[i] as f64) as f32; bg_b[i] = (cb[i] as f64 / mm[i] as f64) as f32; } } true };
    let fit_fg = |in_band: &dyn Fn(usize) -> bool, bg_r: &[f32], bg_g: &[f32], bg_b: &[f32], fg: &mut [f64; 3]| {
        let dd: Vec<f32> = (0..n).map(|i| if inside[i] != 0 && in_band(i) { ((p[4 * i] as f64 - bg_r[i] as f64).powi(2) + (p[4 * i + 1] as f64 - bg_g[i] as f64).powi(2) + (p[4 * i + 2] as f64 - bg_b[i] as f64).powi(2)).sqrt() as f32 } else { 0.0 }).collect();
        let tp = top(&dd, frac); let (mut acc, mut an) = ([0f64; 3], 0f64);
        for i in 0..n { if dd[i] > 0.0 && dd[i] as f64 >= tp * 0.97 { for k in 0..3 { acc[k] += p[4 * i + k] as f64; } an += 1.0; } }
        if an > 0.0 { *fg = acc.map(|v| v / an); } };
    if let Some(bd) = band { let (y0, y1) = (0i64.max(bd[0].floor() as i64) as usize, (h as i64).min(bd[1].ceil() as i64).max(0) as usize); let mut mm = vec![0f32; n];
        for i in 0..n { let y = i / w; if inside[i] != 0 && (y < y0 || y >= y1) { mm[i] = 1.0; } }
        if fit_bg(&mut mm, &mut bg_r, &mut bg_g, &mut bg_b) { fit_fg(&|i: usize| { let y = i / w; y >= y0 && y < y1 }, &bg_r, &bg_g, &bg_b, &mut fg); } }
    let ink_of = |t: &mut Vec<f32>, fg: &[f64; 3], bg_r: &[f32], bg_g: &[f32], bg_b: &[f32]| -> f64 { let mut m = 0f64;
        for i in 0..n { if inside[i] == 0 { t[i] = 0.0; continue; } let (vr, vg, vb) = (fg[0] - bg_r[i] as f64, fg[1] - bg_g[i] as f64, fg[2] - bg_b[i] as f64); let vv0 = vr * vr + vg * vg + vb * vb; let vv = if vv0 == 0.0 { 1.0 } else { vv0 };
            let q = ((p[4 * i] as f64 - bg_r[i] as f64) * vr + (p[4 * i + 1] as f64 - bg_g[i] as f64) * vg + (p[4 * i + 2] as f64 - bg_b[i] as f64) * vb) / vv; t[i] = if q >= 0.02 { q.min(1.0) as f32 } else { 0.0 }; m += t[i] as f64; } m };
    for _ in 0..2 {
        ink_of(&mut t, &fg, &bg_r, &bg_g, &bg_b);
        let mut hard: Vec<f32> = t.iter().map(|&v| if v > 0.2 { 1.0 } else { 0.0 }).collect(); box_blur(&mut hard, w, h, 2usize.max((r as f64 * 0.08).round() as usize));
        let mut mm: Vec<f32> = (0..n).map(|i| if inside[i] != 0 && (hard[i] as f64) < 0.01 { 1.0 } else { 0.0 }).collect();
        if !fit_bg(&mut mm, &mut bg_r, &mut bg_g, &mut bg_b) { break; }
        match band { Some(bd) => fit_fg(&|i: usize| { let y = (i / w) as f64; y >= bd[0] && y < bd[1] }, &bg_r, &bg_g, &bg_b, &mut fg), None => fit_fg(&|_| true, &bg_r, &bg_g, &bg_b, &mut fg) }
    }
    ink_of(&mut t, &fg, &bg_r, &bg_g, &bg_b);
    Local { fg: fg.map(|v| crate::tipografia::jround(v)), t, frac }
}
/// tmSegment: dónde está cada letra en la tinta (componentes conectados, unidos o partidos hasta tener tantos como letras)
fn segment(s: &mut Linea, ls: &[Letra], band: Option<[f64; 2]>) -> Option<Vec<Tb>> {
    let (ww, hh) = (s.w, s.h); let mut lab = vec![-1i64; ww * hh];
    #[derive(Clone, Copy)] struct Co { l: f64, r: f64, t: f64, b: f64, n: f64, m: f64, grp: Option<usize> }
    let mut comps: Vec<Co> = vec![];
    for i in 0..ww * hh {
        if s.t[i] < 0.45 || lab[i] >= 0 { continue; }
        let mut c = Co { l: ww as f64, r: -1.0, t: hh as f64, b: -1.0, n: 0.0, m: 0.0, grp: None }; let mut st = vec![i]; lab[i] = comps.len() as i64;
        while let Some(k) = st.pop() { let (x, y) = (k % ww, k / ww); c.n += 1.0; c.m += s.t[k] as f64; c.l = c.l.min(x as f64); c.r = c.r.max(x as f64); c.t = c.t.min(y as f64); c.b = c.b.max(y as f64);
            for dy in -1i64..=1 { for dx in -1i64..=1 { let (xx, yy) = (x as i64 + dx, y as i64 + dy); if xx < 0 || yy < 0 || xx >= ww as i64 || yy >= hh as i64 { continue; } let q = yy as usize * ww + xx as usize; if lab[q] < 0 && s.t[q] >= 0.45 { lab[q] = comps.len() as i64; st.push(q); } } } }
        c.r += 1.0; c.b += 1.0; comps.push(c);
    }
    let mut szs: Vec<f64> = ls.iter().map(|l| l.size).collect(); szs.sort_by(|a, b| a.partial_cmp(b).unwrap()); let szm = if szs.is_empty() { 1.0 } else { szs[szs.len() >> 1] };
    if let (Some(bd), false) = (band, comps.is_empty()) {
        let bh = bd[1] - bd[0]; let rule = |c: &Co| (c.r - c.l > 1.5 * szm && c.r - c.l > 12.0 * (c.b - c.t)) || (c.b - c.t >= 1.5 * bh && c.r - c.l <= 0.12 * (c.b - c.t));
        let own = |c: &Co| { let ov = c.b.min(bd[1]) - c.t.max(bd[0]); ov >= 0.4 * (c.b - c.t) && c.b - c.t <= 2.2 * bh && !rule(c) };
        let keep_m: f64 = comps.iter().filter(|c| own(c)).map(|c| c.m).sum(); let all_m: f64 = comps.iter().map(|c| c.m).sum();
        if keep_m >= 0.5 * all_m { let off: Vec<bool> = comps.iter().map(|c| !own(c)).collect();
            if off.iter().any(|&o| o) { let mut rm: Vec<u8> = (0..ww * hh).map(|i| (lab[i] >= 0 && off[lab[i] as usize]) as u8).collect();
                for _ in 0..2 { let r2 = rm.clone(); for y in 0..hh { for x in 0..ww { let i = y * ww + x; if r2[i] != 0 { continue; } if (x > 0 && r2[i - 1] != 0) || (x < ww - 1 && r2[i + 1] != 0) || (y > 0 && r2[i - ww] != 0) || (y < hh - 1 && r2[i + ww] != 0) { if lab[i] < 0 || off[lab[i] as usize] { rm[i] = 1; } } } } }
                for i in 0..ww * hh { if rm[i] != 0 { s.t[i] = 0.0; } }
                let mut k = comps.len(); while k > 0 { k -= 1; if off[k] { comps.remove(k); } } } }
    }
    let big = comps.iter().map(|c| c.n).fold(1.0, f64::max); let mut g: Vec<Co> = comps.iter().copied().filter(|c| c.n >= big * 0.004).collect();
    g.sort_by(|a, b| a.l.partial_cmp(&b.l).unwrap());
    let mut i = 0; while i < g.len() { let mut j = i + 1; while j < g.len() { let (a, b) = (g[i], g[j]); let ov = a.r.min(b.r) - a.l.max(b.l);
        if ov > 0.5 * (a.r - a.l).min(b.r - b.l) { g[i] = Co { l: a.l.min(b.l), r: a.r.max(b.r), t: a.t.min(b.t), b: a.b.max(b.b), n: a.n + b.n, m: a.m + b.m, grp: None }; g.remove(j); j = i + 1; } else { j += 1; } } i += 1; }
    let n = ls.len(); if g.is_empty() { return None; }
    while g.len() > n { let mut k = 0; for i in 1..g.len() { if g[i].n < g[k].n { k = i; } }
        let nb = if k == 0 { 1 } else if k == g.len() - 1 { k - 1 } else if g[k].l - g[k - 1].r < g[k + 1].l - g[k].r { k - 1 } else { k + 1 };
        let (lo, hi) = (k.min(nb), k.max(nb)); let (a, b) = (g[lo], g[hi]); g[lo] = Co { l: a.l.min(b.l), r: a.r.max(b.r), t: a.t.min(b.t), b: a.b.max(b.b), n: a.n + b.n, m: a.m + b.m, grp: None }; g.remove(hi); }
    if g.len() < n {
        let wexp: Vec<f64> = ls.iter().map(|l| 1f64.max(adv(&l.st, &l.c, l.size))).collect(); let gt: f64 = g.iter().map(|q| q.r - q.l).sum();
        let mut cnt: Vec<usize> = g.iter().map(|q| 1usize.max(((n as f64) * (q.r - q.l) / gt).round() as usize)).collect();
        while cnt.iter().sum::<usize>() > n { let mx = *cnt.iter().max().unwrap(); let k = cnt.iter().position(|&c| c == mx).unwrap(); cnt[k] -= 1; }
        while cnt.iter().sum::<usize>() < n { let (mut k, mut best) = (0, -1.0); for (i, q) in g.iter().enumerate() { let v = (q.r - q.l) / cnt[i] as f64; if v > best { best = v; k = i; } } cnt[k] += 1; }
        let mut out = vec![]; let mut li = 0;
        for (gi, q) in g.iter().enumerate() {
            let k = cnt[gi]; let ws = &wexp[li..li + k]; let sw: f64 = ws.iter().sum(); let (gl, gr, gtp, gb) = (q.l as usize, q.r as usize, q.t as usize, q.b as usize);
            let mut proj = vec![0f64; gr - gl]; for y in gtp..gb { for x in gl..gr { proj[x - gl] += s.t[y * ww + x] as f64; } }
            let (mut x0, mut acc) = (gl, 0f64);
            for qq in 0..k {
                let mut x1 = gr;
                if qq < k - 1 { acc += ws[qq]; let want = q.l + (q.r - q.l) * acc / sw; let span = (q.r - q.l) * ws[qq] / sw * 0.6; let pm = proj.iter().copied().fold(1e-6, f64::max);
                    let (mut bx, mut bv) = (want.round() as usize, f64::INFINITY); let a0 = ((x0 + 2) as f64).max((want - span).round()) as i64; let a1 = ((gr as i64 - 2) as f64).min((want + span).round()) as i64;
                    let mut x = a0; while x <= a1 { let v = proj[(x - gl as i64) as usize] / pm + 0.15 * (x as f64 - want).abs() / span.max(1.0); if v < bv { bv = v; bx = x as usize; } x += 1; } x1 = bx; }
                let (mut tt, mut bb) = (hh as f64, -1f64); for y in gtp..gb { for x in x0..x1 { if s.t[y * ww + x] >= 0.45 { tt = tt.min(y as f64); bb = bb.max(y as f64 + 1.0); } } }
                out.push(Co { l: x0 as f64, r: x1 as f64, t: if bb > tt { tt } else { q.t }, b: if bb > tt { bb } else { q.b }, n: 0.0, m: 0.0, grp: if k > 1 { Some(gi) } else { None } }); x0 = x1;
            }
            li += k;
        }
        g = out;
    }
    Some(g.iter().take(n).map(|c| Tb { l: c.l, r: c.r, t: c.t, b: c.b, grp: c.grp }).collect())
}
/// tmDenoise: el ruido del papel, medido lejos de las letras, se resta
fn denoise(s: &mut Linea) -> f64 {
    let n = s.t.len(); let mut hard: Vec<f32> = s.t.iter().map(|&v| if v > 0.25 { 1.0 } else { 0.0 }).collect(); box_blur(&mut hard, s.w, s.h, 2);
    let mut v = vec![]; let mut i = 0; while i < n { if (hard[i] as f64) < 1e-3 { v.push(s.t[i]); } i += 3; } if v.len() < 50 { return 0.0; }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap()); let fl = v[(v.len() as f64 * 0.98).floor() as usize] as f64; if fl < 0.01 { return 0.0; }
    for q in s.t.iter_mut() { *q = if *q as f64 <= fl { 0.0 } else { (1f64.min((*q as f64 - fl) / (1.0 - fl))) as f32 }; }
    fl
}
fn rise(t: &[f32], w: usize, h: usize) -> Option<f64> {
    let mut rs = vec![];
    let mut one = |get: &dyn Fn(usize, usize) -> f64, n: usize, m: usize| { for a in 0..n { let mut i = 0; while i + 1 < m {
        if get(a, i) >= 0.1 { i += 1; continue; } let mut j = i + 1; while j < m && get(a, j) < 0.1 { j += 1; } if j >= m { break; } let lo = j - 1; let mut k = j;
        while k < m && get(a, k) < 0.9 && get(a, k) >= 0.1 && k - lo < 14 { k += 1; }
        if k < m && k > lo && get(a, k) >= 0.9 && k - lo < 14 { let (v0, v1, u0, u1) = (get(a, lo), get(a, lo + 1), get(a, k - 1), get(a, k)); let x1 = lo as f64 + (0.1 - v0) / (v1 - v0).max(1e-6); let x9 = (k - 1) as f64 + (0.9 - u0) / (u1 - u0).max(1e-6); if x9 > x1 { rs.push(x9 - x1); } }
        i = k.max(i + 1); } } };
    one(&|y, x| t[y * w + x] as f64, h, w); one(&|y, x| t[y * w + w - 1 - x] as f64, h, w); one(&|x, y| t[y * w + x] as f64, w, h); one(&|x, y| t[(h - 1 - y) * w + x] as f64, w, h);
    if rs.len() < 24 { return None; } rs.sort_by(|a, b| a.partial_cmp(b).unwrap()); Some(rs[rs.len() >> 1])
}
const SG_G: [f64; 8] = [0.0, 0.35, 0.7, 1.05, 1.5, 2.1, 2.9, 4.0];
fn sigma_img(s: &Linea, ls: &[Letra]) -> Option<f64> {
    let rt = rise(&s.t, s.w, s.h)?; let mut r = vec![];
    for sg in SG_G { r.push(rise(&ink(ls, 0.0, 0.0, s.w, s.h, sg, s.frac, s.f), s.w, s.h)?); }
    if rt <= r[0] { return Some(0.0); } for k in 1..SG_G.len() { if rt <= r[k] { return Some(SG_G[k - 1] + (SG_G[k] - SG_G[k - 1]) * (rt - r[k - 1]) / (r[k] - r[k - 1]).max(1e-6)); } }
    Some(SG_G[SG_G.len() - 1])
}
/// tmSigma: el desenfoque que más parece la tinta (rejilla y sección áurea), sin alejarse medio píxel del medido en los bordes
pub fn sigma(s: &mut Linea, ls: &[Letra]) {
    if let Some(si) = s.sg_img { let s0 = s.sg; if score(s, ls) < 0.85 { s.sg = si; return; } s.sg = s0; }
    let mut f = |s: &mut Linea, sg: f64| { s.sg = sg; score(s, ls) };
    let (mut best, mut bv) = (0f64, -1f64); for sg in SG_G { let v = f(s, sg); if v > bv { bv = v; best = sg; } }
    let (mut a, mut b) = ((best - 0.45).max(0.0), best + 0.45); let g = (5f64.sqrt() - 1.0) / 2.0;
    let (mut c, mut d) = (b - g * (b - a), a + g * (b - a)); let (mut fc, mut fd) = (f(s, c), f(s, d));
    for _ in 0..10 { if fc > fd { b = d; d = c; fd = fc; c = b - g * (b - a); fc = f(s, c); } else { a = c; c = d; fc = fd; d = a + g * (b - a); fd = f(s, d); } }
    let m = (a + b) / 2.0; let fm = f(s, m); s.sg = if fm >= bv { m } else { best };
    if let Some(si) = s.sg_img { s.sg = (si - 0.5).max(0.0).max((si + 0.5).min(s.sg)); }
}

/// Los sitios de cada letra en la caja (tbStops), para una caja de una línea.
fn paradas(e: &Caja, cat: &Catalogo) -> (crate::editable::Maq, Vec<(usize, char, f64, f64, Estilo)>) {
    let l = maquetar(e, cat); let mut out = vec![]; let mut i = 0;
    for ln in &l.lines { for r in &ln.runs {
        let fam = cat.familia(&e.font).cloned(); let st = fam.map(|f| Estilo { fam: f, wt: e.wt, it: e.it });
        let tw = |s: &str| st.as_ref().map(|st| adv(st, s, r.size)).unwrap_or(0.0);
        let (mut base, mut word, mut k) = (0f64, String::new(), 0usize); let chars: Vec<char> = r.t.chars().collect();
        for &c in &chars { if c == ' ' || c == '\t' || word.is_empty() { base = if k > 0 { tw(&chars[..k].iter().collect::<String>()) } else { 0.0 }; word.clear(); }
            let x = r.x + base + if word.is_empty() { 0.0 } else { tw(&word) } + k as f64 * r.tr + r.ws * chars[..k].iter().filter(|c| **c == ' ').count() as f64; if let Some(st) = &st { out.push((i, c, x, ln.y - r.shift, st.clone())); } word.push(c); k += 1; i += 1; if c == ' ' || c == '\t' { word.clear(); } }
    } }
    (l, out)
}
/// tmSetup: el recorte de la línea, su tinta, sus letras de partida, su partición y su desenfoque
pub fn setup(src: &Img, e: &Caja, cat: &Catalogo) -> Result<(Linea, Vec<Letra>), String> {
    let (lay, stops) = paradas(e, cat); if lay.lines.len() != 1 { return Err("La tipografía a medida trabaja por líneas: deja la caja en una sola línea.".into()); }
    let ln = &lay.lines[0]; let [bx, by, bw, bh] = lay.caja; let ang = e.t.as_ref().map_or(0.0, |t| t.rot * std::f64::consts::PI / 180.0);
    let flat = ang.abs() < 1e-9;
    let (mut cxl, mut cyl) = (bx + bw / 2.0, by + bh / 2.0);
    // edAff: la caja girada alrededor del centro de su caja (pivot), con su desplazamiento
    let (cx0, cy0) = match e.t.as_ref() { Some(t) if !flat || t.dx != 0.0 || t.dy != 0.0 => { let (px, py) = (e.bb[0] + e.bb[2] / 2.0, e.bb[1] + e.bb[3] / 2.0); let (u, v) = (cxl - px, cyl - py); let (c, sn) = (ang.cos(), ang.sin()); (px + t.dx + u * c - v * sn, py + t.dy + u * sn + v * c) } _ => (cxl, cyl) };
    let mut p = Prop { cx: cx0, cy: cy0, w: bw, h: bh, ang, ..Default::default() };
    let k = if flat { 1.0 } else { 1f64.max(4f64.min(72.0 / ln.sz.max(1.0)).min(2600.0 / (bw + 0.7 * bh).max(1.0))) };
    let jr = crate::tipografia::jround;
    if flat { let w = 1f64.max(jr(bw + 0.7 * bh)); let h = 1f64.max(jr(bh * 1.7)); p.cx = w / 2.0 - jr(w / 2.0 - cx0); p.cy = h / 2.0 - jr(h / 2.0 - cy0); cxl += p.cx - cx0; cyl += p.cy - cy0; }
    let mut bh_e = bh;
    let cut = |p: &Prop, bh_e: f64| { let mut cr = crop(src, p, 0.35, k, 0.0); let inside = fix_crop(&mut cr, src.w, src.h); let tm = ink_map_img(&cr.cv);
        let im = ink_local(&cr.cv, &tm, &inside, 6f64.max(0.42 * ln.sz.min(bh_e) * k), Some([cr.h as f64 / 2.0 - k * bh_e / 2.0, cr.h as f64 / 2.0 + k * bh_e / 2.0])); (cr, tm, im) };
    let (mut cr, mut tm, mut im) = cut(&p, bh_e);
    let franja = |t: &[f32], w: usize, h: usize, x0: usize, x1: usize| -> (usize, usize, usize, f64) { let mut pr = vec![0f64; h]; for y in 0..h { for x in x0..x1 { pr[y] += t[y * w + x] as f64; } }
        let mut ym = 0; for y in 1..h { if pr[y] > pr[ym] { ym = y; } } let th = pr[ym] * 0.08; let (mut y0, mut y1, mut gap) = (ym, ym, 0usize);
        for y in (0..ym).rev() { if pr[y] > th { y0 = y; gap = 0; } else { gap += 1; if gap as f64 > 0.04 * h as f64 { break; } } }
        gap = 0; for y in ym + 1..h { if pr[y] > th { y1 = y; gap = 0; } else { gap += 1; if gap as f64 > 0.04 * h as f64 { break; } } } (ym, y0, y1, pr[ym]) };
    { let (w, h) = (cr.w, cr.h); let (_, y0, y1, pm) = franja(&im.t, w, h, (w as f64 * 0.1).floor() as usize, (w as f64 * 0.9).ceil() as usize);
      let h_ink = (y1 + 1 - y0) as f64 / k;
      if pm > 0.0 && h_ink > 3.0 && h_ink < 0.55 * bh_e {
        let mut dyc = ((y0 + y1 + 1) as f64 / 2.0 - h as f64 / 2.0) / k; bh_e = h_ink * 1.3; p.h = bh_e;
        if flat { let h2 = 1f64.max(jr(p.h * 1.7)); let cyn = h2 / 2.0 - jr(h2 / 2.0 - (p.cy + dyc)); let w2 = 1f64.max(jr(p.w + 0.7 * p.h)); let cxn = w2 / 2.0 - jr(w2 / 2.0 - p.cx); dyc = cyn - p.cy; p.cy = cyn; cxl += cxn - p.cx; p.cx = cxn; }
        else { p.cx += -ang.sin() * dyc; p.cy += ang.cos() * dyc; }
        cyl += dyc; (cr, tm, im) = cut(&p, bh_e);
      } }
    { let p0 = p.clone(); let ext = p.w.max(2.0 * bh_e); p.w = p0.w + 2.0 * ext; let (c2, _, i2) = cut(&p, bh_e); let (w, h, t) = (c2.w, c2.h, &i2.t);
      let y0 = 0f64.max((h as f64 / 2.0 - 0.5 * k * bh_e).floor()) as usize; let y1 = (h as f64).min((h as f64 / 2.0 + 0.5 * k * bh_e).ceil()) as usize;
      let mass: Vec<f64> = (0..w).map(|x| { let mut q = 0f64; for y in y0..y1 { let v = t[y * w + x] as f64; if v > 0.45 { q += v; } } q }).collect();
      let c0 = jr(w as f64 / 2.0 - k * p0.w / 2.0); let c1 = jr(w as f64 / 2.0 + k * p0.w / 2.0); let gg = 1.5 * k * bh_e;
      let mut runs: Vec<(usize, usize, f64)> = vec![]; let mut cur: Option<usize> = None; let mut gap = 0f64;
      for x in 0..w { if mass[x] > 0.0 { match cur { Some(ci) => { runs[ci].1 = x; runs[ci].2 += mass[x]; } None => { runs.push((x, x, mass[x])); cur = Some(runs.len() - 1); } } gap = 0.0; } else if cur.is_some() { gap += 1.0; if gap > gg { cur = None; } } }
      let mut best: Option<(usize, usize, f64)> = None; for r in &runs { if r.1 as f64 >= c0 && r.0 as f64 <= c1 && best.map_or(true, |b| r.2 > b.2) { best = Some(*r); } }
      if let Some((a, b, _)) = best {
        let wn = (b + 1 - a) as f64 / k + 0.1 * bh_e; let dc = ((a + b + 1) as f64 / 2.0 - w as f64 / 2.0) / k;
        p.w = (p0.w * 0.5).max(wn); p.cx = p0.cx + dc * ang.cos(); p.cy = p0.cy + dc * ang.sin(); cxl += dc;
        if flat { let w2 = 1f64.max(jr(p.w + 0.7 * bh_e)); let cxn = w2 / 2.0 - jr(w2 / 2.0 - p.cx); let h2 = 1f64.max(jr(p.h * 1.7)); let cyn = h2 / 2.0 - jr(h2 / 2.0 - p.cy); cxl += cxn - p.cx; cyl += cyn - p.cy; p.cx = cxn; p.cy = cyn; }
        (cr, tm, im) = cut(&p, bh_e);
      } else { p = p0; } }
    for _ in 0..10 {
        let (w, h) = (cr.w, cr.h); let (y0, y1) = ((h as f64 * 0.25).floor() as usize, (h as f64 * 0.8).ceil() as usize);
        let edge = |x: usize| { let mut v = 0f32; for y in y0..y1.min(h) { v = v.max(im.t[y * w + x]); } v > 0.45 };
        let l = edge(0) || (w > 1 && edge(1)); let r = edge(w - 1) || (w > 1 && edge(w - 2)); if !l && !r { break; }
        let add = (0.6 * bh_e).max(0.12 * bw) / k; let (dl, dr) = (if l { add } else { 0.0 }, if r { add } else { 0.0 });
        let d = (dr - dl) / 2.0; p.w += dl + dr; p.cx += d * ang.cos(); p.cy += d * ang.sin(); cxl += d;
        if flat { let w2 = 1f64.max(jr(p.w + 0.7 * bh_e)); let sx = jr(w2 / 2.0 - p.cx); p.cx = w2 / 2.0 - sx; }
        (cr, tm, im) = cut(&p, bh_e);
    }
    if flat { cxl = p.cx - (cx0 - (bx + bw / 2.0)); }
    let fwd = |x: f64, y: f64| [cr.w as f64 / 2.0 + k * (x - cxl), cr.h as f64 / 2.0 + k * (y - cyl)];
    let mut ls: Vec<Letra> = vec![];
    for (i, c, x, y, st) in &stops { if c.is_whitespace() { continue; } let [x, y] = fwd(*x, *y); ls.push(Letra { c: c.to_string(), i: *i, st: st.clone(), size: e.size * k, x, y, tb: None, m: None, ls: 0.0, w: 0.0, gap: 0.0 }); }
    if ls.is_empty() { return Err("La caja no tiene letras.".into()); }
    let f = if k >= 2.0 { 1 } else { 2usize.max(4usize.min((256.0 / (0.85 * ln.sz * k).max(1.0)).ceil() as usize)) };
    let mut s = Linea { w: cr.w, h: cr.h, t: im.t, frac: im.frac, sg: 0.0, sg_img: None, f, k, cxl, cyl, text: e.plain(), fg: im.fg, bg: tm.bg, floor: 0.0, l0: vec![], t2: None, ext: None, caja: lay.caja, base: ln.y };
    s.floor = denoise(&mut s); s.l0 = ls.clone();
    let mut szs: Vec<f64> = ls.iter().map(|l| l.size).collect(); szs.sort_by(|a, b| a.partial_cmp(b).unwrap()); let sz = szs[szs.len() >> 1];
    let (mut bt, mut bb) = (f64::INFINITY, f64::NEG_INFINITY);
    for l in &ls { let g = glyph_box(&l.st, &l.c); bt = bt.min(g.map_or(l.y - 0.75 * l.size, |g| l.y + g.t * l.size)); bb = bb.max(g.map_or(l.y, |g| l.y + g.b * l.size)); }
    let mut band = if bh_e < bh { [s.h as f64 / 2.0 - 0.55 * k * bh_e, s.h as f64 / 2.0 + 0.55 * k * bh_e] } else { [bt - 0.35 * sz, bb + 0.35 * sz] };
    { let (_, y0, y1, pm) = franja(&s.t, s.w, s.h, 0, s.w); if pm > 0.0 && y1 > y0 { let m = 0.2 * (y1 + 1 - y0) as f64; band = [y0 as f64 - m, (y1 + 1) as f64 + m]; } }
    if let Some(seg) = segment(&mut s, &ls, Some(band)) { if seg.len() == ls.len() { for (j, l) in ls.iter_mut().enumerate() { let tb = seg[j]; l.tb = Some(tb);
        if let Some(g) = glyph_box(&l.st, &l.c) { if g.b - g.t > 0.05 { let sz = (tb.b - tb.t) / (g.b - g.t); if sz > 0.0 { l.size = sz; l.x = tb.l - g.l * sz; l.y = tb.b - g.b * sz; } } } } } }
    match sigma_img(&s, &ls) { Some(sg) => { s.sg = sg; s.sg_img = Some(sg); } None => sigma(&mut s, &ls) }
    let _ = &tm; let _ = (bx, by);
    Ok((s, ls))
}

// ------------------------------------------------------------------------------------------------ las candidatas
static NOTEXT: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"^(Redacted|Redacted Script|Flow (Block|Circular|Rounded)|Linefont|Wavefont|Material (Icons|Symbols).*|Noto (Color )?Emoji|Noto Sans Symbols.*|Noto Music|Bitcount.*|.* Charted|Blaka Hollow|Libre Barcode.*|Rubik (Doodle|Maps|Puddles|Microbe|Spray Paint|Burned|Glitch|Wet Paint|Storm|Iso|Moonrocks|Vinyl|Scribble|Broken Fax|Lines|Pixels|Marker Hatch|80s Fade|Beastly|Bubbles|Distressed|Gemstones|Maze).*|Tiny5|Workbench|Sixtyfour.*|Kablammo|Nabla|Bungee (Hairline|Outline|Shade|Spice|Tint)|Zen Tokyo Zoo)$").unwrap());
/// tmCatalog: las familias del catálogo que dibujan letras
pub fn catalogo(cat: &Catalogo) -> Vec<Arc<Familia>> { cat.familias.iter().filter(|f| !NOTEXT.is_match(&f.nombre)).cloned().collect() }
fn near(ws: &[u16], w: u16) -> u16 { ws.iter().copied().fold(ws[0], |a, b| if (b as i32 - w as i32).abs() < (a as i32 - w as i32).abs() { b } else { a }) }
/// tmFaces: los estilos de unas familias (todos, o el normal y el negrita y su cursiva)
fn faces(fams: &[Arc<Familia>], all: bool) -> Vec<Estilo> {
    let mut out = vec![];
    for f in fams { if f.pesos.is_empty() { continue; } let n4 = near(&f.pesos, 400);
        let ws: Vec<u16> = if all { f.pesos.clone() } else { let mut v = vec![n4]; let n7 = near(&f.pesos, 700); if n7 != n4 { v.push(n7); } v };
        for wt in ws { out.push(Estilo { fam: f.clone(), wt, it: false }); if !f.pesos_it.is_empty() && (all || wt == n4) && f.pesos_it.contains(&wt) { out.push(Estilo { fam: f.clone(), wt, it: true }); } } }
    out
}
fn target_desc(s: &Linea, l: &Letra) -> Option<Desc> {
    if let Some(tb) = l.tb { let (x0, x1, y0, y1) = (0f64.max(tb.l.floor()) as usize, (s.w as f64).min(tb.r.ceil()) as usize, 0f64.max(tb.t.floor()) as usize, (s.h as f64).min(tb.b.ceil()) as usize);
        return desc_of(&|x, y| s.t[(y + y0) * s.w + x + x0] as f64, x1.saturating_sub(x0), y1.saturating_sub(y0)); }
    let x0 = 0f64.max((l.x - l.size * 0.08).floor()) as usize; let x1 = (s.w as f64).min((l.x + adv(&l.st, &l.c, l.size) + l.size * 0.08).ceil()) as usize;
    desc_of(&|x, y| s.t[y * s.w + x + x0] as f64, x1.saturating_sub(x0), s.h)
}
pub struct Corta { pub lists: Vec<Vec<String>>, pub faces: Vec<(Estilo, f64)> }
/// tmShortlist: las familias que mejor se parecen a cada letra, de todo el catálogo
pub fn shortlist(s: &Linea, ls: &[Letra], fams: &[Arc<Familia>], topn: usize) -> Corta {
    use rayon::prelude::*;
    let fc = faces(fams, false); let mut chars: Vec<String> = vec![]; for l in ls { if !chars.contains(&l.c) { chars.push(l.c.clone()); } }
    let tds: Vec<Option<Desc>> = ls.iter().map(|l| target_desc(s, l)).collect();
    let res: Vec<(Vec<f64>, bool)> = fc.par_iter().map(|c| { let mut dl = vec![f64::NAN; ls.len()]; let mut ok = true;
        for ch in &chars { if !real(c, ch) { ok = false; continue; } let d = desc(c, ch); for (j, l) in ls.iter().enumerate() { if &l.c == ch { dl[j] = dist(tds[j].as_ref(), d.as_deref()); } } } (dl, ok) }).collect();
    let mut best: Vec<HashMap<String, f64>> = vec![HashMap::new(); ls.len()]; let mut order: Vec<Vec<String>> = vec![vec![]; ls.len()]; let mut by_face = vec![];
    for (c, (dl, ok)) in fc.iter().zip(&res) {
        for j in 0..ls.len() { if dl[j].is_nan() { continue; } let e = best[j].entry(c.fam.nombre.clone()).or_insert_with(|| { order[j].push(c.fam.nombre.clone()); f64::INFINITY }); if dl[j] < *e { *e = dl[j]; } }
        if *ok { let tot: f64 = dl.iter().map(|v| if v.is_nan() { 2.0 } else { *v }).sum::<f64>() / ls.len() as f64; by_face.push((c.clone(), tot)); }
    }
    let lists = (0..ls.len()).map(|j| { let mut v: Vec<(String, f64)> = order[j].iter().map(|f| (f.clone(), best[j][f])).collect(); v.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap()); v.into_iter().take(topn).map(|q| q.0).collect() }).collect();
    by_face.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
    Corta { lists, faces: by_face }
}
#[derive(Clone, Copy)] struct Sub { t: f64, b: f64, cx: f64, cy: f64 }
/// tmInkSub: los bordes de arriba y abajo de la tinta de una letra (subpíxel) y su centro de tinta
fn ink_sub(s: &Linea, tb: &Tb) -> Sub {
    let w = s.w; let (x0, x1) = (0f64.max(tb.l.floor() - 1.0) as usize, (w as f64).min(tb.r.ceil() + 1.0) as usize); let (y0, y1) = (0f64.max(tb.t.floor() - 2.0) as usize, (s.h as f64).min(tb.b.ceil() + 2.0) as usize);
    let mut pp = vec![]; let (mut mx, mut m, mut mxs, mut mys) = (0f64, 0f64, 0f64, 0f64);
    for y in y0..y1 { let mut v = 0f64; for x in x0..x1 { let q = s.t[y * w + x] as f64; if q > v { v = q; } if q > 0.0 { m += q; mxs += q * (x as f64 + 0.5); mys += q * (y as f64 + 0.5); } } pp.push(v); if v > mx { mx = v; } }
    if !(mx > 0.0) || m == 0.0 { return Sub { t: tb.t, b: tb.b, cx: (tb.l + tb.r) / 2.0, cy: (tb.t + tb.b) / 2.0 }; }
    let hl = mx / 2.0; let (mut tp, mut bt) = (tb.t, tb.b);
    for k in 0..pp.len() { if pp[k] >= hl { tp = y0 as f64 + k as f64 + 0.5 - if k > 0 { (pp[k] - hl) / (pp[k] - pp[k - 1]).max(1e-6) } else { 0.5 }; break; } }
    for k in (0..pp.len()).rev() { if pp[k] >= hl { bt = y0 as f64 + k as f64 + 0.5 + if k < pp.len() - 1 { (pp[k] - hl) / (pp[k] - pp[k + 1]).max(1e-6) } else { 0.5 }; break; } }
    Sub { t: tp, b: bt, cx: mxs / m, cy: mys / m }
}
fn place(s: &Linea, ls: &[Letra], c: &Estilo) -> Vec<Letra> {
    ls.iter().map(|l| { let g = glyph_box(c, &l.c); let mut q = l.con(c); let (Some(g), Some(tb)) = (g, l.tb) else { return q; }; if !(g.b - g.t > 0.05) { return q; }
        let u = if tb.grp.is_none() { Some(ink_sub(s, &tb)) } else { None }; let sz = match u { Some(u) => (u.b - u.t) / (g.b - g.t), None => (tb.b - tb.t) / (g.b - g.t) };
        q.size = sz; match u { Some(u) => { q.x = u.cx - g.cx * sz; q.y = u.cy - g.cy * sz; } None => { q.x = tb.l - g.l * sz; q.y = tb.b - g.b * sz; } } q }).collect()
}
fn unify(ls: &[Letra]) -> Vec<Letra> {
    let mut ss: Vec<f64> = ls.iter().map(|l| l.size).collect(); ss.sort_by(|a, b| a.partial_cmp(b).unwrap()); let mut ys: Vec<f64> = ls.iter().map(|l| l.y).collect(); ys.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let (sz, y) = (ss[ss.len() >> 1], ys[ys.len() >> 1]);
    ls.iter().map(|l| if (l.size - sz).abs() / sz < 0.08 && (l.y - y).abs() < 0.06 * sz { Letra { size: sz, y, ..l.clone() } } else { l.clone() }).collect()
}
#[derive(Clone, Copy)] struct Pr { size: f64, x: f64, y: f64, tr: f64 }
fn row(ls: &[Letra], c: &Estilo, p: Pr) -> Vec<Letra> { let mut x = p.x; ls.iter().map(|l| { let q = Letra { size: p.size, x, y: p.y, ..l.con(c) }; x += adv(c, &l.c, p.size) + p.tr * p.size + l.gap * p.size; q }).collect() }
fn line_fit(s: &Linea, ls: &mut Vec<Letra>, c: &Estilo) -> (Vec<Letra>, f64) {
    let l0 = if s.l0.is_empty() { ls.clone() } else { s.l0.clone() };
    for j in 0..ls.len().saturating_sub(1) { let (a, b) = (&l0[j], &l0[j + 1]); ls[j].gap = 0f64.max((b.x - a.x - adv(&a.st, &a.c, a.size)) / a.size); }
    let g0 = glyph_box(c, &ls[0].c); let mut hs: Vec<f64> = ls.iter().map(|l| { let g = glyph_box(c, &l.c); match (g, l.tb) { (Some(g), Some(tb)) => (tb.b - tb.t) / (g.b - g.t).max(0.05), _ => l.size } }).collect(); hs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let hm = hs[hs.len() >> 1];
    let mut p = Pr { size: hm, x: match ls[0].tb { Some(tb) => tb.l - g0.map_or(0.0, |g| g.l * hm), None => ls[0].x }, y: ls[ls.len() / 2].y, tr: 0.0 }; let mut best = score(s, &row(ls, c, p));
    let mut st = [p.size * 0.03, 0.5f64.max(p.size * 0.02), 0.5f64.max(p.size * 0.02), 0.01];
    for _ in 0..4 { let mut more = true; let mut guard = 0; while more && guard < 8 { guard += 1; more = false; for k in 0..4 { for sg in [1.0, -1.0] { let mut q = p; match k { 0 => q.size += sg * st[0], 1 => q.x += sg * st[1], 2 => q.y += sg * st[2], _ => q.tr += sg * st[3] }; let v = score(s, &row(ls, c, q)); if v > best + 1e-6 { p = q; best = v; more = true; } } } } for v in st.iter_mut() { *v /= 2.0; } }
    (row(ls, c, p).into_iter().map(|mut l| { l.gap = 0.0; l }).collect(), best)
}

// ---- la tira entera
#[derive(Clone, Copy)] struct Ext { l: f64, r: f64, g: [f64; 4], n: usize }
#[derive(Clone, Copy)] pub struct PStr { pub size: f64, pub x: f64, pub y: f64, pub ls: f64, pub wt: u16, ext: Option<Ext> }
#[derive(Clone)] pub struct Uni { pub c: Estilo, pub p: PStr, pub sc: f64, pub lr: Vec<Letra> }
fn es_esp(c: char) -> bool { c == ' ' || c == '\t' || c == '\u{a0}' }
fn str_letters(s: &Linea, c: &Estilo, p: &PStr, ls: &[Letra]) -> Vec<Letra> {
    let c = Estilo { wt: p.wt, ..c.clone() }; let chars: Vec<char> = s.text.chars().collect(); let mut out = vec![]; let mut pre = String::new(); let mut n = 0;
    for (k, &ch) in chars.iter().enumerate() { if !es_esp(ch) { let l0 = ls.get(n); out.push(Letra { c: ch.to_string(), i: l0.map_or(k, |l| l.i), tb: l0.and_then(|l| l.tb), st: c.clone(), size: p.size, x: p.x + if pre.is_empty() { 0.0 } else { adv(&c, &pre, p.size) } + k as f64 * p.ls, y: p.y, m: None, ls: 0.0, w: 0.0, gap: 0.0 }); n += 1; } pre.push(ch); }
    out
}
fn str_of(s: &Linea, c: &Estilo, p: &PStr) -> Letra { let c = Estilo { wt: p.wt, ..c.clone() }; let n = s.text.chars().count(); let w = adv(&c, &s.text, p.size) + n as f64 * p.ls.max(0.0); Letra { c: s.text.clone(), i: 0, st: c, size: p.size, x: p.x, y: p.y, tb: None, m: None, ls: p.ls, w, gap: 0.0 } }
fn score_lo(s: &mut Linea, lr: &[Letra]) -> f64 {
    if s.t2.is_none() { let (w2, h2) = (s.w.div_ceil(2), s.h.div_ceil(2)); let mut t2 = vec![0f32; w2 * h2]; for y in 0..s.h { for x in 0..s.w { t2[(y >> 1) * w2 + (x >> 1)] += s.t[y * s.w + x] / 4.0; } } s.t2 = Some((t2, w2, h2)); }
    let (t2, w2, h2) = s.t2.as_ref().unwrap(); let l2: Vec<Letra> = lr.iter().map(|l| Letra { size: l.size / 2.0, x: l.x / 2.0, y: l.y / 2.0, ls: l.ls / 2.0, w: l.w / 2.0, ..l.clone() }).collect();
    let a = ink(&l2, 0.0, 0.0, *w2, *h2, s.sg / 2.0, s.frac, 1); let (mut mn, mut mx) = (0f64, 0f64);
    for i in 0..a.len() { let (u, v) = (t2[i] as f64, a[i] as f64); if u < v { mn += u; mx += v; } else { mn += v; mx += u; } } if mx > 0.0 { mn / mx } else { 0.0 }
}
fn ext_of(s: &mut Linea, ls: &[Letra]) -> Option<[f64; 4]> {
    if let Some(e) = s.ext { return Some(e); } let tbs: Vec<Tb> = ls.iter().filter_map(|l| l.tb).collect(); if tbs.is_empty() { return None; }
    let l0 = tbs.iter().map(|b| b.l).fold(f64::INFINITY, f64::min); let r0 = tbs.iter().map(|b| b.r).fold(f64::NEG_INFINITY, f64::max); let t0 = tbs.iter().map(|b| b.t).fold(f64::INFINITY, f64::min); let b0 = tbs.iter().map(|b| b.b).fold(f64::NEG_INFINITY, f64::max);
    let w = s.w; let (x0, x1, y0, y1) = (0f64.max(l0.floor() - 3.0) as usize, (w as f64).min(r0.ceil() + 3.0) as usize, 0f64.max(t0.floor() - 3.0) as usize, (s.h as f64).min(b0.ceil() + 3.0) as usize);
    let (mut cm, mut rm) = (vec![0f64; x1 - x0], vec![0f64; y1 - y0]); for y in y0..y1 { for x in x0..x1 { let v = s.t[y * w + x] as f64; if v > cm[x - x0] { cm[x - x0] = v; } if v > rm[y - y0] { rm[y - y0] = v; } } }
    let cross = |a: &[f64], off: usize, first: bool| -> Option<f64> { let mx = a.iter().copied().fold(0.0, f64::max); if !(mx > 0.0) { return None; } let hl = mx / 2.0; let n = a.len();
        if first { for k in 0..n { if a[k] >= hl { return Some(off as f64 + k as f64 + 0.5 - if k > 0 { (a[k] - hl) / (a[k] - a[k - 1]).max(1e-6) } else { 0.5 }); } } }
        else { for k in (0..n).rev() { if a[k] >= hl { return Some(off as f64 + k as f64 + 0.5 + if k < n - 1 { (a[k] - hl) / (a[k] - a[k + 1]).max(1e-6) } else { 0.5 }); } } } None };
    let e = match (cross(&cm, x0, true), cross(&cm, x0, false), cross(&rm, y0, true), cross(&rm, y0, false)) { (Some(l), Some(r), Some(t), Some(b)) => [l, r, t, b], _ => [l0, r0, t0, b0] };
    s.ext = Some(e); Some(e)
}
fn str_init(s: &mut Linea, c: &Estilo, ls: &[Letra]) -> Option<PStr> {
    let [l, r, t, b] = ext_of(s, ls)?; let g = str_box(c, &s.text)?; if !(g[3] - g[2] > 0.05) || !(g[1] - g[0] > 0.05) { return None; }
    let size = (b - t) / (g[3] - g[2]); let n = s.text.chars().count(); let nat = (g[1] - g[0]) * size; let lsp = if n > 1 { (r - l - nat) / (n - 1) as f64 } else { 0.0 };
    Some(PStr { size, x: l - g[0] * size, y: b - g[3] * size, ls: lsp, wt: c.wt, ext: Some(Ext { l, r, g, n }) })
}
/// tmLineStr: la línea como una tira de texto en ese estilo: tamaño, inicio, línea base y espaciado
fn line_str(s: &mut Linea, ls: &[Letra], c: &Estilo, p0: Option<PStr>, levels: usize) -> Option<Uni> {
    if s.text.is_empty() || ls.is_empty() || !ls.iter().all(|l| real(c, &l.c)) { return None; }
    let chars: Vec<char> = s.text.chars().collect(); let n = chars.len(); let idx: Vec<usize> = (0..n).filter(|&k| !es_esp(chars[k])).collect(); if idx.len() != ls.len() { return None; }
    let w0 = |size: f64, k: usize| if k > 0 { adv(c, &chars[..k].iter().collect::<String>(), size) } else { 0.0 };
    let mut p = match p0 { Some(p) => p, None => {
        let mut ss: Vec<f64> = ls.iter().map(|l| l.size).collect(); ss.sort_by(|a, b| a.partial_cmp(b).unwrap()); let size = ss[ss.len() >> 1];
        let mut ys: Vec<f64> = ls.iter().map(|l| l.y).collect(); ys.sort_by(|a, b| a.partial_cmp(b).unwrap()); let y = ys[ys.len() >> 1];
        let r: Vec<(usize, f64)> = ls.iter().enumerate().map(|(j, l)| (idx[j], l.x - w0(size, idx[j]))).collect(); let mut sl = vec![];
        for a in 0..r.len() { for b in a + 1..r.len() { if r[b].0 != r[a].0 { sl.push((r[b].1 - r[a].1) / (r[b].0 as f64 - r[a].0 as f64)); } } }
        sl.sort_by(|a, b| a.partial_cmp(b).unwrap()); let lsp = if sl.is_empty() { 0.0 } else { sl[sl.len() >> 1] }; let mut x0s: Vec<f64> = r.iter().map(|q| q.1 - q.0 as f64 * lsp).collect(); x0s.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let mut p = PStr { size, y, ls: lsp, x: x0s[x0s.len() >> 1], wt: c.wt, ext: None };
        if let Some(q) = str_init(s, c, ls) { if score(s, &[str_of(s, c, &q)]) > score(s, &[str_of(s, c, &p)]) { p = q; } } p } };
    let e0 = p.ext.or(p0.and_then(|q| q.ext)).or(if levels >= 7 { str_init(s, c, ls).and_then(|q| q.ext) } else { None });
    let gs: Vec<GBox> = ls.iter().filter_map(|l| glyph_box(c, &l.c)).collect(); let cy = if gs.is_empty() { -0.35 } else { gs.iter().map(|g| (g.t + g.b) / 2.0).sum::<f64>() / gs.len() as f64 };
    let wn = w0(p.size, n); let sco = |s: &Linea, q: &PStr| score(s, &[str_of(s, c, q)]);
    let mut v = sco(s, &p); let mut st = [p.size * 0.01, 0.3f64.max(p.size * 0.006), 0.3f64.max(p.size * 0.006), 0.05f64.max(p.size * 0.004)];
    let mv = |p: &PStr, st: &[f64; 4], k: usize, sg: f64| -> PStr { let mut q = *p; match k { 4 => { q.x += sg * st[1]; if n > 1 { q.ls -= sg * st[1] / (n - 1) as f64; } } 0 => { let d = sg * st[0]; let dw = wn * d / p.size; q.size += d; q.y -= cy * d; q.x -= dw / 2.0; if n > 1 { q.ls -= dw / 2.0 / (n - 1) as f64; } } 1 => q.x += sg * st[1], 2 => q.y += sg * st[2], _ => q.ls += sg * st[3] } q };
    if p0.is_some() && levels < 7 { for v in st.iter_mut() { *v /= 4.0; } }
    if let (Some(ex), true) = (e0, levels >= 7) {
        let tie = |q: PStr| PStr { x: ex.l - ex.g[0] * q.size, ls: if ex.n > 1 { (ex.r - ex.l - (ex.g[1] - ex.g[0]) * q.size) / (ex.n - 1) as f64 } else { q.ls }, ..q };
        let mut stt = [p.size * 0.01, 0.3f64.max(p.size * 0.006)];
        let p00 = p; p = tie(p); v = sco(s, &p);
        for _ in 0..6 { let mut more = true; let mut guard = 0; while more && guard < 6 { guard += 1; more = false; for k in 0..2 { for sg in [1.0, -1.0] { let q = if k == 0 { tie(PStr { size: p.size + sg * stt[0], y: p.y - cy * sg * stt[0], ..p }) } else { tie(PStr { y: p.y + sg * stt[1], ..p }) }; let vq = sco(s, &q); if vq > v + 1e-6 { p = q; v = vq; more = true; } } } } for x in stt.iter_mut() { *x /= 2.0; } }
        { let mut q0 = PStr { ls: 0.0, x: ex.l - ex.g[0] * p00.size, ..p00 }; let mut v0 = sco(s, &q0); let mut s0 = [q0.size * 0.01, 0.3f64.max(q0.size * 0.006), 0.3f64.max(q0.size * 0.006)];
          for _ in 0..7 { let mut more = true; let mut guard = 0; while more && guard < 6 { guard += 1; more = false; for k in 0..3 { for sg in [1.0, -1.0] { let q = match k { 0 => PStr { size: q0.size + sg * s0[0], y: q0.y - cy * sg * s0[0], ..q0 }, 1 => PStr { x: q0.x + sg * s0[1], ..q0 }, _ => PStr { y: q0.y + sg * s0[2], ..q0 } }; let vq = sco(s, &q); if vq > v0 + 1e-6 { q0 = q; v0 = vq; more = true; } } } } for x in s0.iter_mut() { *x /= 2.0; } }
          if v0 > v { p = q0; v = v0; } }
        for x in st.iter_mut() { *x /= 8.0; }
    }
    for _ in 0..levels { let mut more = true; let mut guard = 0; while more && guard < 6 { guard += 1; more = false; for k in [0, 1, 2, 3, 4] { for sg in [1.0, -1.0] { let q = mv(&p, &st, k, sg); let vq = sco(s, &q); if vq > v + 1e-6 { p = q; v = vq; more = true; } } } } for x in st.iter_mut() { *x /= 2.0; } }
    let lr = vec![str_of(s, c, &p)]; Some(Uni { c: c.clone(), p, sc: v, lr })
}
pub struct Una { pub c: Estilo, pub ls: Vec<Letra>, pub sc: f64, pub uni: Option<Uni> }
/// tmSingle: una sola fuente para toda la línea (letra a letra, como línea entera y como tira)
fn single(s: &mut Linea, ls: &[Letra], short: &Corta, full: &[Estilo]) -> Option<Una> {
    let mut vote: Vec<(String, f64)> = vec![]; for lst in &short.lists { for (r, f) in lst.iter().enumerate() { let w = (lst.len() - r) as f64 / lst.len() as f64; match vote.iter_mut().find(|q| &q.0 == f) { Some(q) => q.1 += w, None => vote.push((f.clone(), w)) } } }
    let mut by_vote = vote.clone(); by_vote.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    let mut fams_top: Vec<String> = vec![]; for f in short.faces.iter().take(12).map(|f| f.0.fam.nombre.clone()).take(8).chain(by_vote.iter().take(8).map(|q| q.0.clone())) { if !fams_top.contains(&f) { fams_top.push(f); } } fams_top.truncate(14);
    let mut out: Vec<Una> = vec![];
    for fam in &fams_top { for c in full.iter().filter(|q| &q.fam.nombre == fam) { if !ls.iter().all(|l| real(c, &l.c)) { continue; } let l1 = place(s, ls, c); let l2 = unify(&l1); let (a, b) = (score(s, &l1), score(s, &l2)); out.push(if b >= a - 0.002 { Una { c: c.clone(), ls: l2, sc: b, uni: None } } else { Una { c: c.clone(), ls: l1, sc: a, uni: None } }); } }
    out.sort_by(|a, b| b.sc.partial_cmp(&a.sc).unwrap());
    for o in out.iter_mut().take(4) { let mut l2 = ls.to_vec(); let (r, sc) = line_fit(s, &mut l2, &o.c); if sc > o.sc { o.ls = r.into_iter().enumerate().map(|(j, l)| Letra { tb: ls[j].tb, ..l }).collect(); o.sc = sc; } }
    let mut seen = HashSet::new(); let mut tops = vec![]; for (k, o) in out.iter().enumerate() { if seen.insert(o.c.fam.nombre.clone()) { tops.push(k); if tops.len() >= 6 { break; } } }
    for &k in &tops { let o_ls = out[k].ls.clone(); let oc = out[k].c.clone(); let mut u = line_str(s, &o_ls, &oc, None, 7);
        if let Some(uu) = u.clone() { let mut best = uu; for c2 in full.iter().filter(|q| q.fam.nombre == oc.fam.nombre && !q.mismo(&oc)) { if !ls.iter().all(|l| real(c2, &l.c)) { continue; } if let Some(u2) = line_str(s, &o_ls, c2, Some(PStr { wt: c2.wt, ..best.p }), 3) { if u2.sc > best.sc { best = u2; } } } u = Some(best); }
        if let Some(u) = u { if out[k].uni.as_ref().map_or(true, |o| u.sc > o.sc) { out[k].uni = Some(u); } } }
    let best_u = out.iter().filter_map(|o| o.uni.as_ref()).map(|u| u.sc).fold(0.0, f64::max);
    if ls.iter().any(|l| l.tb.map_or(false, |t| t.grp.is_some())) || out.is_empty() || out[0].sc < 0.85 || best_u < 0.9 {
        let mut seen: HashSet<(String, u16, bool)> = out.iter().filter_map(|o| o.uni.as_ref()).map(|u| u.c.clave()).collect(); let mut cr = vec![];
        for (c, _) in &short.faces { if !ls.iter().all(|l| real(c, &l.c)) { continue; } if let Some(q) = str_init(s, c, ls) { let v = score_lo(s, &[str_of(s, c, &q)]); cr.push((c.clone(), q, v)); } }
        cr.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap()); let mut nn = 0;
        for (c, q, _) in cr { if nn >= 6 { break; } if !seen.insert(c.clave()) { continue; } nn += 1; if let Some(u) = line_str(s, ls, &c, Some(q), 7) { let l2 = str_letters(s, &c, &u.p, ls); out.push(Una { c: c.clone(), ls: l2, sc: 0.0, uni: Some(u) }); } }
    }
    out.sort_by(|a, b| b.sc.partial_cmp(&a.sc).unwrap());
    if out.is_empty() { return None; }
    let bu = out.iter().filter_map(|o| o.uni.clone()).fold(None::<Uni>, |acc, u| match acc { Some(a) if a.sc >= u.sc => Some(a), _ => Some(u) });
    let mut best = out.swap_remove(0); best.uni = bu; Some(best)
}

// ---- una letra
pub struct Mejor { pub q: Letra, pub v: f64, pub sc: f64 }
/// tmLetter: la letra j entre las candidatas: por forma y luego afinada en tamaño y sitio
pub fn letter(s: &Linea, ls: &[Letra], j: usize, cands: &[Estilo], fresh: f64, keep_n: usize) -> Mejor {
    use rayon::prelude::*;
    let l = &ls[j]; let (c0, c1) = cols(l); let cur = win(s, ls, c0, c1, None);
    let x0 = 0f64.max((l.x - l.size * 0.1).floor()) as usize; let x1 = (s.w as f64).min((l.x + adv(&l.st, &l.c, l.size) + l.size * 0.1).ceil()) as usize;
    let (mut bx0, mut bx1, mut by0, mut by1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
    for y in 0..s.h { for x in x0..x1 { if s.t[y * s.w + x] > 0.45 { bx0 = bx0.min(x as f64); bx1 = bx1.max(x as f64 + 1.0); by0 = by0.min(y as f64); by1 = by1.max(y as f64 + 1.0); } } }
    let tb = l.tb.or(if bx1 > bx0 { Some(Tb { l: bx0, r: bx1, t: by0, b: by1, grp: None }) } else { None });
    let ctr = tb.filter(|t| t.grp.is_none()).and_then(|tb| { let (xa, xb, ya, yb) = (0f64.max(tb.l.floor() - 1.0) as usize, (s.w as f64).min(tb.r.ceil() + 1.0) as usize, 0f64.max(tb.t.floor() - 1.0) as usize, (s.h as f64).min(tb.b.ceil() + 1.0) as usize); let (mut m, mut mx, mut my) = (0f64, 0f64, 0f64);
        for y in ya..yb { for x in xa..xb { let v = s.t[y * s.w + x] as f64; if v > 0.0 { m += v; mx += v * (x as f64 + 0.5); my += v * (y as f64 + 0.5); } } } if m > 0.0 { Some((mx / m, my / m)) } else { None } });
    let try_c = |c: &Estilo| -> Vec<Letra> { let base = Letra { st: c.clone(), ..l.clone() }; let (Some(g), Some(tb)) = (glyph_box(c, &l.c), tb) else { return vec![base]; };
        let u = l.tb.filter(|t| t.grp.is_none()).map(|t| ink_sub(s, &t)); let (gh, gw) = (g.b - g.t, g.r - g.l); let th = u.map_or(tb.b - tb.t, |u| u.b - u.t); let tw = tb.r - tb.l;
        let size = if gh > 0.05 && th > 2.0 { th / gh } else if gw > 0.05 { tw / gw } else { l.size }; let s2 = (l.size * 0.4).max((l.size * 2.5).min(size));
        let mut out = vec![Letra { size: s2, x: tb.l - g.l * s2, y: tb.b - g.b * s2, ..base.clone() }]; if let Some((cx, cy)) = ctr { out.push(Letra { size: s2, x: cx - g.cx * s2, y: cy - g.cy * s2, ..base }); } out };
    let mut a: Vec<(Letra, f64)> = cands.par_iter().filter(|c| real(c, &l.c)).map(|c| { let mut l2 = ls.to_vec(); let (mut q, mut v) = (None, f64::NEG_INFINITY); for z in try_c(c) { l2[j] = z.clone(); let r = win(s, &l2, c0, c1, Some(1)); if r.v > v { v = r.v; q = Some(z); } } (q.unwrap(), v) }).collect();
    a.sort_by(|p, q| q.1.partial_cmp(&p.1).unwrap());
    a.truncate(64usize.max(keep_n * 8));
    let mut k2: Vec<(Letra, f64)> = a.into_par_iter().map(|(q, _)| { let mut l2 = ls.to_vec(); l2[j] = q.clone(); let v = win(s, &l2, c0, c1, None).v; (q, v) }).collect();
    k2.sort_by(|p, q| q.1.partial_cmp(&p.1).unwrap());
    let mut keep: Vec<(Letra, f64)> = k2.into_iter().take(keep_n).collect(); if !keep.iter().any(|a| a.0.st.mismo(&l.st)) { keep.push((l.clone(), cur.v)); }
    let fam_o: HashSet<String> = ls.iter().enumerate().filter(|(k, _)| *k != j).map(|(_, z)| z.st.fam.nombre.clone()).collect(); let face_o: HashSet<(String, u16, bool)> = ls.iter().enumerate().filter(|(k, _)| *k != j).map(|(_, z)| z.st.clave()).collect();
    let pen_of = |q: &Letra| (if face_o.contains(&q.st.clave()) { 0.0 } else if fam_o.contains(&q.st.fam.nombre) { 0.002 } else { fresh }) + if q.st.fam.nombre.ends_with(" SC") { 0.001 } else { 0.0 };
    let res: Vec<(Letra, f64, f64)> = keep.par_iter().map(|(aq, _)| {
        let mut l2 = ls.to_vec(); let g = glyph_box(&aq.st, &l.c); let cur0 = g.map(|_| Letra { size: l.size, x: l.x, y: l.y, ..aq.clone() });
        let mut starts = vec![aq.clone()]; if let Some(c0q) = &cur0 { starts.push(c0q.clone()); starts.push(Letra { y: l.y, ..aq.clone() }); starts.push(Letra { x: l.x, ..aq.clone() }); }
        let (mut q, mut v, mut sc) = (aq.clone(), f64::NEG_INFINITY, 0.0); for s0 in starts { l2[j] = s0.clone(); let rr = win(s, &l2, c0, c1, None); if rr.v > v { v = rr.v; sc = rr.sc; q = s0; } }
        l2[j] = q.clone(); let mut st = [q.size * 0.02, 0.4f64.max(q.size * 0.012), 0.4f64.max(q.size * 0.012)]; let gq = glyph_box(&q.st, &l.c);
        let mv = |q: &Letra, st: &[f64; 3], k: usize, sg: f64| -> Letra { let mut t = q.clone(); match k { 0 => { let d = sg * st[0]; t.size += d; t.x -= gq.map_or(0.0, |g| g.cx) * d; t.y -= gq.map_or(0.0, |g| g.cy) * d; } 1 => t.x += sg * st[1], 2 => t.y += sg * st[2], 3 => { t.x += sg * st[1]; t.y += sg * st[2]; } _ => { t.x += sg * st[1]; t.y -= sg * st[2]; } } t };
        let mut lv = 0; while lv < 8 && st[1] >= 0.025 { let mut more = true; let mut guard = 0; while more && guard < 6 { guard += 1; more = false; for k in 0..5 { for sg in [1.0, -1.0] { let t = mv(&q, &st, k, sg); l2[j] = t.clone(); let rr = win(s, &l2, c0, c1, None); if rr.v > v + 1e-6 { q = t; v = rr.v; sc = rr.sc; more = true; } else { l2[j] = q.clone(); } } } } for x in st.iter_mut() { *x /= 2.0; } lv += 1; }
        for (ki, k) in [(1usize, 1usize), (2, 2), (0, 0)] { let hh = st[ki] * 2.0; st[ki] = hh; let tm = mv(&q, &st, k, -1.0); let tp = mv(&q, &st, k, 1.0); l2[j] = tm; let vm = win(s, &l2, c0, c1, None).v; l2[j] = tp; let vp = win(s, &l2, c0, c1, None).v; l2[j] = q.clone(); st[ki] = hh / 2.0;
            let den = vm - 2.0 * v + vp; if !(den < -1e-9) { continue; } let o = 0.5 * (vm - vp) / den; if !(o.abs() < 1.0) { continue; }
            st[ki] = hh * o; let t = mv(&q, &st, k, 1.0); st[ki] = hh / 2.0; l2[j] = t.clone(); let rr = win(s, &l2, c0, c1, None); if rr.v > v + 1e-7 { q = t; v = rr.v; sc = rr.sc; } else { l2[j] = q.clone(); } }
        (q, v, sc) }).collect();
    let mut best = Mejor { q: l.clone(), v: cur.v - pen_of(l), sc: cur.sc };
    for (q, v, sc) in res { let same = q.st.mismo(&l.st); let pen = pen_of(&q) + if same { 0.0 } else { 2e-4 }; if v - pen > best.v + 1e-6 { best = Mejor { q, v: v - pen, sc }; } }
    best
}
/// tmResplit: las letras pegadas, partidas otra vez donde acaba la tinta de la ya encajada
fn resplit(s: &Linea, ls: &mut [Letra]) -> HashSet<usize> {
    let inkx = |l: &Letra| glyph_box(&l.st, &l.c).map(|g| (l.x + g.l * l.size, l.x + g.r * l.size)); let mut moved = HashSet::new();
    for j in 0..ls.len().saturating_sub(1) {
        let (a, b) = (ls[j].clone(), ls[j + 1].clone()); let (Some(ta), Some(tb)) = (a.tb, b.tb) else { continue; }; if ta.grp.is_none() || ta.grp != tb.grp { continue; }
        let (Some(aa), Some(bb)) = (inkx(&a), inkx(&b)) else { continue; };
        let want = (ta.l + 2.0).max((tb.r - 2.0).min((aa.1 + bb.0) / 2.0)); let lo = (ta.l + 2.0).max((aa.0 + aa.1) / 2.0).round() as i64; let hi = (tb.r - 2.0).min((bb.0 + bb.1) / 2.0).round() as i64;
        let pj = |x: i64| -> f64 { (0..s.h).map(|y| s.t[y * s.w + x as usize] as f64).sum() };
        let mut cut = want.round() as i64; let mut bv = f64::INFINITY; let mut pp = vec![]; let mut pm = 1e-6f64; let mut x = lo; while x <= hi { let v = pj(x); pp.push(v); pm = pm.max(v); x += 1; }
        let mut x = lo; while x <= hi { let v = pp[(x - lo) as usize] / pm + 0.15 * (x as f64 - want).abs() / 1f64.max((hi - lo) as f64 / 2.0); if v < bv { bv = v; cut = x; } x += 1; }
        if (cut as f64 - ta.r).abs() < 1.0 { continue; }
        let fit = |x0: f64, x1: f64, tb: Tb| { let (mut t, mut bt) = (s.h as f64, -1f64); for y in 0..s.h { let mut x = x0 as i64; while (x as f64) < x1 { if x >= 0 && (x as usize) < s.w && s.t[y * s.w + x as usize] >= 0.45 { t = t.min(y as f64); bt = bt.max(y as f64 + 1.0); } x += 1; } }
            Tb { l: x0, r: x1, t: if bt > t { t } else { tb.t }, b: if bt > t { bt } else { tb.b }, grp: tb.grp } };
        ls[j].tb = Some(fit(ta.l, cut as f64, ta)); ls[j + 1].tb = Some(fit(cut as f64, tb.r, tb)); moved.insert(j); moved.insert(j + 1);
    }
    moved
}

/// El resultado de la tipografía a medida.
pub struct Res { pub s: Linea, pub ls: Vec<Letra>, pub sc: f64, pub sc0: f64, pub per: Vec<f64>, pub uni: Option<Uni>, pub nfam: usize }
fn uni_r(s: &Linea, u: &Uni, ls: &[Letra]) -> (Vec<Letra>, f64, Vec<f64>) { let l2 = str_letters(s, &u.c, &u.p, ls); let sc = score(s, &u.lr); let per = l2.iter().map(|l| win_l(s, &u.lr, l).sc).collect(); (l2, sc, per) }
/// tmRun: la línea entera (sin el motor diferenciable)
pub fn run(src: &Img, e: &Caja, cat: &Catalogo, goal: f64, passes: usize) -> Result<Res, String> {
    crate::lienzo::con_sk(src, || {
    let (mut s, mut ls) = setup(src, e, cat)?;
    let catf = catalogo(cat); let nfam = catf.len();
    let short = shortlist(&s, &ls, &catf, 40);
    let mut fin: Vec<String> = vec![]; for f in short.lists.iter().flatten().chain(ls.iter().map(|l| &l.st.fam.nombre)) { if !fin.contains(f) { fin.push(f.clone()); } }
    let full = faces(&fin.iter().filter_map(|f| cat.familia(f).cloned()).collect::<Vec<_>>(), true);
    let cands_of = |j: usize, ls: &[Letra]| -> Vec<Estilo> { full.iter().filter(|c| short.lists[j].contains(&c.fam.nombre) || c.fam.nombre == ls[j].st.fam.nombre).cloned().collect() };
    let mut sc = score(&s, &ls); let sc0 = sc;
    let one = single(&mut s, &ls, &short, &full);
    if let Some(o) = &one { if o.sc > sc { ls = o.ls.clone(); sigma(&mut s, &ls); sc = score(&s, &ls); } }
    let mut uni = one.as_ref().and_then(|o| o.uni.clone());
    if let Some(u) = &uni { if u.sc > sc { sigma(&mut s, &u.lr.clone()); sc = score(&s, &ls); } }
    if let (Some(u), Some(o)) = (uni.clone(), &one) { let olss = o.ls.clone(); let u2 = line_str(&mut s, &olss, &u.c, Some(u.p), 7); let su = score(&s, &u.lr); uni = Some(match u2 { Some(u2) if u2.sc >= su => u2, _ => Uni { sc: su, ..u } }); }
    if let Some(u) = &uni { if u.sc >= goal || (u.sc >= 0.9 && u.sc > sc + 0.03) { let (l2, sc1, per) = uni_r(&s, u, &ls); return Ok(Res { s, ls: l2, sc: sc1, sc0, per, uni: uni.clone(), nfam }); } }
    let mut redo: HashSet<usize> = HashSet::new();
    for pass in 0..passes {
        let mut order: Vec<(usize, f64)> = ls.iter().enumerate().map(|(j, l)| (j, win_l(&s, &ls, l).sc)).collect(); order.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap()); let med = order[order.len() >> 1].1;
        let mut changed = 0;
        for &(j, v) in &order {
            if v >= 0.985f64.min(med - 0.004) && pass > 0 && !redo.contains(&j) { continue; }
            let r = letter(&s, &ls, j, &cands_of(j, &ls), 0.02, 6); let mut l2 = ls.clone(); l2[j] = r.q; let s2 = score(&s, &l2);
            if s2 > sc + 1e-5 { ls = l2; sc = s2; changed += 1; }
        }
        sigma(&mut s, &ls); sc = score(&s, &ls);
        let moved = resplit(&s, &mut ls); let mv = moved.len(); redo = moved;
        if (changed == 0 && mv == 0) || (sc >= goal && pass >= 1 && mv == 0) { break; }
    }
    if let Some(u) = &uni { if score(&s, &u.lr) >= sc - 0.003 { let (l2, sc1, per) = uni_r(&s, u, &ls); return Ok(Res { s, ls: l2, sc: sc1, sc0, per, uni: uni.clone(), nfam }); } }
    let per = ls.iter().map(|l| win_l(&s, &ls, l).sc).collect();
    Ok(Res { s, ls, sc, sc0, per, uni: None, nfam })
})
}
/// Una letra suelta (para la prueba: la configuración verdadera).
pub fn letra(c: &str, i: usize, st: Estilo, size: f64, x: f64, y: f64, m: Option<[f64; 4]>) -> Letra { Letra { c: c.to_string(), i, st, size, x, y, tb: None, m, ls: 0.0, w: 0.0, gap: 0.0 } }

pub fn copia(s: &Linea) -> Linea { s.clone() }
pub fn str_of_pub(s: &Linea, c: &Estilo, p: &PStr) -> Letra { str_of(s, c, p) }
pub fn str_letters_pub(s: &Linea, c: &Estilo, p: &PStr, ls: &[Letra]) -> Vec<Letra> { str_letters(s, c, p, ls) }
pub fn faces_pub(fams: &[Arc<Familia>]) -> Vec<Estilo> { faces(fams, true) }
