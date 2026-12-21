//! p19: cambiar un texto sin dejar rastro, como index.html. Lo de detrás de las letras viejas se reconstruye desde lo que lo
//! rodea: la huella de las letras se mide en el Original (fondoMascaraDatos y fondoMascaraCalc), solo las piezas que caen sobre
//! ella se esconden (fondoSoloLetras) y solo sus huecos se cierran (fondoHuecoLetra); cada trozo del hueco liso se continúa
//! desde el borde con su grano (relleno armónico por niveles y ruido gaussiano repetible) y lo que tiene dibujo o textura se
//! rellena copiando parches de 7 × 7 a varias escalas (PatchMatch de Barnes y otros, 2009, con la votación de Wexler, Shechtman e
//! Irani, 2007). El resultado son tramos de píxeles por color (paleta por corte de la mediana y Floyd–Steinberg), piezas nuevas de
//! la capa de la recreación. Los mismos pasos, en el mismo orden y con las mismas semillas que la web.
use crate::editable::{pintar_zona, EscenaDoc, Geo, Pieza, CAPA_OCULTA, CAPA_REC};
use recrear_nucleo::jsm;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Instant;

/// El Original, como lo dibuja el lienzo sobre blanco (RGBA, alfa 255).
pub struct Orig { pub w: usize, pub h: usize, pub rgba: Vec<u8> }
impl Orig {
    pub fn de_rgba(w: usize, h: usize, src: &[u8]) -> Orig {
        let mut rgba = vec![255u8; w * h * 4];
        for i in 0..w * h { let a = src[4 * i + 3] as u32; for c in 0..3 { rgba[4 * i + c] = if a == 255 { src[4 * i + c] } else { ((src[4 * i + c] as u32 * a + 255 * (255 - a) + 127) / 255) as u8 }; } }
        Orig { w, h, rgba }
    }
    /// drawImage(A.src, x0, y0, w, h, 0, 0, w, h) sobre blanco
    fn zona(&self, x0: i64, y0: i64, w: usize, h: usize) -> Vec<u8> {
        let mut o = vec![255u8; w * h * 4];
        for y in 0..h { let yy = y0 + y as i64; if yy < 0 || yy >= self.h as i64 { continue; }
            for x in 0..w { let xx = x0 + x as i64; if xx < 0 || xx >= self.w as i64 { continue; } let s = 4 * (yy as usize * self.w + xx as usize); let d = 4 * (y * w + x); o[d..d + 4].copy_from_slice(&self.rgba[s..s + 4]); } }
        o
    }
}

fn rgb(h: &str) -> [f64; 3] { if h.len() < 7 { return [0.0; 3]; } [1, 3, 5].map(|i| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(0) as f64) }
fn hex(c: [u8; 3]) -> String { format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]) }
fn cdist(p: [f64; 3], q: [f64; 3]) -> f64 { (p[0] - q[0]).abs().max((p[1] - q[1]).abs()).max((p[2] - q[2]).abs()) }
fn fmin(v: &[f64]) -> f64 { v.iter().copied().fold(f64::INFINITY, f64::min) }
fn fmax(v: &[f64]) -> f64 { v.iter().copied().fold(f64::NEG_INFINITY, f64::max) }

// ------------------------------------------------------------------------------------------------ azar repetible
/// fondoAzar: el generador de la web (mulberry32 sembrado con el hash de la cadena)
pub fn azar(semilla: &str) -> impl FnMut() -> f64 + use<> {
    let mut a: i32 = 0;
    for ch in semilla.chars() { let mut b = [0u16; 2]; let u = ch.encode_utf16(&mut b)[0]; a = a.wrapping_mul(31).wrapping_add(u as i32); }
    move || {
        a = a.wrapping_add(0x6D2B79F5u32 as i32);
        let mut t = (a ^ ((a as u32 >> 15) as i32)).wrapping_mul(1 | a);
        t = t.wrapping_add((t ^ ((t as u32 >> 7) as i32)).wrapping_mul(61 | t)) ^ t;
        ((t ^ ((t as u32 >> 14) as i32)) as u32) as f64 / 4294967296.0
    }
}
fn gauss(rnd: &mut impl FnMut() -> f64) -> f64 { let u = rnd().max(1e-12); let v = rnd(); (-2.0 * u.ln()).sqrt() * (2.0 * std::f64::consts::PI * v).cos() }

// ------------------------------------------------------------------------------------------------ relleno armónico
/// fondoArmonico: cada píxel desconocido, la media de sus vecinos; resuelto primero a 1/2, 1/4… y afinado hacia arriba
pub fn armonico(val: &mut [f32], desc: &[u8], w: usize, h: usize) {
    struct Niv { val: Vec<f32>, desc: Vec<u8>, w: usize, h: usize }
    let mut niv: Vec<Niv> = vec![];
    {
        let (mut lw, mut lh) = (w, h);
        while lw > 24 && lh > 4 {
            let (w2, h2) = (lw.div_ceil(2), lh.div_ceil(2)); let (mut v2, mut d2, mut n2) = (vec![0f32; w2 * h2 * 3], vec![0u8; w2 * h2], vec![0u32; w2 * h2]);
            { let (lv, ld): (&[f32], &[u8]) = if niv.is_empty() { (&*val, desc) } else { let l = niv.last().unwrap(); (&l.val, &l.desc) };
              for y in 0..lh { for x in 0..lw { let i = y * lw + x; if ld[i] != 0 { continue; } let j = (y >> 1) * w2 + (x >> 1); n2[j] += 1; for c in 0..3 { v2[3 * j + c] = (v2[3 * j + c] as f64 + lv[3 * i + c] as f64) as f32; } } } }
            for j in 0..w2 * h2 { if n2[j] > 0 { for c in 0..3 { v2[3 * j + c] = (v2[3 * j + c] as f64 / n2[j] as f64) as f32; } } else { d2[j] = 1; } }
            niv.push(Niv { val: v2, desc: d2, w: w2, h: h2 }); lw = w2; lh = h2;
        }
    }
    fn pasa(v: &mut [f32], d: &[u8], ww: usize, hh: usize, vueltas: usize) {
        for _ in 0..vueltas {
            let mut cambio = 0f64;
            for y in 0..hh { for x in 0..ww {
                let i = y * ww + x; if d[i] == 0 { continue; }
                let (mut n, mut s0, mut s1, mut s2) = (0f64, 0f64, 0f64, 0f64);
                let mut ad = |j: usize| { s0 += v[3 * j] as f64; s1 += v[3 * j + 1] as f64; s2 += v[3 * j + 2] as f64; n += 1.0; };
                if x > 0 { ad(i - 1); } if x < ww - 1 { ad(i + 1); } if y > 0 { ad(i - ww); } if y < hh - 1 { ad(i + ww); }
                if n == 0.0 { continue; }
                let k = 3 * i; let (a, b, c) = (s0 / n, s1 / n, s2 / n);
                cambio = cambio.max((a - v[k] as f64).abs()).max((b - v[k + 1] as f64).abs()).max((c - v[k + 2] as f64).abs());
                v[k] = a as f32; v[k + 1] = b as f32; v[k + 2] = c as f32;
            } }
            if cambio < 0.02 { break; }
        }
    }
    // el nivel más grueso, a fondo
    {
        let (tv, td, tw, th): (&mut [f32], &[u8], usize, usize) = match niv.last_mut() { Some(l) => (&mut l.val, &l.desc, l.w, l.h), None => (&mut *val, desc, w, h) };
        let (mut s, mut n) = ([0f64; 3], 0f64);
        for j in 0..tw * th { if td[j] == 0 { for c in 0..3 { s[c] += tv[3 * j + c] as f64; } n += 1.0; } }
        if n > 0.0 { for i in 0..tw * th { if td[i] != 0 { for c in 0..3 { tv[3 * i + c] = (s[c] / n) as f32; } } } }
        pasa(tv, td, tw, th, 1500);
    }
    // cada nivel fino parte del grueso y se afina
    for l in (0..niv.len()).rev() {
        let (gv, gw) = { let g = &niv[l]; (g.val.clone(), g.w) };
        let (lv, ld, lw, lh): (&mut [f32], &[u8], usize, usize) = if l == 0 { (&mut *val, desc, w, h) } else { let q = &mut niv[l - 1]; (&mut q.val, &q.desc, q.w, q.h) };
        for y in 0..lh { for x in 0..lw { let i = y * lw + x; if ld[i] == 0 { continue; } let j = (y >> 1) * gw + (x >> 1); for c in 0..3 { lv[3 * i + c] = gv[3 * j + c]; } } }
        pasa(lv, ld, lw, lh, 60);
    }
}

// ------------------------------------------------------------------------------------------------ distancia exacta
/// fondoDT: distancia euclídea exacta al cuadrado (Felzenszwalb y Huttenlocher) a lo marcado (a_marca) o a lo de fuera
pub fn dt(m: &[u8], w: usize, h: usize, a_marca: bool) -> Vec<f64> {
    const INF: f64 = 1e20;
    let n = w.max(h); let (mut f, mut d, mut v, mut z) = (vec![0f64; n], vec![0f64; n], vec![0usize; n], vec![0f64; n + 1]);
    let mut dd: Vec<f64> = m.iter().map(|&x| if (x != 0) == a_marca { 0.0 } else { INF }).collect();
    let mut uno = |len: usize, f: &[f64], d: &mut [f64]| {
        let mut k = 0usize; v[0] = 0; z[0] = -INF; z[1] = INF;
        for q in 1..len {
            let qf = q as f64;
            let mut s = ((f[q] + qf * qf) - (f[v[k]] + (v[k] * v[k]) as f64)) / (2.0 * qf - 2.0 * v[k] as f64);
            while s <= z[k] { k -= 1; s = ((f[q] + qf * qf) - (f[v[k]] + (v[k] * v[k]) as f64)) / (2.0 * qf - 2.0 * v[k] as f64); }
            k += 1; v[k] = q; z[k] = s; z[k + 1] = INF;
        }
        k = 0; for q in 0..len { while z[k + 1] < q as f64 { k += 1; } let r = q as f64 - v[k] as f64; d[q] = r * r + f[v[k]]; }
    };
    for x in 0..w { for y in 0..h { f[y] = dd[y * w + x]; } uno(h, &f, &mut d); for y in 0..h { dd[y * w + x] = d[y]; } }
    for y in 0..h { for x in 0..w { f[x] = dd[y * w + x]; } uno(w, &f, &mut d); for x in 0..w { dd[y * w + x] = d[x]; } }
    dd
}

// ------------------------------------------------------------------------------------------------ relleno por parches
struct Nivel { w: usize, h: usize, i: Vec<f32>, hole: Vec<u8>, veto: Vec<u8>, ign: Vec<u8> }
/// fondoEscala: una escala de PatchMatch con votación (parches de 2·pr+1); devuelve el vecino más parecido de cada parche
fn escala(l: &mut Nivel, pr: usize, vueltas: usize, nnini: Option<&dyn Fn(usize) -> i64>, nitido: bool) -> Option<Vec<i64>> {
    let (ww, hh) = (l.w, l.h); let n = ww * hh; let pr_i = pr as i64;
    let mut rs: i32 = 1234567;
    let mut azar = || { rs ^= rs << 13; rs ^= ((rs as u32) >> 17) as i32; rs ^= rs << 5; (rs as u32) as f64 / 4294967296.0 };
    let w1 = ww + 1; let mut mal = vec![0i32; w1 * (hh + 1)];
    for y in 0..hh { let mut f = 0; for x in 0..ww { let i = y * ww + x; if l.hole[i] != 0 || l.veto[i] != 0 { f += 1; } mal[(y + 1) * w1 + x + 1] = mal[y * w1 + x + 1] + f; } }
    let mut fuente = vec![0u8; n]; let mut lista = vec![];
    if ww > 2 * pr && hh > 2 * pr { for y in pr..hh - pr { for x in pr..ww - pr {
        if mal[(y + pr + 1) * w1 + x + pr + 1] - mal[(y - pr) * w1 + x + pr + 1] - mal[(y + pr + 1) * w1 + x - pr] + mal[(y - pr) * w1 + x - pr] == 0 { fuente[y * ww + x] = 1; lista.push(y * ww + x); }
    } } }
    if lista.is_empty() { return None; }
    let mut toca = vec![0u8; n];
    for i in 0..n { if l.hole[i] != 0 { let (x, y) = ((i % ww) as i64, (i / ww) as i64); for dy in -pr_i..=pr_i { let yy = y + dy; if yy < 0 || yy >= hh as i64 { continue; } for dx in -pr_i..=pr_i { let xx = x + dx; if xx >= 0 && xx < ww as i64 { toca[yy as usize * ww + xx as usize] = 1; } } } } }
    let obj: Vec<usize> = (0..n).filter(|&i| toca[i] != 0).collect();
    let mut nn = vec![-1i64; n]; let mut ddv = vec![0f32; n];
    let (img, ign, hole) = (&mut l.i, &l.ign, &l.hole);
    let dist = |img: &[f32], p: usize, q: usize, lim: f64| -> f64 {
        let (px, py, qx, qy) = ((p % ww) as i64, (p / ww) as i64, (q % ww) as i64, (q / ww) as i64); let (mut s, mut m) = (0f64, 0f64);
        for dy in -pr_i..=pr_i { let ty = py + dy; if ty < 0 || ty >= hh as i64 { continue; } let tb = ty * ww as i64; let sb = (qy + dy) * ww as i64;
            for dx in -pr_i..=pr_i { let tx = px + dx; if tx < 0 || tx >= ww as i64 { continue; } let t = (tb + tx) as usize; if ign[t] != 0 { continue; }
                let (a, b) = (3 * t, 3 * (sb + qx + dx) as usize);
                let (d0, d1, d2) = (img[a] as f64 - img[b] as f64, img[a + 1] as f64 - img[b + 1] as f64, img[a + 2] as f64 - img[b + 2] as f64);
                s += d0 * d0 + d1 * d1 + d2 * d2; m += 1.0; if m > 8.0 && s > lim * m { return f64::INFINITY; } } }
        if m > 0.0 { s / m } else { f64::INFINITY }
    };
    let valido = |fuente: &[u8], x: i64, y: i64| x >= pr_i && y >= pr_i && x < ww as i64 - pr_i && y < hh as i64 - pr_i && fuente[y as usize * ww + x as usize] != 0;
    for &p in &obj {
        let mut q = nnini.map_or(-1, |f| f(p)); if q >= 0 && fuente[q as usize] == 0 { q = -1; } let (x, y) = ((p % ww) as f64, (p / ww) as f64);
        let mut t = 0; while q < 0 && t < 40 { let cx = jsm::round(x + (2.0 * azar() - 1.0) * 24.0) as i64; let cy = jsm::round(y + (2.0 * azar() - 1.0) * 24.0) as i64; if valido(&fuente, cx, cy) { q = cy * ww as i64 + cx; } t += 1; }
        if q < 0 { q = lista[(azar() * lista.len() as f64) as usize] as i64; }
        nn[p] = q; ddv[p] = dist(img, p, q as usize, f64::INFINITY) as f32;
    }
    let vota = |img: &mut Vec<f32>, nn: &[i64], ddv: &mut [f32]| {
        let mut ds: Vec<f64> = vec![]; let mut k = 0; while k < obj.len() { let v = ddv[obj[k]] as f64; if v.is_finite() { ds.push(v); } k += 7; }
        ds.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let s2 = 2.0 * 4f64.max(if ds.is_empty() { 4.0 } else { ds[(0.75 * (ds.len() - 1) as f64).floor() as usize] });
        let (mut acc, mut ws) = (vec![0f32; 3 * n], vec![0f32; n]);
        for &p in &obj {
            let q = nn[p] as usize; let om = (-(ddv[p] as f64) / s2).exp() + 1e-6; let (px, py, qx, qy) = ((p % ww) as i64, (p / ww) as i64, (q % ww) as i64, (q / ww) as i64);
            for dy in -pr_i..=pr_i { let ty = py + dy; if ty < 0 || ty >= hh as i64 { continue; } for dx in -pr_i..=pr_i { let tx = px + dx; if tx < 0 || tx >= ww as i64 { continue; } let t = (ty * ww as i64 + tx) as usize; if hole[t] == 0 { continue; }
                let b = 3 * ((qy + dy) * ww as i64 + qx + dx) as usize;
                for c in 0..3 { acc[3 * t + c] = (acc[3 * t + c] as f64 + om * img[b + c] as f64) as f32; } ws[t] = (ws[t] as f64 + om) as f32; } }
        }
        for t in 0..n { if hole[t] != 0 && ws[t] > 0.0 { for c in 0..3 { img[3 * t + c] = (acc[3 * t + c] as f64 / ws[t] as f64) as f32; } } }
        for &p in &obj { ddv[p] = dist(img, p, nn[p] as usize, f64::INFINITY) as f32; }
    };
    if nnini.is_some() { vota(img, &nn, &mut ddv); }
    for _ in 0..vueltas {
        for pasa in 0..2 {
            let ad = pasa == 0; let sx: i64 = if ad { -1 } else { 1 };
            for kk in 0..obj.len() {
                let k = if ad { kk } else { obj.len() - 1 - kk };
                let p = obj[k]; let (x, y) = ((p % ww) as i64, (p / ww) as i64);
                let mut prueba = |q: i64, nn: &mut [i64], ddv: &mut [f32]| { if q < 0 || q == nn[p] { return; } let d = dist(img, p, q as usize, ddv[p] as f64); if d < ddv[p] as f64 { ddv[p] = d as f32; nn[p] = q; } };
                if x + sx >= 0 && x + sx < ww as i64 { let a = (p as i64 + sx) as usize; if toca[a] != 0 && nn[a] >= 0 { let q = nn[a]; let qx = q % ww as i64 - sx; let qy = q / ww as i64; if valido(&fuente, qx, qy) { prueba(qy * ww as i64 + qx, &mut nn, &mut ddv); } } }
                if y + sx >= 0 && y + sx < hh as i64 { let b = (p as i64 + sx * ww as i64) as usize; if toca[b] != 0 && nn[b] >= 0 { let q = nn[b]; let qx = q % ww as i64; let qy = q / ww as i64 - sx; if valido(&fuente, qx, qy) { prueba(qy * ww as i64 + qx, &mut nn, &mut ddv); } } }
                let mut r = ww.max(hh) as i64;
                while r >= 1 { let q = nn[p]; let cx = jsm::round((q % ww as i64) as f64 + (2.0 * azar() - 1.0) * r as f64) as i64; let cy = jsm::round((q / ww as i64) as f64 + (2.0 * azar() - 1.0) * r as f64) as i64; if valido(&fuente, cx, cy) { prueba(cy * ww as i64 + cx, &mut nn, &mut ddv); } r >>= 1; }
            }
        }
        vota(img, &nn, &mut ddv);
    }
    if nitido { for &p in &obj { if hole[p] != 0 && nn[p] >= 0 { let b = 3 * nn[p] as usize; for c in 0..3 { img[3 * p + c] = img[b + c]; } } } }
    Some(nn)
}
/// fondoRellena: el hueco resuelto primero a la mitad y a la cuarta parte y afinado hacia arriba (devuelve los colores, en RGB)
pub fn rellena(k: &[u8], hueco: &[u8], vetado: Option<&[u8]>, w: usize, h: usize, aparte: Option<&[u8]>, limite_ms: f64) -> Option<Vec<f32>> {
    let t0 = Instant::now(); let n0 = w * h;
    let mut i0 = vec![0f32; 3 * n0]; let (mut veto0, mut ign0) = (vec![0u8; n0], vec![0u8; n0]);
    for i in 0..n0 { for c in 0..3 { i0[3 * i + c] = k[4 * i + c] as f32; } let ap = aparte.map_or(false, |a| a[i] != 0); if vetado.map_or(false, |v| v[i] != 0) || ap { veto0[i] = 1; } if ap { ign0[i] = 1; } }
    let d = dt(hueco, w, h, false); let mut ds: Vec<f64> = (0..n0).filter(|&i| hueco[i] != 0).map(|i| d[i]).collect();
    if ds.is_empty() { return Some(i0); }
    ds.sort_by(|a, b| a.partial_cmp(b).unwrap()); let d90 = ds[(0.9 * (ds.len() - 1) as f64).floor() as usize].sqrt();
    let nl = 2f64.max(3f64.min((2f64.max(d90 / 1.5)).log2().ceil())) as usize;
    let mut niveles = vec![Nivel { w, h, i: i0, hole: hueco.to_vec(), veto: veto0, ign: ign0 }];
    for l in 0..nl {
        let a = &niveles[l]; let (w2, h2) = (a.w.div_ceil(2), a.h.div_ceil(2)); if w2 < 40 || h2 < 40 { break; }
        let (mut i2, mut hole2, mut veto2, mut ign2) = (vec![0f32; 3 * w2 * h2], vec![0u8; w2 * h2], vec![0u8; w2 * h2], vec![0u8; w2 * h2]);
        for y2 in 0..h2 { for x2 in 0..w2 {
            let (mut n, mut nh, mut nt, mut s0, mut s1, mut s2, mut ve, mut ig) = (0f64, 0, 0, 0f64, 0f64, 0f64, 0u8, 0u8);
            for dy in 0..2 { for dx in 0..2 { let (x, y) = (2 * x2 + dx, 2 * y2 + dy); if x >= a.w || y >= a.h { continue; } nt += 1; let i = y * a.w + x;
                if a.hole[i] != 0 { nh += 1; } else { s0 += a.i[3 * i] as f64; s1 += a.i[3 * i + 1] as f64; s2 += a.i[3 * i + 2] as f64; n += 1.0; } ve |= a.veto[i]; ig |= a.ign[i]; } }
            let j = y2 * w2 + x2; let hu = nh * 2 > nt; hole2[j] = hu as u8; veto2[j] = ve; ign2[j] = (ig != 0 && !hu) as u8;
            if !hu && n > 0.0 { i2[3 * j] = (s0 / n) as f32; i2[3 * j + 1] = (s1 / n) as f32; i2[3 * j + 2] = (s2 / n) as f32; }
        } }
        niveles.push(Nivel { w: w2, h: h2, i: i2, hole: hole2, veto: veto2, ign: ign2 });
    }
    // en la escala más pequeña se parte de lo liso: la continuación armónica de lo de alrededor, sin lo que es aparte
    { let t = niveles.last_mut().unwrap(); let n = t.w * t.h; let guarda = t.i.clone(); let desc: Vec<u8> = (0..n).map(|i| (t.hole[i] != 0 || t.ign[i] != 0) as u8).collect();
      armonico(&mut t.i, &desc, t.w, t.h); for i in 0..n { if t.ign[i] != 0 && t.hole[i] == 0 { for c in 0..3 { t.i[3 * i + c] = guarda[3 * i + c]; } } } }
    let mut nnc: Option<(Vec<i64>, usize, usize)> = None; let nl = niveles.len();
    for l in (0..nl).rev() {
        if l < nl - 1 {
            let (ci, cw, ch) = { let c = &niveles[l + 1]; (c.i.clone(), c.w, c.h) };
            let lv = &mut niveles[l]; let ww = lv.w;
            for i in 0..ww * lv.h { if lv.hole[i] != 0 { let (x, y) = (i % ww, i / ww); let j = (ch - 1).min(y >> 1) * cw + (cw - 1).min(x >> 1); for c in 0..3 { lv.i[3 * i + c] = ci[3 * j + c]; } } }
        }
        let (ww, lh) = (niveles[l].w, niveles[l].h);
        let nni = nnc.as_ref().map(|(nc, wc, hc)| { let (nc, wc, hc) = (nc.clone(), *wc, *hc); move |p: usize| -> i64 { let (x, y) = (p % ww, p / ww); let j = (hc - 1).min(y >> 1) * wc + (wc - 1).min(x >> 1); let c = nc[j]; if c < 0 { return -1; }
            let (cx, cy) = (2 * (c as usize % wc) + (x & 1), 2 * (c as usize / wc) + (y & 1)); if cx < ww && cy < lh { (cy * ww + cx) as i64 } else { -1 } } });
        let vueltas = if t0.elapsed().as_secs_f64() * 1000.0 > limite_ms { 0 } else if l == nl - 1 { 6 } else { 4 };
        let r = match &nni { Some(f) => escala(&mut niveles[l], 3, vueltas, Some(f as &dyn Fn(usize) -> i64), l == 0), None => escala(&mut niveles[l], 3, vueltas, None, l == 0) };
        match r { Some(nn) => { nnc = Some((nn, ww, lh)); } None => { if l == 0 { return None; } } }
    }
    Some(std::mem::take(&mut niveles[0].i))
}

// ------------------------------------------------------------------------------------------------ paleta
/// fondoPaleta: corte por la mediana a maxcol colores y difusión del error de Floyd y Steinberg dentro del hueco
pub fn paleta(t: &[f32], hueco: &[u8], w: usize, h: usize, maxcol: usize) -> Option<(Vec<[u8; 3]>, Vec<i16>)> {
    let idx: Vec<usize> = (0..w * h).filter(|&i| hueco[i] != 0).collect(); if idx.is_empty() { return None; }
    let rango = |caja: &[usize]| { let (mut mn, mut mx) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]); for &i in caja { for k in 0..3 { let v = t[3 * i + k] as f64; if v < mn[k] { mn[k] = v; } if v > mx[k] { mx[k] = v; } } } [mx[0] - mn[0], mx[1] - mn[1], mx[2] - mn[2]] };
    let mut rs = vec![rango(&idx)]; let mut cajas = vec![idx];
    while cajas.len() < maxcol {
        let (mut b, mut bv) = (usize::MAX, 0f64);
        for j in 0..cajas.len() { let r = fmax(&rs[j]); let v = r * (cajas[j].len() as f64).sqrt(); if cajas[j].len() > 1 && r > 1.5 && v > bv { bv = v; b = j; } }
        if b == usize::MAX { break; }
        let m = fmax(&rs[b]); let k = rs[b].iter().position(|&v| v == m).unwrap();
        let mut caja = std::mem::take(&mut cajas[b]); caja.sort_by(|&p, &q| (t[3 * p + k] as f64 - t[3 * q + k] as f64).partial_cmp(&0.0).unwrap());
        let a2 = caja.split_off(caja.len() >> 1);
        rs[b] = rango(&caja); cajas[b] = caja; rs.push(rango(&a2)); cajas.push(a2);
    }
    let pal: Vec<[u8; 3]> = cajas.iter().map(|c| { let mut s = [0f64; 3]; for &i in c { for k in 0..3 { s[k] += t[3 * i + k] as f64; } } s.map(|v| jsm::round(v / c.len() as f64).clamp(0.0, 255.0) as u8) }).collect();
    let mut e = vec![0f32; 3 * w * h]; let mut out = vec![-1i16; w * h];
    for y in 0..h { for x in 0..w {
        let i = y * w + x; if hueco[i] == 0 { continue; }
        let c = [t[3 * i] as f64 + e[3 * i] as f64, t[3 * i + 1] as f64 + e[3 * i + 1] as f64, t[3 * i + 2] as f64 + e[3 * i + 2] as f64]; let (mut best, mut bd) = (0usize, f64::INFINITY);
        for (j, p) in pal.iter().enumerate() { let (d0, d1, d2) = (c[0] - p[0] as f64, c[1] - p[1] as f64, c[2] - p[2] as f64); let d = d0 * d0 + d1 * d1 + d2 * d2; if d < bd { bd = d; best = j; } }
        out[i] = best as i16; let p = pal[best]; let er = [c[0] - p[0] as f64, c[1] - p[1] as f64, c[2] - p[2] as f64];
        let mut da = |j: usize, f: f64| { if hueco[j] != 0 { for k in 0..3 { e[3 * j + k] = (e[3 * j + k] as f64 + er[k] * f) as f32; } } };
        if x < w - 1 { da(i + 1, 7.0 / 16.0); } if y < h - 1 { if x > 0 { da(i + w - 1, 3.0 / 16.0); } da(i + w, 5.0 / 16.0); if x < w - 1 { da(i + w + 1, 1.0 / 16.0); } }
    } }
    Some((pal, out))
}

// ------------------------------------------------------------------------------------------------ qué es letra, en el Original
/// La huella de las letras de una línea, medida en el Original (fondoMascaraCalc).
pub struct Mascara { pub x0: i64, pub y0: i64, pub w: usize, pub h: usize, pub letra: Vec<u8>, pub huella: Vec<u8>, pub grueso: Vec<u8>, pub tc: [f64; 3], pub tintas: Vec<[f64; 3]>, pub contraste: f64, pub hw: f64, pub lector: bool, cerca: std::sync::OnceLock<Vec<u8>> }
/// fondoTam: el tamaño de letra de una línea, sin creérselo si no cabe en su caja
pub fn tam(p: &[f64; 5], size: f64) -> f64 { let ph = if p[3] != 0.0 { p[3] } else if size != 0.0 { size } else { 10.0 }; 4f64.max((if size != 0.0 { size } else if p[3] != 0.0 { p[3] } else { 10.0 }).min(1.3 * ph)) }
fn clave(p: &[f64; 5], size: f64) -> String { [p[0], p[1], p[2], p[3], p[4], size].iter().map(|v| (jsm::round(v * 100.0) as i64).to_string()).collect::<Vec<_>>().join(":") }
fn mismo(q: &[f64; 5], p: &[f64; 5]) -> bool { (q[0] - p[0]).abs() < 0.5 && (q[1] - p[1]).abs() < 0.5 && (q[2] - p[2]).abs() < 0.5 }
struct Otra { cx: f64, cy: f64, c: f64, s: f64, a2: f64, b2: f64 }

/// fondoMascara: la de una línea (calculada una vez por escena)
pub fn mascara(sc: &EscenaDoc, g: &Geo) -> Option<Arc<Mascara>> {
    let k = clave(&g.p, g.size);
    if let Some(m) = sc.masc.borrow().get(&k) { return m.clone(); }
    let m = mascara_calc(sc, g).map(Arc::new);
    sc.masc.borrow_mut().insert(k, m.clone()); m
}
fn mascara_calc(sc: &EscenaDoc, g: &Geo) -> Option<Mascara> {
    let og = sc.orig.as_ref()?; let p = g.p;
    let size = tam(&p, g.size); let pad = 1.5f64.max(0.15 * size); let ang = p[4]; let (c2, s2) = (ang.cos(), ang.sin());
    let hw = p[2] / 2.0 + pad; let hh = p[3].max(1.15 * size) / 2.0 + pad; let rh = 4f64.max(0.6 * size); let rv = 3f64.max(0.25 * size);
    let cs: Vec<[f64; 2]> = [[-hw - rh, -hh - rv], [hw + rh, -hh - rv], [hw + rh, hh + rv], [-hw - rh, hh + rv]].iter().map(|&[u, v]| [p[0] + c2 * u - s2 * v, p[1] + s2 * u + c2 * v]).collect();
    let xs: Vec<f64> = cs.iter().map(|q| q[0]).collect(); let ys: Vec<f64> = cs.iter().map(|q| q[1]).collect();
    let x0 = 0i64.max(fmin(&xs).floor() as i64); let y0 = 0i64.max(fmin(&ys).floor() as i64);
    let x1 = (sc.w.ceil() as i64).min(fmax(&xs).ceil() as i64); let y1 = (sc.h.ceil() as i64).min(fmax(&ys).ceil() as i64);
    if x1 - x0 < 4 || y1 - y0 < 4 || (x1 - x0) * (y1 - y0) > 16_000_000 { return None; }
    let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize); let n = w * h;
    let o = og.zona(x0, y0, w, h);
    let mut otras = vec![];
    for t in &sc.cajas { if t.del { continue; } for g2 in &t.doc_geo { let q = g2.p; if mismo(&q, &p) { continue; }
        let z2 = tam(&q, g2.size); let p2 = 1.5f64.max(0.1 * z2); let a2 = q[2] / 2.0 + p2; let b2 = q[3].max(1.15 * z2) / 2.0 + p2; let r2 = a2.hypot(b2);
        if q[0] + r2 < x0 as f64 || q[0] - r2 > x1 as f64 || q[1] + r2 < y0 as f64 || q[1] - r2 > y1 as f64 { continue; }
        otras.push(Otra { cx: q[0], cy: q[1], c: (-q[4]).cos(), s: (-q[4]).sin(), a2, b2 }); } }
    let f0: Option<[f64; 3]> = if g.fill.len() >= 7 { Some(rgb(&g.fill)) } else { None };
    // ---- fondoMascaraCalc
    let (c, s) = ((-ang).cos(), (-ang).sin());
    let mut zona = vec![0u8; n]; let (mut hb, mut hr) = (vec![0f64; 4096], vec![0f64; 4096]); let (mut nb, mut nr) = (0f64, 0f64);
    let dist = |k: usize, t: [f64; 3]| (o[k] as f64 - t[0]).abs().max((o[k + 1] as f64 - t[1]).abs()).max((o[k + 2] as f64 - t[2]).abs());
    let bin = |k: usize| (((o[k] >> 4) as usize) << 8) | (((o[k + 1] >> 4) as usize) << 4) | (o[k + 2] >> 4) as usize;
    let hw_t = p[2] / 2.0 + pad; let hh_t = p[3] / 2.0 + pad;
    let ajena = |xx: f64, yy: f64| otras.iter().any(|q| (q.c * (xx - q.cx) - q.s * (yy - q.cy)).abs() <= q.a2 && (q.s * (xx - q.cx) + q.c * (yy - q.cy)).abs() <= q.b2);
    for y in 0..h { for x in 0..w {
        let (xx, yy) = (x0 as f64 + x as f64 + 0.5, y0 as f64 + y as f64 + 0.5); let u = (c * (xx - p[0]) - s * (yy - p[1])).abs(); let v = (s * (xx - p[0]) + c * (yy - p[1])).abs();
        let i = y * w + x; let b = bin(4 * i);
        if u <= hw && v <= hh { if !otras.is_empty() && !(u <= hw_t && v <= hh_t) && ajena(xx, yy) { continue; } zona[i] = 1; hb[b] += 1.0; nb += 1.0; }
        else if u <= hw + rh && v <= hh + rv { if !otras.is_empty() && ajena(xx, yy) { continue; } zona[i] = 2; hr[b] += 1.0; nr += 1.0; }
    } }
    if nb <= 50.0 || nr <= 50.0 { return None; }
    let mut propio = vec![0u8; 4096]; let (mut top, mut tv) = (-1i64, 0f64);
    for b in 0..4096 { let fb = hb[b] / nb; let fr = hr[b] / nr; if fb > 0.002 && fb > 4.0 * fr + 0.002 { propio[b] = 1; if fb > tv { tv = fb; top = b as i64; } } }
    let cb_of = |b: usize| [(((b >> 8) << 4) + 8) as f64, ((((b >> 4) & 15) << 4) + 8) as f64, (((b & 15) << 4) + 8) as f64];
    let mut lector = false;
    if let Some(f0) = f0 { let (mut bf, mut vf) = (-1i64, 0f64); for b in 0..4096 { if propio[b] == 0 || hb[b] / nb < 0.01 { continue; } if cdist(cb_of(b), f0) <= 40.0 && hb[b] > vf { vf = hb[b]; bf = b as i64; } } if bf >= 0 { top = bf; tv = vf / nb; lector = true; } }
    if top < 0 || tv < 0.01 { return None; }
    let t0 = cb_of(top as usize); let mut tc = [0f64; 3]; let mut nn = 0f64;
    for i in 0..n { if zona[i] == 1 && dist(4 * i, t0) <= 20.0 { let k = 4 * i; for q in 0..3 { tc[q] += o[k + q] as f64; } nn += 1.0; } }
    for q in 0..3 { tc[q] /= nn.max(1.0); }
    let mut ring: Vec<f64> = vec![]; let mut i = 0; while i < n { if zona[i] == 2 { ring.push(dist(4 * i, tc)); } i += 3; }
    ring.sort_by(|a, b| a.partial_cmp(b).unwrap()); let contraste = if ring.is_empty() { 0.0 } else { ring[ring.len() >> 1] };
    if contraste < 18.0 { return None; }
    let thr = 14f64.max(0.2 * contraste); let mut nucleo = vec![0u8; n]; let mut cola = vec![];
    for i in 0..n { if zona[i] == 1 && dist(4 * i, tc) <= thr { nucleo[i] = 1; cola.push(i); } }
    let mut q = 0; while q < cola.len() { let i = cola[q]; let (x, y) = (i % w, i / w);
        let mut mira = |j: usize, nucleo: &mut Vec<u8>, cola: &mut Vec<usize>| { if nucleo[j] == 0 && zona[j] == 2 && dist(4 * j, tc) <= thr { nucleo[j] = 1; cola.push(j); } };
        if x > 0 { mira(i - 1, &mut nucleo, &mut cola); } if x < w - 1 { mira(i + 1, &mut nucleo, &mut cola); } if y > 0 { mira(i - w, &mut nucleo, &mut cola); } if y < h - 1 { mira(i + w, &mut nucleo, &mut cola); } q += 1; }
    let d1 = dt(&nucleo, w, h, false); let mut cr = vec![];
    for y in 1..h - 1 { for x in 1..w - 1 { let i = y * w + x; if nucleo[i] == 0 { continue; } let d = d1[i];
        if d1[i - 1] > d || d1[i + 1] > d || d1[i - w] > d || d1[i + w] > d || d1[i - w - 1] > d || d1[i - w + 1] > d || d1[i + w - 1] > d || d1[i + w + 1] > d { continue; } cr.push(d.sqrt()); } }
    if cr.len() < 4 { return None; }
    cr.sort_by(|a, b| a.partial_cmp(b).unwrap()); let media = cr[cr.len() >> 1];
    // nativo: lo «grueso» (un recuadro o una mancha del color del texto detrás de las letras) tiene que ser más grueso que
    // cualquier trazo de letra: medio grosor de al menos 0,12 del cuerpo (un trazo de 0,24 em, más que el de una Black). Sin
    // ese mínimo, en un título en negrita la mediana la bajan los remates finos y el trazo grueso de la C o la O quedaba fuera
    // de la letra: se quedaba en el fondo y lo de alrededor salía manchado. RECREAR_SIN_GRUESO_TAM vuelve a la web.
    let r_min = if std::env::var_os("RECREAR_SIN_GRUESO_TAM").is_some() { 0.0 } else { 0.12 * size };
    let r = 2.5f64.max(2.2 * media).max(r_min); let mut letra = nucleo.clone(); let mut e = vec![0u8; n]; let mut hay_e = false;
    for i in 0..n { if nucleo[i] != 0 && d1[i] >= r * r { e[i] = 1; hay_e = true; } }
    if hay_e { let d2 = dt(&e, w, h, true); let l2 = (r + 0.5) * (r + 0.5); for i in 0..n { if nucleo[i] != 0 && d2[i] <= l2 { letra[i] = 0; } } }
    let nl: f64 = letra.iter().map(|&v| v as f64).sum();
    if nl / nb < 0.005 || nl / nb > 0.7 { return None; }
    // el contorno o la sombra
    let do_ = 2f64.max(jsm::round(1.5 * media)) as i64; let dl = dt(&letra, w, h, true);
    let (mut tot, mut cer, mut toca) = (vec![0f64; 4096], vec![0f64; 4096], vec![0f64; 4096]); let mut sello = vec![-1i64; 4096]; let mut nper: i64 = 0;
    let mut bp = vec![-1i32; n]; let do2 = (do_ * do_) as f64;
    for i in 0..n { let b = bin(4 * i); bp[i] = if letra[i] != 0 || zona[i] == 0 || propio[b] == 0 { -1 } else { b as i32 }; if zona[i] != 0 && letra[i] == 0 { tot[b] += 1.0; if dl[i] <= do2 { cer[b] += 1.0; } } }
    for y in 0..h { for x in 0..w {
        let i = y * w + x; if letra[i] == 0 || !((x > 0 && letra[i - 1] == 0) || (x < w - 1 && letra[i + 1] == 0) || (y > 0 && letra[i - w] == 0) || (y < h - 1 && letra[i + w] == 0)) { continue; }
        if (x + y) & 1 != 0 { continue; } nper += 1;
        let (ya, yb, xa, xb) = (0i64.max(y as i64 - do_) as usize, ((h - 1) as i64).min(y as i64 + do_) as usize, 0i64.max(x as i64 - do_) as usize, ((w - 1) as i64).min(x as i64 + do_) as usize);
        for yy in ya..=yb { for j in yy * w + xa..=yy * w + xb { let b = bp[j]; if b < 0 || sello[b as usize] == nper { continue; } sello[b as usize] = nper; toca[b as usize] += 1.0; } }
    } }
    let mut base = letra.clone(); let mut tintas: Vec<[f64; 3]> = vec![];
    if nper > 0 { for b in 0..4096 {
        if propio[b] == 0 || toca[b] / (nper as f64) < 0.25 || cer[b] / tot[b].max(1.0) < 0.8 { continue; }
        let cb = cb_of(b); if cdist(cb, tc) <= thr + 12.0 { continue; }
        tintas.push(cb); for i in 0..n { if base[i] != 0 || zona[i] == 0 || dl[i] > do2 { continue; } if bin(4 * i) == b { base[i] = 1; } }
    } }
    // el borde suavizado
    let dx_ = 2f64.max(jsm::round(0.7 * media)); let db = dt(&base, w, h, true); let mut banda = vec![]; let mut desc = vec![0u8; n]; let mut val = vec![0f32; 3 * n];
    for i in 0..n { for q in 0..3 { val[3 * i + q] = o[4 * i + q] as f32; } if base[i] != 0 { desc[i] = 1; } else if zona[i] != 0 && db[i] <= dx_ * dx_ { desc[i] = 1; banda.push(i); } }
    armonico(&mut val, &desc, w, h);
    banda.sort_by(|&a, &b| db[a].partial_cmp(&db[b]).unwrap());
    let mut huella = base.clone(); let mut todas = vec![tc]; todas.extend(tintas.iter().copied());
    for &i in &banda {
        if db[i] <= 2.0 { huella[i] = 1; continue; }
        let (x, y) = (i % w, i / w); if !((x > 0 && huella[i - 1] != 0) || (x < w - 1 && huella[i + 1] != 0) || (y > 0 && huella[i - w] != 0) || (y < h - 1 && huella[i + w] != 0)) { continue; }
        let k = 4 * i; let (b0, b1, b2) = (val[3 * i] as f64, val[3 * i + 1] as f64, val[3 * i + 2] as f64);
        for t in &todas {
            let (v0, v1, v2) = (t[0] - b0, t[1] - b1, t[2] - b2); let vv = v0 * v0 + v1 * v1 + v2 * v2; if vv < 400.0 { continue; }
            let a = ((o[k] as f64 - b0) * v0 + (o[k + 1] as f64 - b1) * v1 + (o[k + 2] as f64 - b2) * v2) / vv; if a < 0.15 || a > 1.25 { continue; }
            let ee = [o[k] as f64 - b0 - a * v0, o[k + 1] as f64 - b1 - a * v1, o[k + 2] as f64 - b2 - a * v2];
            if (ee[0] * ee[0] + ee[1] * ee[1] + ee[2] * ee[2]).sqrt() <= 12f64.max(0.25 * vv.sqrt()) { huella[i] = 1; break; }
        }
    }
    let grueso: Vec<u8> = (0..n).map(|i| (nucleo[i] != 0 && letra[i] == 0) as u8).collect();
    Some(Mascara { x0, y0, w, h, letra, huella, grueso, tc, tintas, contraste, hw: media, lector, cerca: Default::default() })
}

// ------------------------------------------------------------------------------------------------ qué piezas son letra
/// fondoSoloLetras: de las piezas que el lector tomó por letras, las que pintan sobre todo dentro de la huella
pub fn solo_letras(sc: &EscenaDoc, geos: &[Geo], piezas: &[usize]) -> Vec<usize> {
    let ms: Vec<Option<Arc<Mascara>>> = geos.iter().map(|g| mascara(sc, g)).collect();
    if ms.is_empty() || ms.iter().any(|m| m.is_none()) || piezas.is_empty() { return piezas.to_vec(); }
    let ms: Vec<Arc<Mascara>> = ms.into_iter().flatten().collect();
    let (mut x0, mut y0, mut x1, mut y1) = (i64::MAX, i64::MAX, i64::MIN, i64::MIN);
    for m in &ms { x0 = x0.min(m.x0); y0 = y0.min(m.y0); x1 = x1.max(m.x0 + m.w as i64); y1 = y1.max(m.y0 + m.h as i64); }
    let (ww, hh) = ((x1 - x0) as usize, (y1 - y0) as usize); if ww * hh > 16_000_000 { return piezas.to_vec(); }
    let (mut hu, mut gr) = (vec![0u8; ww * hh], vec![0u8; ww * hh]);
    for m in &ms { for y in 0..m.h { for x in 0..m.w { let j = (m.y0 - y0) as usize * ww + y * ww + (m.x0 - x0) as usize + x; if m.huella[y * m.w + x] != 0 { hu[j] = 1; } if m.grueso[y * m.w + x] != 0 { gr[j] = 1; } } } }
    let cand: Vec<usize> = piezas.iter().copied().filter(|&k| { let b = sc.piezas[k].bb; b[0] < x1 as f64 && b[0] + b[2] > x0 as f64 && b[1] < y1 as f64 && b[1] + b[3] > y0 as f64 }).collect();
    if cand.is_empty() { return vec![]; }
    // cada pieza con un color propio (un número), en su orden de pintado; luego se cuenta lo suyo
    use skia_safe::{surfaces, AlphaType, ColorType, ImageInfo};
    let mut s = surfaces::raster_n32_premul((ww as i32, hh as i32)).expect("lienzo"); let cv = s.canvas(); cv.clear(skia_safe::Color::BLACK); cv.translate((-x0 as f32, -y0 as f32));
    let mut mapa: HashMap<u32, usize> = HashMap::new(); let mut orden: Vec<(u8, f64, usize)> = vec![];
    for (i, &k) in cand.iter().enumerate() { let id = ((i as u32 + 1).wrapping_mul(10368889)) & 0xFFFFFF; mapa.insert(id, i); let e = &sc.piezas[k]; orden.push((e.layer, e.z, i)); }
    orden.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.partial_cmp(&b.1).unwrap()));
    for (_, _, i) in orden { let id = ((i as u32 + 1).wrapping_mul(10368889)) & 0xFFFFFF; let mut e = sc.piezas[cand[i]].clone(); e.fill = hex([(id >> 16) as u8, (id >> 8) as u8, id as u8]); crate::editable::pieza_en(cv, &e); }
    let info = ImageInfo::new((ww as i32, hh as i32), ColorType::RGBA8888, AlphaType::Unpremul, None);
    let mut d = vec![0u8; ww * hh * 4]; assert!(s.read_pixels(&info, &mut d, ww * 4, (0, 0)));
    let (mut tot, mut den, mut gru) = (vec![0f64; cand.len()], vec![0f64; cand.len()], vec![0f64; cand.len()]);
    for i in 0..ww * hh { let key = ((d[4 * i] as u32) << 16) | ((d[4 * i + 1] as u32) << 8) | d[4 * i + 2] as u32; let Some(&j) = mapa.get(&key) else { continue; }; tot[j] += 1.0; if hu[i] != 0 { den[j] += 1.0; } else if gr[i] != 0 { gru[j] += 1.0; } }
    let pos: HashMap<usize, usize> = cand.iter().enumerate().map(|(i, &k)| (k, i)).collect();
    piezas.iter().copied().filter(|k| {
        let Some(&j) = pos.get(k) else { return false; };
        if tot[j] >= 3.0 { return den[j] / tot[j] >= 0.6 && gru[j] / tot[j] < 0.2; }
        let b = sc.piezas[*k].bb; let (x, y) = ((b[0] + b[2] / 2.0).floor() as i64 - x0, (b[1] + b[3] / 2.0).floor() as i64 - y0);
        x >= 0 && y >= 0 && x < ww as i64 && y < hh as i64 && hu[y as usize * ww + x as usize] != 0
    }).collect()
}
/// fondoHuecoLetra: para ocrHoles, un contorno interior solo se cierra si al menos el 90 % de su recorrido está a 2 px o menos de la huella
pub fn hueco_letra(sc: &EscenaDoc, g: &Geo) -> Option<Box<dyn Fn(&[[f64; 2]]) -> bool>> {
    let m = mascara(sc, g)?;
    m.cerca.get_or_init(|| dt(&m.huella, m.w, m.h, true).iter().map(|&d| (d <= 4.0) as u8).collect());
    Some(Box::new(move |l: &[[f64; 2]]| {
        let cerca = m.cerca.get().unwrap(); let (mut n, mut k) = (0f64, 0f64);
        for j in 0..l.len() { let (a, b) = (l[j], l[(j + 1) % l.len()]); let pasos = 1f64.max(((b[0] - a[0]).hypot(b[1] - a[1]) / 1.5).ceil()) as usize;
            for t in 0..pasos { let x = (a[0] + (b[0] - a[0]) * t as f64 / pasos as f64).floor() as i64 - m.x0; let y = (a[1] + (b[1] - a[1]) * t as f64 / pasos as f64).floor() as i64 - m.y0; n += 1.0;
                if x >= 0 && y >= 0 && x < m.w as i64 && y < m.h as i64 && cerca[y as usize * m.w + x as usize] != 0 { k += 1.0; } } }
        n > 0.0 && k / n >= 0.9
    }))
}

// ------------------------------------------------------------------------------------------------ una línea
/// Lo que prepara fondoLineaPrepPasos para reconstruir una línea.
pub struct Prep { uid: String, n: usize, x0: i64, y0: i64, x1: i64, y1: i64, w: usize, h: usize, hueco: Vec<u8>, pub nh: usize, m: Option<Vec<u8>>, k: Vec<u8>, vv: Vec<u8>, b: Vec<u8>, vuelve: Vec<u8>, modelo: Vec<u8>, aparte: Vec<u8>, size: f64,
    /// lo que se ve sin las letras viejas y sin la corrección exacta (Vv de la web): lo que queda al quitar la corrección del hueco
    vsin: Vec<u8> }
fn bb_de(sc: &EscenaDoc, k: usize) -> [f64; 4] { sc.piezas[k].bb }
pub fn linea_prep(sc: &EscenaDoc, g: &Geo, gone: &HashSet<usize>, uid: &str, nlin: usize) -> Option<Prep> {
    let p = g.p; let size = tam(&p, g.size); let pad = 1.5f64.max(0.15 * size);
    let (c, s, c2, s2) = ((-p[4]).cos(), (-p[4]).sin(), p[4].cos(), p[4].sin());
    let hw = p[2] / 2.0 + pad; let hh = p[3].max(1.15 * size) / 2.0 + pad;
    let dentro = |x: f64, y: f64| { let u = c * (x - p[0]) - s * (y - p[1]); let v = s * (x - p[0]) + c * (y - p[1]); u.abs() <= hw && v.abs() <= hh };
    let cs: Vec<[f64; 2]> = [[-hw, -hh], [hw, -hh], [hw, hh], [-hw, hh]].iter().map(|&[u, v]| [p[0] + c2 * u - s2 * v, p[1] + s2 * u + c2 * v]).collect();
    let xs: Vec<f64> = cs.iter().map(|q| q[0]).collect(); let ys: Vec<f64> = cs.iter().map(|q| q[1]).collect();
    let (mut bx0, mut by0, mut bx1, mut by1) = (fmin(&xs), fmin(&ys), fmax(&xs), fmax(&ys));
    let mut gl: Vec<usize> = gone.iter().copied().collect(); gl.sort();
    let mias: Vec<usize> = gl.iter().copied().filter(|&k| { let b = bb_de(sc, k); b[0] < bx1 + 0.5 * size && b[0] + b[2] > bx0 - 0.5 * size && b[1] < by1 + 0.5 * size && b[1] + b[3] > by0 - 0.5 * size }).collect();
    for &k in &mias { let b = bb_de(sc, k); bx0 = bx0.min(b[0]); by0 = by0.min(b[1]); bx1 = bx1.max(b[0] + b[2]); by1 = by1.max(b[1] + b[3]); }
    let ms = mascara(sc, g);
    if let Some(m) = &ms { bx0 = bx0.min(m.x0 as f64); by0 = by0.min(m.y0 as f64); bx1 = bx1.max((m.x0 + m.w as i64) as f64); by1 = by1.max((m.y0 + m.h as i64) as f64); }
    let mm = 8f64.max(0.6 * size).ceil() as i64;
    let x0 = 0i64.max(bx0.floor() as i64 - mm); let y0 = 0i64.max(by0.floor() as i64 - mm);
    let x1 = (sc.w.ceil() as i64).min(bx1.ceil() as i64 + mm); let y1 = (sc.h.ceil() as i64).min(by1.ceil() as i64 + mm);
    if x1 - x0 < 3 || y1 - y0 < 3 || (x1 - x0) * (y1 - y0) > 16_000_000 { return None; }
    let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize); let n = w * h;
    let mut hueco = vec![0u8; n]; let mut m: Option<Vec<u8>> = None;
    if let Some(ms) = &ms {
        for y in 0..ms.h { for x in 0..ms.w { if ms.huella[y * ms.w + x] == 0 { continue; } let (xx, yy) = (ms.x0 + x as i64 - x0, ms.y0 + y as i64 - y0); if xx >= 0 && yy >= 0 && xx < w as i64 && yy < h as i64 { hueco[yy as usize * w + xx as usize] = 1; } } }
    } else {
        // sin medida fiable de las letras: lo que cubrían las piezas viejas y, dentro de la caja, lo que tiene el color del texto
        let mut mk = vec![0u8; n];
        if !mias.is_empty() {
            use skia_safe::{surfaces, AlphaType, ColorType, ImageInfo};
            let mut su = surfaces::raster_n32_premul((w as i32, h as i32)).expect("lienzo"); let cv = su.canvas(); cv.clear(skia_safe::Color::BLACK); cv.translate((-x0 as f32, -y0 as f32));
            let mut ord: Vec<usize> = mias.clone(); ord.sort_by(|&a, &b| sc.piezas[a].z.partial_cmp(&sc.piezas[b].z).unwrap());
            for k in ord { let mut e = sc.piezas[k].clone(); e.fill = "#FFFFFF".into(); crate::editable::pieza_en(cv, &e); }
            let info = ImageInfo::new((w as i32, h as i32), ColorType::RGBA8888, AlphaType::Unpremul, None);
            let mut cov = vec![0u8; n * 4]; assert!(su.read_pixels(&info, &mut cov, w * 4, (0, 0)));
            for i in 0..n { if cov[4 * i] > 6 { mk[i] = 1; } }
        }
        if let Some(og) = &sc.orig {
            let o = og.zona(x0, y0, w, h); let fg = rgb(if g.fill.is_empty() { "#000000" } else { &g.fill }); let bg = rgb(if g.bg.is_empty() { &sc.background } else { &g.bg });
            let v = [fg[0] - bg[0], fg[1] - bg[1], fg[2] - bg[2]]; let vv = v[0] * v[0] + v[1] * v[1] + v[2] * v[2]; let span = vv.sqrt();
            if span >= 20.0 { for y in 0..h { for x in 0..w {
                if !dentro(x0 as f64 + x as f64 + 0.5, y0 as f64 + y as f64 + 0.5) { continue; } let i = y * w + x; let k = 4 * i;
                let t = ((o[k] as f64 - bg[0]) * v[0] + (o[k + 1] as f64 - bg[1]) * v[1] + (o[k + 2] as f64 - bg[2]) * v[2]) / vv;
                let e = [o[k] as f64 - (bg[0] + t * v[0]), o[k + 1] as f64 - (bg[1] + t * v[1]), o[k + 2] as f64 - (bg[2] + t * v[2])]; let off = (e[0] * e[0] + e[1] * e[1] + e[2] * e[2]).sqrt();
                if t > 0.3 && t < 1.3 && off < 20f64.max(0.3 * span) { mk[i] = 1; }
            } } }
        }
        let r = 1f64.max(jsm::round(0.06 * size)) as usize; hueco = mk.clone();
        for _ in 0..r { let mut n2 = hueco.clone(); for y in 0..h { for x in 0..w { let i = y * w + x; if hueco[i] != 0 { continue; } if (x > 0 && hueco[i - 1] != 0) || (x < w - 1 && hueco[i + 1] != 0) || (y > 0 && hueco[i - w] != 0) || (y < h - 1 && hueco[i + w] != 0) { n2[i] = 1; } } } hueco = n2; }
        m = Some(mk);
    }
    // nativo: lo que el detector de texto marca como texto dentro de la caja de la línea, agrandado como el unclip de
    // PaddleOCR, también es hueco: el borrado no depende de que el ajuste de la fuente haya acertado (letras con contorno
    // o sombra sobre fotos, o un ajuste desplazado dejaban las letras viejas a la vista). RECREAR_SIN_HUECO_DETECTOR lo quita.
    // Solo si hace falta: si las letras ajustadas ya cubren el núcleo del texto que ve el detector (probabilidad > 0,5),
    // el hueco se queda ajustado a ellas (se reconstruye menos fondo); si no lo cubren (el ajuste falló), se suma.
    // RECREAR_HUECO_DETECTOR_SIEMPRE=1 lo suma siempre.
    if let (Some(pm), true) = (&sc.prob_texto, std::env::var_os("RECREAR_SIN_HUECO_DETECTOR").is_none()) {
        let r = 2f64.max(0.4 * p[3]);
        let lado = |xx: f64, yy: f64, mu: f64, mv: f64| { let u = c * (xx - p[0]) - s * (yy - p[1]); let v = s * (xx - p[0]) + c * (yy - p[1]); u.abs() <= p[2] / 2.0 + mu && v.abs() <= p[3] / 2.0 + mv };
        let mut tx = vec![0u8; n]; let mut nucleo = vec![0u8; n];
        for y in 0..h { for x in 0..w { let (xx, yy) = (x0 as f64 + x as f64 + 0.5, y0 as f64 + y as f64 + 0.5); if lado(xx, yy, 0.5 * r, 0.5 * r) { let pr = pm.en(xx, yy); if pr > 0.3 { tx[y * w + x] = 1; } if pr > 0.5 { nucleo[y * w + x] = 1; } } } }
        let hace_falta = std::env::var_os("RECREAR_HUECO_DETECTOR_SIEMPRE").is_some() || {
            let dh = dt(&hueco, w, h, true);
            let (nn, cub) = (0..n).filter(|&i| nucleo[i] != 0).fold((0usize, 0usize), |(a, b), i| (a + 1, b + (dh[i] <= 9.0) as usize));
            nn > 0 && (cub as f64) < 0.6 * nn as f64
        };
        if hace_falta && tx.iter().any(|&v| v != 0) {
            let d = dt(&tx, w, h, true);
            for y in 0..h { for x in 0..w { let i = y * w + x; if d[i] <= r * r && lado(x0 as f64 + x as f64 + 0.5, y0 as f64 + y as f64 + 0.5, r, r) { hueco[i] = 1; } } }
        }
    }
    // nativo: lo que el hueco encierra también es hueco: el relleno de unas letras con contorno (letras blancas con
    // borde oscuro: el hueco sale del color del borde y el interior blanco quedaba a la vista) y el ojo de la «o».
    // Solo trozos que no tocan el borde de la ventana, dentro de la caja de la línea y no mayores que unos pocos altos
    // de letra al cuadrado. RECREAR_SIN_ENCERRADO lo quita.
    if std::env::var_os("RECREAR_SIN_ENCERRADO").is_none() {
        let (hwz, hhz) = (p[2] / 2.0 + 3.0, p[3].max(1.15 * size) / 2.0 + 3.0);
        let max_area = (4.0 * size * size).max(64.0) as usize;
        let mut visto = vec![false; n]; let mut cola = Vec::new();
        for i0 in 0..n {
            if hueco[i0] != 0 || visto[i0] { continue; }
            let mut comp = vec![i0]; visto[i0] = true; cola.clear(); cola.push(i0); let mut toca = false;
            while let Some(i) = cola.pop() {
                let (x, y) = (i % w, i / w);
                if x == 0 || y == 0 || x + 1 == w || y + 1 == h { toca = true; }
                for j in [if x > 0 { i - 1 } else { usize::MAX }, if x + 1 < w { i + 1 } else { usize::MAX }, if y > 0 { i - w } else { usize::MAX }, if y + 1 < h { i + w } else { usize::MAX }] {
                    if j != usize::MAX && hueco[j] == 0 && !visto[j] { visto[j] = true; cola.push(j); comp.push(j); }
                }
                if comp.len() > max_area { toca = true; }
            }
            if toca || comp.len() > max_area { continue; }
            let dentro_caja = comp.iter().all(|&i| { let (xx, yy) = (x0 as f64 + (i % w) as f64 + 0.5, y0 as f64 + (i / w) as f64 + 0.5); let u = c * (xx - p[0]) - s * (yy - p[1]); let v = s * (xx - p[0]) + c * (yy - p[1]); u.abs() <= hwz && v.abs() <= hhz });
            if dentro_caja { for &i in &comp { hueco[i] = 1; } }
        }
    }
    for y in 0..h { for x in 0..w { let i = y * w + x; if hueco[i] != 0 && (x < 1 || y < 1 || x >= w - 1 || y >= h - 1) { hueco[i] = 0; } } }
    let mut nh = hueco.iter().filter(|&&v| v != 0).count(); if nh == 0 { return None; }
    // lo que se ve ahora sin las letras viejas y lo que se veía antes, con ellas (sin «Precisión máxima», sin corrección exacta: Vv = V)
    let de_caja = |k: usize| { let e = &sc.piezas[k]; e.doc_cover.as_deref() == Some(uid) || e.fondo.as_deref() == Some(uid) };
    let fuera = |k: usize| gone.contains(&k) || de_caja(k);
    let vw = pintar_zona(sc, x0, y0, w, h, &fuera, None);
    let hay_exacta = sc.piezas.iter().any(|e| e.exacta && !e.del);
    let vsin = if hay_exacta { let f2 = |k: usize| fuera(k) || sc.piezas[k].exacta; pintar_zona(sc, x0, y0, w, h, &f2, None) } else { vw.clone() };
    let bw = pintar_zona(sc, x0, y0, w, h, &de_caja, Some(gone));
    // las demás líneas no sirven de modelo ni se restauran; tampoco el fondo grueso del color del texto de esta
    let (mut vetado, mut modelo) = (vec![0u8; n], vec![0u8; n]);
    if let Some(ms) = &ms { for y in 0..ms.h { let yy = ms.y0 + y as i64 - y0; if yy < 0 || yy >= h as i64 { continue; } for x in 0..ms.w { let xx = ms.x0 + x as i64 - x0; if xx >= 0 && xx < w as i64 && ms.grueso[y * ms.w + x] != 0 { modelo[yy as usize * w + xx as usize] = 1; } } } }
    let mut propia = vec![0u8; n];
    for t in &sc.cajas { if t.del { continue; } let suya = t.uid == uid; for g2 in &t.doc_geo {
        let q = g2.p; if mismo(&q, &p) { continue; }
        let z2 = tam(&q, g2.size); let p2 = 1.5f64.max(0.15 * z2); let a2 = q[2] / 2.0 + p2; let b2 = q[3].max(1.15 * z2) / 2.0 + p2; let r2 = a2.hypot(b2);
        if q[0] + r2 < x0 as f64 || q[0] - r2 > x1 as f64 || q[1] + r2 < y0 as f64 || q[1] - r2 > y1 as f64 { continue; }
        let (qc, qs) = ((-q[4]).cos(), (-q[4]).sin());
        let ya = 0i64.max((q[1] - r2 - y0 as f64).floor() as i64) as usize; let yb = (h as i64).min((q[1] + r2 - y0 as f64).ceil() as i64).max(0) as usize;
        let xa = 0i64.max((q[0] - r2 - x0 as f64).floor() as i64) as usize; let xb = (w as i64).min((q[0] + r2 - x0 as f64).ceil() as i64).max(0) as usize;
        for y in ya..yb { for x in xa..xb { let (xx, yy) = (x0 as f64 + x as f64 + 0.5 - q[0], y0 as f64 + y as f64 + 0.5 - q[1]); if (qc * xx - qs * yy).abs() <= a2 && (qs * xx + qc * yy).abs() <= b2 { vetado[y * w + x] = 1; if suya { propia[y * w + x] = 1; } } } }
    } }
    // el canto y el halo de las letras vectorizadas: también hueco
    {
        let dh = dt(&hueco, w, h, true);
        let tintas: Vec<[f64; 3]> = match &ms { Some(ms) => { let mut t = vec![ms.tc]; t.extend(ms.tintas.iter().copied()); t } None => vec![rgb(if g.fill.is_empty() { "#000000" } else { &g.fill })] };
        let lejos = 24f64.max(ms.as_ref().map_or(24.0, |m| 0.3 * m.contraste));
        let rf = 3f64.max(jsm::round(ms.as_ref().map_or(3.0, |m| m.hw)));
        let grueso = |x: usize, y: usize| { let Some(ms) = &ms else { return false; }; let (xx, yy) = (x0 + x as i64 - ms.x0, y0 + y as i64 - ms.y0); xx >= 0 && yy >= 0 && xx < ms.w as i64 && yy < ms.h as i64 && ms.grueso[yy as usize * ms.w + xx as usize] != 0 };
        for i in 0..n {
            if hueco[i] != 0 || vetado[i] != 0 { continue; } let (x, y) = (i % w, i / w); if x < 1 || y < 1 || x >= w - 1 || y >= h - 1 { continue; }
            let k = 4 * i; let cambia = bw[k] != vw[k] || bw[k + 1] != vw[k + 1] || bw[k + 2] != vw[k + 2];
            let canto = dh[i] <= rf * rf && !grueso(x, y) && tintas.iter().any(|t| cdist([vw[k] as f64, vw[k + 1] as f64, vw[k + 2] as f64], *t) < lejos);
            if dh[i] <= 4.0 || (cambia && dh[i] <= 9.0) || canto { hueco[i] = 1; }
        }
        // el hueco no sale de la zona de su línea: fuera de ella todo vuelve a ser lo que se veía (nada cambia fuera de la caja)
        // la zona: la caja de la línea con 3 px de margen, más lo que de verdad pintaban sus letras (con 2 px)
        let hz = p[3].max(1.15 * size) / 2.0 + 3.0; let wz = p[2] / 2.0 + 3.0;
        let en_zona = |x: f64, y: f64| { let u = c * (x - p[0]) - s * (y - p[1]); let v = s * (x - p[0]) + c * (y - p[1]); u.abs() <= wz && v.abs() <= hz };
        let suya = match &ms { Some(ms) => { let mut t = vec![0u8; n]; for y in 0..ms.h { for x in 0..ms.w { if ms.huella[y * ms.w + x] == 0 { continue; } let (xx, yy) = (ms.x0 + x as i64 - x0, ms.y0 + y as i64 - y0); if xx >= 0 && yy >= 0 && xx < w as i64 && yy < h as i64 { t[yy as usize * w + xx as usize] = 1; } } }
            let d = dt(&t, w, h, true); d.iter().map(|&v| (v <= 4.0) as u8).collect::<Vec<u8>>() } None => vec![0u8; n] };
        // fuera de la zona solo sigue siendo hueco lo que pintaban las piezas escondidas (si volviera, la letra vieja volvería)
        if std::env::var_os("RECREAR_SIN_ZONA").is_none() { for i in 0..n { let k = 4 * i; let cambia = bw[k] != vw[k] || bw[k + 1] != vw[k + 1] || bw[k + 2] != vw[k + 2];
            if hueco[i] != 0 && suya[i] == 0 && !cambia && !en_zona(x0 as f64 + (i % w) as f64 + 0.5, y0 as f64 + (i / w) as f64 + 0.5) { hueco[i] = 0; } } }
        nh = hueco.iter().filter(|&&v| v != 0).count();
        if nh == 0 { return None; }
    }
    // fuera del hueco, lo que se veía (también en las otras líneas: lo que una pieza escondida pintaba allí vuelve)
    let mut kk = vw.clone(); let mut vuelve = vec![0u8; n];
    for i in 0..n { if hueco[i] != 0 || propia[i] != 0 { continue; } let k = 4 * i; if bw[k] == vw[k] && bw[k + 1] == vw[k + 1] && bw[k + 2] == vw[k + 2] { continue; } vuelve[i] = 1; kk[k..k + 3].copy_from_slice(&bw[k..k + 3]); }
    let aparte = modelo.clone(); for i in 0..n { if vetado[i] != 0 { modelo[i] = 1; } }
    Some(Prep { uid: uid.to_string(), n: nlin, x0, y0, x1, y1, w, h, hueco, nh, m, k: kk, vv: vw, b: bw, vuelve, modelo, aparte, size, vsin })
}
/// fondoLisoGrano: el hueco continuado desde el borde y, si alrededor hay grano, con su misma fuerza
fn liso_grano(c: &Prep, k: &[u8], hueco: &[u8]) -> Vec<f32> {
    let (w, h, n) = (c.w, c.h, c.w * c.h); let mut t = vec![0f32; 3 * n]; for i in 0..n { for q in 0..3 { t[3 * i + q] = k[4 * i + q] as f32; } }
    armonico(&mut t, hueco, w, h);
    let mut res: [Vec<f64>; 3] = [vec![], vec![], vec![]];
    for y in 1..h - 1 { for x in 1..w - 1 {
        let i = y * w + x; let mut libre = true; 'a: for dy in -1i64..=1 { for dx in -1i64..=1 { let j = (i as i64 + dy * w as i64 + dx) as usize; if c.hueco[j] != 0 || c.m.as_ref().map_or(false, |m| m[j] != 0) { libre = false; break 'a; } } }
        if !libre { continue; }
        for q in 0..3 { let mut sum = 0f64; for dy in -1i64..=1 { for dx in -1i64..=1 { if dx != 0 || dy != 0 { sum += k[4 * (i as i64 + dy * w as i64 + dx) as usize + q] as f64; } } } res[q].push(k[4 * i + q] as f64 - sum / 8.0); }
    } }
    let sig: Vec<f64> = res.iter().map(|a| { if a.len() < 50 { return 0.0; } let mut t: Vec<f64> = a.iter().map(|v| v.abs()).collect(); t.sort_by(|p, q| p.partial_cmp(q).unwrap()); 1.4826 * t[t.len() >> 1] / (1.0f64 + 1.0 / 8.0).sqrt() }).collect();
    let mut junto = false;
    if res[0].len() >= 50 { let (mut sxy, mut sxx, mut syy) = (0f64, 0f64, 0f64); for j in 0..res[0].len() { let (p, q) = (res[0][j], res[1][j]); sxy += p * q; sxx += p * p; syy += q * q; } junto = sxy / (sxx * syy + 1e-9).sqrt() > 0.5; }
    let mut rnd = azar(&format!("{}:{}", c.uid, c.n)); let grano = fmax(&sig) > 0.8;
    if grano { for i in 0..n { if hueco[i] != 0 { let z0 = gauss(&mut rnd); for q in 0..3 { let z = if junto { z0 } else { gauss(&mut rnd) }; t[3 * i + q] = (t[3 * i + q] as f64 + sig[q] * z) as f32; } } } }
    t
}
struct Plano { fuera: Vec<u8>, copia: Vec<u8>, resto: usize, grano: Vec<(Vec<usize>, [f64; 3], bool)> }
/// fondoPlano: cada trozo del hueco mira su borde: liso, liso con grano o con dibujo o textura (lo único que se copia)
fn plano(c: &Prep) -> Plano {
    let (w, h, n) = (c.w, c.h, c.w * c.h); let (k, hueco, modelo) = (&c.k, &c.hueco, &c.modelo);
    let mut lab = vec![-1i64; n]; let mut comp: Vec<Vec<usize>> = vec![];
    for i in 0..n { if hueco[i] != 0 && lab[i] < 0 { let id = comp.len() as i64; let mut q = vec![i]; lab[i] = id; let mut t = 0;
        while t < q.len() { let j = q[t]; let (x, y) = (j % w, j / w);
            for nb in [if x > 0 { j as i64 - 1 } else { -1 }, if x < w - 1 { j as i64 + 1 } else { -1 }, if y > 0 { j as i64 - w as i64 } else { -1 }, if y < h - 1 { (j + w) as i64 } else { -1 }] {
                if nb >= 0 && hueco[nb as usize] != 0 && lab[nb as usize] < 0 { lab[nb as usize] = id; q.push(nb as usize); } } t += 1; }
        comp.push(q); } }
    let w1 = w + 1; let mut ss = [vec![0f64; w1 * (h + 1)], vec![0f64; w1 * (h + 1)], vec![0f64; w1 * (h + 1)]]; let mut cn = vec![0f64; w1 * (h + 1)];
    for y in 0..h { let (mut a0, mut a1, mut a2, mut nn) = (0f64, 0f64, 0f64, 0f64); for x in 0..w { let i = y * w + x; if hueco[i] == 0 && modelo[i] == 0 { a0 += k[4 * i] as f64; a1 += k[4 * i + 1] as f64; a2 += k[4 * i + 2] as f64; nn += 1.0; }
        let (o, u) = ((y + 1) * w1 + x + 1, y * w1 + x + 1); ss[0][o] = ss[0][u] + a0; ss[1][o] = ss[1][u] + a1; ss[2][o] = ss[2][u] + a2; cn[o] = cn[u] + nn; } }
    let media = |x: usize, y: usize, q: usize| { let (xa, xb, ya, yb) = (x.saturating_sub(2), w.min(x + 3), y.saturating_sub(2), h.min(y + 3)); let f = |a: &[f64]| a[yb * w1 + xb] - a[ya * w1 + xb] - a[yb * w1 + xa] + a[ya * w1 + xa]; let nn = f(&cn); if nn != 0.0 { f(&ss[q]) / nn } else { k[4 * (y * w + x) + q] as f64 } };
    let mut tipo = vec![0u8; comp.len()]; let mut grano = vec![]; let mut sello = vec![-1i64; n]; let mut resto = 0;
    for (id, q) in comp.iter().enumerate() {
        let (mut nn, mut rg) = (0f64, 0f64); let (mut mn, mut mx, mut lmn, mut lmx, mut s2) = ([255f64; 3], [0f64; 3], [255f64; 3], [0f64; 3], [0f64; 3]);
        for &j in q { let (x, y) = (j % w, j / w); for dy in -2i64..=2 { let yy = y as i64 + dy; if yy < 0 || yy >= h as i64 { continue; } for dx in -2i64..=2 { let xx = x as i64 + dx; if xx < 0 || xx >= w as i64 { continue; }
            let i = yy as usize * w + xx as usize; if hueco[i] != 0 || modelo[i] != 0 || sello[i] == id as i64 { continue; } sello[i] = id as i64; nn += 1.0;
            let mut d = [0f64; 3]; for qq in 0..3 { let v = k[4 * i + qq] as f64; let l = media(xx as usize, yy as usize, qq); if v < mn[qq] { mn[qq] = v; } if v > mx[qq] { mx[qq] = v; } if l < lmn[qq] { lmn[qq] = l; } if l > lmx[qq] { lmx[qq] = l; } d[qq] = v - l; s2[qq] += d[qq] * d[qq]; } rg += d[0] * d[1]; } } }
        if nn < 8.0 { tipo[id] = 2; resto += q.len(); continue; }
        let rango = (mx[0] - mn[0]).max(mx[1] - mn[1]).max(mx[2] - mn[2]); let forma = (lmx[0] - lmn[0]).max(lmx[1] - lmn[1]).max(lmx[2] - lmn[2]); let sig = (fmax(&s2) / nn).sqrt();
        tipo[id] = if rango <= 4.0 { 0 } else if forma <= 10.0 && sig <= 12.0 { 1 } else { 2 }; if tipo[id] == 2 { resto += q.len(); }
        if tipo[id] == 1 { grano.push((q.clone(), s2.map(|v| (v / nn).sqrt()), rg / (s2[0] * s2[1] + 1e-9).sqrt() > 0.5)); }
    }
    let (mut fuera, mut copia) = (vec![0u8; n], vec![0u8; n]); for (id, q) in comp.iter().enumerate() { for &j in q { if tipo[id] == 2 { copia[j] = 1; } else { fuera[j] = 1; } } }
    Plano { fuera, copia, resto, grano }
}
/// Una ventana de la imagen tal como se ve ahora (sin las letras viejas), más grande que la de la línea: el contexto que
/// mira el relleno con la red.
pub struct Ventana { pub x0: i64, pub y0: i64, pub w: usize, pub h: usize, pub rgba: Vec<u8> }

/// La ventana de contexto de una línea para el relleno con la red (relleno_nn::ventana alrededor de su hueco).
fn contexto(sc: &EscenaDoc, c: &Prep, gone: &HashSet<usize>, uid: &str) -> Option<Ventana> {
    let (mut hx0, mut hy0, mut hx1, mut hy1) = (i64::MAX, i64::MAX, i64::MIN, i64::MIN);
    for y in 0..c.h { for x in 0..c.w { if c.hueco[y * c.w + x] != 0 { let (xx, yy) = (c.x0 + x as i64, c.y0 + y as i64); hx0 = hx0.min(xx); hy0 = hy0.min(yy); hx1 = hx1.max(xx + 1); hy1 = hy1.max(yy + 1); } } }
    if hx1 <= hx0 { return None; }
    let (iw, ih) = (sc.w.ceil() as usize, sc.h.ceil() as usize);
    let [x0, y0, x1, y1] = crate::relleno_nn::ventana([hx0, hy0, hx1, hy1], iw, ih);
    let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
    if w < 2 || h < 2 || w * h > 16_000_000 { return None; }
    let de_caja = |k: usize| { let e = &sc.piezas[k]; e.doc_cover.as_deref() == Some(uid) || e.fondo.as_deref() == Some(uid) };
    let fuera = |k: usize| gone.contains(&k) || de_caja(k);
    Some(Ventana { x0, y0, w, h, rgba: pintar_zona(sc, x0, y0, w, h, &fuera, None) })
}

/// fondoLineaRelleno: lo liso continuado desde el borde con su grano; lo demás, copiando parches
pub fn linea_relleno(c: &Prep) -> Vec<f32> { linea_relleno_ctx(c, None) }

/// Como linea_relleno; con la ventana de contexto y el modelo de relleno (relleno_nn), lo que tiene dibujo o textura lo
/// rellena la red en vez de la copia de parches. Lo liso, igual en los dos casos.
pub fn linea_relleno_ctx(c: &Prep, ctx: Option<&Ventana>) -> Vec<f32> {
    let pl = plano(c); let n = c.w * c.h;
    let mut t0 = vec![0f32; 3 * n]; for i in 0..n { for q in 0..3 { t0[3 * i + q] = c.k[4 * i + q] as f32; } }
    armonico(&mut t0, &c.hueco, c.w, c.h);
    let mut rnd = azar(&format!("{}:{}", c.uid, c.n));
    for (q, sig, junto) in &pl.grano { for &j in q { let z0 = gauss(&mut rnd); for k in 0..3 { let z = if *junto { z0 } else { gauss(&mut rnd) }; t0[3 * j + k] = (t0[3 * j + k] as f64 + sig[k] * z) as f32; } } }
    if pl.resto == 0 { return t0; }
    let mut k2 = c.k.clone(); for i in 0..n { if pl.fuera[i] != 0 { for q in 0..3 { k2[4 * i + q] = jsm::round(t0[3 * i + q] as f64).clamp(0.0, 255.0) as u8; } } }
    if let (Some(red), Some(v)) = (crate::relleno_nn::global(), ctx) {
        // la ventana con lo ya sabido de la línea (lo liso, ya continuado); no se sabe lo que tiene dibujo
        let mut rgba = v.rgba.clone(); let mut hue = vec![0u8; v.w * v.h];
        // la red ve las otras líneas: darlas por desconocidas (sus cajas enteras) la dejaba sin contexto e inventaba
        // (medido en OTR, entrenamiento). RECREAR_RELLENO_CON_MODELO=1 las da por desconocidas, como antes.
        let con_modelo = std::env::var_os("RECREAR_RELLENO_CON_MODELO").is_some();
        for y in 0..c.h { for x in 0..c.w {
            let (xx, yy) = (c.x0 + x as i64 - v.x0, c.y0 + y as i64 - v.y0);
            if xx < 0 || yy < 0 || xx >= v.w as i64 || yy >= v.h as i64 { continue; }
            let (i, j) = (y * c.w + x, yy as usize * v.w + xx as usize);
            rgba[4 * j..4 * j + 3].copy_from_slice(&k2[4 * i..4 * i + 3]);
            if pl.copia[i] != 0 || (con_modelo && c.modelo[i] != 0) { hue[j] = 1; }
        } }
        // RECREAR_RELLENO_NN_FINO=1: la red solo rellena los trozos finos del hueco (forma de letra: medio grosor ≤ 0,25
        // del cuerpo); los gruesos (un rectángulo entero) van con la copia de parches, que no inventa objetos
        let suya: Vec<u8> = if std::env::var_os("RECREAR_RELLENO_NN_FINO").is_some() {
            let d = dt(&pl.copia, c.w, c.h, false); let lim = (0.25 * c.size).max(3.0); let lim2 = lim * lim;
            let mut lab = vec![usize::MAX; n]; let mut out = vec![0u8; n]; let mut pila = Vec::new();
            for i0 in 0..n { if pl.copia[i0] == 0 || lab[i0] != usize::MAX { continue; }
                let mut comp = vec![i0]; lab[i0] = i0; pila.clear(); pila.push(i0); let mut maxd = 0f64;
                while let Some(i) = pila.pop() { maxd = maxd.max(d[i]); let (x, y) = (i % c.w, i / c.w);
                    for j in [if x > 0 { i - 1 } else { usize::MAX }, if x + 1 < c.w { i + 1 } else { usize::MAX }, if y > 0 { i - c.w } else { usize::MAX }, if y + 1 < c.h { i + c.w } else { usize::MAX }] {
                        if j != usize::MAX && pl.copia[j] != 0 && lab[j] == usize::MAX { lab[j] = i0; pila.push(j); comp.push(j); } } }
                if maxd <= lim2 { for &i in &comp { out[i] = 1; } } }
            out
        } else { pl.copia.clone() };
        if suya.iter().any(|&v| v != 0) { if let Some(r) = red.rellenar(&rgba, v.w, v.h, &hue) {
            if let Ok(dir) = std::env::var("RECREAR_DEPURA_RED") {
                let mut a = format!("P6 {} {} 255\n", v.w, v.h).into_bytes(); for i in 0..v.w * v.h { a.extend_from_slice(&rgba[4 * i..4 * i + 3]); }
                let _ = std::fs::write(format!("{dir}/red_{}_{}_entra.ppm", c.uid, c.n), a);
                let mut m = format!("P5 {} {} 255\n", v.w, v.h).into_bytes(); m.extend(hue.iter().map(|&x| if x != 0 { 255u8 } else { 0 }));
                let _ = std::fs::write(format!("{dir}/red_{}_{}_hueco.pgm", c.uid, c.n), m);
                let mut o = format!("P6 {} {} 255\n", v.w, v.h).into_bytes(); for i in 0..v.w * v.h { for q in 0..3 { o.push(r[3 * i + q].clamp(0.0, 255.0) as u8); } }
                let _ = std::fs::write(format!("{dir}/red_{}_{}_sale.ppm", c.uid, c.n), o);
                let nan = r.iter().filter(|x| !x.is_finite()).count(); eprintln!("  red {} {}: ventana {}×{} en ({}, {}), hueco {} px, salida no finita {nan}", c.uid, c.n, v.w, v.h, v.x0, v.y0, hue.iter().filter(|&&x| x != 0).count());
            }
            for y in 0..c.h { for x in 0..c.w {
                let i = y * c.w + x; if suya[i] == 0 { continue; }
                let (xx, yy) = (c.x0 + x as i64 - v.x0, c.y0 + y as i64 - v.y0);
                if xx < 0 || yy < 0 || xx >= v.w as i64 || yy >= v.h as i64 { continue; }
                let j = yy as usize * v.w + xx as usize; for q in 0..3 { t0[3 * i + q] = r[3 * j + q]; }
            } }
            let resto: Vec<u8> = (0..n).map(|i| (pl.copia[i] != 0 && suya[i] == 0) as u8).collect();
            if !resto.iter().any(|&v| v != 0) { return t0; }
            // lo grueso, con parches, sabiendo ya lo que puso la red
            for i in 0..n { if suya[i] != 0 { for q in 0..3 { k2[4 * i + q] = jsm::round(t0[3 * i + q] as f64).clamp(0.0, 255.0) as u8; } } }
            let t = rellena(&k2, &resto, Some(&c.modelo), c.w, c.h, Some(&c.aparte), 8000.0).unwrap_or_else(|| liso_grano(c, &k2, &resto));
            for i in 0..n { if resto[i] != 0 { for q in 0..3 { t0[3 * i + q] = t[3 * i + q]; } } }
            return t0;
        } }
    }
    if pl.resto > 400000 { return t0; }
    let t = rellena(&k2, &pl.copia, Some(&c.modelo), c.w, c.h, Some(&c.aparte), 8000.0).unwrap_or_else(|| liso_grano(c, &k2, &pl.copia));
    for i in 0..n { if pl.copia[i] != 0 { for q in 0..3 { t0[3 * i + q] = t[3 * i + q]; } } }
    t0
}
/// fondoLineaFin: los tramos de píxeles por color (de la paleta) del hueco y los que vuelven a verse como antes
pub fn linea_fin(c: &Prep, t: &[f32]) -> Vec<(u32, Vec<i32>)> {
    let Some((pal, out)) = paleta(t, &c.hueco, c.w, c.h, 256) else { return vec![]; };
    let mut runs: Vec<(u32, Vec<i32>)> = vec![]; let mut idx: HashMap<u32, usize> = HashMap::new();
    let mut pon = |x: i32, y: i32, r: u8, g: u8, b: u8| { let key = ((r as u32) << 16) | ((g as u32) << 8) | b as u32; let j = *idx.entry(key).or_insert_with(|| { runs.push((key, vec![])); runs.len() - 1 }); let a = &mut runs[j].1; let l = a.len();
        if l > 0 && a[l - 2] == y && a[l - 3] + a[l - 1] == x { a[l - 1] += 1; } else { a.extend([x, y, 1]); } };
    for y in 0..c.h { for x in 0..c.w {
        let i = y * c.w + x; let k = 4 * i; let (xx, yy) = ((c.x0 + x as i64) as i32, (c.y0 + y as i64) as i32);
        if c.hueco[i] != 0 { let [r, g, b] = pal[out[i] as usize]; if c.vsin[k] != r || c.vsin[k + 1] != g || c.vsin[k + 2] != b { pon(xx, yy, r, g, b); } }
        else if c.vuelve[i] != 0 { pon(xx, yy, c.b[k], c.b[k + 1], c.b[k + 2]); }
    } }
    let _ = (c.x1, c.y1);
    runs
}
const PM_TRAMOS: usize = 2000;
fn pix_box(r: &[i32]) -> [f64; 4] { let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN); for t in r.chunks_exact(3) { x0 = x0.min(t[0]); x1 = x1.max(t[0] + t[2]); y0 = y0.min(t[1]); y1 = y1.max(t[1] + 1); } if x0 == i32::MAX { [0.0; 4] } else { [x0 as f64, y0 as f64, (x1 - x0) as f64, (y1 - y0) as f64] } }

/// Lo que dejó al_dia: cuántas líneas, píxeles del hueco y piezas nuevas.
#[derive(Default, Debug, Clone)]
pub struct Hecho { pub lineas: usize, pub hueco: usize, pub piezas: usize, pub ms: f64 }
/// fondoAlDia: de una vez, todo lo que falta por reconstruir (como «Listo»): por cada caja tocada, cada línea, y sus piezas nuevas
/// encima de la recreación, de esa caja (docCover) y de ese texto (fondo)
pub fn al_dia(sc: &mut EscenaDoc) -> Hecho {
    let t0 = Instant::now(); let mut hecho = Hecho::default();
    let cola = std::mem::take(&mut sc.pend);
    for (uid, gone) in cola {
        // también una caja borrada: lo de detrás de sus letras se reconstruye (la web lo deja sin rehacer; con «Precisión
        // máxima» quedaría la corrección exacta de las letras viejas a la vista)
        let Some(ci) = sc.cajas.iter().position(|x| x.uid == uid) else { continue; }; if sc.cajas[ci].doc_clean { continue; }
        let g: HashSet<usize> = gone.iter().copied().collect();
        let capa = gone.first().and_then(|&k| sc.piezas[k].doc_layer).unwrap_or(CAPA_REC);
        let geos = sc.cajas[ci].doc_geo.clone();
        let mut pares = vec![];
        for (n, geo) in geos.iter().enumerate() { let prep = linea_prep(sc, geo, &g, &uid, n);
            if let Ok(dir) = std::env::var("RECREAR_DEPURA_FONDO") {
                eprintln!("fondo {uid} línea {n}: geo {:?} size {:.1} → {}", geo.p.map(|v| (v * 10.0).round() / 10.0), geo.size, match &prep { Some(c) => format!("ventana {}×{} en ({}, {}), hueco {} px", c.w, c.h, c.x0, c.y0, c.nh), None => "sin hueco".into() });
                if let Some(c) = &prep { let mut b = format!("P5 {} {} 255\n", c.w, c.h).into_bytes(); b.extend(c.hueco.iter().map(|&v| if v != 0 { 255u8 } else { 0 })); let _ = std::fs::write(format!("{dir}/hueco_{uid}_{n}.pgm"), b); }
            }
            if let Some(c) = prep {
            let ctx = crate::relleno_nn::global().and_then(|_| contexto(sc, &c, &g, &uid));
            let t = linea_relleno_ctx(&c, ctx.as_ref()); hecho.lineas += 1; hecho.hueco += c.nh; pares.push(linea_fin(&c, &t)); quitar_exacta(sc, &c); } }
        let num = |s: &str| s.chars().filter(|c| c.is_ascii_digit()).collect::<String>().parse::<u64>().unwrap_or(0);
        let mut mid = sc.piezas.iter().map(|x| num(&x.id)).chain(sc.cajas.iter().map(|x| num(&x.id))).max().unwrap_or(0);
        let mut mz = sc.piezas.iter().map(|x| x.z).chain(sc.cajas.iter().map(|x| x.z)).fold(0.0, f64::max);
        for runs in pares { for (col, r) in runs { for ch in r.chunks(3 * PM_TRAMOS) {
            mid += 1; mz += 1.0; sc.n_fondo += 1; let rr = ch.to_vec(); let bb = pix_box(&rr);
            sc.piezas.push(Pieza { id: format!("e{mid}"), uid: format!("u{}", crate::editable::fnv(&format!("fondo|{uid}|{}", sc.n_fondo))), z: mz, fill: hex([(col >> 16) as u8, (col >> 8) as u8, col as u8]),
                paths: vec![], bb, layer: capa, doc_of: None, del: false, runs: Some(rr), fondo: Some(uid.clone()), doc_cover: Some(uid.clone()), doc_layer: None, by: "ocr", exacta: false });
            hecho.piezas += 1;
        } } }
    }
    let _ = CAPA_OCULTA;
    hecho.ms = t0.elapsed().as_secs_f64() * 1000.0; hecho
}

/// Con «Precisión máxima»: fuera la corrección exacta del hueco (eran las letras viejas, píxel a píxel), como fondoLineaFin.
fn quitar_exacta(sc: &mut EscenaDoc, c: &Prep) {
    let (x0, y0, x1, y1, w) = (c.x0 as i32, c.y0 as i32, c.x1 as i32, c.y1 as i32, c.w);
    for e in sc.piezas.iter_mut() {
        if !e.exacta || e.del { continue; } let Some(r) = e.runs.as_ref() else { continue };
        let mut out: Vec<i32> = Vec::with_capacity(r.len()); let mut toco = false;
        for t in r.chunks_exact(3) {
            let (rx, ry, rl) = (t[0], t[1], t[2]);
            if ry < y0 || ry >= y1 || rx + rl <= x0 || rx >= x1 { out.extend([rx, ry, rl]); continue; }
            let mut s0 = -1i32;
            for xx in rx..rx + rl {
                let en = xx >= x0 && xx < x1 && c.hueco[(ry - y0) as usize * w + (xx - x0) as usize] != 0;
                if en { toco = true; if s0 >= 0 { out.extend([s0, ry, xx - s0]); s0 = -1; } } else if s0 < 0 { s0 = xx; }
            }
            if s0 >= 0 { out.extend([s0, ry, rx + rl - s0]); }
        }
        if toco { if out.is_empty() { e.del = true; } else { let b = pix_box(&out); e.bb = b; } e.runs = Some(out); }
    }
}
