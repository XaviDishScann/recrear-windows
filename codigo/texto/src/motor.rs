//! El motor diferenciable de la «Tipografía a medida» (mtRefine de index.html): las letras como contornos, su cobertura suave
//! (distancia con signo al contorno), la misma medida que la búsqueda (desenfoque, normalización y Σ mín ÷ Σ máx) y su
//! gradiente hasta los parámetros de la línea (sitio, tamaño, espaciado, escala horizontal, inclinación, giro y arco) y de cada
//! letra (sitio, tamaño y giro propios), ajustados con Adam. Lo que entra en la solución solo entra si la medida de siempre sube.
//! Los contornos salen de las curvas de la fuente (aplanadas a una milésima de em), no de un calco del dibujo.
use crate::medida::{self as tm, cols, score, win, Estilo, Letra, Linea, Res, Uni};
use crate::tipografia::blur;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock, Mutex};

/// Los contornos de una letra o una tira, en em, hacia abajo y con el origen en la línea base.
pub struct Contorno { loops: Vec<Vec<f64>>, bb: [f64; 4], nv: usize }
static OL: LazyLock<Mutex<HashMap<(String, u16, bool, String, i64), Arc<Contorno>>>> = LazyLock::new(Default::default);
fn outline(st: &Estilo, s: &str, ls_em: f64) -> Arc<Contorno> {
    let k = (st.fam.nombre.clone(), st.wt, st.it, s.to_string(), (ls_em * 1e5).round() as i64);
    if let Some(o) = OL.lock().unwrap().get(&k) { return o.clone(); }
    let mut loops: Vec<Vec<f64>> = vec![]; let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    if let Some(c) = st.cara() {
        let p = c.trazo(s, 1.0, ls_em, 0.0, 0.0); let mut cur: Vec<f64> = vec![];
        let push = |cur: &mut Vec<f64>, x: f64, y: f64| { let n = cur.len(); if n >= 2 && (cur[n - 2] - x).abs() < 1e-9 && (cur[n - 1] - y).abs() < 1e-9 { return; } cur.push(x); cur.push(y); };
        let seg = |a: f64| 2usize.max(32usize.min((a * 400.0).sqrt().ceil() as usize));
        for (v, pts) in skia_safe::path::Iter::new(&p, true) {
            use skia_safe::path::Verb;
            match v {
                Verb::Move => { if cur.len() >= 6 { loops.push(std::mem::take(&mut cur)); } cur.clear(); push(&mut cur, pts[0].x as f64, pts[0].y as f64); }
                Verb::Line => push(&mut cur, pts[1].x as f64, pts[1].y as f64),
                Verb::Quad | Verb::Conic => { let (a, b, c2) = (pts[0], pts[1], pts[2]); let l = ((b.x - a.x).hypot(b.y - a.y) + (c2.x - b.x).hypot(c2.y - b.y)) as f64; let n = seg(l);
                    for i in 1..=n { let t = i as f64 / n as f64; let u = 1.0 - t; push(&mut cur, u * u * a.x as f64 + 2.0 * u * t * b.x as f64 + t * t * c2.x as f64, u * u * a.y as f64 + 2.0 * u * t * b.y as f64 + t * t * c2.y as f64); } }
                Verb::Cubic => { let (a, b, c2, d) = (pts[0], pts[1], pts[2], pts[3]); let l = ((b.x - a.x).hypot(b.y - a.y) + (c2.x - b.x).hypot(c2.y - b.y) + (d.x - c2.x).hypot(d.y - c2.y)) as f64; let n = seg(l);
                    for i in 1..=n { let t = i as f64 / n as f64; let u = 1.0 - t; let (w0, w1, w2, w3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                        push(&mut cur, w0 * a.x as f64 + w1 * b.x as f64 + w2 * c2.x as f64 + w3 * d.x as f64, w0 * a.y as f64 + w1 * b.y as f64 + w2 * c2.y as f64 + w3 * d.y as f64); } }
                Verb::Close => { let n = cur.len(); if n >= 4 && (cur[0] - cur[n - 2]).abs() < 1e-9 && (cur[1] - cur[n - 1]).abs() < 1e-9 { cur.truncate(n - 2); } if cur.len() >= 6 { loops.push(std::mem::take(&mut cur)); } cur.clear(); }
                _ => {}
            }
        }
        if cur.len() >= 6 { loops.push(cur); }
    }
    for l in &loops { for k in (0..l.len()).step_by(2) { x0 = x0.min(l[k]); x1 = x1.max(l[k]); y0 = y0.min(l[k + 1]); y1 = y1.max(l[k + 1]); } }
    let nv = loops.iter().map(|l| l.len() / 2).sum();
    let o = Arc::new(Contorno { loops, bb: [x0, y0, x1, y1], nv }); let mut m = OL.lock().unwrap(); if m.len() > 4000 { m.clear(); } m.insert(k, o.clone()); o
}

// ---- los parámetros
const G_K: [&str; 9] = ["dx", "dy", "ls", "lsp", "lsx", "rot", "shx", "kap", "off"];
const L_K: [&str; 6] = ["dx", "dy", "ls", "rot", "lsx", "shx"];
type Par = HashMap<&'static str, f64>;
fn par(keys: &[&'static str]) -> Par { keys.iter().map(|k| (*k, 0.0)).collect() }
struct Escalas { g: Par, l: Par }
fn scales(size: f64, lh: f64) -> Escalas { let lh = size.max(if lh > 0.0 { lh } else { size * 3.0 });
    Escalas { g: [("dx", 0.6), ("dy", 0.6), ("ls", 0.006), ("lsp", 0.25), ("lsx", 0.6 / lh), ("rot", 0.6 / lh), ("shx", 0.6 / (0.7 * size)), ("kap", 0.6 / (lh * lh)), ("off", 0.15)].into_iter().collect(),
        l: [("dx", 0.6), ("dy", 0.6), ("ls", 0.008), ("rot", 0.6 / (0.45 * size)), ("lsx", 0.6 / (0.3 * size)), ("shx", 0.6 / (0.7 * size))].into_iter().collect() } }
struct Ras { x0: usize, y0: usize, rw: usize, rh: usize, sd: Vec<f32>, id: Vec<i32>, c: Vec<f32> }
struct Item { st: Estilo, s: String, k: usize, x: f64, y: f64, size: f64, o: Arc<Contorno>, l: Option<Letra>, m0: Option<[f64; 4]>, v: Vec<f64>, sg: Vec<u32>, q: Par, vt: Vec<f64>, gv: Vec<f64>, r: Option<Ras> }
struct Geo { ox: f64, oy: f64, m: [f64; 4], size: f64 }
struct P { w: usize, h: usize, t: Vec<f32>, sg: f64, frac: f64, d: f64, items: Vec<Item>, cx: f64, cy: f64, g: Par, sc: Escalas, grad: bool, q: Vec<f32>, text: String }
fn gv_(p: &Par, k: &str) -> f64 { *p.get(k).unwrap_or(&0.0) }
/// mtVerts: los vértices de una letra en el recorte para unos parámetros
fn verts(cx: f64, cy: f64, it: &Item, g: &Par, q: &Par, out: &mut [f64]) -> Geo {
    let s = (gv_(g, "ls") + gv_(q, "ls")).exp(); let sx = gv_(g, "lsx").exp(); let sz = it.size * s;
    let xx = it.x + gv_(q, "dx") + gv_(g, "lsp") * it.k as f64; let yy = it.y + gv_(q, "dy"); let u = (xx - cx) * gv_(g, "ls").exp() * sx; let v = (yy - cy) * gv_(g, "ls").exp() + gv_(g, "kap") * u * u;
    let th = gv_(q, "rot") + (2.0 * gv_(g, "kap") * u).atan(); let (cr, sr) = (gv_(g, "rot").cos(), gv_(g, "rot").sin());
    let ox = cx + gv_(g, "dx") + cr * u - sr * v; let oy = cy + gv_(g, "dy") + sr * u + cr * v;
    let a00 = sz * sx * gv_(q, "lsx").exp(); let a01 = -sz * (gv_(g, "shx") + gv_(q, "shx")); let a11 = sz; let (ca, sa) = ((th + gv_(g, "rot")).cos(), (th + gv_(g, "rot")).sin());
    let (mut m00, mut m01, mut m10, mut m11) = (ca * a00, ca * a01 - sa * a11, sa * a00, sa * a01 + ca * a11);
    if let Some(m0) = it.m0 { let (n00, n01, n10, n11) = (m00 * m0[0] + m01 * m0[1], m00 * m0[2] + m01 * m0[3], m10 * m0[0] + m11 * m0[1], m10 * m0[2] + m11 * m0[3]); m00 = n00; m01 = n01; m10 = n10; m11 = n11; }
    let vv = &it.v; for k in (0..vv.len()).step_by(2) { let (x, y) = (vv[k], vv[k + 1]); out[k] = ox + m00 * x + m01 * y; out[k + 1] = oy + m10 * x + m11 * y; }
    Geo { ox, oy, m: [m00 / sz, m10 / sz, m01 / sz, m11 / sz], size: sz }
}
/// mtRasterJS: la distancia con signo al contorno (y su segmento más cercano) en la caja de la letra
fn raster(it: &mut Item, ww: usize, hh: usize, d: f64) {
    let v = &it.vt; let s = &it.sg; let ns = s.len() / 2; let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for k in (0..v.len()).step_by(2) { x0 = x0.min(v[k]); x1 = x1.max(v[k]); y0 = y0.min(v[k + 1]); y1 = y1.max(v[k + 1]); }
    let xa = 0f64.max((x0 - d - 1.0).floor()) as usize; let ya = 0f64.max((y0 - d - 1.0).floor()) as usize; let xb = (ww as f64).min((x1 + d + 1.0).ceil()).max(0.0) as usize; let yb = (hh as f64).min((y1 + d + 1.0).ceil()).max(0.0) as usize;
    let (rw, rh) = (xb.saturating_sub(xa), yb.saturating_sub(ya)); let n = rw * rh; let mut sd = vec![0f32; n]; let mut id = vec![-1i32; n];
    if n > 0 {
        let c = 4usize; let (cw, ch) = (rw.div_ceil(c), rh.div_ceil(c)); let mut cells: Vec<Vec<u32>> = vec![vec![]; cw * ch];
        for sgi in 0..ns { let (a, b) = (s[2 * sgi] as usize, s[2 * sgi + 1] as usize); let (ax, ay, bx, by) = (v[2 * a], v[2 * a + 1], v[2 * b], v[2 * b + 1]);
            let cx0 = 0f64.max(((ax.min(bx) - d - xa as f64) / c as f64).floor()) as usize; let cx1 = ((cw as f64 - 1.0).min(((ax.max(bx) + d - xa as f64) / c as f64).floor())).max(-1.0);
            let cy0 = 0f64.max(((ay.min(by) - d - ya as f64) / c as f64).floor()) as usize; let cy1 = ((ch as f64 - 1.0).min(((ay.max(by) + d - ya as f64) / c as f64).floor())).max(-1.0);
            if cx1 < 0.0 || cy1 < 0.0 { continue; } for cy in cy0..=cy1 as usize { for cx in cx0..=cx1 as usize { cells[cy * cw + cx].push(sgi as u32); } } }
        let d2 = d * d; let mut xs: Vec<f64> = vec![];
        for y in 0..rh { let py = ya as f64 + y as f64 + 0.5; xs.clear();
            for sgi in 0..ns { let (a, b) = (s[2 * sgi] as usize, s[2 * sgi + 1] as usize); let (ay, by) = (v[2 * a + 1], v[2 * b + 1]); if (ay > py) != (by > py) { let (ax, bx) = (v[2 * a], v[2 * b]); xs.push(ax + (py - ay) * (bx - ax) / (by - ay)); } }
            xs.sort_by(|p, q| p.partial_cmp(q).unwrap()); let mut ci = 0;
            for x in 0..rw { let px = xa as f64 + x as f64 + 0.5; while ci < xs.len() && xs[ci] < px { ci += 1; } let ins = ci & 1 == 1;
                let (mut bd, mut bs) = (d2, -1i32);
                for &sgi in &cells[(y / c) * cw + x / c] { let (a, b) = (s[2 * sgi as usize] as usize, s[2 * sgi as usize + 1] as usize); let (ax, ay) = (v[2 * a], v[2 * a + 1]); let (ex, ey) = (v[2 * b] - ax, v[2 * b + 1] - ay); let l2 = ex * ex + ey * ey;
                    let mut t = if l2 > 1e-12 { ((px - ax) * ex + (py - ay) * ey) / l2 } else { 0.0 }; t = t.clamp(0.0, 1.0); let (dx, dy) = (px - ax - t * ex, py - ay - t * ey); let dd = dx * dx + dy * dy; if dd < bd { bd = dd; bs = sgi as i32; } }
                let o = y * rw + x; let dv = if bs >= 0 { bd.sqrt() } else { d }; sd[o] = if ins { -dv } else { dv } as f32; id[o] = bs; } }
    }
    it.r = Some(Ras { x0: xa, y0: ya, rw, rh, sd, id, c: vec![0f32; n] });
}
fn top(a: &[f32], frac: f64) -> f64 {
    let n = a.len(); let mx = a.iter().copied().fold(0f32, f32::max) as f64; if !(mx > 0.0) { return 1.0; }
    let mut hist = vec![0u32; 4096]; let k = 4095.0 / mx; for &v in a { hist[(v as f64 * k) as usize] += 1; }
    let want = n as i64 - ((n as i64 - 1).min((n as f64 * (1.0 - frac)).floor() as i64)); let mut c = 0i64;
    for b in (0..4096).rev() { c += hist[b] as i64; if c >= want { return (b as f64 / k).max(1e-9); } } 1.0
}
/// mtEval: la medida y, si se pide, el gradiente de cada vértice
fn eval(p: &mut P) -> (f64, f64) {
    let (ww, hh, n) = (p.w, p.h, p.w * p.h); let (cx, cy) = (p.cx, p.cy);
    for it in p.items.iter_mut() { if it.vt.len() != it.v.len() { it.vt = vec![0.0; it.v.len()]; } let mut vt = std::mem::take(&mut it.vt); verts(cx, cy, it, &p.g, &it.q, &mut vt); it.vt = vt; raster(it, ww, hh, p.d); }
    let qq = &mut p.q; qq.clear(); qq.resize(n, 1.0);
    for it in p.items.iter_mut() { let r = it.r.as_mut().unwrap(); for y in 0..r.rh { for x in 0..r.rw { let o = y * r.rw + x; let z = r.sd[o] as f64; let v = if z <= -0.5 { 1.0 } else if z >= 0.5 { 0.0 } else { 0.5 - z }; r.c[o] = v as f32; let i = (r.y0 + y) * ww + r.x0 + x; qq[i] = (qq[i] as f64 * (1.0 - v)) as f32; } } }
    let a0: Vec<f32> = qq.iter().map(|&q| 1.0 - q).collect(); let a = blur(&a0, ww, hh, p.sg); let tp = top(&a, p.frac);
    let (mut s, mut k) = (0f64, 0f64); for &v in &a { if v as f64 >= tp * 0.97 { s += v as f64; k += 1.0; } } let nm = if k > 0.0 { s / k } else { 1.0 };
    let (mut mn, mut mx) = (0f64, 0f64); let mut vv = vec![0f32; n];
    for i in 0..n { let q = a[i] as f64 / nm; let w = if q >= 0.02 { q.min(1.0) } else { 0.0 }; vv[i] = w as f32; let u = p.t[i] as f64; if w < u { mn += w; mx += u; } else { mn += u; mx += w; } }
    let sc = if mx > 0.0 { mn / mx } else { 0.0 }; if !p.grad { return (sc, 0.0); }
    let inv = 1.0 / nm; let ga: Vec<f32> = (0..n).map(|i| { let q = a[i] as f64 * inv; if q < 0.02 || q >= 1.0 { 0.0 } else { ((if vv[i] < p.t[i] { 1.0 / mx } else { -sc / mx }) * inv) as f32 } }).collect();
    let g_a = blur(&ga, ww, hh, p.sg);
    for it in p.items.iter_mut() { let r = it.r.as_ref().unwrap(); let vt = &it.vt; let sgs = &it.sg; it.gv = vec![0.0; vt.len()];
        for y in 0..r.rh { for x in 0..r.rw { let o = y * r.rw + x; let sgi = r.id[o]; if sgi < 0 { continue; } let ii = (r.y0 + y) * ww + r.x0 + x; let c = r.c[o] as f64;
            let gc = g_a[ii] as f64 * if c < 0.999999 { qq[ii] as f64 / (1.0 - c) } else { 0.0 }; let z = r.sd[o] as f64; let dcd = if z > -0.5 && z < 0.5 { 1.0 } else { 0.0 }; if gc == 0.0 || dcd < 1e-7 { continue; }
            let g = gc * dcd; let (ia, ib) = (sgs[2 * sgi as usize] as usize, sgs[2 * sgi as usize + 1] as usize); let (ax, ay) = (vt[2 * ia], vt[2 * ia + 1]); let (ex, ey) = (vt[2 * ib] - ax, vt[2 * ib + 1] - ay);
            let (px, py) = (r.x0 as f64 + x as f64 + 0.5, r.y0 as f64 + y as f64 + 0.5); let l2 = ex * ex + ey * ey; let mut tt = if l2 > 1e-12 { ((px - ax) * ex + (py - ay) * ey) / l2 } else { 0.0 }; tt = tt.clamp(0.0, 1.0);
            let (dx, dy) = (px - ax - tt * ex, py - ay - tt * ey); let dd = dx.hypot(dy); if dd < 1e-9 { continue; }
            let sgn = if z < 0.0 { -1.0 } else { 1.0 }; let (nx, ny) = (dx / dd, dy / dd); let k2 = -g * sgn;
            it.gv[2 * ia] += k2 * -(1.0 - tt) * nx; it.gv[2 * ia + 1] += k2 * -(1.0 - tt) * ny; it.gv[2 * ib] += k2 * -tt * nx; it.gv[2 * ib + 1] += k2 * -tt * ny; } } }
    (sc, 0.0)
}
/// mtParamGrad: del gradiente de los vértices al de los parámetros (diferencias centradas de verts)
fn param_grad(p: &P, act_g: &[&'static str], act_l: &[&'static str]) -> (Par, Vec<Par>) {
    let dot = |it: &Item, key: &'static str, is_l: bool, h: f64| -> f64 { let (mut a, mut b) = (vec![0.0; it.v.len()], vec![0.0; it.v.len()]);
        let (mut g0, mut q0) = (p.g.clone(), it.q.clone()); if is_l { *q0.get_mut(key).unwrap() += h; } else { *g0.get_mut(key).unwrap() += h; } verts(p.cx, p.cy, it, &g0, &q0, &mut a);
        let (mut g1, mut q1) = (p.g.clone(), it.q.clone()); if is_l { *q1.get_mut(key).unwrap() -= h; } else { *g1.get_mut(key).unwrap() -= h; } verts(p.cx, p.cy, it, &g1, &q1, &mut b);
        let s: f64 = it.gv.iter().enumerate().map(|(k, g)| g * (a[k] - b[k])).sum(); s / (2.0 * h) };
    let mut gg = Par::new(); for &key in act_g { if key == "off" { gg.insert(key, 0.0); continue; } let h = p.sc.g[key] * 0.05; gg.insert(key, p.items.iter().map(|it| dot(it, key, false, h)).sum()); }
    let gl = p.items.iter().map(|it| act_l.iter().map(|&key| (key, dot(it, key, true, p.sc.l[key] * 0.05))).collect()).collect();
    (gg, gl)
}
/// mtFit: Adam en unidades de paso, con un tirón suave a cero en lo de cada letra; devuelve (encaje inicial, mejor)
fn fit(p: &mut P, act_g: &[&'static str], act_l: &[&'static str], iters: usize, lr0: f64) -> (f64, f64) {
    let (b1, b2, lam) = (0.9f64, 0.99f64, 2e-5f64);
    let keys: Vec<(bool, &'static str, usize)> = act_g.iter().map(|k| (true, *k, 0)).chain((0..p.items.len()).flat_map(|j| act_l.iter().map(move |k| (false, *k, j)))).collect();
    let (mut m, mut v) = (vec![0f64; keys.len()], vec![0f64; keys.len()]);
    let mut best: Option<(Par, Vec<Par>)> = None; let (mut bs, mut sc0, mut last, mut fac, mut halv, mut t0) = (f64::NEG_INFINITY, None, 0usize, 1f64, 0, 0usize);
    let mut i = 0; while i < iters {
        p.grad = true; let (sc, _) = eval(p); if sc0.is_none() { sc0 = Some(sc); }
        if sc > bs + 1e-7 { bs = sc; best = Some((p.g.clone(), p.items.iter().map(|it| it.q.clone()).collect())); last = i; }
        if i - last >= 10 { halv += 1; if halv > 5 { break; } fac *= 0.5; last = i; let (g, qs) = best.clone().unwrap(); p.g = g; for (it, q) in p.items.iter_mut().zip(qs) { it.q = q; } m.fill(0.0); v.fill(0.0); t0 = i; i += 1; continue; }
        let (gg, gl) = param_grad(p, act_g, act_l); let lr = fac * lr0 * (0.1 + 0.9 * 0.5 * (1.0 + (std::f64::consts::PI * i as f64 / iters as f64).cos()));
        for (k, &(isg, key, j)) in keys.iter().enumerate() { let s = if isg { p.sc.g[key] } else { p.sc.l[key] }; let cur = if isg { p.g[key] } else { p.items[j].q[key] };
            let mut g = (if isg { gg[key] } else { gl[j][key] }) * s; if !isg { g -= 2.0 * lam * cur / s; } if !g.is_finite() { continue; }
            m[k] = b1 * m[k] + (1.0 - b1) * g; v[k] = b2 * v[k] + (1.0 - b2) * g * g; let e = (i - t0 + 1) as i32; let mh = m[k] / (1.0 - b1.powi(e)); let vh = v[k] / (1.0 - b2.powi(e));
            let nv = cur + lr * s * mh / (vh.sqrt() + 1e-12 + 1e-3 * (vh + 1e-30).sqrt()); if isg { p.g.insert(key, nv); } else { p.items[j].q.insert(key, nv); } }
        i += 1;
    }
    if let Some((g, qs)) = best { p.g = g; for (it, q) in p.items.iter_mut().zip(qs) { it.q = q; } }
    (sc0.unwrap_or(0.0), bs)
}
fn item(st: Estilo, s: String, k: usize, x: f64, y: f64, size: f64, l: Option<Letra>, m0: Option<[f64; 4]>, ls_em: f64) -> Item {
    let o = outline(&st, &s, ls_em); let mut v = Vec::with_capacity(o.nv * 2); let mut sg = vec![]; let mut nv = 0u32;
    for lp in &o.loops { let n = (lp.len() / 2) as u32; v.extend_from_slice(lp); for kk in 0..n { sg.push(nv + kk); sg.push(nv + (kk + 1) % n); } nv += n; }
    Item { st, s, k, x, y, size, o, l, m0, v, sg, q: par(&L_K), vt: vec![], gv: vec![], r: None }
}
/// mtItems: de una solución (letras sueltas o una tira) a los elementos del motor
fn items_de(s: &Linea, r: &Res) -> Vec<Item> {
    let mut out = vec![];
    if let Some(u) = &r.uni { let c = Estilo { wt: u.p.wt, ..u.c.clone() }; let m0 = u.lr.first().and_then(|l| l.m);
        if u.p.ls.abs() < 1e-3 * u.p.size { out.push(item(c, s.text.clone(), 0, u.p.x, u.p.y, u.p.size, None, m0, 0.0)); }
        else { let ch: Vec<char> = s.text.chars().collect(); let mm = m0.unwrap_or([1.0, 0.0, 0.0, 1.0]);
            for i in 0..ch.len() { if ch[i].is_whitespace() { continue; } let d = tm::adv(&c, &ch[..i].iter().collect::<String>(), u.p.size) + i as f64 * u.p.ls; out.push(item(c.clone(), ch[i].to_string(), i, u.p.x + mm[0] * d, u.p.y + mm[1] * d, u.p.size, None, m0, 0.0)); } }
    } else { for (j, l) in r.ls.iter().enumerate() { out.push(item(l.st.clone(), l.c.clone(), j, l.x, l.y, l.size, Some(l.clone()), l.m, 0.0)); } }
    out
}
fn lin(m: &[f64; 4]) -> bool { (m[0] - 1.0).abs() + m[1].abs() + m[2].abs() + (m[3] - 1.0).abs() < 1e-6 }
/// mtRefine: el motor sobre una solución; devuelve (antes, después, la solución)
fn refine(s: &Linea, r: &Res, todo: bool) -> Option<(f64, f64, Vec<Letra>, Option<Uni>)> {
    let items = items_de(s, r); if items.is_empty() { return None; }
    let xs: Vec<f64> = items.iter().flat_map(|it| [it.x, it.x + it.size * it.o.bb[2]]).collect(); let ys: Vec<f64> = items.iter().map(|it| it.y).collect();
    let size = items.iter().map(|it| it.size).sum::<f64>() / items.len() as f64; let (xmin, xmax) = (xs.iter().copied().fold(f64::INFINITY, f64::min), xs.iter().copied().fold(f64::NEG_INFINITY, f64::max));
    let mut p = P { w: s.w, h: s.h, t: s.t.clone(), sg: s.sg, frac: s.frac, d: 2.0, items, cx: (xmin + xmax) / 2.0, cy: ys.iter().sum::<f64>() / ys.len() as f64 - size * 0.35, g: par(&G_K), sc: scales(size, (xmax - xmin) / 2.0), grad: false, q: vec![], text: s.text.clone() };
    let strip = r.uni.is_some(); let one_shape = strip && p.items.len() == 1 && p.items[0].s.chars().count() > 1;
    let mut ag: Vec<&'static str> = vec!["dx", "dy", "ls"]; if !one_shape { ag.push("lsp"); } if todo { ag.extend(["lsx", "shx", "rot"]); } if todo && !strip { ag.push("kap"); }
    let al: Vec<&'static str> = if strip { vec![] } else { let mut v = vec!["dx", "dy", "ls"]; if todo { v.push("rot"); } v };
    let sc0 = match &r.uni { Some(u) => score(s, &u.lr), None => score(s, &r.ls) };
    let g1: Vec<&'static str> = ag.iter().copied().filter(|k| ["dx", "dy", "ls", "lsp", "off"].contains(k)).collect(); let l1: Vec<&'static str> = al.iter().copied().filter(|k| !["rot", "lsx", "shx"].contains(k)).collect();
    fit(&mut p, &g1, &l1, 80, 0.25);
    if todo { let dk: Vec<&'static str> = ag.iter().copied().filter(|k| ["lsx", "shx", "rot", "kap"].contains(k)).collect(); p.grad = false; let mut cur = eval(&mut p).0;
        for pass in 0..2 { for &k in &dk { let v0 = p.g[k]; let (mut bv, mut bs) = (v0, cur);
            for f in [-32.0, -24.0, -16.0, -12.0, -8.0, -5.0, -3.0, -2.0, 2.0, 3.0, 5.0, 8.0, 12.0, 16.0, 24.0, 32.0] { p.g.insert(k, v0 + f * p.sc.g[k] / (pass + 1) as f64); p.grad = false; let sc = eval(&mut p).0; if sc > bs + 1e-6 { bs = sc; bv = p.g[k]; } }
            p.g.insert(k, bv); cur = bs; } }
        let mut gd: Vec<&'static str> = vec!["dx", "dy", "ls"]; if ag.contains(&"lsp") { gd.push("lsp"); } gd.extend(dk.iter().copied()); let ld: Vec<&'static str> = al.iter().copied().filter(|k| ["rot", "lsx", "shx"].contains(k)).collect();
        fit(&mut p, &gd, &ld, 150, 0.6); }
    fit(&mut p, &ag, &al, 120, 0.15);
    // mtBack: de los parámetros a letras
    let g = p.g.clone();
    if let Some(u) = &r.uni { let it0 = &p.items[0]; let mut tmpv = vec![0.0; it0.v.len()]; let geo = verts(p.cx, p.cy, it0, &g, &it0.q, &mut tmpv); let sg = g["ls"].exp(); let sz = u.p.size * sg;
        let ch: Vec<char> = p.text.chars().collect(); let pre = tm::adv(&it0.st, &ch[..it0.k].iter().collect::<String>(), sz) + it0.k as f64 * (u.p.ls + g["lsp"]) * sg; let mm = geo.m;
        let (x, y) = (geo.ox - mm[0] * pre, geo.oy - mm[1] * pre); let mut pp = u.p; pp.size = sz; pp.x = x; pp.y = y; pp.ls = (u.p.ls + g["lsp"]) * sg;
        let m = if lin(&geo.m) { None } else { Some(geo.m) }; let mut lr = tm::str_of_pub(s, &u.c, &pp); lr.m = m;
        let sc1 = score(s, std::slice::from_ref(&lr)); let u2 = Uni { c: u.c.clone(), p: pp, sc: sc1, lr: vec![lr] };
        return Some((sc0, sc1, vec![], Some(u2)));
    }
    let ls: Vec<Letra> = p.items.iter().map(|it| { let mut tmpv = vec![0.0; it.v.len()]; let geo = verts(p.cx, p.cy, it, &g, &it.q, &mut tmpv); let mut l = it.l.clone().unwrap(); l.x = geo.ox; l.y = geo.oy; l.size = geo.size; l.m = if lin(&geo.m) { None } else { Some(geo.m) }; l }).collect();
    let sc1 = score(s, &ls); Some((sc0, sc1, ls, None))
}
fn adopt(s: &Linea, r: &Res, ls: Vec<Letra>, uni: Option<Uni>) -> Res {
    if let Some(u) = uni { let l2 = tm::str_letters_pub(s, &u.c, &u.p, &r.ls); let sc = score(s, &u.lr); let per = l2.iter().map(|l| { let (a, b) = cols(l); win(s, &u.lr, a, b, None).sc }).collect();
        return Res { s: tm::copia(s), ls: l2, sc, sc0: r.sc0, per, uni: Some(u), nfam: r.nfam }; }
    let sc = score(s, &ls); let per = ls.iter().map(|l| { let (a, b) = cols(l); win(s, &ls, a, b, None).sc }).collect();
    Res { s: tm::copia(s), ls, sc, sc0: r.sc0, per, uni: None, nfam: r.nfam }
}
/// mtReFont: la fuente de cada letra otra vez, ya con su giro, inclinación y escala
fn refont(s: &Linea, ls0: &[Letra], faces_of: &dyn Fn(usize, &Letra) -> Vec<Estilo>) -> (Vec<Letra>, usize) {
    let mut ls = ls0.to_vec(); let mut cambios = 0;
    for j in 0..ls.len() {
        let l = ls[j].clone(); let fs = faces_of(j, &l); if fs.is_empty() { continue; } let mm = l.m.unwrap_or([1.0, 0.0, 0.0, 1.0]); let (c0, c1) = cols(&l); let cur = win(s, &ls, c0, c1, None); let Some(g0) = tm::glyph_box(&l.st, &l.c) else { continue; };
        let fam_o: HashSet<String> = ls.iter().enumerate().filter(|(k, _)| *k != j).map(|(_, z)| z.st.fam.nombre.clone()).collect(); let face_o: HashSet<(String, u16, bool)> = ls.iter().enumerate().filter(|(k, _)| *k != j).map(|(_, z)| (z.st.fam.nombre.clone(), z.st.wt, z.st.it)).collect();
        let pen = |q: &Letra| (if face_o.contains(&(q.st.fam.nombre.clone(), q.st.wt, q.st.it)) { 0.0 } else if fam_o.contains(&q.st.fam.nombre) { 0.002 } else { 0.012 }) + if q.st.fam.nombre.ends_with(" SC") { 0.001 } else { 0.0 };
        let (cx0, cy0, h0) = (l.x + l.size * (mm[0] * g0.cx + mm[2] * g0.cy), l.y + l.size * (mm[1] * g0.cx + mm[3] * g0.cy), g0.b - g0.t);
        use rayon::prelude::*;
        let mut a: Vec<(Letra, f64)> = fs.par_iter().filter(|c| !(c.fam.nombre == l.st.fam.nombre && c.wt == l.st.wt && c.it == l.st.it) && tm::real(c, &l.c)).filter_map(|c| { let g = tm::glyph_box(c, &l.c)?;
            let size = if g.b - g.t > 0.05 && h0 > 0.05 { l.size * h0 / (g.b - g.t) } else { l.size }; let q = Letra { st: c.clone(), size, x: cx0 - size * (mm[0] * g.cx + mm[2] * g.cy), y: cy0 - size * (mm[1] * g.cx + mm[3] * g.cy), ..l.clone() };
            let mut l2 = ls.clone(); l2[j] = q.clone(); Some((q, win(s, &l2, c0, c1, Some(1)).v)) }).collect();
        a.sort_by(|p, q| q.1.partial_cmp(&p.1).unwrap());
        let res: Vec<(Letra, f64)> = a.par_iter().take(4).map(|(q0, _)| { let mut l2 = ls.clone(); let mut q = q0.clone(); l2[j] = q.clone(); let mut v = win(s, &l2, c0, c1, None).v; let mut st = [q.size * 0.02, 0.4f64.max(q.size * 0.012), 0.4f64.max(q.size * 0.012)];
            let mut lv = 0; while lv < 6 && st[1] >= 0.05 { let mut more = true; let mut guard = 0; while more && guard < 5 { guard += 1; more = false; for k in 0..3 { for sg in [1.0, -1.0] { let mut t = q.clone(); match k { 0 => t.size += sg * st[0], 1 => t.x += sg * st[1], _ => t.y += sg * st[2] } l2[j] = t.clone(); let rr = win(s, &l2, c0, c1, None).v; if rr > v + 1e-6 { q = t; v = rr; more = true; } else { l2[j] = q.clone(); } } } } for x in st.iter_mut() { *x /= 2.0; } lv += 1; }
            (q, v) }).collect();
        let mut best = (l.clone(), cur.v - pen(&l)); for (q, v) in res { let vv = v - pen(&q) - 2e-4; if vv > best.1 + 1e-6 { best = (q, vv); } }
        if !(best.0.st.fam.nombre == l.st.fam.nombre && best.0.st.wt == l.st.wt && best.0.st.it == l.st.it && best.0.x == l.x) { ls[j] = best.0; cambios += 1; }
    }
    (ls, cambios)
}
/// tmRun con el motor: la búsqueda da la fuente y el arranque; el motor afina todo a la vez y solo entra si sube el encaje
pub fn run(src: &crate::lienzo::Img, e: &crate::editable::Caja, cat: &crate::fuentes::Catalogo, min_gain: f64) -> Result<Res, String> {
    let r = tm::run(src, e, cat, 0.97, 3)?; let s = tm::copia(&r.s);
    let mut out = r; let mut cur = out.sc;
    if let Some((_, sc1, ls, u)) = refine(&s, &out, false) { if sc1 > cur + 1e-5 { out = adopt(&s, &out, ls, u); cur = sc1; } }
    if let Some((_, sc1, ls, u)) = refine(&s, &out, true) { if sc1 > cur + min_gain { out = adopt(&s, &out, ls, u); cur = sc1;
        for _ in 0..2 { if out.uni.is_some() { break; } let antes = cur;
            let short = tm::shortlist(&s, &out.ls, &tm::catalogo(cat), 40); let mut fin: Vec<String> = vec![]; for f in short.lists.iter().flatten().chain(out.ls.iter().map(|l| &l.st.fam.nombre)) { if !fin.contains(f) { fin.push(f.clone()); } }
            let full = tm::faces_pub(&fin.iter().filter_map(|f| cat.familia(f).cloned()).collect::<Vec<_>>());
            let (ls2, nc) = refont(&s, &out.ls, &|j, l| full.iter().filter(|c| short.lists.get(j).map_or(false, |x| x.contains(&c.fam.nombre)) || c.fam.nombre == l.st.fam.nombre).cloned().collect());
            if nc > 0 { let r2 = Res { ls: ls2.clone(), ..adopt(&s, &out, ls2.clone(), None) }; let m2 = refine(&s, &r2, true); let s2 = m2.as_ref().map_or(score(&s, &ls2), |m| m.1);
                if s2 > cur + 1e-5 { out = match m2 { Some((_, sc1, ls3, u3)) if sc1 >= score(&s, &ls2) => adopt(&s, &r2, ls3, u3), _ => r2 }; cur = s2; } }
            if !(cur > antes + 1e-4) { break; } } } }
    let _ = Arc::new(0);
    Ok(out)
}
