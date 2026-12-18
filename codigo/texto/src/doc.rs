//! El documento editable: la detección pensada para documentos (columnas, tablas, cifras sueltas), la fuente de cada
//! línea y el análisis (tipo, bloques, papeles, campos). Puerto de la capa «doc» de la web (index.html 11589–13012).
use crate::lienzo::Img;
use crate::ocr::*;
use crate::tess::Lector;
use crate::texto_norm::norm;
use crate::tipografia::Fam;
use regex::Regex;
use std::sync::LazyLock;

fn re(s: &str) -> Regex { Regex::new(s).unwrap() }
pub const DOC_GAP: f64 = 1.5;
pub static DOC_SCRIPT: LazyLock<Regex> = LazyLock::new(|| re(r"Great Vibes|Dancing Script|Pacifico|Satisfy|Sacramento|Kaushan Script|Caveat|Shadows Into Light|Indie Flower|Gloria Hallelujah|Architects Daughter|Lobster|Permanent Marker"));
static RE_NUM0: LazyLock<Regex> = LazyLock::new(|| re(r"(?:\d|[€$£%])$"));
static RE_NUM1: LazyLock<Regex> = LazyLock::new(|| re(r"^(?:[-+]?\d|[€$£])"));
static RE_LN: LazyLock<Regex> = LazyLock::new(|| re(r"[\p{L}\p{N}]"));
static RE_L2: LazyLock<Regex> = LazyLock::new(|| re(r"\p{L}{2}"));
static RE_L3: LazyLock<Regex> = LazyLock::new(|| re(r"\p{L}{3}"));
static RE_LNSYM: LazyLock<Regex> = LazyLock::new(|| re(r"[\p{L}\p{N}€$%]"));
pub static DOC_AMT: LazyLock<Regex> = LazyLock::new(|| re(r"^[+-]?\d{1,3}(?:[.,\s\u{a0}]\d{3})*[.,]\d{2}$"));
static RE_CUR: LazyLock<Regex> = LazyLock::new(|| re(r"^([€$£¥])?\s?(.*?)\s?([€$£¥])?$"));

pub fn doc_med(a: &[f64]) -> f64 { med(a) }
pub fn med_ang(p: &[Prop]) -> f64 { let mut a = Vec::new(); for q in p { let n = (jr(q.w / q.h.max(1.0)) as usize).max(1); for _ in 0..n.min(20) { a.push(q.ang); } } med(&a) }
fn jr(v: f64) -> f64 { (v + 0.5).floor() }
fn n_ln(s: &str) -> usize { RE_LN.find_iter(s).count() }
pub fn doc_use(conf: f64, text: &str) -> bool { conf >= 55.0 && RE_LN.is_match(text) && (n_ln(text) >= 2 || conf >= 75.0) }
fn pc(cx: f64, cy: f64, w: f64, h: f64, ang: f64) -> Prop { Prop { cx, cy, w, h, ang, ..Default::default() } }

/// docSplit: una línea con un hueco de columna dentro se parte en sus trozos.
pub fn split(p: Prop) -> Vec<Prop> {
    let Some(ww) = p.words.clone() else { return vec![p] }; if ww.len() < 2 { return vec![p]; }
    let mut grp: Vec<Vec<PPal>> = vec![vec![ww[0].clone()]];
    for i in 1..ww.len() { let g = ww[i].a - ww[i - 1].b; if g > DOC_GAP * p.h || (g > 0.8 * p.h && RE_NUM0.is_match(&ww[i - 1].t) && RE_NUM1.is_match(&ww[i].t)) { grp.push(vec![ww[i].clone()]); } else { grp.last_mut().unwrap().push(ww[i].clone()); } }
    if grp.len() < 2 { return vec![p]; }
    let (c, s) = (p.ang.cos(), p.ang.sin());
    grp.into_iter().map(|ws| {
        let a = ws[0].a; let b = ws[ws.len() - 1].b; let du = (a + b) / 2.0 - p.w / 2.0; let n: usize = ws.iter().map(|w| nch(&w.t)).sum();
        let text = web_case(&ws.iter().map(|w| w.t.as_str()).collect::<Vec<_>>().join(" ")); let conf = ws.iter().map(|w| w.conf * nch(&w.t) as f64).sum::<f64>() / (n.max(1) as f64);
        Prop { usar: doc_use(conf, &text), text, conf, cx: p.cx + c * du, cy: p.cy + s * du, w: (b - a).max(1.0), words: Some(ws.iter().map(|w| PPal { a: w.a - a, b: w.b - a, ..w.clone() }).collect()),
            gaps: vec![], narrow: vec![], alt: None, cut: vec![], split: true, nbr: vec![], from: Some(Desde { cx: p.cx, cy: p.cy, du }), ..p.clone() }
    }).collect()
}
fn dist3(d: &[u8], j: usize, bg: &[f64; 3]) -> f64 { ((d[j] as f64 - bg[0]).powi(2) + (d[j + 1] as f64 - bg[1]).powi(2) + (d[j + 2] as f64 - bg[2]).powi(2)).sqrt() }
/// docReanchor: el trozo, en la franja de tinta de la inclinación del documento.
pub fn reanchor(src: &Img, p: &mut Prop, ang: f64) {
    if let Some(f) = &p.from { p.cx = f.cx + ang.cos() * f.du; p.cy = f.cy + ang.sin() * f.du; }
    let mut p0 = p.clone(); p0.ang = ang; p0.nbr = vec![]; p0.cut_l = None;
    let cr = crop(src, &p0, 0.1, 1.0, 1.4); let (w, h) = (cr.w, cr.h);
    if w < 4 || h < 6 { return; }
    let d = &cr.cv.rgba; let mut bs = [Vec::new(), Vec::new(), Vec::new()];
    for x in 0..w { for y in [0, h - 1] { let j = (y * w + x) * 4; for c in 0..3 { bs[c].push(d[j + c]); } } }
    let bg: [f64; 3] = std::array::from_fn(|c| { let mut a = bs[c].clone(); a.sort(); a[a.len() >> 1] as f64 });
    let row: Vec<f64> = (0..h).map(|y| (0..w).filter(|&x| dist3(d, (y * w + x) * 4, &bg) > 60.0).count() as f64 / w as f64).collect();
    let mut bands: Vec<[usize; 2]> = Vec::new(); let mut a: i64 = -1;
    for y in 0..=h { if y < h && row[y] > 0.01 { if a < 0 { a = y as i64; } } else if a >= 0 { bands.push([a as usize, y]); a = -1; } }
    let mut mg: Vec<[usize; 2]> = Vec::new(); for b in bands { if let Some(l) = mg.last_mut() { if (b[0] - l[1]) as f64 <= 2f64.max(0.15 * p.h) { l[1] = b[1]; continue; } } mg.push(b); }
    let cover = |b: &[usize; 2]| { let n = 10; let mut hit = [0u8; 10]; for y in b[0]..b[1] { for x in 0..w { if dist3(d, (y * w + x) * 4, &bg) > 60.0 { hit[((x as f64 / w as f64 * n as f64).floor() as usize).min(n - 1)] = 1; } } } hit.iter().map(|&v| v as f64).sum::<f64>() / n as f64 };
    let c0 = h as f64 / 2.0;
    let val = |b: &[usize; 2]| cover(b) - 1.2 * ((b[0] + b[1]) as f64 / 2.0 - c0).abs() / p.h.max(1.0) - 0.5 * ((((b[1] - b[0]) as f64).max(1.0)) / p.h.max(1.0)).ln().abs();
    let mut cands: Vec<([usize; 2], f64)> = mg.iter().filter(|b| (b[1] - b[0]) as f64 >= 0.4 * p.h).map(|b| (*b, val(b))).collect();
    cands.sort_by(|u, v| v.1.partial_cmp(&u.1).unwrap());
    let Some((best, _)) = cands.first() else { return };
    let q = cr.back(w as f64 / 2.0, (best[0] + best[1]) as f64 / 2.0);
    p.cx = q[0]; p.cy = q[1]; p.ang = ang; p.reanchored = true;
}
/// docUncovered: la tinta que ninguna lectura cubrió, leída a trozos.
pub fn uncovered(src: &Img, lec: &mut Lector, p: Vec<Prop>, k: f64, ang: f64) -> Vec<Prop> {
    let cn = norm_canvas(canvas(src, k, ang), 20f64.max(0.05 * src.w.min(src.h) as f64)); let (ww, hh) = (cn.cv.w, cn.cv.h);
    let d = &cn.cv.rgba; let mut bin: Vec<u8> = (0..ww * hh).map(|i| (d[i * 4] < 140) as u8).collect();
    let fwd = cn.inv.inv();
    for q in &p {
        let (c, s) = (q.ang.cos(), q.ang.sin()); let hw = q.w / 2.0 + 0.3 * q.h; let hv = q.h / 2.0 + 0.2 * q.h;
        let cs: Vec<[f64; 2]> = [(-hw, -hv), (hw, -hv), (hw, hv), (-hw, hv)].iter().map(|&(u, v)| fwd.ap([q.cx + c * u - s * v, q.cy + s * u + c * v])).collect();
        let x0 = cs.iter().map(|z| z[0]).fold(f64::INFINITY, f64::min).floor().max(0.0) as usize; let x1 = (cs.iter().map(|z| z[0]).fold(f64::NEG_INFINITY, f64::max).ceil().min(ww as f64)).max(0.0) as usize;
        let y0 = cs.iter().map(|z| z[1]).fold(f64::INFINITY, f64::min).floor().max(0.0) as usize; let y1 = (cs.iter().map(|z| z[1]).fold(f64::NEG_INFINITY, f64::max).ceil().min(hh as f64)).max(0.0) as usize;
        for y in y0..y1 { if x0 < x1 { bin[y * ww + x0..y * ww + x1].fill(0); } }
    }
    // manchas conexas por tramos de fila
    let mut runs: Vec<[usize; 3]> = Vec::new(); let mut par: Vec<usize> = Vec::new(); let mut prev: Vec<usize> = Vec::new();
    fn find(par: &mut Vec<usize>, mut i: usize) -> usize { while par[i] != i { par[i] = par[par[i]]; i = par[i]; } i }
    for y in 0..hh {
        let mut cur = Vec::new(); let mut x = 0;
        while x < ww { if bin[y * ww + x] == 0 { x += 1; continue; } let a = x; while x < ww && bin[y * ww + x] != 0 { x += 1; } let id = runs.len(); runs.push([y, a, x]); par.push(id); cur.push(id); }
        let mut j = 0; for &id in &cur { let [_, a, b] = runs[id]; while j < prev.len() && runs[prev[j]][2] < a { j += 1; } let mut q = j; while q < prev.len() && runs[prev[q]][1] <= b { let ra = find(&mut par, id); let rb = find(&mut par, prev[q]); if ra != rb { par[ra] = rb; } q += 1; } }
        prev = cur;
    }
    struct M { x0: usize, x1: usize, y0: usize, y1: usize, n: usize }
    let mut orden: Vec<usize> = Vec::new(); let mut mm: std::collections::HashMap<usize, M> = std::collections::HashMap::new();
    for i in 0..runs.len() { let r = runs[i]; let rr = find(&mut par, i);
        let m = mm.entry(rr).or_insert_with(|| { orden.push(rr); M { x0: r[1], x1: r[2], y0: r[0], y1: r[0] + 1, n: 0 } });
        m.x0 = m.x0.min(r[1]); m.x1 = m.x1.max(r[2]); m.y0 = m.y0.min(r[0]); m.y1 = m.y1.max(r[0] + 1); m.n += r[2] - r[1]; }
    let hs: Vec<f64> = p.iter().map(|q| q.h * k).collect(); let mh = if hs.is_empty() { 20.0 } else { med(&hs) };
    let lo = 4f64.max(0.45 * mh); let hi = 2.8 * lo.max(mh);
    let mut cc: Vec<&M> = orden.iter().map(|r| &mm[r]).filter(|m| { let w = (m.x1 - m.x0) as f64; let h = (m.y1 - m.y0) as f64; let f = m.n as f64 / (w * h); h >= lo && h <= hi && w <= 12.0 * h && f > 0.06 && f < 0.97 }).collect();
    cc.sort_by_key(|m| m.x0);
    struct L { x0: usize, x1: usize, y0: usize, y1: usize, hm: f64 }
    let mut ls: Vec<L> = Vec::new();
    for m in cc { let h = (m.y1 - m.y0) as f64; let mut best: Option<(usize, f64)> = None;
        for (i, l) in ls.iter().enumerate() { let ov = l.y1.min(m.y1) as f64 - l.y0.max(m.y0) as f64; let g = m.x0 as f64 - l.x1 as f64;
            if ov >= 0.5 * h.min((l.y1 - l.y0) as f64) && g <= 1.2 * h.max(l.hm) && g > -h { if best.map_or(true, |b| g < b.1) { best = Some((i, g)); } } }
        if let Some((i, _)) = best { let l = &mut ls[i]; l.x1 = l.x1.max(m.x1); l.y0 = l.y0.min(m.y0); l.y1 = l.y1.max(m.y1); l.hm = l.hm.max(h); }
        else { ls.push(L { x0: m.x0, x1: m.x1, y0: m.y0, y1: m.y1, hm: h }); } }
    let mut cand: Vec<&L> = ls.iter().filter(|l| (l.x1 - l.x0) as f64 >= 0.5 * l.hm).collect();
    cand.sort_by(|a, b| a.y0.cmp(&b.y0).then(a.x0.cmp(&b.x0))); cand.truncate(90);
    let mut add = Vec::new();
    for l in cand {
        let ctr = cn.inv.ap([(l.x0 + l.x1) as f64 / 2.0, (l.y0 + l.y1) as f64 / 2.0]); let pq = pc(ctr[0], ctr[1], (l.x1 - l.x0) as f64 / k, (l.y1 - l.y0) as f64 / k, ang);
        let sc = 1f64.max(4f64.min(40.0 / pq.h.max(1.0))); let mut best: Option<Prop> = None;
        let cr = crop(src, &pq, 0.8, sc, 0.45);
        for psm in [7, 8] {
            let c3 = Lienzo2 { cv: cr.cv.clone(), k: sc, ang, inv: cr.inv() };
            for l3 in leer(lec, &c3, psm).iter().filter(|x| !x.words.is_empty()) { let p3 = propose(l3); if !p3.text.trim().is_empty() && best.as_ref().map_or(true, |b| p3.conf > b.conf) { best = Some(p3); } }
            if best.as_ref().map_or(false, |b| b.conf >= 80.0) { break; }
        }
        if let Some(b) = &best { let dv = (-ang.sin() * (b.cx - pq.cx) + ang.cos() * (b.cy - pq.cy)).abs(); if dv > 0.5 * pq.h.max(b.h) { best = None; } }
        if let Some(mut b) = best { if b.conf >= 50.0 && RE_LNSYM.is_match(&b.text) { b.ang = angle(src, &b); b.found = Some("tinta"); b.usar = doc_use(b.conf, &b.text); add.push(b); } }
    }
    if add.is_empty() { return p; }
    let mut all = p; all.extend(add); let mut j = join(all); ordenar(&mut j); j
}
/// docCurrency: el símbolo de moneda separado de su cifra.
pub fn currency(src: &Img, lec: &mut Lector, mut p: Vec<Prop>, _ang: f64) -> Vec<Prop> {
    for i in 0..p.len() {
        if !DOC_AMT.is_match(p[i].text.trim()) { continue; }
        let q = p[i].clone(); let h = q.h; let pq = pc(q.cx, q.cy, q.w + 3.0 * h, h, q.ang);
        let sc = 1f64.max(4f64.min(40.0 / h.max(1.0))); let cr = crop(src, &pq, 0.2, sc, 0.3);
        let c3 = Lienzo2 { cv: cr.cv.clone(), k: sc, ang: pq.ang, inv: cr.inv() };
        let mut best: Option<Prop> = None;
        for mut l3 in leer(lec, &c3, 7).into_iter().filter(|x| !x.words.is_empty()) {
            for w in l3.words.iter_mut() { if matches!(w.t.as_str(), "€" | "$" | "£" | "¥") { w.t = format!("\u{1}{}", w.t); } }
            let mut p3 = propose(&l3); let at: Vec<usize> = p3.text.chars().enumerate().filter(|(_, c)| *c == '\u{1}').map(|(j, _)| j).collect();
            let sh = |g: &Hueco| Hueco { i: g.i - at.iter().filter(|&&j| j < g.i).count(), ..g.clone() };
            p3.gaps = p3.gaps.iter().map(sh).collect(); p3.narrow = p3.narrow.iter().map(sh).collect(); p3.alt = None;
            p3.text = p3.text.replace('\u{1}', ""); if let Some(ws) = p3.words.as_mut() { for w in ws { w.t = w.t.replace('\u{1}', ""); } }
            if best.as_ref().map_or(true, |b| p3.conf > b.conf) { best = Some(p3); }
        }
        let Some(b) = best else { continue };
        let t = b.text.trim().to_string(); let core: String = q.text.trim().chars().filter(|c| !c.is_whitespace()).collect();
        let Some(m) = RE_CUR.captures(&t) else { continue };
        let (m1, m3) = (m.get(1).map(|x| x.as_str().to_string()), m.get(3).map(|x| x.as_str().to_string()));
        if !(m1.is_some() || m3.is_some()) || (m1.is_some() && m3.is_some()) || m.get(2).unwrap().as_str().chars().filter(|c| !c.is_whitespace()).collect::<String>() != core { continue; }
        let (c, s) = (pq.ang.cos(), pq.ang.sin()); let ub = c * (b.cx - q.cx) + s * (b.cy - q.cy);
        let out_r = ub + b.w / 2.0 - q.w / 2.0; let out_l = q.w / 2.0 - (b.w / 2.0 - ub);
        if if m3.is_some() { out_r < 0.35 * h } else { out_l < 0.35 * h } { continue; }
        if b.conf < 60.0 { continue; }
        let r = &mut p[i]; r.text = t; r.cx = b.cx; r.cy = b.cy; r.w = b.w; r.h = r.h.max(b.h); r.words = b.words.clone(); r.conf = r.conf.min(b.conf); r.sym = m1.or(m3);
    }
    p
}
/// docGrowInk: la caja de unos trozos dudosos, ampliada a las manchas de tinta que la tocan.
fn grow_ink(src: &Img, pu: &Prop, others: &[&Prop]) -> (Prop, bool) {
    let (c, s) = (pu.ang.cos(), pu.ang.sin()); let k = 0.25f64.max(1f64.min(50.0 / pu.h.max(1.0)));
    let mut pb = pu.clone(); pb.w = pu.w + 4.0 * pu.h; pb.h = pu.h * 2.6; pb.nbr = vec![]; pb.cut_l = None;
    let cr = crop(src, &pb, 0.0, k, 0.0); let (w, h) = (cr.w, cr.h); let d = &cr.cv.rgba;
    let y: Vec<f64> = (0..w * h).map(|i| 0.299 * d[i * 4] as f64 + 0.587 * d[i * 4 + 1] as f64 + 0.114 * d[i * 4 + 2] as f64).collect();
    let mut ys = y.clone(); ys.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let paper = ys[ys.len() >> 1]; let ink = if paper > 128.0 { ys[(0.01 * ys.len() as f64).floor() as usize] } else { ys[(0.99 * ys.len() as f64).floor() as usize] };
    if (paper - ink).abs() < 40.0 { return (pu.clone(), false); }
    let thr = (paper + ink) / 2.0; let mut bin: Vec<u8> = y.iter().map(|&v| if paper > ink { (v < thr) as u8 } else { (v > thr) as u8 }).collect();
    let to_c = |x: f64, yy: f64| { let dx = x - pu.cx; let dy = yy - pu.cy; (w as f64 / 2.0 + k * (c * dx + s * dy), h as f64 / 2.0 + k * (-s * dx + c * dy)) };
    for q in others { let (qx, qy) = to_c(q.cx, q.cy); let hw = k * (q.w / 2.0 + 0.15 * q.h); let hv = k * (q.h / 2.0 + 0.15 * q.h);
        if qx + hw < 0.0 || qx - hw > w as f64 || qy + hv < 0.0 || qy - hv > h as f64 { continue; }
        let ya = (qy - hv).floor().max(0.0) as usize; let yb = ((qy + hv).ceil().min(h as f64)).max(0.0) as usize; let xa = (qx - hw).floor().max(0.0) as usize; let xb = ((qx + hw).ceil().min(w as f64)).max(0.0) as usize;
        for yy in ya..yb { if xa < xb { bin[yy * w + xa..yy * w + xb].fill(0); } } }
    let bx0 = w as f64 / 2.0 - k * pu.w / 2.0; let bx1 = w as f64 / 2.0 + k * pu.w / 2.0; let by0 = h as f64 / 2.0 - k * pu.h / 2.0; let by1 = h as f64 / 2.0 + k * pu.h / 2.0;
    let mut seen = vec![0u8; w * h]; let (mut x0, mut x1, mut y0, mut y1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY); let mut any = false;
    let ya = by0.floor().max(0.0) as usize; let yb = (by1.ceil().min(h as f64)).max(0.0) as usize; let xa = bx0.floor().max(0.0) as usize; let xb = (bx1.ceil().min(w as f64)).max(0.0) as usize;
    for yy in ya..yb { for xx in xa..xb {
        let i0 = yy * w + xx; if bin[i0] == 0 || seen[i0] != 0 { continue; }
        let mut st = vec![i0]; seen[i0] = 1; let (mut a0, mut a1, mut b0, mut b1, mut n) = (usize::MAX, 0usize, usize::MAX, 0usize, 0usize);
        while let Some(i) = st.pop() { let x = i % w; let yq = i / w; n += 1; a0 = a0.min(x); a1 = a1.max(x); b0 = b0.min(yq); b1 = b1.max(yq);
            for j in [i as i64 - 1, i as i64 + 1, i as i64 - w as i64, i as i64 + w as i64] { if j < 0 || j >= (w * h) as i64 { continue; } let j = j as usize; if seen[j] != 0 || bin[j] == 0 || ((j % w) as i64 - x as i64).abs() > 1 { continue; } seen[j] = 1; st.push(j); } }
        if n < 4 || a0 == 0 || b0 == 0 || a1 >= w - 1 || b1 >= h - 1 { continue; }
        any = true; x0 = x0.min(a0 as f64); x1 = x1.max(a1 as f64 + 1.0); y0 = y0.min(b0 as f64); y1 = y1.max(b1 as f64 + 1.0);
    } }
    if !any { return (pu.clone(), false); }
    x0 = x0.min(bx0); x1 = x1.max(bx1); y0 = y0.min(by0); y1 = y1.max(by1);
    let um = ((x0 + x1) / 2.0 - w as f64 / 2.0) / k; let vm = ((y0 + y1) / 2.0 - h as f64 / 2.0) / k;
    (pc(pu.cx + c * um - s * vm, pu.cy + s * um + c * vm, (x1 - x0) / k, (y1 - y0) / k, pu.ang), true)
}
fn weak(p: &Prop) -> bool { p.conf < 85.0 && (p.text.chars().filter(|c| c.is_alphabetic()).count() < 3 || !RE_L3.is_match(&p.text)) }
/// docReread: los trozos dudosos que están juntos se leen otra vez como una sola línea; la medida decide.
pub fn reread(src: &Img, lec: &mut Lector, p: Vec<Prop>, ang: f64, todas: &[Fam]) -> (Vec<Prop>, usize) {
    let wi: Vec<usize> = (0..p.len()).filter(|&i| weak(&p[i])).collect(); let mut used = vec![false; p.len()]; let mut out: Vec<(Vec<usize>, Prop)> = Vec::new();
    let (c, s) = (ang.cos(), ang.sin());
    for &i in &wi {
        if used[i] { continue; } let mut cg = vec![i]; used[i] = true;
        let mut grow = true; while grow { grow = false;
            for &j in &wi { if used[j] { continue; } let q = &p[j];
                if cg.iter().any(|&r| { let r = &p[r]; let hm = r.h.max(q.h); let du = (c * (q.cx - r.cx) + s * (q.cy - r.cy)).abs() - (q.w + r.w) / 2.0; let dv = (-s * (q.cx - r.cx) + c * (q.cy - r.cy)).abs(); du < 1.0 * hm && dv < 0.8 * hm }) { cg.push(j); used[j] = true; grow = true; } } }
        let mut u = Vec::new(); let mut v = Vec::new();
        for &j in &cg { let q = &p[j]; u.push(c * q.cx + s * q.cy - q.w / 2.0); u.push(c * q.cx + s * q.cy + q.w / 2.0); v.push(-s * q.cx + c * q.cy - q.h / 2.0); v.push(-s * q.cx + c * q.cy + q.h / 2.0); }
        let u0 = u.iter().cloned().fold(f64::INFINITY, f64::min); let u1 = u.iter().cloned().fold(f64::NEG_INFINITY, f64::max); let v0 = v.iter().cloned().fold(f64::INFINITY, f64::min); let v1 = v.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let (um, vm) = ((u0 + u1) / 2.0, (v0 + v1) / 2.0);
        let mut pg = pc(c * um - s * vm, s * um + c * vm, u1 - u0, v1 - v0, ang);
        let oth: Vec<&Prop> = (0..p.len()).filter(|j| !wi.contains(j)).map(|j| &p[j]).collect();
        for _ in 0..4 { let (n, _) = grow_ink(src, &pg, &oth); let grew = n.w > 1.02 * pg.w || n.h > 1.02 * pg.h; pg = n; if !grew { break; } }
        out.push((cg, pg));
    }
    let scr: Vec<Fam> = todas.iter().filter(|f| DOC_SCRIPT.is_match(&f.f.nombre)).cloned().collect();
    let mut p = p.into_iter().map(Some).collect::<Vec<_>>(); let mut nuevas = Vec::new(); let mut n = 0;
    for (cg, pu) in out {
        let mut cand: Vec<Prop> = Vec::new();
        for th in [30.0, 45.0, 64.0] {
            let sc = th / pu.h.max(1.0); let cr = crop(src, &pu, 0.3, sc, 0.25); let c3 = Lienzo2 { cv: cr.cv.clone(), k: sc, ang, inv: cr.inv() };
            for l3 in leer(lec, &c3, 7).iter().filter(|x| !x.words.is_empty()) { let mut p3 = propose(l3); p3.alt = None; if RE_L2.is_match(&p3.text) && !cand.iter().any(|q| q.text == p3.text) { cand.push(p3); } }
        }
        if cand.is_empty() { continue; }
        for q in cand.iter_mut() { q.cx = pu.cx; q.cy = pu.cy; q.w = pu.w; q.h = pu.h; q.ang = pu.ang; q.words = None; }
        cand.sort_by(|a, b| b.conf.partial_cmp(&a.conf).unwrap());
        let o0 = OpcFit { verify: Some(false), gaps: Some(cand[0].gaps.clone()), narrow: Some(cand[0].narrow.clone()), nfam: Some(3), ..Default::default() };
        let fa = fit(src, &cand[0], &cand[0].text.clone(), &OpcFit { fams: Some(todas), ..o0.clone() }, todas);
        let fb = fit(src, &cand[0], &cand[0].text.clone(), &OpcFit { fams: Some(&scr), nfam: Some(20), ..o0.clone() }, todas);
        let f0 = match (fa, fb) { (None, b) => b, (a, None) => a, (Some(a), Some(b)) => if b.sc > a.sc { Some(b) } else { Some(a) } };
        let Some(f0) = f0 else { continue };
        let mut fams: Vec<Fam> = todas.iter().filter(|f| f.f.nombre == f0.fam.nombre).cloned().collect();
        fams.extend(todas.iter().filter(|f| DOC_SCRIPT.is_match(&f.f.nombre) && f.f.nombre != f0.fam.nombre).take(4).cloned());
        let mut best = (0usize, f0.sc);
        for (qi, q) in cand.iter().enumerate().skip(1).take(5) { let o = OpcFit { fams: Some(&fams), verify: Some(false), gaps: Some(q.gaps.clone()), narrow: Some(q.narrow.clone()), nfam: Some(3), ..Default::default() };
            if let Some(f) = fit(src, q, &q.text, &o, todas) { if f.sc > best.1 { best = (qi, f.sc); } } }
        if best.1 < 0.4 { continue; }
        let mut q = cand.swap_remove(best.0); q.ang = angle(src, &q); q.found = Some("releida"); q.fit_read = Some(format!("{:.4}", best.1)); q.usar = doc_use(q.conf, &q.text);
        for j in cg { p[j] = None; } nuevas.push(q); n += 1;
    }
    let mut p: Vec<Prop> = p.into_iter().flatten().collect(); p.extend(nuevas); (p, n)
}
fn key(t: &str) -> String { norm(t).chars().filter(|c| c.is_alphabetic() || c.is_numeric()).collect() }
/// docDetect: toda la detección del documento.
pub fn detect_doc(src: &Img, lec: &mut Lector, todas: &[Fam]) -> Vec<Prop> {
    let (mut p, _) = detect(src, lec);
    for q in p.iter_mut() { q.usar = doc_use(q.conf, &q.text); }
    let hs: Vec<f64> = p.iter().map(|q| q.h).collect(); let hm = { let m = med(&hs); if m == 0.0 { 20.0 } else { m } };
    let big = src.w.max(src.h) as f64; let k = 0.5f64.max(4f64.min(30.0 / hm).min(6000.0 / big)); let ang = med_ang(&p);
    { let c = canvas(src, k, ang);
      let mut ps: Vec<Prop> = leer(lec, &c, 11).iter().map(propose).filter(|q| !q.text.trim().is_empty() && q.conf >= 60.0 && RE_LN.is_match(&q.text)).collect();
      if !ps.is_empty() { for q in ps.iter_mut() { q.ang = angle(src, q); q.sparse = true; q.usar = doc_use(q.conf, &q.text); } p = merge(p, ps); } }
    let mut p: Vec<Prop> = join(p).into_iter().flat_map(split).collect();
    for q in p.iter_mut() { if q.split && (q.ang - ang).abs() > 0.01 { reanchor(src, q, ang); } }
    if p.len() >= 2 { p = uncovered(src, lec, p, k, ang).into_iter().flat_map(split).collect(); }
    p = currency(src, lec, p, ang);
    let (p, _) = reread(src, lec, p, ang, todas);
    let mut out: Vec<Prop> = Vec::new();
    for q in p { if out.iter().any(|r| (r.cx - q.cx).hypot(r.cy - q.cy) < 0.4 * q.h.min(r.h) && norm(&r.text) == norm(&q.text)) { continue; } out.push(q); }
    let bad = |q: &Prop| (q.ang - ang).abs() + if q.found == Some("tinta") { 0.005 } else { 0.0 } + if q.split { 0.002 } else { 0.0 } + if q.reanchored { 0.01 } else { 0.0 };
    let mut i = out.len(); while i > 0 { i -= 1; let pk = key(&out[i].text);
        let kill = out.iter().enumerate().any(|(j, q)| j != i && key(&q.text) == pk && nch(&pk) >= 2 && (q.cy - out[i].cy).abs() < 2.5 * out[i].h.max(q.h) && (q.cx - out[i].cx).abs() < 0.5 * out[i].w.max(q.w) && (bad(q) < bad(&out[i]) || (bad(q) == bad(&out[i]) && j < i)));
        if kill { out.remove(i); } }
    let (c, s) = (ang.cos(), ang.sin());
    let mut i = out.len(); while i > 0 { i -= 1; let pp = &out[i];
        let kill = out.iter().enumerate().any(|(j, q)| { if j == i || q.text.encode_utf16().count() <= pp.text.encode_utf16().count() + 2 || q.conf < pp.conf { return false; }
            let hm = pp.h.max(q.h); let du = c * (pp.cx - q.cx) + s * (pp.cy - q.cy); let dv = -s * (pp.cx - q.cx) + c * (pp.cy - q.cy);
            dv.abs() < 0.35 * hm && (pp.h - q.h).abs() < 0.35 * hm && du - pp.w / 2.0 > -q.w / 2.0 - 0.3 * hm && du + pp.w / 2.0 < q.w / 2.0 + 0.3 * hm });
        if kill { out.remove(i); } }
    for q in out.iter_mut() { if !q.usar { q.usar = doc_use(q.conf, &q.text); } }
    let nb = vecinas(&out); for (q, n) in out.iter_mut().zip(nb) { q.nbr = n; }
    ordenar(&mut out); out
}
