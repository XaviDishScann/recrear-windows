//! El trazado del motor anterior de index.html (paletteOf, classify, thinFix, contours, simplify, traceWin sin
//! limpieza, paintRec, gblur, recScore, missingCols), con la misma aritmética de JavaScript: double en las cuentas,
//! float32 donde la app usa Float32Array, Uint8ClampedArray al escribir, Map en orden de inserción y el sort de V8.
use crate::anterior::u8c;
use crate::jsm;
use crate::jssort;
use crate::teselas::Px;
use skia_safe::{surfaces, AlphaType, Color, ColorType, ImageInfo, Matrix, Paint, PathBuilder, PathFillType, Rect};

pub type Rgb = [f64; 3];
pub type Lazo = Vec<[f64; 2]>;

/// La ventana de la recreación, en píxeles del Original.
#[derive(Clone, Copy, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Ventana { pub x: f64, pub y: f64, pub w: f64, pub h: f64 }

#[inline] pub fn cdist(p: &Rgb, q: &Rgb) -> f64 { jsm::max(jsm::max((p[0] - q[0]).abs(), (p[1] - q[1]).abs()), (p[2] - q[2]).abs()) }
#[inline] fn f32r(x: f64) -> f64 { x as f32 as f64 }

/// `paletteOf(px, w, h, extra)`: los colores planos más frecuentes, a lo sumo 24, y los que se añaden después.
pub fn palette_of(px: &[u8], w: usize, h: usize, extra: &[Rgb]) -> Vec<Rgb> {
    let n_px = w * h;
    let st = ((n_px as f64 / 300000.0).floor() as usize).max(1);
    let mut idx = vec![u32::MAX; 1 << 15];
    let mut bins: Vec<[f64; 4]> = vec![];
    let mut n = 0f64;
    let mut i = w + 1;
    let fin = (n_px as isize - w as isize - 1).max(0) as usize;
    let wi = w as isize * 4;
    while i < fin {
        let j = i * 4; let mut mx = 0i32;
        for o in [-4isize, 4, -wi, wi] {
            let k = (j as isize + o) as usize;
            let d = (px[j] as i32 - px[k] as i32).abs() + (px[j + 1] as i32 - px[k + 1] as i32).abs() + (px[j + 2] as i32 - px[k + 2] as i32).abs();
            mx = mx.max(d);
        }
        if mx <= 36 {
            let k = ((px[j] >> 3) as usize) << 10 | ((px[j + 1] >> 3) as usize) << 5 | (px[j + 2] >> 3) as usize;
            if idx[k] == u32::MAX { idx[k] = bins.len() as u32; bins.push([0.0; 4]); }
            let b = &mut bins[idx[k] as usize];
            b[0] += px[j] as f64; b[1] += px[j + 1] as f64; b[2] += px[j + 2] as f64; b[3] += 1.0; n += 1.0;
        }
        i += st;
    }
    let mut cand = bins;
    jssort::sort_by(&mut cand, |p, q| q[3] - p[3]);
    struct E { c: Rgb, n: f64 }
    let mut pal: Vec<E> = vec![];
    let lim = jsm::max(3.0, n * 0.0002);
    for b in &cand {
        if b[3] < lim || pal.len() >= 24 { break; }
        let c = [b[0] / b[3], b[1] / b[3], b[2] / b[3]];
        if !pal.iter().any(|p| cdist(&p.c, &c) < 28.0) { pal.push(E { c, n: 0.0 }); }
    }
    for c in extra { if !pal.iter().any(|p| cdist(&p.c, c) < 18.0) { pal.push(E { c: *c, n: 0.0 }); } }
    if pal.is_empty() { pal.push(E { c: [255.0; 3], n: 0.0 }); }
    for _ in 0..2 {
        let mut acc = vec![[0f64; 4]; pal.len()];
        for b in &cand {
            let c = [b[0] / b[3], b[1] / b[3], b[2] / b[3]];
            let (mut bi, mut bd) = (0usize, 1e9);
            for (i, p) in pal.iter().enumerate() { let d = cdist(&p.c, &c); if d < bd { bd = d; bi = i; } }
            if bd < 30.0 { let a = &mut acc[bi]; a[0] += b[0]; a[1] += b[1]; a[2] += b[2]; a[3] += b[3]; }
        }
        for (i, p) in pal.iter_mut().enumerate() {
            if acc[i][3] != 0.0 && !extra.iter().any(|e| cdist(e, &p.c) < 1.0) { p.c = [acc[i][0] / acc[i][3], acc[i][1] / acc[i][3], acc[i][2] / acc[i][3]]; }
            p.n = acc[i][3];
        }
    }
    let mut pal: Vec<E> = pal.into_iter().filter(|p| p.n > 0.0 || extra.iter().any(|e| cdist(e, &p.c) < 18.0)).collect();
    // sort de V8 sobre objetos: se ordenan índices y se reconstruye
    let mut ix: Vec<usize> = (0..pal.len()).collect();
    { let ns: Vec<f64> = pal.iter().map(|p| p.n).collect(); jssort::sort_by(&mut ix, |a, b| ns[*b] - ns[*a]); }
    let mut out = Vec::with_capacity(ix.len());
    for i in ix { let c = pal[i].c; out.push([jsm::round(c[0]), jsm::round(c[1]), jsm::round(c[2])]); }
    pal.clear();
    out
}

/// `classify(px, n, pal)`: el color de la paleta más cercano y, en un borde, la mezcla de dos tintas que mejor explica el píxel.
pub struct Clases { pub c1: Vec<u8>, pub c2: Vec<u8>, pub t: Vec<f32> }
pub fn classify(px: &[u8], n: usize, pal: &[Rgb]) -> Clases {
    let k_n = pal.len();
    let (mut c1, mut c2, mut t) = (vec![0u8; n], vec![0u8; n], vec![0f32; n]);
    for i in 0..n {
        let j = i * 4; let (r, g, b) = (px[j] as f64, px[j + 1] as f64, px[j + 2] as f64);
        let (mut bi, mut bd) = (0usize, 1e12);
        for k in 0..k_n { let (dr, dg, db) = (r - pal[k][0], g - pal[k][1], b - pal[k][2]); let d = dr * dr + dg * dg + db * db; if d < bd { bd = d; bi = k; } }
        c1[i] = bi as u8; c2[i] = bi as u8; t[i] = 1.0;
        if bd < 64.0 || k_n < 2 { continue; }
        let (ar, ag, ab) = (pal[bi][0], pal[bi][1], pal[bi][2]); let mut best = 1e12;
        for k in 0..k_n {
            if k == bi { continue; }
            let (er, eg, eb) = (ar - pal[k][0], ag - pal[k][1], ab - pal[k][2]);
            let mut ee = er * er + eg * eg + eb * eb; if ee == 0.0 { ee = 1.0; }
            let mut s = ((r - pal[k][0]) * er + (g - pal[k][1]) * eg + (b - pal[k][2]) * eb) / ee; s = if s < 0.0 { 0.0 } else if s > 1.0 { 1.0 } else { s };
            let (qr, qg, qb) = (r - pal[k][0] - s * er, g - pal[k][1] - s * eg, b - pal[k][2] - s * eb); let res = qr * qr + qg * qg + qb * qb;
            if res < best { best = res; c2[i] = k as u8; t[i] = s as f32; }
        }
        if best > 2500.0 { c2[i] = bi as u8; t[i] = 1.0; }
    }
    Clases { c1, c2, t }
}

/// `thinFix(cov, w, h, iso)`: cada píxel a medio cubrir con su propio nivel, para que el contorno encierre justo su parte.
pub fn thin_fix(cov: &mut [f32], w: usize, h: usize, iso: f64) {
    let (wi, hi) = (w as i64, h as i64);
    let at = |cov: &[f32], x: i64, y: i64| -> f64 { if x < 0 || y < 0 || x >= wi || y >= hi { 0.0 } else { cov[(y * wi + x) as usize] as f64 } };
    let mut g = vec![0f32; cov.len()]; let mut u = [0f32; 16];
    for y in 0..hi { for x in 0..wi {
        let i = (y * wi + x) as usize; let c = cov[i] as f64;
        if c <= 0.02 || c >= 0.98 { g[i] = cov[i]; continue; }
        let mut k = 0;
        for sy in 0..4 { for sx in 0..4 {
            let xx = x as f64 + (sx as f64 + 0.5) / 4.0 - 0.5; let yy = y as f64 + (sy as f64 + 0.5) / 4.0 - 0.5;
            let (i0, j0) = (xx.floor(), yy.floor()); let (fx, fy) = (xx - i0, yy - j0); let (i0, j0) = (i0 as i64, j0 as i64);
            u[k] = ((at(cov, i0, j0) * (1.0 - fx) + at(cov, i0 + 1, j0) * fx) * (1.0 - fy) + (at(cov, i0, j0 + 1) * (1.0 - fx) + at(cov, i0 + 1, j0 + 1) * fx) * fy) as f32; k += 1;
        } }
        u.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let q = (1.0 - c) * 16.0; let lo = jsm::min(15.0, jsm::max(0.0, (q - 0.5).floor())); let hi2 = jsm::min(15.0, lo + 1.0); let f = jsm::min(1.0, jsm::max(0.0, q - 0.5 - lo));
        let tau = u[lo as usize] as f64 * (1.0 - f) + u[hi2 as usize] as f64 * f;
        g[i] = jsm::max(0.0, jsm::min(1.0, c - tau + iso)) as f32;
    } }
    cov.copy_from_slice(&g);
}

/// `contours(cov, gw, gh, iso)`: los contornos al nivel iso (marching squares), cada lazo con el interior a su izquierda.
pub fn contours(cov: &[f32], gw: usize, gh: usize, iso: f64) -> Vec<Lazo> {
    let (gwi, ghi) = (gw as i64, gh as i64);
    let at = |x: i64, y: i64| -> f64 { if x < 0 || y < 0 || x >= gwi || y >= ghi { 0.0 } else { cov[(y * gwi + x) as usize] as f64 } };
    let g = gwi + 1;
    let eid = |x: i64, y: i64, v: i64| -> usize { ((((y + 1) * (g + 1) + (x + 1)) << 1) | v) as usize };
    let tam = (((ghi + 2) * (g + 1) + g + 2) << 1) as usize;
    // pts y lk: Map de la app; aquí índices densos y el orden de inserción de lk aparte
    let mut pts_ix = vec![u32::MAX; tam];
    let mut pts: Vec<[f64; 2]> = vec![];
    let mut lk_ix = vec![u32::MAX; tam];
    let mut lk: Vec<(usize, Vec<usize>)> = vec![];
    let mut pt = |x: i64, y: i64, v: i64, pts_ix: &mut Vec<u32>, pts: &mut Vec<[f64; 2]>| -> usize {
        let k = eid(x, y, v);
        if pts_ix[k] == u32::MAX {
            let p = if v == 1 { let (a, b) = (at(x, y), at(x, y + 1)); [x as f64, y as f64 + (iso - a) / (b - a)] } else { let (a, b) = (at(x, y), at(x + 1, y)); [x as f64 + (iso - a) / (b - a), y as f64] };
            pts_ix[k] = pts.len() as u32; pts.push(p);
        }
        k
    };
    let mut link = |a: usize, b: usize, lk_ix: &mut Vec<u32>, lk: &mut Vec<(usize, Vec<usize>)>| {
        for (s, t) in [(a, b), (b, a)] {
            if lk_ix[s] == u32::MAX { lk_ix[s] = lk.len() as u32; lk.push((s, vec![])); }
            lk[lk_ix[s] as usize].1.push(t);
        }
    };
    for y in -1..ghi { for x in -1..gwi {
        let (a, b, c, d) = (at(x, y), at(x + 1, y), at(x + 1, y + 1), at(x, y + 1));
        let (ia, ib, ic, id) = (a >= iso, b >= iso, c >= iso, d >= iso);
        if ia == ib && ib == ic && ic == id { continue; }
        let mut e = [0usize; 4]; let mut ne = 0;
        if ia != ib { e[ne] = pt(x, y, 0, &mut pts_ix, &mut pts); ne += 1; }
        if ib != ic { e[ne] = pt(x + 1, y, 1, &mut pts_ix, &mut pts); ne += 1; }
        if id != ic { e[ne] = pt(x, y + 1, 0, &mut pts_ix, &mut pts); ne += 1; }
        if ia != id { e[ne] = pt(x, y, 1, &mut pts_ix, &mut pts); ne += 1; }
        if ne == 2 { link(e[0], e[1], &mut lk_ix, &mut lk); }
        else if ne == 4 {
            if ((a + b + c + d) / 4.0 >= iso) == ia { link(e[0], e[1], &mut lk_ix, &mut lk); link(e[2], e[3], &mut lk_ix, &mut lk); }
            else { link(e[0], e[3], &mut lk_ix, &mut lk); link(e[1], e[2], &mut lk_ix, &mut lk); }
        }
    } }
    let mut loops: Vec<Lazo> = vec![];
    let mut seen = vec![false; tam];
    for ki in 0..lk.len() {
        let k0 = lk[ki].0;
        if seen[k0] { continue; }
        let mut l: Lazo = vec![]; let mut prev = usize::MAX; let mut k = Some(k0);
        while let Some(kk) = k {
            if seen[kk] { break; }
            seen[kk] = true; l.push(pts[pts_ix[kk] as usize]);
            let nb = &lk[lk_ix[kk] as usize].1;
            let nx = if nb[0] != prev { Some(nb[0]) } else { nb.get(1).copied() };
            prev = kk; k = nx;
        }
        if l.len() >= 3 { loops.push(l); }
    }
    let val = |xx: f64, yy: f64| -> f64 { let (i, j) = (xx.floor(), yy.floor()); let (fx, fy) = (xx - i, yy - j); let (i, j) = (i as i64, j as i64);
        (at(i, j) * (1.0 - fx) + at(i + 1, j) * fx) * (1.0 - fy) + (at(i, j + 1) * (1.0 - fx) + at(i + 1, j + 1) * fx) * fy };
    for l in loops.iter_mut() {
        let n = l.len(); let mut v = 0f64;
        let mut idx: Vec<(f64, usize)> = (0..n).map(|i| (jsm::hypot2(l[(i + 1) % n][0] - l[i][0], l[(i + 1) % n][1] - l[i][1]), i)).collect();
        jssort::sort_by(&mut idx, |p, q| q.0 - p.0);
        for &(len, i) in idx.iter().take(7) {
            if len < 1e-6 { continue; }
            let (p, q) = (l[i], l[(i + 1) % n]); let (mx, my) = ((p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0);
            let (nx, ny) = (-(q[1] - p[1]) / len * 0.3, (q[0] - p[0]) / len * 0.3);
            let s = val(mx + nx, my + ny) - val(mx - nx, my - ny);
            v += if s > 0.0 { 1.0 } else if s < 0.0 { -1.0 } else { s };
        }
        if v < 0.0 { l.reverse(); }
    }
    loops
}

/// `simplify(L, eps)`: menos puntos, nunca a más de eps del contorno.
pub fn simplify(l: &Lazo, eps: f64) -> Lazo {
    let n = l.len(); if n < 8 { return l.clone(); }
    let (mut far, mut fd) = (0usize, -1f64);
    for k in 1..n { let d = jsm::pow(l[k][0] - l[0][0], 2.0) + jsm::pow(l[k][1] - l[0][1], 2.0); if d > fd { fd = d; far = k; } }
    let el = n + 1; let e = |k: usize| if k == n { l[0] } else { l[k] };
    let mut keep = vec![false; el]; let e2 = eps * eps; let mut st: Vec<(usize, usize)> = vec![(0, far), (far, el - 1)];
    keep[0] = true; keep[far] = true;
    while let Some((i, j)) = st.pop() {
        if j <= i + 1 { continue; }
        let ([x1, y1], [x2, y2]) = (e(i), e(j)); let (dx, dy) = (x2 - x1, y2 - y1); let dd = dx * dx + dy * dy;
        let (mut bi, mut bd) = (usize::MAX, e2);
        for k in i + 1..j {
            let [x, y] = e(k); let c = dx * (y - y1) - dy * (x - x1);
            let d = if dd < 1e-12 { jsm::pow(x - x1, 2.0) + jsm::pow(y - y1, 2.0) } else { c * c / dd };
            if d > bd { bd = d; bi = k; }
        }
        if bi != usize::MAX { keep[bi] = true; st.push((i, bi)); st.push((bi, j)); }
    }
    let out: Lazo = (0..n).filter(|&k| keep[k]).map(|k| l[k]).collect();
    if out.len() >= 3 { out } else { l.clone() }
}

/// `traceWin(win, k, pal, iso, eps)` sin limpieza: las capas (una por tinta; la 0 es el fondo), en píxeles del Original.
pub fn trace_win(an: &mut crate::anterior::Anterior, win: Ventana, k: f64, pal: &[Rgb], iso: f64, eps: f64) -> Vec<Vec<Lazo>> {
    let (t, m) = (1536i64, 3i64);
    let tw = (win.w * k).ceil() as i64; let th = (win.h * k).ceil() as i64;
    let nx = (tw as f64 / t as f64).ceil() as i64; let ny = (th as f64 / t as f64).ceil() as i64;
    let mut layers: Vec<Vec<Lazo>> = vec![vec![]; pal.len()];
    for ty in 0..ny { for tx in 0..nx {
        let x0 = (tx * t - m).max(0); let y0 = (ty * t - m).max(0); let x1 = tw.min((tx + 1) * t + m); let y1 = th.min((ty + 1) * t + m);
        let s = an.src_tile(win.x + x0 as f64 / k, win.y + y0 as f64 / k, (x1 - x0) as f64 / k, (y1 - y0) as f64 / k, k, false);
        let n = s.w * s.h;
        let cl2 = classify(&s.d, n, pal);
        // cada tinta es independiente de las demás: se trazan a la vez y se guardan en el orden de la app
        use rayon::prelude::*;
        let por_capa: Vec<Vec<Lazo>> = (1..pal.len()).into_par_iter().map(|l| {
            let lu = l as u8; let mut any = false; let mut cov = vec![0f32; n];
            for i in 0..n {
                let (a, b) = (cl2.c1[i] >= lu, cl2.c2[i] >= lu);
                let v = if a == b { if a { 1.0 } else { 0.0 } } else if a { cl2.t[i] as f64 } else { 1.0 - cl2.t[i] as f64 };
                cov[i] = v as f32; if v >= iso { any = true; }
            }
            if !any { let mut mx = 0f64; for i in 0..n { if cov[i] as f64 > mx { mx = cov[i] as f64; } } if mx < 0.1 { return vec![]; } }
            thin_fix(&mut cov, s.w, s.h, iso);
            contours(&cov, s.w, s.h, iso).iter().map(|lp| simplify(lp, eps).iter().map(|p| [win.x + (x0 as f64 + p[0] + 0.5) / k, win.y + (y0 as f64 + p[1] + 0.5) / k]).collect()).collect()
        }).collect();
        for (l, v) in por_capa.into_iter().enumerate() { layers[l + 1].extend(v); }
    } }
    layers
}

fn color(c: &Rgb) -> Color { let r = |v: f64| jsm::round(v) as u8; Color::from_rgb(r(c[0]), r(c[1]), r(c[2])) }

/// `paintRec(rec, can)` de unas capas (sin escena): el fondo de la tinta 0 y cada capa con nonzero y antialias.
pub fn paint_rec(win: Ventana, pal: &[Rgb], layers: &[Vec<Lazo>], w: usize, h: usize) -> Vec<u8> {
    let (wi, hi) = (w as i32, h as i32);
    let mut s = surfaces::raster_n32_premul((wi, hi)).expect("lienzo");
    let cv = s.canvas();
    let (kx, ky) = (w as f64 / win.w, h as f64 / win.h);
    let mut bg = Paint::default(); bg.set_color(color(&pal[0])); cv.draw_rect(Rect::from_wh(wi as f32, hi as f32), &bg);
    cv.set_matrix(&Matrix::new_all(kx as f32, 0.0, (-win.x * kx) as f32, 0.0, ky as f32, (-win.y * ky) as f32, 0.0, 0.0, 1.0).into());
    for (i, ls) in layers.iter().enumerate() {
        if i == 0 || ls.is_empty() { continue; }
        let mut pb = PathBuilder::new();
        for l in ls { pb.move_to((l[0][0] as f32, l[0][1] as f32)); for q in &l[1..] { pb.line_to((q[0] as f32, q[1] as f32)); } pb.close(); }
        let mut p = pb.detach(); p.set_fill_type(PathFillType::Winding);
        let mut pa = Paint::default(); pa.set_anti_alias(true); pa.set_color(color(&pal[i]));
        cv.draw_path(&p, &pa);
    }
    cv.reset_matrix();
    let info = ImageInfo::new((wi, hi), ColorType::RGBA8888, AlphaType::Unpremul, None);
    let mut buf = vec![0u8; w * h * 4];
    assert!(s.read_pixels(&info, &mut buf, w * 4, (0, 0)));
    buf
}

/// `gblur(px, w, h, sg)`: desenfoque gaussiano separable (Float32Array intermedio, Uint8ClampedArray al final).
pub fn gblur(px: &[u8], w: usize, h: usize, sg: f64) -> Vec<u8> {
    if !(sg >= 0.2) { return px.to_vec(); }
    let r = (sg * 3.0).ceil() as i64; let mut k: Vec<f64> = vec![]; let mut t = 0f64;
    for i in -r..=r { let v = jsm::exp(-((i * i) as f64) / (2.0 * sg * sg)); k.push(v); t += v; }
    for q in k.iter_mut() { *q /= t; }
    let (wi, hi) = (w as i64, h as i64);
    let mut tmp = vec![0f32; w * h * 3]; let mut out = vec![0u8; px.len()];
    for y in 0..hi { for x in 0..wi {
        let (mut a, mut b, mut c) = (0f64, 0f64, 0f64);
        for i in -r..=r { let xx = (wi - 1).min(0.max(x + i)); let j = ((y * wi + xx) * 4) as usize; let q = k[(i + r) as usize]; a += px[j] as f64 * q; b += px[j + 1] as f64 * q; c += px[j + 2] as f64 * q; }
        let o = ((y * wi + x) * 3) as usize; tmp[o] = a as f32; tmp[o + 1] = b as f32; tmp[o + 2] = c as f32;
    } }
    for y in 0..hi { for x in 0..wi {
        let (mut a, mut b, mut c) = (0f64, 0f64, 0f64);
        for i in -r..=r { let yy = (hi - 1).min(0.max(y + i)); let o = ((yy * wi + x) * 3) as usize; let q = k[(i + r) as usize]; a += tmp[o] as f64 * q; b += tmp[o + 1] as f64 * q; c += tmp[o + 2] as f64 * q; }
        let j = ((y * wi + x) * 4) as usize; out[j] = u8c(a); out[j + 1] = u8c(b); out[j + 2] = u8c(c); out[j + 3] = 255;
    } }
    out
}

/// `recScore(rec, ref, sg)` con S.tol = 0: % de píxeles con diferencia máxima por canal ≤ 1, y cuáles fallan.
pub struct Nota { pub p: f64, pub miss: Vec<u8> }
pub fn rec_score_px(pintado: &[u8], r: &Px, sg: f64) -> Nota {
    let px = gblur(pintado, r.w, r.h, sg); let n = r.w * r.h; let thr = 1.0f64; let mut miss = vec![0u8; n]; let mut ok = 0usize;
    for i in 0..n { let j = i * 4; let d = (0..3).map(|c| (px[j + c] as i32 - r.d[j + c] as i32).abs()).max().unwrap() as f64; if d <= thr { ok += 1; } else { miss[i] = 1; } }
    Nota { p: ok as f64 / n as f64 * 100.0, miss }
}
pub fn rec_score(win: Ventana, pal: &[Rgb], layers: &[Vec<Lazo>], r: &Px, sg: f64) -> Nota {
    rec_score_px(&paint_rec(win, pal, layers, r.w, r.h), r, sg)
}

/// `missingCols(ref, miss, pal)`: los colores planos que la recreación deja fuera, a lo sumo 6.
pub fn missing_cols(r: &Px, miss: &[u8], pal: &[Rgb]) -> Vec<Rgb> {
    let (w, h, px) = (r.w, r.h, &r.d);
    let mut idx = vec![u32::MAX; 1 << 12]; let mut bins: Vec<[f64; 4]> = vec![];
    let wi = w as isize * 4;
    for y in 1..h.saturating_sub(1) { for x in 1..w.saturating_sub(1) {
        let i = y * w + x; if miss[i] == 0 { continue; } let j = i * 4; let mut mx = 0i32;
        for o in [-4isize, 4, -wi, wi] { let k = (j as isize + o) as usize; mx = mx.max((px[j] as i32 - px[k] as i32).abs() + (px[j + 1] as i32 - px[k + 1] as i32).abs() + (px[j + 2] as i32 - px[k + 2] as i32).abs()); }
        if mx > 30 { continue; }
        let k = ((px[j] >> 4) as usize) << 8 | ((px[j + 1] >> 4) as usize) << 4 | (px[j + 2] >> 4) as usize;
        if idx[k] == u32::MAX { idx[k] = bins.len() as u32; bins.push([0.0; 4]); }
        let b = &mut bins[idx[k] as usize]; b[0] += px[j] as f64; b[1] += px[j + 1] as f64; b[2] += px[j + 2] as f64; b[3] += 1.0;
    } }
    let lim = jsm::max(6.0, (w * h) as f64 * 0.00005);
    let mut v: Vec<[f64; 4]> = bins.into_iter().filter(|b| b[3] >= lim).collect();
    jssort::sort_by(&mut v, |p, q| q[3] - p[3]);
    v.into_iter().map(|b| [b[0] / b[3], b[1] / b[3], b[2] / b[3]]).filter(|c| !pal.iter().any(|p| cdist(p, c) < 18.0)).take(6).collect()
}
