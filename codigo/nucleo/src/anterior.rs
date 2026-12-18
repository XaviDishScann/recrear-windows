//! El «motor anterior» de la app web (recreateOld y lo que usa), portado paso a paso desde index.html con la misma
//! aritmética de double que JavaScript. Las teselas salen de `teselas::CacheCc`, idénticas a las de Chrome 153.
use crate::teselas::{CacheCc, Px};

/// Uint8ClampedArray: ToUint8Clamp (redondeo al par más cercano en los empates).
#[inline] pub fn u8c(x: f64) -> u8 {
    if x.is_nan() || x <= 0.0 { return 0; }
    if x >= 255.0 { return 255; }
    let f = x.floor();
    let r = if f + 0.5 < x { f + 1.0 } else if x < f + 0.5 { f } else if (f as i64) % 2 == 0 { f } else { f + 1.0 };
    r as u8
}
/// Math.round de JavaScript.
#[inline] pub fn jround(x: f64) -> f64 { (x + 0.5).floor() }

/// Ajustes de la app que cambian las teselas (`S.dn`: «limpiar», `S.cl`: «limpieza de escaneos»).
#[derive(Clone, Copy, Default, Debug)]
pub struct Ajustes { pub dn: bool, pub cl: bool }

pub struct Anterior {
    pub cache: CacheCc,
    pub w: f64,
    pub h: f64,
    /// `isJpg(A)`: por el nombre del archivo
    pub nombre_jpg: bool,
    /// `isRaw(A)`: imagen de píxeles (no vectorial ni recreada)
    pub raw: bool,
    pub s: Ajustes,
    /// `CG`: grado de limpieza que elige recreateOld (0, 1 o 2); empieza en 2
    pub cg: u8,
    jpg: Option<bool>,
    ruido: Option<f64>,
    escaneo: Option<bool>,
}

impl Anterior {
    pub fn nuevo(cache: CacheCc, nombre_jpg: bool, s: Ajustes) -> Anterior {
        let (w, h) = (cache.dw as f64, cache.dh as f64);
        Anterior { cache, w, h, nombre_jpg, raw: true, s, cg: 2, jpg: None, ruido: None, escaneo: None }
    }

    /// `srcTile(x, y, w, h, k, dn)`
    pub fn src_tile(&mut self, x: f64, y: f64, w: f64, h: f64, k: f64, dn: bool) -> Px {
        let mut t = self.cache.src_tile(x, y, w, h, k);
        if (self.s.dn || dn) && self.raw && !(dn && !self.s.dn && self.cg == 0) {
            if dn && self.jpeg_like() { dejpeg(&mut t); } else { clean(&mut t); }
        }
        t
    }

    /// Las muestras de tamaño completo de noiseOf/scanLike/jpegLike: centradas en (fx, fy), sin redondear.
    fn muestra(&mut self, fx: f64, fy: f64, lado: f64, alinear: bool) -> Px {
        let (ow, oh) = (self.w, self.h);
        let (w, h) = (lado.min(ow), lado.min(oh));
        let (x0, y0) = if alinear {
            let x = ((ow - w).min(jround(ow * fx - w / 2.0))).max(0.0) as i64 & !7;
            (x as f64, ((oh - h).min(jround(oh * fy - h / 2.0))).max(0.0))
        } else { ((ow - w).min(ow * fx - w / 2.0).max(0.0), (oh - h).min(oh * fy - h / 2.0).max(0.0)) };
        self.src_tile(x0, y0, w, h, 1.0, false)
    }

    /// Olvida el resultado guardado de jpegLike (`A._jpg = null`).
    pub fn reiniciar_jpg(&mut self) { self.jpg = None; }

    /// `jpegLike(A)`: un JPG por el nombre, o bloques de 8×8 visibles en el brillo.
    pub fn jpeg_like(&mut self) -> bool {
        if let Some(v) = self.jpg { return v; }
        if self.nombre_jpg { self.jpg = Some(true); return true; }
        let (mut on, mut off, mut n_on, mut n_off) = (0f64, 0f64, 0u64, 0u64);
        for (fx, fy) in [(0.5, 0.5), (0.3, 0.3), (0.7, 0.65)] {
            let t = self.muestra(fx, fy, 256.0, true); let p = &t.d;
            let yy = |i: usize| 0.299 * p[i * 4] as f64 + 0.587 * p[i * 4 + 1] as f64 + 0.114 * p[i * 4 + 2] as f64;
            for y in 0..t.h { for x in 1..t.w.saturating_sub(1) {
                let i = y * t.w + x; let d = (yy(i) - yy(i - 1)).abs();
                if d > 12.0 { continue; }
                if x % 8 == 0 { on += d; n_on += 1; } else { off += d; n_off += 1; }
            } }
        }
        let v = n_on > 200 && off > 0.0 && (on / n_on as f64) / (off / n_off as f64) > 1.35;
        self.jpg = Some(v); v
    }

    /// `noiseOf(A)`: la mediana del salto entre un píxel y sus vecinos, en tres muestras.
    pub fn noise_of(&mut self) -> f64 {
        if let Some(v) = self.ruido { return v; }
        let mut mx = 0f64;
        for (fx, fy) in [(0.5, 0.5), (0.3, 0.3), (0.7, 0.65)] {
            let t = self.muestra(fx, fy, 320.0, false); let p = &t.d; let tw = t.w as isize;
            let yy = |i: isize| { let i = i as usize; 0.299 * p[i * 4] as f64 + 0.587 * p[i * 4 + 1] as f64 + 0.114 * p[i * 4 + 2] as f64 };
            let mut v: Vec<f64> = vec![];
            let mut y = 2isize;
            while y < t.h as isize - 2 {
                let mut x = 2isize;
                while x < tw - 2 {
                    let i = y * tw + x; let (mut lo, mut hi) = (255f64, 0f64);
                    for dy in -2..=2 { for dx in -2..=2 { let q = yy(i + dy * tw + dx); if q < lo { lo = q; } if q > hi { hi = q; } } }
                    if hi - lo <= 40.0 { v.push((4.0 * yy(i) - yy(i - 1) - yy(i + 1) - yy(i - tw) - yy(i + tw)).abs()); }
                    x += 2;
                }
                y += 2;
            }
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            mx = mx.max(v.get(v.len() >> 1).copied().unwrap_or(0.0));
        }
        self.ruido = Some(mx); mx
    }

    /// `scanLike(A)`: los píxeles planos vecinos casi nunca repiten color exacto en un escaneo o una foto.
    pub fn scan_like(&mut self) -> bool {
        if let Some(v) = self.escaneo { return v; }
        let (mut eq, mut n) = (0u64, 0u64);
        for (fx, fy) in [(0.5, 0.5), (0.3, 0.3), (0.7, 0.65), (0.25, 0.75), (0.75, 0.25)] {
            let t = self.muestra(fx, fy, 256.0, false); let p = &t.d; let tw = t.w;
            for y in 1..t.h.saturating_sub(1) { for x in 1..tw.saturating_sub(1) {
                let i = (y * tw + x) * 4; let j = i + 4; let u = i - tw * 4;
                let ad = |a: u8, b: u8| (a as i32 - b as i32).abs();
                let d = ad(p[i], p[j]) + ad(p[i + 1], p[j + 1]) + ad(p[i + 2], p[j + 2]);
                let e = ad(p[i], p[u]) + ad(p[i + 1], p[u + 1]) + ad(p[i + 2], p[u + 2]);
                if d > 24 || e > 24 { continue; }
                n += 1; if d == 0 { eq += 1; }
            } }
        }
        let v = n > 500 && (eq as f64 / n as f64) < 0.45;
        self.escaneo = Some(v); v
    }
}

/// `clean(g, w, h)`: media 3×3 de los vecinos de color parecido (suma de diferencias ≤ 36).
pub fn clean(t: &mut Px) {
    let (w, h) = (t.w, t.h); let p = &t.d; let mut o = p.clone();
    for y in 1..h.saturating_sub(1) { for x in 1..w.saturating_sub(1) {
        let j = (y * w + x) * 4; let (mut r, mut g, mut b, mut n) = (0u32, 0u32, 0u32, 0u32);
        for dy in -1isize..=1 { for dx in -1isize..=1 {
            let k = (j as isize + (dy * w as isize + dx) * 4) as usize;
            let s = (p[k] as i32 - p[j] as i32).abs() + (p[k + 1] as i32 - p[j + 1] as i32).abs() + (p[k + 2] as i32 - p[j + 2] as i32).abs();
            if s <= 36 { r += p[k] as u32; g += p[k + 1] as u32; b += p[k + 2] as u32; n += 1; }
        } }
        o[j] = u8c(r as f64 / n as f64); o[j + 1] = u8c(g as f64 / n as f64); o[j + 2] = u8c(b as f64 / n as f64);
    } }
    t.d = o;
}

/// `dejpeg(g, w, h)`: dos pasadas de media 5×5 con pesos 1 / 0,4 según el parecido, sin cruzar bordes reales.
pub fn dejpeg(t: &mut Px) {
    let (w, h) = (t.w, t.h); let mut p = std::mem::take(&mut t.d);
    for _ in 0..2 {
        let mut o = p.clone();
        for y in 2..h.saturating_sub(2) { for x in 2..w.saturating_sub(2) {
            let j = (y * w + x) * 4; let (mut r, mut g, mut b, mut n) = (0f64, 0f64, 0f64, 0f64);
            for dy in -2isize..=2 { for dx in -2isize..=2 {
                let k = (j as isize + (dy * w as isize + dx) * 4) as usize;
                let d = (p[k] as i32 - p[j] as i32).abs() + (p[k + 1] as i32 - p[j + 1] as i32).abs() + (p[k + 2] as i32 - p[j + 2] as i32).abs();
                if d > 54 { continue; }
                let wt = if d < 18 { 1.0 } else { 0.4 };
                r += p[k] as f64 * wt; g += p[k + 1] as f64 * wt; b += p[k + 2] as f64 * wt; n += wt;
            } }
            o[j] = u8c(r / n); o[j + 1] = u8c(g / n); o[j + 2] = u8c(b / n);
        } }
        p = o;
    }
    t.d = p;
}

use crate::trazado::{self, Lazo, Nota, Rgb, Ventana};

/// Lo que recreateExact tiene antes de sceneUp: la paleta, las capas del mejor nivel de contorno y su nota.
pub struct Exacto {
    pub pal: Vec<Rgb>,
    pub iso: f64,
    pub layers: Vec<Vec<Lazo>>,
    pub score: Nota,
    pub rounds: Vec<f64>,
    /// `sf`: el desenfoque del escaneo a resolución completa
    pub sf: f64,
    pub kr: f64,
    pub r: Px,
}

impl Anterior {
    /// La primera mitad de `recreateExact` (todo menos sceneUp), para la ventana `win`.
    pub fn recrear_exacto(&mut self, win: Ventana) -> Exacto {
        let lado = crate::jsm::max(win.w, win.h);
        let kr = crate::jsm::min(1.0, 4096.0 / lado);
        let r = self.src_tile(win.x, win.y, win.w, win.h, kr, false);
        let kq = crate::jsm::min(kr, 1200.0 / lado);
        let q = self.src_tile(win.x, win.y, win.w, win.h, kq, false);
        let qref_es_r = kq == kr;
        let mut pal = trazado::palette_of(&q.d, q.w, q.h, &[]);
        let (mut extra, mut last, mut rounds, mut sq): (Vec<Rgb>, f64, Vec<f64>, f64) = (vec![], -1.0, vec![], 0.0);
        for ronda in 0..4 {
            let layers = trazado::trace_win(self, win, kq, &pal, 0.5, 0.12);
            let qref = if qref_es_r { &r } else { &q };
            let pintado = trazado::paint_rec(win, &pal, &layers, qref.w, qref.h);
            if ronda == 0 {
                let mut bp = -1f64;
                for sg in [0.0, 0.35, 0.6, 0.85, 1.1, 1.5, 2.0, 2.7, 3.5] { let p = trazado::rec_score_px(&pintado, qref, sg).p; if p > bp + 0.01 { bp = p; sq = sg; } }
            }
            let sc = trazado::rec_score_px(&pintado, qref, sq); rounds.push(sc.p);
            if sc.p <= last + 0.02 || sc.p >= 99.9 { break; }
            last = sc.p;
            let add = trazado::missing_cols(qref, &sc.miss, &pal); if add.is_empty() { break; }
            extra.extend(add); pal = trazado::palette_of(&q.d, q.w, q.h, &extra);
        }
        let big = win.w * 1.0 * win.h * 1.0;
        let isos: &[f64] = if big > 40e6 { &[0.5] } else { &[0.5, 0.45, 0.55] };
        let s0 = sq * kr / kq;
        let mut best: Option<(f64, Vec<Vec<Lazo>>, Nota, Vec<u8>)> = None;
        for &iso in isos {
            let layers = trazado::trace_win(self, win, 1.0, &pal, iso, 0.08);
            let pintado = trazado::paint_rec(win, &pal, &layers, r.w, r.h);
            let score = trazado::rec_score_px(&pintado, &r, s0);
            if best.as_ref().map_or(true, |b| score.p > b.2.p) { best = Some((iso, layers, score, pintado)); }
            if best.as_ref().unwrap().2.p >= 99.9 { break; }
        }
        let (iso, layers, mut score, pintado) = best.unwrap();
        let mut sf = s0;
        if sf > 0.0 { for m in [0.75, 1.25, 0.6, 1.5] { let sc = trazado::rec_score_px(&pintado, &r, s0 * m); if sc.p > score.p + 0.005 { score = sc; sf = s0 * m; } } }
        Exacto { pal, iso, layers, score, rounds, sf, kr, r }
    }
}
