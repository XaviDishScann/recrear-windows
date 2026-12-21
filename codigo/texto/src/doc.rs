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
/// nativo: corte en el hueco entre columnas. Tesseract junta a veces en una línea el final de una línea de la columna
/// izquierda con la de la derecha («…bubbles that are 2 Experimental apparatus…»): el hueco no llega a DOC_GAP porque el
/// canal entre columnas es estrecho. Un canal es una franja de la página (en x) que cae en un hueco entre palabras, o
/// fuera del texto, en muchas líneas a la vez; las líneas que lo cruzan con un hueco de verdad se parten ahí.
pub fn partir_columnas(p: Vec<Prop>) -> Vec<Prop> {
    if std::env::var_os("RECREAR_SIN_COLUMNAS").is_some() || p.len() < 6 { return p; }
    let hs: Vec<f64> = p.iter().map(|q| q.h).collect(); let hm = { let mut b = hs.clone(); b.sort_by(|x, y| x.partial_cmp(y).unwrap()); b[b.len() / 2] };
    // huecos de cada línea en x de la página (líneas casi rectas)
    let x0 = |q: &Prop| q.cx - q.ang.cos() * q.w / 2.0;
    let mut huecos: Vec<(usize, f64, f64)> = vec![];
    for (i, q) in p.iter().enumerate() { if q.ang.abs() > 0.05 { continue; } let Some(ws) = &q.words else { continue };
        for k in 1..ws.len() { let g = ws[k].a - ws[k - 1].b; if g > 0.45 * q.h.min(1.5 * hm) { huecos.push((i, x0(q) + ws[k - 1].b, x0(q) + ws[k].a)); } } }
    // un canal: el centro de un hueco que cae dentro de huecos de al menos 4 líneas distintas, y que no cruza tinta de
    // más líneas de las que lo respetan
    let mut cortes: Vec<Vec<usize>> = vec![vec![]; p.len()];
    let mut usados = vec![false; huecos.len()];
    for hi in 0..huecos.len() {
        if usados[hi] { continue; }
        let c = (huecos[hi].1 + huecos[hi].2) / 2.0;
        let en: Vec<usize> = (0..huecos.len()).filter(|&j| huecos[j].1 <= c && huecos[j].2 >= c).collect();
        let lineas: std::collections::BTreeSet<usize> = en.iter().map(|&j| huecos[j].0).collect();
        if lineas.len() < 4 { continue; }
        // líneas que pasan por c con tinta (una palabra encima): si son más que las que lo respetan, no es un canal
        let cruzan = p.iter().filter(|q| q.ang.abs() <= 0.05 && q.words.as_ref().map_or(false, |ws| ws.iter().any(|w| x0(q) + w.a < c && x0(q) + w.b > c))).count();
        if cruzan > lineas.len() { continue; }
        for &j in &en { usados[j] = true; let (i, a, _) = huecos[j]; let q = &p[i]; let ws = q.words.as_ref().unwrap();
            if let Some(k) = (1..ws.len()).find(|&k| (x0(q) + ws[k - 1].b - a).abs() < 1e-6) { if !cortes[i].contains(&k) { cortes[i].push(k); } } }
    }
    let mut out = vec![];
    for (i, q) in p.into_iter().enumerate() {
        if cortes[i].is_empty() { out.push(q); continue; }
        let ws = q.words.clone().unwrap(); let mut cs = cortes[i].clone(); cs.sort(); cs.insert(0, 0); cs.push(ws.len());
        let (c, s) = (q.ang.cos(), q.ang.sin());
        for r in cs.windows(2) { let (i0, j0) = (r[0], r[1]); if j0 <= i0 { continue; } let g = &ws[i0..j0];
            let a = g[0].a; let b = g[g.len() - 1].b; let du = (a + b) / 2.0 - q.w / 2.0; let n: usize = g.iter().map(|w| nch(&w.t)).sum();
            let text = web_case(&g.iter().map(|w| w.t.as_str()).collect::<Vec<_>>().join(" ")); let conf = g.iter().map(|w| w.conf * nch(&w.t) as f64).sum::<f64>() / (n.max(1) as f64);
            out.push(Prop { usar: doc_use(conf, &text), text, conf, cx: q.cx + c * du, cy: q.cy + s * du, w: (b - a).max(1.0), words: Some(g.iter().map(|w| PPal { a: w.a - a, b: w.b - a, ..w.clone() }).collect()),
                gaps: vec![], narrow: vec![], alt: None, cut: vec![], split: true, nbr: vec![], from: Some(Desde { cx: q.cx, cy: q.cy, du }), ..q.clone() }); }
    }
    out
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
fn dep_det(et: &str, p: &[Prop]) { if std::env::var_os("RECREAR_DEPURA_DET").is_some() { for q in p { eprintln!("det {et}: ({:.0},{:.0},{:.0}) {:.1} | {}", q.cx, q.cy, q.w, q.conf, q.text); } } }
/// El color de la tinta de un tramo de la línea (u de a a b desde su borde izquierdo): la mediana de los píxeles que más se
/// separan del fondo (el borde del tramo), si hay bastantes.
fn color_tramo(src: &Img, q: &Prop, a: f64, b: f64) -> Option<[f64; 3]> {
    // el fondo, de una franja justo por fuera de la caja (arriba y abajo): por dentro, en una caja ceñida a unas cifras, el
    // borde es casi todo tinta y el «fondo» salía del color de la letra (y la tinta, del color del fondo)
    let (c, s) = (q.ang.cos(), q.ang.sin()); let (hw, hh) = (q.w / 2.0, q.h / 2.0); let fuera = 2f64.max(0.2 * q.h);
    let pt = |u: f64, v: f64| (q.cx + c * (u - hw) - s * v, q.cy + s * (u - hw) + c * v);
    let he = hh + 1.0 + fuera;
    let cs = [pt(a, -he), pt(b, -he), pt(a, he), pt(b, he)];
    let x0 = cs.iter().map(|p| p.0).fold(f64::MAX, f64::min).floor().max(0.0) as usize; let x1 = (cs.iter().map(|p| p.0).fold(f64::MIN, f64::max).ceil() as usize).min(src.w);
    let y0 = cs.iter().map(|p| p.1).fold(f64::MAX, f64::min).floor().max(0.0) as usize; let y1 = (cs.iter().map(|p| p.1).fold(f64::MIN, f64::max).ceil() as usize).min(src.h);
    if x1 <= x0 + 2 || y1 <= y0 + 2 { return None; }
    let (mut borde, mut dentro): (Vec<[u8; 3]>, Vec<[u8; 3]>) = (vec![], vec![]);
    for y in y0..y1 { for x in x0..x1 { let (dx, dy) = (x as f64 + 0.5 - q.cx, y as f64 + 0.5 - q.cy); let u = c * dx + s * dy + hw; let v = -s * dx + c * dy;
        if u < a || u > b || v.abs() > he { continue; } let j = (y * src.w + x) * 4; let px = [src.rgba[j], src.rgba[j + 1], src.rgba[j + 2]];
        if v.abs() > hh + 1.0 { borde.push(px); } else if v.abs() <= hh && u >= a + 1.0 && u <= b - 1.0 { dentro.push(px); } } }
    if borde.len() < 8 || dentro.len() < 16 { return None; }
    let med = |v: &mut Vec<u8>| { v.sort(); v[v.len() / 2] as f64 };
    let bg = [med(&mut borde.iter().map(|p| p[0]).collect()), med(&mut borde.iter().map(|p| p[1]).collect()), med(&mut borde.iter().map(|p| p[2]).collect())];
    let d = |p: &[u8; 3]| (p[0] as f64 - bg[0]).abs().max((p[1] as f64 - bg[1]).abs()).max((p[2] as f64 - bg[2]).abs());
    let mut ds: Vec<f64> = dentro.iter().map(d).collect(); ds.sort_by(|x, y| x.partial_cmp(y).unwrap());
    let corte = ds[(ds.len() as f64 * 0.8) as usize].max(60.0);
    let tinta: Vec<&[u8; 3]> = dentro.iter().filter(|p| d(p) >= corte).collect();
    if tinta.len() < 6 { return None; }
    let t = [med(&mut tinta.iter().map(|p| p[0]).collect()), med(&mut tinta.iter().map(|p| p[1]).collect()), med(&mut tinta.iter().map(|p| p[2]).collect())];
    // una «tinta» del color del fondo no es tinta
    if (t[0] - bg[0]).abs().max((t[1] - bg[1]).abs()).max((t[2] - bg[2]).abs()) < 40.0 { return None; }
    Some(t)
}
/// Parte una línea donde cambia el color de sus palabras (cada trozo, su caja y sus palabras).
fn partir_color(src: &Img, q: Prop) -> Vec<Prop> {
    let Some(ws) = q.words.clone() else { return vec![q] };
    let toks: Vec<&str> = q.text.split(' ').filter(|t| !t.is_empty()).collect();
    if ws.len() < 2 || toks.len() != ws.len() || toks.iter().zip(ws.iter()).any(|(t, w)| *t != w.t.as_str()) { return vec![q]; }
    // solo palabras de dos letras o más dan color (una «I» estrecha mide mal su tinta); las otras van con la de su izquierda
    let cols: Vec<Option<[f64; 3]>> = ws.iter().map(|w| if w.t.chars().filter(|c| c.is_alphanumeric()).count() >= 2 { color_tramo(src, &q, w.a, w.b) } else { None }).collect();
    let dist = |x: [f64; 3], y: [f64; 3]| (x[0] - y[0]).abs().max((x[1] - y[1]).abs()).max((x[2] - y[2]).abs());
    let mut cortes = vec![0usize]; let mut ult: Option<[f64; 3]> = None;
    for k in 0..ws.len() { if let Some(y) = cols[k] { if let Some(x) = ult { if dist(x, y) > 80.0 { cortes.push(k); } } ult = Some(y); } }
    if std::env::var_os("RECREAR_DEPURA_COLOR").is_some() { eprintln!("COLOR «{}» w {:.1} h {:.1} palabras {:?} colores {:?} cortes {:?}", q.text, q.w, q.h, ws.iter().map(|w| (w.t.clone(), w.a.round(), w.b.round())).collect::<Vec<_>>(), cols.iter().map(|c| c.map(|c| [c[0].round(), c[1].round(), c[2].round()])).collect::<Vec<_>>(), cortes); }
    if cortes.len() == 1 { return vec![q]; }
    cortes.push(ws.len());
    let (c, s) = (q.ang.cos(), q.ang.sin());
    cortes.windows(2).map(|r| { let (i, j) = (r[0], r[1]); let (a, b) = (ws[i].a, ws[j - 1].b); let du = (a + b) / 2.0 - q.w / 2.0;
        let mut n = q.clone(); n.cx = q.cx + c * du; n.cy = q.cy + s * du; n.w = b - a; n.text = toks[i..j].join(" ");
        n.words = Some(ws[i..j].iter().map(|w| PPal { a: w.a - a, b: w.b - a, ..w.clone() }).collect());
        n.gaps.clear(); n.narrow.clear(); n.alt = None; n.cut_l = None; n.split = true; n }).collect()
}

/// Área de la intersección de dos cajas [x0, y0, x1, y1].
fn inter_cajas(a: [f64; 4], b: [f64; 4]) -> f64 { (a[2].min(b[2]) - a[0].max(b[0])).max(0.0) * (a[3].min(b[3]) - a[1].max(b[1])).max(0.0) }
/// La caja recta que contiene un rectángulo girado.
fn caja_recta(cx: f64, cy: f64, w: f64, h: f64, ang: f64) -> [f64; 4] {
    let (c, s) = (ang.cos().abs(), ang.sin().abs()); let (ex, ey) = ((w * c + h * s) / 2.0, (w * s + h * c) / 2.0);
    [cx - ex, cy - ey, cx + ex, cy + ey]
}

/// La tinta de una caja del detector (que lleva margen alrededor de las letras): el centro, ancho y alto de lo que hay
/// dentro. Se separan letras y fondo por luminancia (umbral de Otsu); las letras son lo que no toca el borde de la caja.
/// None si no sale una mancha clara (entonces vale la caja del detector, reducida).
fn apretar(src: &Img, caja: [f64; 5]) -> Option<(f64, f64, f64, f64)> {
    let [cx, cy, w, h, ang] = caja;
    let (gw, gh) = (w.round().max(4.0) as usize, h.round().max(4.0) as usize);
    if gw * gh > 4_000_000 { return None; }
    let (c, s) = (ang.cos(), ang.sin());
    let lum = |x: f64, y: f64| -> f64 {
        let (x0, y0) = (x.floor(), y.floor()); let (fx, fy) = (x - x0, y - y0);
        let px = |xx: f64, yy: f64| { let (xx, yy) = ((xx as isize).clamp(0, src.w as isize - 1) as usize, (yy as isize).clamp(0, src.h as isize - 1) as usize); let o = (yy * src.w + xx) * 4;
            0.299 * src.rgba[o] as f64 + 0.587 * src.rgba[o + 1] as f64 + 0.114 * src.rgba[o + 2] as f64 };
        px(x0, y0) * (1.0 - fx) * (1.0 - fy) + px(x0 + 1.0, y0) * fx * (1.0 - fy) + px(x0, y0 + 1.0) * (1.0 - fx) * fy + px(x0 + 1.0, y0 + 1.0) * fx * fy
    };
    let mut g = vec![0f64; gw * gh];
    for v in 0..gh { for u in 0..gw {
        let (lu, lv) = (u as f64 + 0.5 - gw as f64 / 2.0, v as f64 + 0.5 - gh as f64 / 2.0);
        g[v * gw + u] = lum(cx + lu * c - lv * s - 0.5, cy + lu * s + lv * c - 0.5);
    } }
    // Otsu
    let mut hist = [0f64; 256]; for &x in &g { hist[x.round().clamp(0.0, 255.0) as usize] += 1.0; }
    let n = g.len() as f64; let total: f64 = (0..256).map(|i| i as f64 * hist[i]).sum();
    let (mut wb, mut sb, mut mejor, mut t) = (0f64, 0f64, -1f64, 128usize);
    for i in 0..256 { wb += hist[i]; if wb == 0.0 { continue; } let wf = n - wb; if wf == 0.0 { break; } sb += i as f64 * hist[i];
        let (mb, mf) = (sb / wb, (total - sb) / wf); let var = wb * wf * (mb - mf) * (mb - mf); if var > mejor { mejor = var; t = i; } }
    // las letras: la clase que menos sale en el borde de la caja
    let borde: Vec<f64> = (0..gw).flat_map(|u| [g[u], g[(gh - 1) * gw + u]]).chain((0..gh).flat_map(|v| [g[v * gw], g[v * gw + gw - 1]])).collect();
    let osc_borde = borde.iter().filter(|&&x| x <= t as f64).count() as f64 / borde.len().max(1) as f64;
    let oscuras = osc_borde < 0.5;
    let es = |x: f64| if oscuras { x <= t as f64 } else { x > t as f64 };
    let filas: Vec<usize> = (0..gh).map(|v| (0..gw).filter(|&u| es(g[v * gw + u])).count()).collect();
    let min_fila = (gw / 50).max(2);
    let pico = (0..gh).max_by_key(|&v| filas[v])?;
    if filas[pico] < min_fila { return None; }
    let (mut v0, mut v1) = (pico, pico);
    while v0 > 0 && filas[v0 - 1] >= min_fila { v0 -= 1; }
    while v1 + 1 < gh && filas[v1 + 1] >= min_fila { v1 += 1; }
    let cols: Vec<bool> = (0..gw).map(|u| (v0..=v1).any(|v| es(g[v * gw + u]))).collect();
    let u0 = cols.iter().position(|&b| b)?; let u1 = cols.iter().rposition(|&b| b)?;
    let (nw, nh) = ((u1 - u0 + 1) as f64, (v1 - v0 + 1) as f64);
    if nh < 0.3 * h || nw < 0.3 * w || nh > 0.98 * h { return None; }
    let (du, dv) = ((u0 + u1 + 1) as f64 / 2.0 - gw as f64 / 2.0, (v0 + v1 + 1) as f64 / 2.0 - gh as f64 / 2.0);
    Some((cx + du * c - dv * s, cy + du * s + dv * c, nw, nh))
}

/// Cuántas letras de `p` no casan dentro de `t` en el mejor sitio (distancia de edición de `p` contra un trozo de `t`).
fn cambios_dentro(p: &[char], t: &[char]) -> usize {
    if p.is_empty() { return 0; }
    let mut prev = vec![0usize; t.len() + 1];
    for (i, &a) in p.iter().enumerate() {
        let mut cur = vec![i + 1; t.len() + 1];
        for (j, &b) in t.iter().enumerate() { cur[j + 1] = (prev[j] + (a != b) as usize).min(prev[j + 1] + 1).min(cur[j] + 1); }
        prev = cur;
    }
    prev.into_iter().min().unwrap_or(p.len())
}
fn letras_min(s: &str) -> Vec<char> { s.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect() }

/// nativo: las líneas que encuentra el detector de texto (detector_nn, PP-OCRv5) y el análisis de página de Tesseract no
/// ve (letras con contorno o sombra sobre fotos, rótulos de colores, texto suelto) o ve solo a trozos («bathroo», «and»
/// y «toilet» de «A bathroom with a / toilet and a sink»). Cada caja del detector se lee con el segundo lector:
///  - si no la tapa ninguna línea leída, se añade si lo leído es texto con confianza (0,5 desde tres letras; dos, 0,7;
///    una sola, 0,97);
///  - si la tapan líneas leídas que caen dentro de ella y el detector lee claramente más (y lo de esas líneas está en su
///    lectura), la línea del detector las sustituye (con confianza 0,8).
/// RECREAR_SIN_DETECTOR_NN lo quita.
fn lineas_detector(src: &Img, out: &mut Vec<Prop>) {
    let (Some(det), Some(lec)) = (crate::detector_nn::global(), crate::lector_nn::global()) else { return };
    let dep = std::env::var_os("RECREAR_DEPURA_DETECTOR").is_some();
    let cajas_out: Vec<[f64; 4]> = out.iter().map(|q| caja_recta(q.cx, q.cy, q.w, q.h, q.ang)).collect();
    let mut quitar: std::collections::HashSet<usize> = std::collections::HashSet::new();
    let mut nuevas: Vec<Prop> = Vec::new();
    for c in det.detectar(&src.rgba, src.w, src.h) {
        let [cx, cy, w, h, ang] = c.caja;
        let b = caja_recta(cx, cy, w, h, ang); let area = ((b[2] - b[0]) * (b[3] - b[1])).max(1.0);
        let vivas = || out.iter().enumerate().filter(|(i, q)| q.usar && !quitar.contains(i));
        let tapada = vivas().map(|(i, _)| inter_cajas(b, cajas_out[i])).sum::<f64>() / area;
        // las líneas leídas que caen dentro de esta caja (al menos el 60 % de su área)
        let dentro: Vec<usize> = vivas().filter(|(i, _)| { let y = cajas_out[*i]; inter_cajas(b, y) / ((y[2] - y[0]) * (y[3] - y[1])).max(1.0) >= 0.6 }).map(|(i, _)| i).collect();
        if tapada >= 0.3 && dentro.is_empty() { if dep { eprintln!("DETECTOR fuera: tapada {:.0} % por líneas leídas, caja {:?}", 100.0 * tapada, c.caja.map(|v| v.round())); } continue; }
        // nativo: si las líneas leídas que caen dentro cubren la caja de punta a punta (queda sin cubrir menos de un tercio
        // de alto de letra, entre los bordes y los huecos; cubiertas de verdad quedan 0 px), la lectura del detector no puede
        // traer nada más: no se lee (en una página de documento eran 50 lecturas, la mitad del tiempo de leer). Con más sin
        // cubrir puede faltar un signo («1 euro =», 21 px de 26). RECREAR_DETECTOR_RELEE lo quita.
        if tapada >= 0.3 && std::env::var_os("RECREAR_DETECTOR_RELEE").is_none() {
            let rb = crate::detector_nn::caja_para_lector(c.caja); let (ca, sa) = (ang.cos(), ang.sin()); let mitad = rb[2] / 2.0;
            let mut tramos: Vec<(f64, f64)> = dentro.iter().map(|&i| { let q = &out[i]; let u = (q.cx - cx) * ca + (q.cy - cy) * sa; ((u - q.w / 2.0).max(-mitad), (u + q.w / 2.0).min(mitad)) }).filter(|t| t.1 > t.0).collect();
            tramos.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
            let (mut cubierto, mut hasta) = (0.0, -mitad);
            for (a, b) in tramos { if b > hasta { cubierto += b - a.max(hasta); hasta = b; } }
            let sin = rb[2] - cubierto;
            if sin <= 0.35 * rb[3] { if dep { eprintln!("DETECTOR ya leída: sin cubrir {sin:.1} px (alto {:.1}) en {:?}", rb[3], c.caja.map(|v| v.round())); } continue; }
        }
        let Some((texto, conf)) = lec.leer_caja(&src.rgba, src.w, src.h, crate::detector_nn::caja_para_lector(c.caja)) else { if dep { eprintln!("DETECTOR fuera: el lector no lee nada en {:?}", c.caja.map(|v| v.round())); } continue };
        let ld = letras_min(&texto); let nl = ld.len();
        let sustituye = tapada >= 0.3;
        if sustituye {
            // ¿lee claramente más que las líneas que tapa, y lo de ellas está en su lectura?
            let suyas: Vec<Vec<char>> = dentro.iter().map(|&i| letras_min(&out[i].text)).collect();
            let n_suyas: usize = suyas.iter().map(|v| v.len()).sum();
            let casan = suyas.iter().all(|v| cambios_dentro(v, &ld) * 10 <= 3 * v.len().max(1));
            // nativo: o lee lo mismo que la línea de Tesseract y algún signo más que ella dejó fuera de su caja («1 euro» por
            // «1 euro =» en una tabla de cambios): lo suyo, entero, dentro de la lectura del detector, que tiene más
            // caracteres, y con confianza alta. RECREAR_SIN_SIGNOS_DETECTOR lo quita.
            let compacto = |t: &str| -> String { t.chars().filter(|c| !c.is_whitespace()).collect() };
            let nn_c = compacto(&texto); let su_c: Vec<String> = dentro.iter().map(|&i| compacto(&out[i].text)).collect();
            let contenidas = { let mut pos = 0usize; su_c.iter().all(|s| !s.is_empty() && match nn_c.get(pos..).and_then(|r| r.find(s.as_str())) { Some(k) => { pos += k + s.len(); true } None => false }) };
            // (una sola línea de Tesseract dentro: con varias podrían ser columnas de una tabla, que no se juntan)
            let mas_signos = conf >= 0.9 && su_c.len() == 1 && contenidas && nn_c.chars().count() > su_c.iter().map(|s| s.chars().count()).sum::<usize>() && std::env::var_os("RECREAR_SIN_SIGNOS_DETECTOR").is_none();
            if (conf < 0.8 || nl < n_suyas + 2 || !casan) && !mas_signos {
                if dep { eprintln!("DETECTOR fuera: tapada {:.0} % y «{texto}» ({conf:.2}) no mejora {:?}", 100.0 * tapada, dentro.iter().map(|&i| out[i].text.clone()).collect::<Vec<_>>()); }
                continue;
            }
        } else if nl == 0 || (nl == 1 && conf < 0.97) || (nl == 2 && conf < 0.7) || conf < 0.5 {
            // una sola letra o cifra (la «a» de una frase partida en dos cajas) solo si el lector está casi seguro: los
            // trozos de logotipos que parecen una letra se leen con poca confianza
            if dep { eprintln!("DETECTOR fuera: «{texto}» confianza {conf:.2}"); }
            continue;
        }
        let (x, y, ww, hh) = apretar(src, c.caja).unwrap_or((cx, cy, (w - 0.4 * h).max(2.0), h / 1.4));
        let mut q = Prop { text: texto, conf: conf as f64 * 100.0, cx: x, cy: y, w: ww, h: hh, ang, ang_local: ang, found: Some("detector"), sparse: true, ..Default::default() };
        // el giro: el de la tinta afina el del detector si está cerca; si se aleja más de 1°, manda el del detector (que
        // ve toda la línea: con letras de contorno o sombra la medida de la tinta se confunde)
        let a_tinta = angle(src, &q);
        if (a_tinta - ang).abs() <= 0.0175 || std::env::var_os("RECREAR_DET_ANGULO_TINTA").is_some() { q.ang = a_tinta; }
        q.ang_local = q.ang;
        q.usar = doc_use(q.conf, &q.text);
        if !q.usar { if dep { eprintln!("DETECTOR fuera: «{}» no pasa doc_use", q.text); } continue; }
        if dep { eprintln!("DETECTOR «{}» conf {:.2} caja {:?} → [{x:.1}, {y:.1}, {ww:.1}, {hh:.1}, {:.2}°]{}", q.text, conf, c.caja.map(|v| (v * 10.0).round() / 10.0), q.ang.to_degrees(),
            if sustituye { format!(" en lugar de {:?}", dentro.iter().map(|&i| out[i].text.clone()).collect::<Vec<_>>()) } else { String::new() }); }
        if sustituye { quitar.extend(dentro.iter().copied()); }
        nuevas.push(q);
    }
    let mut k = 0; out.retain(|_| { let r = !quitar.contains(&k); k += 1; r });
    out.extend(nuevas);
}

/// nativo: con el detector, las líneas cortas de Tesseract (hasta tres letras, confianza < 90) donde el detector no ve
/// nada de texto (probabilidad media < 0,05 en su caja) son dibujos o texturas de una foto que Tesseract toma por letras
/// («NA», «Ny», «eA»): no se ofrecen para editar. Solo si la línea es lo bastante grande para que el detector la vea
/// (8 px de alto a su escala). RECREAR_SIN_FILTRO_DETECTOR lo quita.
fn quitar_sin_texto(src: &Img, out: &mut Vec<Prop>) {
    if std::env::var_os("RECREAR_SIN_FILTRO_DETECTOR").is_some() { return; }
    let Some(mp) = crate::detector_nn::global().and_then(|d| d.mapa_de(&src.rgba, src.w, src.h)) else { return };
    let dep = std::env::var_os("RECREAR_DEPURA_DETECTOR").is_some();
    let escala = mp.h as f64 / mp.ih.max(1) as f64;
    out.retain(|q| {
        if !q.usar || q.found == Some("detector") || q.conf >= 90.0 { return true; }
        let nl = q.text.chars().filter(|c| c.is_alphanumeric()).count();
        if nl > 3 || q.h * escala < 8.0 { return true; }
        let (c, s) = (q.ang.cos(), q.ang.sin()); let (mut suma, mut n) = (0f64, 0f64);
        let pasos = |l: f64| ((l / 2.0).ceil() as usize).clamp(2, 40);
        let (nu, nv) = (pasos(q.w), pasos(q.h));
        for i in 0..nu { for j in 0..nv {
            let (u, v) = ((i as f64 + 0.5) / nu as f64 - 0.5, (j as f64 + 0.5) / nv as f64 - 0.5);
            let (x, y) = (q.cx + c * u * q.w - s * v * q.h, q.cy + s * u * q.w + c * v * q.h);
            suma += mp.en(x, y) as f64; n += 1.0;
        } }
        let p = if n > 0.0 { suma / n } else { 1.0 };
        if p < 0.05 { if dep { eprintln!("FILTRO fuera: «{}» ({}, conf {:.0}): el detector no ve texto ({p:.3})", q.text, q.found.unwrap_or("tesseract"), q.conf); } return false; }
        true
    });
}

/// nativo: la raya de un recuadro pegada a una línea (el borde de una celda, en un plano o un formulario) no es texto:
/// el lector la lee «|» (o «I», «l», «1», «[», «]», «}», «!»…) al final o al principio y estira la caja de la línea hasta
/// ella, también en alto. En un plano, «00-9» pegado al borde de su celda salía «00-9|» en 33 px en vez de 18, en
/// Alegreya seminegrita y gris (el gris del borde): la fuente, el cuerpo y el color salían de la línea con la raya, y al
/// editarla sus letras no eran «suyas» y quedaban como manchas negras bajo el texto nuevo. Si en ese extremo, dentro de
/// la caja, hay una raya vertical de tinta mucho más alta que las letras, se quita del texto (si el lector la leyó como
/// un signo) y la caja vuelve a ser la de la tinta de las letras. RECREAR_SIN_RAYAS lo quita.
fn quitar_rayas(src: &Img, out: &mut [Prop]) {
    if std::env::var_os("RECREAR_SIN_RAYAS").is_some() { return; }
    for q in out.iter_mut() { if let Some(r) = sin_raya(src, q) { *q = r; } }
}

/// Lo que se ve en la caja de una línea, en su eje (u a lo largo, v de arriba abajo, desde su centro): la banda de sus
/// letras (v de arriba y de abajo), dónde empieza y acaba su tinta (u) y las rayas de sus extremos dentro de la caja (u
/// donde acaba la de la izquierda y donde empieza la de la derecha), y cuántos grupos de columnas seguidas con tinta
/// tienen sus letras (casi siempre, uno por letra).
struct Rayas { banda: (f64, f64), tinta: (f64, f64), ini: Option<f64>, fin: Option<f64>, grupos: usize }

/// Una raya es una columna de tinta seguida mucho más alta que cualquier letra de la línea: o bien mucho más que la caja
/// (1,6 altos, o 10 px más: la raya de un borde sigue por la celda de arriba o de abajo, aunque la caja se haya estirado
/// hasta ella), o bien, en el grupo de columnas de un extremo, más de 2,5 veces lo más alto del resto de la línea. Así
/// el palo de un «1», de una «I» o de una «l» nunca es raya: mide como las otras cifras o letras (antes la raya se
/// comparaba con el alto «típico» de las columnas, que en cifras con remates sale bajo porque las curvas las cortan, y
/// «15/07/2025» perdía su «1» e «IVA» su «I»).
fn rayas(src: &Img, q: &Prop) -> Option<Rayas> {
    if q.h < 4.0 || q.w < 2.0 { return None; }
    let (c, s) = (q.ang.cos(), q.ang.sin());
    let lum = |u: f64, v: f64| -> Option<f64> { let (x, y) = (q.cx + c * u - s * v, q.cy + s * u + c * v); let (xi, yi) = (x.floor() as i64, y.floor() as i64);
        if xi < 0 || yi < 0 || xi >= src.w as i64 || yi >= src.h as i64 { return None; }
        let k = (yi as usize * src.w + xi as usize) * 4; let p = &src.rgba[k..k + 3]; Some(0.299 * p[0] as f64 + 0.587 * p[1] as f64 + 0.114 * p[2] as f64) };
    let (hw, hh) = (q.w / 2.0, q.h / 2.0);
    // tinta y papel de la caja (percentiles 5 y 95 de la luminancia): el papel es lo más abundante; la tinta, el otro extremo
    let mut ls = vec![]; let mut u = -hw; while u <= hw { let mut v = -hh; while v <= hh { if let Some(l) = lum(u, v) { ls.push(l); } v += 1.0; } u += 1.0; }
    if ls.len() < 30 { return None; }
    ls.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let (p5, p95, med) = (ls[ls.len() / 20], ls[ls.len() * 19 / 20], ls[ls.len() / 2]); if p95 - p5 < 40.0 { return None; }
    let oscura = (med - p5) > (p95 - med); let thr = (p5 + p95) / 2.0;
    let tinta = |u: f64, v: f64| lum(u, v).map_or(false, |l| if oscura { l < thr } else { l > thr });
    // las filas de una raya horizontal (el borde de abajo o de arriba de una celda: tinta en casi todo el ancho de la
    // caja), que no son de ninguna letra
    let n_v = (0.5 * q.h).ceil() as i64 + 1;
    let horizontal: Vec<bool> = (-n_v..=n_v).map(|v| { let mut n = 0.0; let mut u = -hw; while u <= hw { if tinta(u, v as f64) { n += 1.0; } u += 1.0; } n > 0.8 * q.w.max(1.0) }).collect();
    let es_h = |v: f64| { let i = v.round() as i64 + n_v; i >= 0 && (i as usize) < horizontal.len() && horizontal[i as usize] };
    // en cada columna (de la caja y un poco fuera), el tramo de tinta seguido que pasa por la línea: el que tiene la
    // tinta más cerca del centro (sin contar las filas de una raya horizontal), hasta 4 altos de caja arriba y abajo
    let tramo = |u: f64| -> Option<(f64, f64)> {
        let v0 = (0..=n_v).flat_map(|d| if d == 0 { vec![0.0] } else { vec![-(d as f64), d as f64] }).filter(|&v| v.abs() <= 0.5 * q.h).find(|&v| !es_h(v) && tinta(u, v))?;
        let (mut a, mut b) = (v0, v0);
        while a - 1.0 >= -4.0 * q.h && tinta(u, a - 1.0) { a -= 1.0; }
        while b + 1.0 <= 4.0 * q.h && tinta(u, b + 1.0) { b += 1.0; }
        Some((a, b + 1.0)) };
    let us: Vec<f64> = { let mut v = vec![]; let mut u = -hw - 0.4 * q.h; while u <= hw + 0.4 * q.h { v.push(u); u += 1.0; } v };
    let tr: Vec<Option<(f64, f64)>> = us.iter().map(|&u| tramo(u)).collect();
    let largo = |k: usize| tr[k].map_or(0.0, |t| t.1 - t.0);
    let dentro = |k: usize| us[k] >= -hw - 1.0 && us[k] <= hw + 1.0;
    let mut raya: Vec<bool> = (0..us.len()).map(|k| largo(k) >= (1.6 * q.h).max(q.h + 10.0)).collect();
    // los grupos de columnas seguidas con tinta dentro de la caja; el primero y el último, frente a lo más alto del resto
    let mut grupos: Vec<(usize, usize)> = vec![]; let mut k = 0;
    while k < us.len() { if tr[k].is_some() && dentro(k) { let k0 = k; while k < us.len() && tr[k].is_some() && dentro(k) { k += 1; } grupos.push((k0, k)); } else { k += 1; } }
    if grupos.len() >= 2 {
        for g in [grupos[0], grupos[grupos.len() - 1]] {
            let h_o = (0..us.len()).filter(|&k| dentro(k) && (k < g.0 || k >= g.1) && !raya[k]).map(largo).fold(0.0, f64::max);
            if h_o < 3.0 { continue; }
            for k in g.0..g.1 { if largo(k) >= (2.5 * h_o).max(h_o + 12.0) { raya[k] = true; } }
        }
    }
    // la tinta de las letras: las columnas de la caja con tinta que no son raya
    let letras: Vec<usize> = (0..us.len()).filter(|&k| dentro(k) && tr[k].is_some() && !raya[k]).collect();
    let (&k0, &k1) = (letras.first()?, letras.last()?);
    if k1 <= k0 { return None; }
    // las rayas de los extremos, dentro de la caja y fuera de la tinta de las letras
    let ini = (0..k0).filter(|&k| raya[k] && dentro(k)).max().map(|k| us[k] + 1.0);
    let fin = (k1 + 1..us.len()).filter(|&k| raya[k] && dentro(k)).min().map(|k| us[k]);
    // la banda: filas seguidas, desde el centro, con tinta en las columnas de las letras (y no en casi todas: eso es el
    // borde de abajo o de arriba de la celda)
    let cols: Vec<f64> = (k0..=k1).filter(|&k| !raya[k]).map(|k| us[k]).collect();
    let ancho = cols.len() as f64;
    let fila = |v: f64| { let n = cols.iter().filter(|&&u| tinta(u, v)).count() as f64; n > 0.0 && n < 0.8 * ancho };
    let v0 = [0.0, -1.0, 1.0, -2.0, 2.0, -0.25 * q.h, 0.25 * q.h].into_iter().find(|&v| fila(v))?;
    let (mut a, mut b) = (v0, v0);
    while a - 1.0 >= -1.5 * q.h && fila(a - 1.0) { a -= 1.0; }
    while b + 1.0 <= 1.5 * q.h && fila(b + 1.0) { b += 1.0; }
    let grupos_letras = (k0..=k1).filter(|&k| !raya[k] && tr[k].is_some() && (k == k0 || raya[k - 1] || tr[k - 1].is_none())).count();
    Some(Rayas { banda: (a, b + 1.0), tinta: (us[k0], us[k1] + 1.0), ini, fin, grupos: grupos_letras })
}

/// El alto de la tinta de las letras de una línea (las filas seguidas con tinta de letra, sin las rayas de un borde): en
/// cifras, su alto; de ahí sale el cuerpo de una línea sin letras sin fiarse del ajuste.
pub fn alto_letra(src: &Img, q: &Prop) -> Option<f64> {
    let r = rayas(src, q)?; let h = r.banda.1 - r.banda.0;
    if std::env::var_os("RECREAR_DEPURA_CORTO").is_some() { eprintln!("  alto de «{}»: caja {:.0}×{:.0}: {h:.0} px{}", q.text, q.w, q.h, if r.ini.is_some() || r.fin.is_some() { " (sin la raya)" } else { "" }); }
    (h >= 3.0).then_some(h.min(q.h + 2.0))
}

/// El alto de la tinta en fracciones de píxel, medido igual en el Original y en lo dibujado (para que el umbral y el
/// suavizado se anulen al comparar): en cada columna, de la primera a la última fila con tinta (más de media), contando
/// las filas de dentro enteras y las de los bordes por su tinta (0..1: la fracción de píxel que cubre el contorno); de
/// todas las columnas, el percentil 80 (casi todas las columnas de una cifra van de arriba abajo; la coma, el guion o la
/// barra de una fecha, en diagonal, cortan cada columna en poco y no llegan).
/// `t(col, fila)`: la tinta (0..1) de un píxel; `cols`, `filas`: dónde mirar.
fn alto_columnas(t: &dyn Fn(i64, i64) -> f64, cols: (i64, i64), filas: (i64, i64)) -> Option<f64> {
    let mut largos: Vec<f64> = vec![];
    for c in cols.0..cols.1 {
        let Some(a) = (filas.0..filas.1).find(|&v| t(c, v) > 0.5) else { continue };
        let b = (filas.0..filas.1).rev().find(|&v| t(c, v) > 0.5).unwrap_or(a);
        let fuera = |v: i64| if v >= filas.0 && v < filas.1 { t(c, v) } else { 0.0 };
        let l = if b > a { (b - a - 1) as f64 + t(c, a) + t(c, b) } else { t(c, a) } + fuera(a - 1) + fuera(b + 1);
        largos.push(l);
    }
    if largos.len() < 3 { return None; }
    largos.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let h = largos[((largos.len() - 1) as f64 * 0.8).round() as usize];
    (h >= 3.0).then_some(h)
}

/// El alto de la tinta de las cifras de una línea en fracciones de píxel (alto_columnas) dentro de la banda y las columnas
/// de sus letras (rayas: sin las rayas de un borde). La tinta de cada píxel, entre el papel (percentil 90 de la banda) y
/// la tinta (percentil 2).
pub fn alto_tinta_frac(src: &Img, q: &Prop) -> Option<f64> {
    let r = rayas(src, q)?;
    let (c, s) = (q.ang.cos(), q.ang.sin());
    let lum = |u: f64, v: f64| -> Option<f64> { let (x, y) = (q.cx + c * u - s * v, q.cy + s * u + c * v); let (xi, yi) = (x.floor() as i64, y.floor() as i64);
        if xi < 0 || yi < 0 || xi >= src.w as i64 || yi >= src.h as i64 { return None; }
        let k = (yi as usize * src.w + xi as usize) * 4; let p = &src.rgba[k..k + 3]; Some(0.299 * p[0] as f64 + 0.587 * p[1] as f64 + 0.114 * p[2] as f64) };
    // la banda con un píxel de margen; las columnas de la tinta de las letras, sin las rayas de los extremos
    let (f0, f1) = ((r.banda.0 - 1.0).floor() as i64, (r.banda.1 + 1.0).ceil() as i64);
    let u0 = r.tinta.0.max(r.ini.unwrap_or(f64::MIN)).floor() as i64; let u1 = r.tinta.1.min(r.fin.unwrap_or(f64::MAX)).ceil() as i64;
    if u1 - u0 < 2 || f1 - f0 < 4 { return None; }
    let mut ls: Vec<f64> = vec![];
    for u in u0..u1 { for v in f0..f1 { if let Some(l) = lum(u as f64, v as f64) { ls.push(l); } } }
    if ls.len() < 20 { return None; }
    ls.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let (lo, hi, med) = (ls[ls.len() / 50], ls[ls.len() * 9 / 10], ls[ls.len() / 2]);
    let oscura = (med - lo) > (hi - med) || (hi - med).abs() < 1.0;
    let (papel, tinta) = if oscura { (hi, lo) } else { (lo, ls[ls.len() * 49 / 50]) };
    if (papel - tinta).abs() < 30.0 { return None; }
    let t = |u: i64, v: i64| -> f64 { lum(u as f64, v as f64).map_or(0.0, |l| ((papel - l) / (papel - tinta)).clamp(0.0, 1.0)) };
    let h = alto_columnas(&t, (u0, u1), (f0, f1));
    if std::env::var_os("RECREAR_DEPURA_CORTO").is_some() { eprintln!("  alto fino de «{}»: {:?} (banda {:.0})", q.text, h, r.banda.1 - r.banda.0); }
    h
}

/// El mismo alto (alto_columnas) del texto dibujado con `cara` a `size`, sin espaciado: lo que mediría alto_tinta_frac
/// si el Original estuviera escrito así.
fn alto_dibujado(cara: &crate::fuentes::Cara, text: &str, size: f64) -> Option<f64> {
    let path = cara.trazo(text, size, 0.0, 0.0, 0.0);
    let b = path.compute_tight_bounds(); if b.is_empty() { return None; }
    // un margen de dos píxeles; el origen en una posición fraccionaria fija (no siempre en el borde de un píxel)
    let (ox, oy) = (2.0 - b.left as f64 + 0.37, 2.0 - b.top as f64 + 0.41);
    let (w, h) = ((b.width() as f64 + 5.0).ceil() as usize, (b.height() as f64 + 5.0).ceil() as usize);
    let mut tin = crate::lienzo::Tinta::nueva(w, h);
    let a = tin.pintar(&cara.trazo(text, size, 0.0, ox, oy)).to_vec();
    let t = |u: i64, v: i64| -> f64 { if u < 0 || v < 0 || u >= w as i64 || v >= h as i64 { 0.0 } else { a[v as usize * w + u as usize] as f64 / 255.0 } };
    alto_columnas(&t, (0, w as i64), (0, h as i64))
}

/// La línea sin las rayas de sus extremos (None si no las tiene): sin el signo que el lector leyó en la raya (si lo leyó)
/// y con la caja de la tinta de sus letras.
pub fn sin_raya(src: &Img, q: &Prop) -> Option<Prop> {
    let r = rayas(src, q)?;
    if r.ini.is_none() && r.fin.is_none() { return None; }
    // el signo que el lector leyó en la raya: «|» siempre; los que también son letras o signos de verdad («1», «l», «I»,
    // «)», «]»…) solo si sobra justo uno: sus letras tienen un grupo de tinta cada una y el texto, una más. Si el lector
    // no leyó la raya y la caja la cogió, la última letra es de verdad (un «01-1» junto al borde no pierde su «1»)
    let barra = |c: char| "|¦".contains(c);
    let parecido = |c: char| "[]{}()Il1!/\\ijJ".contains(c);
    let mut texto: Vec<char> = q.text.trim().chars().collect();
    let mut leida = false;
    for fin in [true, false] {
        if (if fin { r.fin } else { r.ini }).is_none() || texto.len() < 2 { continue; }
        let c0 = if fin { texto[texto.len() - 1] } else { texto[0] };
        let sobra = texto.iter().filter(|c| !c.is_whitespace()).count() == r.grupos + 1;
        if !(barra(c0) || (parecido(c0) && sobra)) { continue; }
        if fin { texto.pop(); while texto.last() == Some(&' ') { texto.pop(); } } else { texto.remove(0); while texto.first() == Some(&' ') { texto.remove(0); } }
        leida = true;
    }
    if texto.iter().filter(|c| c.is_alphanumeric()).count() == 0 { return None; }
    let (u0, u1) = (r.tinta.0.max(r.ini.unwrap_or(f64::MIN)), r.tinta.1.min(r.fin.unwrap_or(f64::MAX)));
    let (v0, v1) = r.banda;
    if !(u1 > u0 && v1 > v0) { return None; }
    let (c, s) = (q.ang.cos(), q.ang.sin());
    let (uc, vc) = ((u0 + u1) / 2.0, (v0 + v1) / 2.0);
    let mut n = q.clone();
    n.cx = q.cx + c * uc - s * vc; n.cy = q.cy + s * uc + c * vc; n.w = (u1 - u0) + 2.0; n.h = q.h.min((v1 - v0) + 2.0);
    // sin el signo, las palabras y huecos de la lectura ya no casan con el texto
    if leida { n.text = texto.into_iter().collect(); n.words = None; n.gaps.clear(); n.narrow.clear(); n.alt = None; n.cut.clear(); }
    if std::env::var_os("RECREAR_DEPURA_RAYAS").is_some() { eprintln!("  raya: «{}» → «{}», caja {:.0}×{:.0} → {:.0}×{:.0}", q.text, n.text, q.w, q.h, n.w, n.h); }
    Some(n)
}

pub fn detect_doc(src: &Img, lec: &mut Lector, todas: &[Fam]) -> Vec<Prop> {
    crate::lienzo::con_sk(src, || {
    let mut t = std::time::Instant::now();
    let (mut p, _) = detect(src, lec); dep_det("detect", &p);
    tiempo("leer: detect", &mut t);
    for q in p.iter_mut() { q.usar = doc_use(q.conf, &q.text); }
    let hs: Vec<f64> = p.iter().map(|q| q.h).collect(); let hm = { let m = med(&hs); if m == 0.0 { 20.0 } else { m } };
    let big = src.w.max(src.h) as f64; let k = 0.5f64.max(4f64.min(30.0 / hm).min(6000.0 / big)); let ang = med_ang(&p);
    { let c = canvas(src, k, ang);
      let mut ps: Vec<Prop> = leer(lec, &c, 11).iter().map(propose).filter(|q| !q.text.trim().is_empty() && q.conf >= 60.0 && RE_LN.is_match(&q.text)).collect();
      if !ps.is_empty() { for q in ps.iter_mut() { q.ang = angle(src, q); q.sparse = true; q.usar = doc_use(q.conf, &q.text); } p = merge(p, ps); } }
    dep_det("merge", &p);
    tiempo("leer: lienzo psm 11", &mut t);
    let mut p: Vec<Prop> = join(p).into_iter().flat_map(split).collect(); dep_det("split", &p);
    let mut p = partir_columnas(std::mem::take(&mut p)); dep_det("columnas", &p);
    for q in p.iter_mut() { if q.split && (q.ang - ang).abs() > 0.01 { reanchor(src, q, ang); } }
    if p.len() >= 2 { p = uncovered(src, lec, p, k, ang).into_iter().flat_map(split).collect(); }
    dep_det("uncovered", &p); tiempo("leer: uncovered", &mut t); p = currency(src, lec, p, ang);
    let (p, _) = reread(src, lec, p, ang, todas); dep_det("reread", &p);
    tiempo("leer: currency+reread", &mut t);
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
    // nativo: una línea con palabras de dos colores («7.2» en rojo y «Matrix Multiplication» en azul) son dos cajas, cada
    // una con su color (la web la toma como una sola, con un color, y al editarla las letras del otro color se quedan)
    // nativo: una línea con un giro muy distinto del de la página, si con el de la página dibuja igual de nítida, lo toma
    if std::env::var_os("RECREAR_SIN_GIRO_PAGINA").is_none() && out.iter().filter(|q| (q.ang - ang).abs() < 0.01).count() >= 3 {
        for q in out.iter_mut() { if (q.ang - ang).abs() > 0.03 && crate::ocr::giro_pagina_vale(src, q, ang) { q.ang = ang; } }
    }
    // nativo: las líneas que solo ve el detector de texto (contorno o sombra sobre fotos, rótulos de colores)
    tiempo("leer: limpieza", &mut t);
    lineas_detector(src, &mut out);
    tiempo("leer: lineas_detector", &mut t);
    quitar_rayas(src, &mut out);
    quitar_sin_texto(src, &mut out);
    if std::env::var_os("RECREAR_SIN_COLORES").is_none() { out = out.into_iter().flat_map(|q| partir_color(src, q)).collect(); }
    for q in out.iter_mut() { let t = crate::ocr::junta_web(&q.text); if t != q.text { q.text = t; q.gaps.clear(); q.narrow.clear(); q.alt = None; } }
    for q in out.iter_mut() { if !q.usar { q.usar = doc_use(q.conf, &q.text); } }
    // nativo: si no quedó ninguna línea, la imagen puede ser una sola línea que el análisis de página no ve (una palabra
    // suelta, letra muy gruesa, condensada o caligráfica): se lee como una línea (PSM 7). Si su texto no es el bueno, la
    // segunda lectura (lector_nn) lo corrige al afinar. RECREAR_SIN_LINEA_SOLA lo quita.
    if !out.iter().any(|q| q.usar) && std::env::var_os("RECREAR_SIN_LINEA_SOLA").is_none() {
        let c = canvas(src, k, ang);
        let ps: Vec<Prop> = leer(lec, &c, 7).iter().map(propose).filter(|q| q.text.chars().any(|ch| ch.is_alphanumeric()) && q.conf >= 20.0).collect();
        for mut q in ps { q.ang = angle(src, &q); q.usar = true; q.found = Some("linea_sola"); out.push(q); }
    }
    let nb = vecinas(&out); for (q, n) in out.iter_mut().zip(nb) { q.nbr = n; }
    tiempo("leer: resto", &mut t);
    ordenar(&mut out); out
})
}

// ---- la fuente de cada línea (docFit y sus pasos)
#[derive(Clone)]
pub struct Fila { pub p: Prop, pub i: usize, pub f: Option<Fuente>, pub fs: Option<Fuente>, pub text: String, pub read_text: Option<String>, pub variant: Option<String>, pub kept_read: Option<String> }
#[derive(Default, Clone)]
pub struct DocLog { pub sigma_px: Option<f64>, pub var_log: Vec<String>, pub wt_log: Vec<String> }
fn keep_first(r: &mut Fila) {
    let ok = r.p.words.as_ref().and_then(|w| w.first()).map_or(false, |w| RE_L2.is_match(&w.t) && RE_WORDCH.is_match(&w.t) && w.conf >= 75.0);
    if r.p.alt.is_some() && ok { r.p.alt = None; }
}
static RE_WORDCH: LazyLock<Regex> = LazyLock::new(|| re(r"^[\p{L}\p{N}.,:;'’()-]+$"));
pub struct Sub { pub p: Prop, pub text: String, pub pre: String }
pub fn sub_p(p: &Prop, text: &str) -> Option<Sub> {
    let w = p.words.as_ref()?; if w.len() < 3 || nch(text) <= 28 { return None; }
    let ok = |x: &PPal| x.conf >= 80.0; let mut i = 0; while i < w.len() && !ok(&w[i]) { i += 1; }
    let mut sub: Vec<&PPal> = Vec::new(); let mut n = 0;
    let mut j = i; while j < w.len() && ok(&w[j]) { sub.push(&w[j]); n += nch(&w[j].t) + 1; if n >= 18 { break; } j += 1; }
    if sub.len() < 2 || n < 10 { return None; }
    let st = sub.iter().map(|x| x.t.as_str()).collect::<Vec<_>>().join(" "); let a = sub[0].a; let b = sub[sub.len() - 1].b; let du = (a + b) / 2.0 - p.w / 2.0; let (c, sn) = (p.ang.cos(), p.ang.sin());
    let pre = w[..i].iter().map(|x| x.t.as_str()).collect::<Vec<_>>().join(" ") + if i > 0 { " " } else { "" };
    Some(Sub { p: Prop { cx: p.cx + c * du, cy: p.cy + sn * du, w: b - a, words: None, gaps: vec![], narrow: vec![], alt: None, ..p.clone() }, text: st, pre })
}
fn sub_place(r: &Fila, s: &Sub, fs: &Fuente) -> Fuente {
    let adv = if !s.pre.is_empty() { fs.fam.cara(fs.wt).map(|k| k.ancho(&s.pre, fs.size, 0.0)).unwrap_or(0.0) + fs.sp * nch(&s.pre) as f64 } else { 0.0 };
    let (c, sn) = (r.p.ang.cos(), r.p.ang.sin());
    Fuente { text: r.text.clone(), x: fs.x - c * adv, y: fs.y - sn * adv, wsc: None, part: Some(s.text.clone()), ..fs.clone() }
}
fn is_cur_sym(c: char) -> bool { matches!(c, '€' | '$' | '£' | '%') }
/// docTakeText: el cambio de texto de la medida se acepta en palabras dudosas y en espacios junto a cifras y símbolos.
fn take_text(r: &mut Fila) {
    let Some(f) = r.f.as_mut() else { return }; if f.text == r.text { return; }
    let a: Vec<char> = r.text.chars().collect(); let b: Vec<char> = f.text.chars().collect(); let w = r.p.words.clone().unwrap_or_default();
    let mut i = 0; while i < a.len() && i < b.len() && a[i] == b[i] { i += 1; }
    let (mut ja, mut jb) = (a.len(), b.len()); while ja > i && jb > i && a[ja - 1] == b[jb - 1] { ja -= 1; jb -= 1; }
    let mid_a: String = a[i..ja].iter().collect(); let mid_b: String = b[i..jb].iter().collect();
    let dg = |c: Option<&char>| c.map_or(false, |c| c.is_ascii_digit());
    let prev = if i > 0 { a.get(i - 1) } else { None };
    let digit_space = mid_a.trim().is_empty() && mid_b.trim().is_empty() && ((dg(prev) && a.get(ja).map_or(false, |&c| is_cur_sym(c))) || (prev.map_or(false, |&c| matches!(c, '€' | '$' | '£')) && dg(a.get(ja))));
    let word_at = |k: usize| -> Option<usize> { let mut n = 0; for q in 0..w.len() { let e = n + nch(&w[q].t); if k <= e { return Some(q); } n = e + 1; } None };
    let mut touched: Vec<usize> = Vec::new(); let lo = i.saturating_sub(1); let hi = i.max(ja);
    for k in lo..=hi { if let Some(q) = word_at(k) { if !touched.contains(&q) { touched.push(q); } } }
    let sure = touched.iter().any(|&q| w[q].conf >= 85.0);
    if digit_space || !sure || w.is_empty() { r.text = f.text.clone(); return; }
    r.kept_read = Some(f.text.clone()); f.text = r.text.clone();
}
fn fit_ref(src: &Img, r: &mut Fila, todas: &[Fam]) -> (Option<Fuente>, bool) {
    keep_first(r);
    if let Some(s) = sub_p(&r.p, &r.text) { (fit(src, &s.p, &s.text, &OpcFit::default(), todas), true) }
    else { let t = r.text.clone(); (fit_best(src, &mut r.p, &t, todas, None, None), false) }
}
fn fit_row(src: &Img, r: &mut Fila, pool: &[Fam], sg: Option<f64>, rf: f64, todas: &[Fam]) -> (Option<Fuente>, Option<Fuente>) {
    let s = if !pool.is_empty() { sub_p(&r.p, &r.text) } else { None }; let mut f: Option<Fuente> = None; let mut fs: Option<Fuente> = None;
    if let Some(s) = &s { fs = fit(src, &s.p, &s.text, &OpcFit { fams: Some(pool), verify: Some(false), sigma_px: sg, ..Default::default() }, todas);
        if let Some(q) = &fs { let fl: Vec<Fam> = pool.iter().filter(|x| x.f.nombre == q.fam.nombre).cloned().collect(); f = fit(src, &r.p, &r.text, &OpcFit { fams: Some(&fl), sigma_px: sg, ..Default::default() }, todas); } }
    if let (Some(s), Some(q)) = (&s, &fs) { if f.as_ref().map_or(true, |x| x.sc < q.sc - 0.1) { f = Some(sub_place(r, s, q)); } }
    if f.is_none() && !pool.is_empty() { f = fit(src, &r.p, &r.text, &OpcFit { fams: Some(pool), sigma_px: sg, ..Default::default() }, todas); }
    let scq = fs.as_ref().map(|x| x.sc).or(f.as_ref().map(|x| x.sc)).unwrap_or(0.0);
    if f.is_none() || scq < 0.35f64.min(0.6 * rf) { keep_first(r); let t = r.text.clone(); let f2 = fit_best(src, &mut r.p, &t, todas, None, None);
        if let Some(f2) = f2 { if f.as_ref().map_or(true, |x| f2.sc > x.sc + 0.03) { f = Some(f2); } } }
    (f, fs)
}
fn rgb_of(h: &str) -> [f64; 3] { [1, 3, 5].map(|i| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(0) as f64) }
fn cdist(p: [f64; 3], q: [f64; 3]) -> f64 { (p[0] - q[0]).abs().max((p[1] - q[1]).abs()).max((p[2] - q[2]).abs()) }
fn sc_of(r: &Fila) -> f64 { r.fs.as_ref().map(|x| x.sc).unwrap_or_else(|| r.f.as_ref().unwrap().sc) }
fn rel(r: &Fila) -> f64 { let s = sc_of(r); s * s * 24f64.min(nch(&r.text) as f64) }
/// docStyleVote: cada estilo (tamaño y color) con una familia.
fn style_vote(src: &Img, rows: &mut [Fila], fams: &[Fam], sg: Option<f64>, todas: &[Fam]) {
    let ok: Vec<usize> = (0..rows.len()).filter(|&i| rows[i].f.as_ref().map_or(false, |f| !DOC_SCRIPT.is_match(&f.fam.nombre))).collect();
    let mut par: Vec<usize> = (0..ok.len()).collect();
    fn find(par: &mut Vec<usize>, i: usize) -> usize { if par[i] == i { i } else { let r = find(par, par[i]); par[i] = r; r } }
    for i in 0..ok.len() { for j in i + 1..ok.len() { let (a, b) = (rows[ok[i]].f.as_ref().unwrap(), rows[ok[j]].f.as_ref().unwrap());
        if (a.size / b.size - 1.0).abs() < 0.08 && cdist(rgb_of(&a.fill), rgb_of(&b.fill)) < 70.0 { let fi = find(&mut par, i); let fj = find(&mut par, j); par[fi] = fj; } } }
    let mut orden: Vec<usize> = Vec::new(); let mut g: std::collections::HashMap<usize, Vec<usize>> = Default::default();
    for (i, &ri) in ok.iter().enumerate() { let r = find(&mut par, i); g.entry(r).or_insert_with(|| { orden.push(r); vec![] }).push(ri); }
    for r0 in orden { let gr = &g[&r0]; if gr.len() < 3 { continue; }
        let mut tot: Vec<(String, f64)> = Vec::new(); let mut all = 0.0;
        for &ri in gr { let fam = rows[ri].f.as_ref().unwrap().fam.nombre.clone(); let v = rel(&rows[ri]); if let Some(e) = tot.iter_mut().find(|e| e.0 == fam) { e.1 += v; } else { tot.push((fam, v)); } all += v; }
        let mut srt = tot.clone(); srt.sort_by(|x, y| y.1.partial_cmp(&x.1).unwrap()); let (fam, w) = srt[0].clone();
        if w < 0.4 * all { continue; }
        let fl: Vec<Fam> = fams.iter().filter(|f| f.f.nombre == fam).cloned().collect(); if fl.is_empty() { continue; }
        for &ri in gr { let r = &mut rows[ri]; if r.f.as_ref().unwrap().fam.nombre == fam { continue; }
            let o = OpcFit { fams: Some(&fl), verify: Some(false), sigma_px: sg, ..Default::default() };
            let mut f2: Option<Fuente> = None; let mut sc_s: Option<f64> = None;
            if let Some(s) = sub_p(&r.p, &r.text) { if let Some(fs) = fit(src, &s.p, &s.text, &o, todas) { let fl2 = fit(src, &r.p, &r.text, &o, todas);
                f2 = Some(match fl2 { Some(x) if x.sc >= fs.sc - 0.1 => x, _ => sub_place(r, &s, &fs) }); sc_s = Some(fs.sc); } }
            else { f2 = fit(src, &r.p, &r.text, &o, todas); }
            let mine = sc_of(r); let theirs = f2.as_ref().map(|x| sc_s.unwrap_or(x.sc)).unwrap_or(0.0);
            if let Some(mut x) = f2 { if theirs >= 0.75 * mine { x.cand = r.f.as_ref().unwrap().cand.clone(); x.text = r.text.clone(); r.f = Some(x); } }
        } }
}
/// ocrHarmonize: una línea pasa a la familia que más pesa en el resto, si estaba entre sus candidatas casi empatadas.
pub fn harmonize(src: &Img, rows: &mut [Fila], todas: &[Fam]) {
    let ok: Vec<usize> = (0..rows.len()).filter(|&i| rows[i].f.as_ref().map_or(false, |f| !f.cand.is_empty())).collect();
    let wt = |r: &Fila| { let f = r.f.as_ref().unwrap(); f.size * (nch(&r.text).max(1) as f64) * 0.2f64.max(f.sc) };
    for &ri in &ok {
        let (best_v, fam_r) = { let f = rows[ri].f.as_ref().unwrap(); (f.cand[0].2, f.fam.nombre.clone()) };
        let mut tot: std::collections::HashMap<String, f64> = Default::default();
        for &qi in &ok { if qi != ri { *tot.entry(rows[qi].f.as_ref().unwrap().fam.nombre.clone()).or_insert(0.0) += wt(&rows[qi]); } }
        let mine = *tot.get(&fam_r).unwrap_or(&0.0); let wr = wt(&rows[ri]);
        let mut pick: Option<(String, f64)> = None;
        for c in &rows[ri].f.as_ref().unwrap().cand { if c.0 == fam_r || c.2 < best_v - 0.03 { continue; } let w = *tot.get(&c.0).unwrap_or(&0.0); if w > mine.max(wr) && pick.as_ref().map_or(true, |p| w > p.1) { pick = Some((c.0.clone(), w)); } }
        let Some((pf, _)) = pick else { continue };
        let fl: Vec<Fam> = todas.iter().filter(|f| f.f.nombre == pf).cloned().collect();
        let t = rows[ri].f.as_ref().unwrap().text.clone();
        if let Some(mut f2) = fit(src, &rows[ri].p, &t, &OpcFit { fams: Some(&fl), verify: Some(false), ..Default::default() }, todas) { f2.cand = rows[ri].f.as_ref().unwrap().cand.clone(); rows[ri].f = Some(f2); }
    }
}
/// docWeightCheck: el grosor de las líneas que encajan claramente peor, y el grosor votado de cada estilo.
fn weight_check(src: &Img, rows: &mut [Fila], d: &mut DocLog, todas: &[Fam]) {
    let sg = d.sigma_px;
    let ok: Vec<usize> = (0..rows.len()).filter(|&i| rows[i].f.as_ref().map_or(false, |f| !DOC_SCRIPT.is_match(&f.fam.nombre))).collect();
    let medv = med(&ok.iter().map(|&i| sc_of(&rows[i])).collect::<Vec<_>>());
    let low: Vec<usize> = ok.iter().copied().filter(|&i| sc_of(&rows[i]) < 0.75 * medv).collect();
    for ri in low { let r = &mut rows[ri]; let famn = r.f.as_ref().unwrap().fam.nombre.clone();
        let Some(f) = todas.iter().find(|q| q.f.nombre == famn) else { continue }; let fl = vec![f.clone()];
        let s = if r.fs.is_some() { sub_p(&r.p, &r.text) } else { None };
        let (pp, text) = match &s { Some(s) => (s.p.clone(), s.text.clone()), None => (r.p.clone(), r.text.clone()) };
        let cur_sc = sc_of(r); let cur_wt = r.fs.as_ref().or(r.f.as_ref()).unwrap().wt;
        let best = fit(src, &pp, &text, &OpcFit { fams: Some(&fl), verify: Some(false), sigma_px: sg, ..Default::default() }, todas);
        let mut l = format!("{} | {} {:.4}", r.text, cur_wt, cur_sc);
        if let Some(mut b) = best { l += &format!(" → {} {:.4}", b.wt, b.sc); if b.sc > cur_sc + 0.05 { l += " ✓";
            if let Some(s) = &s { r.f = Some(sub_place(r, s, &b)); r.fs = Some(b); } else { b.text = r.text.clone(); b.cand = r.f.as_ref().unwrap().cand.clone(); r.f = Some(b); } } }
        d.wt_log.push(l);
    }
    // el grosor votado de cada estilo (familia, tamaño y color)
    let mut by: Vec<Vec<usize>> = Vec::new();
    for &ri in &ok { let f = rows[ri].f.as_ref().unwrap();
        if let Some(g) = by.iter_mut().find(|g| { let f0 = rows[g[0]].f.as_ref().unwrap(); f0.fam.nombre == f.fam.nombre && (f0.size / f.size - 1.0).abs() < 0.08 && cdist(rgb_of(&f0.fill), rgb_of(&f.fill)) < 70.0 }) { g.push(ri); } else { by.push(vec![ri]); } }
    for g in by { if g.len() < 3 { continue; }
        let mut tot: Vec<(u16, f64)> = Vec::new(); let mut all = 0.0;
        for &ri in &g { let w = rows[ri].f.as_ref().unwrap().wt; let v = rel(&rows[ri]); if let Some(e) = tot.iter_mut().find(|e| e.0 == w) { e.1 += v; } else { tot.push((w, v)); } all += v; }
        let mut srt = tot.clone(); srt.sort_by(|x, y| y.1.partial_cmp(&x.1).unwrap()); let (wt, w) = srt[0]; if w < 0.5 * all { continue; }
        let gm = med(&g.iter().map(|&i| sc_of(&rows[i])).collect::<Vec<_>>());
        let famn = rows[g[0]].f.as_ref().unwrap().fam.nombre.clone();
        let Some(f) = todas.iter().find(|q| q.f.nombre == famn) else { continue }; if !f.wts.contains(&wt) { continue; }
        let fl = vec![Fam { wts: vec![wt], ..f.clone() }];
        for &ri in &g { let r = &mut rows[ri]; let cur = sc_of(r); if r.f.as_ref().unwrap().wt == wt || cur >= 0.85 * gm { continue; }
            let s = if r.fs.is_some() { sub_p(&r.p, &r.text) } else { None };
            let (pp, text) = match &s { Some(s) => (s.p.clone(), s.text.clone()), None => (r.p.clone(), r.text.clone()) };
            let f2 = fit(src, &pp, &text, &OpcFit { fams: Some(&fl), verify: Some(false), sigma_px: sg, ..Default::default() }, todas);
            let mut l = format!("{} | {} {:.4} voto {}", r.text, r.f.as_ref().unwrap().wt, cur, wt);
            if let Some(mut x) = f2 { l += &format!(" {:.4}", x.sc); if x.wt == wt && x.sc >= 0.9 * cur { l += " ✓";
                if let Some(s) = &s { r.f = Some(sub_place(r, s, &x)); r.fs = Some(x); } else { x.text = r.text.clone(); x.cand = r.f.as_ref().unwrap().cand.clone(); r.f = Some(x); } } }
            d.wt_log.push(l);
        } }
}

// ---- dudas de la lectura que decide la tinta (docInkFix)
static RE_DO1: LazyLock<Regex> = LazyLock::new(|| re(r"^[A-Z]{2}[O0-9]{2}$"));
static RE_4D: LazyLock<Regex> = LazyLock::new(|| re(r"(?-u:\b)[0-9]{4}(?-u:\b)"));
static RE_DASH: LazyLock<Regex> = LazyLock::new(|| re(r"\S - \S"));
static RE_SYMS: LazyLock<Regex> = LazyLock::new(|| re(r"^[€$£%]|[0-9][€$£%]$|^[€$£][0-9]|[0-9] [€$£%]$|^[€$£] [0-9]"));
static RE_DIGRUN: LazyLock<Regex> = LazyLock::new(|| re(r"[0-9()\-–+]{5,}"));
static RE_TOK: LazyLock<Regex> = LazyLock::new(|| re(r"^[+(]?[0-9()\-–+]{4,}$"));
static RE_DIGS: LazyLock<Regex> = LazyLock::new(|| re(r"^[0-9\s\-–]+$"));
static RE_END: LazyLock<Regex> = LazyLock::new(|| re(r"[0-9] ?[€$£%]$"));
static RE_START: LazyLock<Regex> = LazyLock::new(|| re(r"^[€$£] ?[0-9]"));
static RE_END_SP: LazyLock<Regex> = LazyLock::new(|| re(r"[0-9] [€$£%]$"));
static RE_START_SP: LazyLock<Regex> = LazyLock::new(|| re(r"^[€$£] [0-9]"));
fn ndig(s: &str) -> usize { s.chars().filter(|c| c.is_ascii_digit()).count() }
pub fn digit_o(t: &str) -> String {
    t.split(' ').map(|w| {
        if RE_DO1.is_match(w) && cs_from(w, 2).contains('O') && RE_4D.is_match(t) { return cs(w, 0, 2) + &cs_from(w, 2).replace('O', "0"); }
        if ndig(w) >= 2 && w.contains('O') && !w.replace('O', "").chars().any(|c| c.is_alphabetic()) { return w.replace('O', "0"); }
        w.to_string() }).collect::<Vec<_>>().join(" ")
}
struct Col { x0: f64, x1: f64, y0: f64, y1: f64 }
fn ink_cols(src: &Img, p: &Prop) -> Option<(Vec<Col>, f64)> {
    let k = 1f64.max(4f64.min(40.0 / p.h.max(1.0))); let cr = crop(src, p, 0.3, k, 0.15); let (w, h) = (cr.w, cr.h); let d = &cr.cv.rgba;
    let y: Vec<f64> = (0..w * h).map(|i| 0.299 * d[i * 4] as f64 + 0.587 * d[i * 4 + 1] as f64 + 0.114 * d[i * 4 + 2] as f64).collect();
    let mut edge = Vec::new(); for x in 0..w { edge.push(y[x]); edge.push(y[(h - 1) * w + x]); } edge.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let paper = edge[edge.len() >> 1]; let mut ys = y.clone(); ys.sort_by(|a, b| a.partial_cmp(b).unwrap()); let ink = ys[(0.02 * ys.len() as f64).floor() as usize];
    if (paper - ink).abs() < 40.0 { return None; }
    let thr = (paper + ink) / 2.0; let dark = |v: f64| if paper > ink { v < thr } else { v > thr };
    let mut cl: Vec<[usize; 4]> = Vec::new(); let mut cur = false;
    for x in 0..w { let (mut y0, mut y1) = (-1i64, -1i64); for yy in 0..h { if dark(y[yy * w + x]) { if y0 < 0 { y0 = yy as i64; } y1 = yy as i64; } }
        if y0 >= 0 { if !cur { cl.push([x, x + 1, y0 as usize, y1 as usize]); cur = true; } else { let c = cl.last_mut().unwrap(); c[1] = x + 1; c[2] = c[2].min(y0 as usize); c[3] = c[3].max(y1 as usize); } } else { cur = false; } }
    Some((cl.iter().map(|c| Col { x0: c[0] as f64 / k, x1: c[1] as f64 / k, y0: c[2] as f64 / k, y1: (c[3] + 1) as f64 / k }).collect(), p.h))
}
struct Gl { adv: f64, l: f64, r: f64, w: f64 }
fn glyph(f: &Fuente, ch: &str) -> Gl {
    let q = 1f64.max(200.0 / f.size.max(1.0)); let Some(cara) = f.fam.cara(f.wt) else { return Gl { adv: 0.0, l: 0.0, r: 0.0, w: 0.0 } };
    let adv = cara.ancho(ch, f.size * q, 0.0); let b = cara.trazo(ch, f.size * q, 0.0, 0.0, 0.0).compute_tight_bounds();
    let (l, r) = if b.is_empty() { (0.0, 0.0) } else { (b.left as f64, b.right as f64) };
    Gl { adv: adv / q, l: l / q, r: r / q, w: (r - l) / q }
}
fn dash_fix(t: &str) -> String { let c: Vec<char> = t.chars().collect(); let mut o = c.clone(); let mut i = 1;
    while i + 3 < c.len() + 0 { if c[i] == ' ' && c[i + 1] == '-' && c[i + 2] == ' ' && !c[i - 1].is_whitespace() && !c[i + 3].is_whitespace() { o[i + 1] = '–'; i += 3; } else { i += 1; } } o.into_iter().collect() }
fn find_chars(h: &[char], n: &[char], from: usize) -> Option<usize> { if n.is_empty() || h.len() < n.len() { return None; } (from..=h.len() - n.len()).find(|&i| h[i..i + n.len()] == *n) }
pub struct Arreglo { pub text: String, pub kind: &'static str }
fn ink_fix(src: &Img, p: &Prop, t: &str, f: &Fuente) -> Vec<Arreglo> {
    let mut out = Vec::new();
    let t0 = digit_o(t); if t0 != t { out.push(Arreglo { text: t0, kind: "cifra" }); }
    let i = if RE_DASH.is_match(t) || RE_SYMS.is_match(t) || RE_DIGRUN.is_match(t) { ink_cols(src, p) } else { None };
    let Some((cl, ih)) = i else { return out }; if cl.is_empty() { return out; }
    let sp = f.sp;
    if RE_DASH.is_match(t) {
        let flat: Vec<usize> = (0..cl.len()).filter(|&i| i > 0 && i < cl.len() - 1 && (cl[i].y1 - cl[i].y0) < 0.22 * ih && (cl[i].x1 - cl[i].x0) > 0.15 * ih).collect();
        let nd = t.matches(" - ").count();
        if flat.len() == nd {
            let tall: Vec<&Col> = (0..cl.len()).filter(|i| !flat.contains(i)).map(|i| &cl[i]).collect(); let digs: Vec<char> = t.chars().filter(|c| c.is_ascii_digit()).collect();
            let kq = if tall.len() == digs.len() && digs.len() >= 2 && RE_DIGS.is_match(t) { med(&tall.iter().enumerate().map(|(i, c)| (c.x1 - c.x0) / 0.5f64.max(glyph(f, &digs[i].to_string()).w)).collect::<Vec<_>>()) } else { 1.0 };
            let wh = kq * glyph(f, "-").w; let we = kq * glyph(f, "–").w; let wi = med(&flat.iter().map(|&i| cl[i].x1 - cl[i].x0).collect::<Vec<_>>());
            if (wi - we).abs() < 0.75 * (wi - wh).abs() && we - wh > 0.15 * wh { out.push(Arreglo { text: dash_fix(t), kind: "raya" }); }
        }
    }
    { let ws = p.words.clone().unwrap_or_default(); let pad = 0.3 * p.h; let tc: Vec<char> = t.chars().collect(); let mut pos = 0;
      for w in &ws {
        let tok: Vec<char> = w.t.chars().collect(); let Some(at) = find_chars(&tc, &tok, pos) else { continue }; pos = at + tok.len();
        if !RE_TOK.is_match(&w.t) || ndig(&w.t) < 5 { continue; }
        let mine: Vec<&Col> = cl.iter().filter(|c| c.x0 + c.x1 > 2.0 * (w.a + pad - 0.25 * p.h) && c.x0 + c.x1 < 2.0 * (w.b + pad + 0.25 * p.h)).collect();
        if mine.len() != tok.len() { continue; }
        let dig = |c: char| c.is_ascii_digit(); let dj: Vec<usize> = (0..tok.len()).filter(|&j| dig(tok[j])).collect();
        let kq = med(&dj.iter().map(|&j| (mine[j].x1 - mine[j].x0) / 0.5f64.max(glyph(f, &tok[j].to_string()).w)).collect::<Vec<_>>());
        let inner: Vec<f64> = (1..tok.len()).filter(|&j| dig(tok[j - 1]) && dig(tok[j])).map(|j| mine[j].x0 - mine[j - 1].x1).collect();
        let gin = if inner.len() >= 3 { Some(med(&inner)) } else { None };
        let spw = (if kq > 0.4 && kq < 2.5 { kq } else { 1.0 }) * (glyph(f, " ").adv + sp);
        let gap = |j: usize| { let a = glyph(f, &tok[j - 1].to_string()); let b = glyph(f, &tok[j].to_string()); let par = matches!(tok[j - 1], '(' | ')') || matches!(tok[j], '(' | ')');
            (mine[j].x0 - mine[j - 1].x1, match gin { Some(g) if !par => g, _ => (a.adv - a.r) + sp + b.l }) };
        let dash = |c: char| c == '-' || c == '–'; let mut ins: Vec<usize> = Vec::new();
        let mut j = 1; while j < tok.len() {
            if dash(tok[j]) && j + 1 < tok.len() { let (lg, lg0) = gap(j); let (rg, rg0) = gap(j + 1); let g = lg + rg; let g0 = lg0 + rg0; let g1 = g0 + 2.0 * spw;
                if (g - g1).abs() + 0.25 * spw < (g - g0).abs() { ins.push(j); ins.push(j + 1); } j += 2; continue; }
            let (g, g0) = gap(j); let g1 = g0 + spw; if (g - g1).abs() + 0.25 * spw < (g - g0).abs() { ins.push(j); } j += 1; }
        if !ins.is_empty() { let mut nt = String::new(); for (j, &c) in tok.iter().enumerate() { if ins.contains(&j) { nt.push(' '); } nt.push(c); }
            let s: String = tc[..at].iter().collect::<String>() + &nt + &tc[at + tok.len()..].iter().collect::<String>(); out.push(Arreglo { text: s, kind: "espacio_cifras" }); break; }
      } }
    let end = RE_END.is_match(t); let start = RE_START.is_match(t);
    if (end || start) && cl.len() >= 2 {
        let tc: Vec<char> = t.chars().collect();
        let sym = if end { tc[tc.len() - 1] } else { tc[0] };
        let dig = if end { let s = t.trim_end_matches(is_cur_sym); let s = s.strip_suffix(' ').unwrap_or(s); s.chars().last().unwrap_or('0') } else { let s = &t[sym.len_utf8()..]; s.trim_start_matches(' ').chars().next().unwrap_or('0') };
        let g = if end { cl[cl.len() - 1].x0 - cl[cl.len() - 2].x1 } else { cl[1].x0 - cl[0].x1 };
        let s = glyph(f, &sym.to_string()); let dd = glyph(f, &dig.to_string()); let spw = glyph(f, " ").adv;
        let g0 = if end { (dd.adv - dd.r) + sp + s.l } else { (s.adv - s.r) + sp + dd.l }; let g1 = g0 + spw + sp;
        let has = if end { RE_END_SP.is_match(t) } else { RE_START_SP.is_match(t) }; let want = (g - g1).abs() < (g - g0).abs();
        let clear = ((g - g1).abs() - (g - g0).abs()).abs() > 0.25 * spw;
        if clear && want != has {
            let n = tc.len(); let nt: String = if end { if want { let mut v = tc.clone(); v.insert(n - 1, ' '); v.into_iter().collect() } else { let mut v = tc.clone(); v.remove(n - 2); v.into_iter().collect() } }
                else if want { let mut v = tc.clone(); v.insert(1, ' '); v.into_iter().collect() } else { let mut v = tc.clone(); v.remove(1); v.into_iter().collect() };
            out.push(Arreglo { text: nt, kind: "espacio" });
        }
    }
    out
}
/// docVariantPass: cada duda que decide la tinta, con la letra medida otra vez con el texto nuevo.
fn variant_pass(src: &Img, rows: &mut [Fila], d: &mut DocLog, todas: &[Fam]) {
    let sg = d.sigma_px;
    for ri in 0..rows.len() {
        if rows[ri].f.is_none() { continue; }
        let from = rows[ri].text.clone(); let mut why: Vec<&'static str> = Vec::new(); let mut t = from.clone(); let mut f = rows[ri].f.clone().unwrap(); let mut logged = false;
        for _ in 0..4 {
            let fx = ink_fix(src, &rows[ri].p, &t, &f); let Some(a) = fx.into_iter().next() else { break }; if a.text == t { break; }
            why.push(a.kind); t = a.text; logged = true;
            if rows[ri].fs.is_some() || a.kind == "cifra" { continue; }
            let mut set = vec![f.fam.nombre.clone()];
            for (qi, q) in rows.iter().enumerate() { if qi == ri { continue; } if let Some(qf) = &q.f { if !DOC_SCRIPT.is_match(&qf.fam.nombre) && (qf.size / rows[ri].f.as_ref().unwrap().size - 1.0).abs() < 0.1 && !set.contains(&qf.fam.nombre) { set.push(qf.fam.nombre.clone()); } } }
            let fl: Vec<Fam> = todas.iter().filter(|x| set.contains(&x.f.nombre)).cloned().collect();
            let f2 = if fl.is_empty() { None } else { fit(src, &rows[ri].p, &t, &OpcFit { verify: Some(false), fams: Some(&fl), nfam: Some(fl.len()), sigma_px: sg, ..Default::default() }, todas) };
            match f2 { Some(mut x) if x.sc >= f.sc - 0.02 => { x.text = t.clone(); x.cand = f.cand.clone(); f = x; } _ => { f.text = t.clone(); } }
        }
        if !logged { continue; }
        d.var_log.push(format!("{} → {} ({})", from, t, why.join(",")));
        if t != from { let r = &mut rows[ri]; r.read_text = Some(r.read_text.clone().unwrap_or(from)); r.text = t.clone(); f.text = t; r.f = Some(f); r.variant = Some(why.join(",")); }
    }
}
/// docFit: la fuente de cada línea del documento.
/// Lo nativo de una línea ya medida: la fuente decidida con su dibujo afinado (criba de todo el catálogo), el color
/// dentro de sus letras, la primera letra y las letras que se confunden.
pub fn afinar_fila(src: &Img, r: &mut Fila, todas: &[Fam]) { let _ = afinar_fila_err(src, r, todas); }
/// Tiempos de cada paso de afinar_fila_err, sumados (RECREAR_DEPURA_TIEMPOS): elegir, segunda lectura, color, primera
/// letra, confusiones; en microsegundos.
pub static T_AFINAR: [std::sync::atomic::AtomicU64; 5] = [const { std::sync::atomic::AtomicU64::new(0) }; 5];
fn medir<R>(k: usize, f: impl FnOnce() -> R) -> R {
    if !DEPURA_TIEMPOS.load(std::sync::atomic::Ordering::Relaxed) { return f(); }
    let t = std::time::Instant::now(); let r = f(); T_AFINAR[k].fetch_add(t.elapsed().as_micros() as u64, std::sync::atomic::Ordering::Relaxed); r
}
pub static DEPURA_TIEMPOS: LazyLock<std::sync::atomic::AtomicBool> = LazyLock::new(|| std::sync::atomic::AtomicBool::new(std::env::var_os("RECREAR_DEPURA_TIEMPOS").is_some()));
fn tiempo(paso: &str, t: &mut std::time::Instant) { if DEPURA_TIEMPOS.load(std::sync::atomic::Ordering::Relaxed) { eprintln!("  tiempo {paso}: {} ms", t.elapsed().as_millis()); } *t = std::time::Instant::now(); }
/// afinar_fila, y la diferencia que queda con la fuente elegida (para comparar con otra después).
pub fn afinar_fila_err(src: &Img, r: &mut Fila, todas: &[Fam]) -> Option<f64> {
    let caja = [r.p.cx, r.p.cy, r.p.w, r.p.h, r.p.ang]; let mut err = None;
    if let Some(f) = r.f.as_mut() {
        if let Some((fam, wt, it, a)) = medir(0, || crate::afinar::elegir_en(src, f, todas, Some(caja))) { err = Some(a.err); if a.ganancia > 0.0 || !std::sync::Arc::ptr_eq(&fam, &f.fam) || wt != f.wt || it != f.it { f.fam = fam; f.wt = wt; f.it = it; f.x = a.x; f.y = a.y; f.size = a.size; f.sp = a.sp; f.ang = a.ang; f.ws = a.ws; } }
        // la segunda lectura (lector neuronal): si lee otra cosa, decide el dibujo
        if let Some(e) = medir(1, || crate::afinar::otra_lectura(src, f, todas, caja)) { err = Some(e); r.text = f.text.clone(); }
        // guiones con su largo (con el equivocado, lo que sigue se corre y gana otra fuente): con ellos, otra vez la fuente
        if let Some(t) = crate::afinar::guiones(src, f) {
            let mut g = f.clone(); g.text = t;
            if let Some((fam, wt, it, a)) = crate::afinar::elegir_en(src, &g, todas, Some(caja)) {
                g.fam = fam; g.wt = wt; g.it = it; g.x = a.x; g.y = a.y; g.size = a.size; g.sp = a.sp; g.ang = a.ang; g.ws = a.ws; err = Some(a.err);
            }
            *f = g; r.text = f.text.clone();
        }
        // espacios de más entre dos partes de la línea: con ellos, otra vez la fuente (con un solo espacio no encajaba ninguna)
        if let Some(t) = crate::afinar::espacios_dobles(src, f) {
            let mut g = f.clone(); g.text = t;
            if let Some((fam, wt, it, a)) = crate::afinar::elegir_en(src, &g, todas, Some(caja)) {
                g.fam = fam; g.wt = wt; g.it = it; g.x = a.x; g.y = a.y; g.size = a.size; g.sp = a.sp; g.ang = a.ang; g.ws = a.ws; err = Some(a.err);
            }
            *f = g; r.text = f.text.clone();
        }
        if let Some(c) = f.cara() { if let Some(col) = medir(2, || crate::afinar::color_texto(src, &c, f)) {
            // nativo: con el color de la lectura más oscuro (o más claro) que el de verdad, la tinta parece más fina (o más
            // gruesa) y gana otro grosor (un 400 leído 300); si el color medido cambia de verdad, otra vez la fuente con él.
            // RECREAR_SIN_RECOLOR lo quita.
            let lejos = { let (a, b) = (crate::afinar::rgb(&f.fill), crate::afinar::rgb(&col)); ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt() > 24.0 };
            f.fill = col;
            if lejos && std::env::var_os("RECREAR_SIN_RECOLOR").is_none() {
                if let Some((fam, wt, it, a)) = crate::afinar::elegir_en(src, f, todas, Some(caja)) { f.fam = fam; f.wt = wt; f.it = it; f.x = a.x; f.y = a.y; f.size = a.size; f.sp = a.sp; f.ang = a.ang; f.ws = a.ws; err = Some(a.err); }
            }
        } }
        if let Some(t) = medir(3, || crate::afinar::primera_letra(src, f)) { f.text = t.clone(); r.text = t; }
        // nativo: la diferencia que queda (si no se midió, la de la línea tal cual), y por píxel de línea (ancho × cuerpo):
        // con una fuente mal elegida la línea dibuja mal y las correcciones letra a letra no son de fiar («–El» → «-e1»),
        // así que solo se hacen si la línea dibuja bien (RECREAR_CONFUSIONES_TOPE, 0,03; en el BOE las buenas dan 0,005)
        if err.is_none() { err = crate::afinar::error_tal_cual(src, f); }
        let tope: f64 = std::env::var("RECREAR_CONFUSIONES_TOPE").ok().and_then(|v| v.parse().ok()).unwrap_or(0.03);
        let dens = f.cara().map(|c| c.ancho(&f.text, f.size, f.sp)).filter(|w| *w > 0.0).and_then(|w| err.map(|e| e / (w * f.size.max(1.0))));
        let bien = std::env::var_os("RECREAR_CONFUSIONES_LINEA").is_some() || dens.map_or(true, |d| d <= tope);
        if std::env::var_os("RECREAR_SIN_CONFUSIONES").is_none() && bien { if let Some(t) = medir(4, || crate::afinar::confusiones(src, f)) {
            // un cambio que mueve lo que sigue (guion, espacio, signo) cambia el dibujo de toda la línea: otra vez la fuente
            let antes: Vec<char> = f.text.chars().collect(); let nuevo: Vec<char> = t.chars().collect();
            let mueve = antes.len() != nuevo.len() || antes.iter().zip(nuevo.iter()).any(|(a, b)| a != b && "-–— ×x".contains(*a));
            f.text = t.clone(); r.text = t;
            if mueve { if let Some((fam, wt, it, a)) = crate::afinar::elegir_en(src, f, todas, Some(caja)) { f.fam = fam; f.wt = wt; f.it = it; f.x = a.x; f.y = a.y; f.size = a.size; f.sp = a.sp; f.ang = a.ang; f.ws = a.ws; err = Some(a.err); } }
        } }
    }
    err
}
/// nativo: afinar cada línea de un documento. En uno largo (12 líneas o más) la criba de todo el catálogo se hace solo en
/// unas líneas representativas (las más largas de cada cuerpo, grosor y estilo, hasta 8 y al menos 4); las demás criban
/// entre las familias que salieron en ellas, la suya y sus candidatas. Si una línea así dibuja claramente peor que las
/// representativas (un 60 % más de diferencia por píxel de línea que su mediana), se repite con todo el catálogo: una
/// línea con otra fuente (un título, una firma) la encuentra. En una página del BOE la criba era dos tercios del tiempo.
/// RECREAR_SIN_CRIBA_DOC criba todas las líneas con todo el catálogo.
fn afinar_documento(src: &Img, rows: &mut [Fila], todas: &[Fam]) -> Vec<Option<f64>> {
    use rayon::prelude::*;
    let con_f: Vec<usize> = (0..rows.len()).filter(|&i| rows[i].f.is_some()).collect();
    if con_f.len() < 12 || std::env::var_os("RECREAR_SIN_CRIBA_DOC").is_some() { return rows.par_iter_mut().map(|r| afinar_fila_err(src, r, todas)).collect(); }
    let letras = |r: &Fila| r.text.chars().filter(|c| c.is_alphanumeric()).count();
    let mut orden = con_f.clone(); orden.sort_by(|&a, &b| letras(&rows[b]).cmp(&letras(&rows[a])).then(a.cmp(&b)));
    let mut reps: Vec<usize> = vec![]; let mut claves: std::collections::HashSet<(i64, u16, bool)> = Default::default();
    for &i in &orden { let f = rows[i].f.as_ref().unwrap(); if letras(&rows[i]) < 4 { break; }
        if claves.insert(((f.size.max(1.0).ln() / 0.12).round() as i64, f.wt, f.it)) { reps.push(i); } if reps.len() >= 8 { break; } }
    for &i in &orden { if reps.len() >= 4 { break; } if !reps.contains(&i) { reps.push(i); } }
    let mut errs: Vec<Option<f64>> = vec![None; rows.len()];
    // la diferencia por píxel de línea (ancho por cuerpo), para comparar líneas de distinto largo
    let densidad = |r: &Fila, e: Option<f64>| -> Option<f64> { let f = r.f.as_ref()?; let w = f.cara()?.ancho(&f.text, f.size, f.sp); let e = e?; (w > 0.0 && f.size > 0.0).then(|| e / (w * f.size)) };
    let hechas: Vec<(usize, Fila, Option<f64>)> = reps.par_iter().map(|&i| { let mut r = rows[i].clone(); let e = afinar_fila_err(src, &mut r, todas); (i, r, e) }).collect();
    let mut fams: std::collections::HashSet<String> = Default::default(); let mut dens: Vec<f64> = vec![];
    for (i, r, e) in hechas { if let Some(f) = &r.f { fams.insert(f.fam.nombre.clone()); } if let Some(d) = densidad(&r, e) { dens.push(d); } errs[i] = e; rows[i] = r; }
    let tope = 1.6 * med(&dens);
    if DEPURA_TIEMPOS.load(std::sync::atomic::Ordering::Relaxed) { eprintln!("  criba de documento: {} representativas, familias {:?}, densidad mediana {:.4}", reps.len(), fams, med(&dens)); }
    let vueltas = std::sync::atomic::AtomicUsize::new(0);
    let resto: Vec<usize> = con_f.iter().copied().filter(|i| !reps.contains(i)).collect();
    let hechas: Vec<(usize, Fila, Option<f64>)> = resto.par_iter().map(|&i| {
        let r0 = rows[i].clone();
        let mut mias = fams.clone();
        if let Some(f) = &r0.f { mias.insert(f.fam.nombre.clone()); for c in f.cand.iter().take(3) { mias.insert(c.0.clone()); } }
        let sub: Vec<Fam> = todas.iter().filter(|f| mias.contains(&f.f.nombre)).cloned().collect();
        let mut r = r0.clone(); let e = afinar_fila_err(src, &mut r, &sub);
        if dens.is_empty() || densidad(&r, e).map_or(true, |d| d > tope) { vueltas.fetch_add(1, std::sync::atomic::Ordering::Relaxed); let mut r2 = r0; let e2 = afinar_fila_err(src, &mut r2, todas); return (i, r2, e2); }
        (i, r, e)
    }).collect();
    if DEPURA_TIEMPOS.load(std::sync::atomic::Ordering::Relaxed) { eprintln!("  criba de documento: {} de {} líneas repetidas con todo el catálogo", vueltas.load(std::sync::atomic::Ordering::Relaxed), resto.len()); }
    for (i, r, e) in hechas { errs[i] = e; rows[i] = r; }
    errs
}
/// nativo: un documento usa pocas familias. Las que llevan al menos el 15 % de las letras (hasta tres) son las del
/// documento; una línea con otra familia pasa a la mejor de las del documento si dibuja casi igual (hasta un 3 % peor).
/// En letra pequeña la criba de cada línea sola falla más (una Sacramento en un «€120,00»); una familia que gana
/// claramente se queda (un título con otra fuente). RECREAR_SIN_ARMONIA lo quita.
/// Familias de documento habituales (las del catálogo o las instaladas que las igualan): para las líneas que no dicen de
/// qué fuente son.
const COMUNES: [&str; 26] = ["Arimo", "Liberation Sans", "Arial", "Helvetica", "Roboto", "Open Sans", "Noto Sans", "Lato", "Carlito", "Calibri",
    "DejaVu Sans", "Verdana", "Tahoma", "Segoe UI", "Tinos", "Liberation Serif", "Times New Roman", "Cousine", "Liberation Mono", "Courier New",
    "Source Sans 3", "Montserrat", "Inter", "Caladea", "Cambria", "Georgia"];

/// nativo: las líneas sin letras (cifras y signos: «00-9», «123.456», «12/03/2026», «1.234,56 €») no dicen de qué fuente
/// son: con dos o tres formas de cifra, decenas de familias encajan igual y cada línea elegía la suya (en un plano con
/// 42 coordenadas en Arimo salían Martian Mono, Raleway, Lobster Two, Indie Flower…). Eligen juntas una sola familia: la
/// que, entre las de documento habituales y las de las líneas con letras del mismo documento, dibuja mejor a la vez las
/// más grandes (hasta 6); cada línea sin letras pasa a ella si no dibuja claramente peor (hasta un 40 % más de
/// diferencia que con la suya). RECREAR_SIN_CORTO lo quita.
fn fuente_de_lo_corto(src: &Img, rows: &mut [Fila], todas: &[Fam], errs: &[Option<f64>]) {
    use rayon::prelude::*;
    if std::env::var_os("RECREAR_SIN_CORTO").is_some() { return; }
    let dep = std::env::var_os("RECREAR_DEPURA_CORTO").is_some();
    let letras = |t: &str| t.chars().filter(|c| c.is_alphabetic()).count();
    let corta = |t: &str| letras(t) <= 1 && t.chars().filter(|c| c.is_ascii_digit()).count() >= 2;
    let cortas: Vec<usize> = (0..rows.len()).filter(|&i| rows[i].f.as_ref().map_or(false, |f| corta(&f.text))).collect();
    if cortas.is_empty() { return; }
    let mut nombres: Vec<String> = COMUNES.iter().filter(|n| todas.iter().any(|f| f.f.nombre == **n)).map(|s| s.to_string()).collect();
    for r in rows.iter() { if let Some(f) = &r.f { if letras(&f.text) >= 8 && !nombres.contains(&f.fam.nombre) { nombres.push(f.fam.nombre.clone()); } } }
    let cand: Vec<Fam> = todas.iter().filter(|f| nombres.contains(&f.f.nombre)).cloned().collect();
    if cand.is_empty() { return; }
    // el alto de la tinta de cada una (sus cifras): de ahí su cuerpo con cada cara, sin dejarlo libre al afinar (con cifras
    // pequeñas y JPEG el afinado se iba a 21-24 px y trazos finos donde había 18 px normales)
    let altos: std::collections::HashMap<usize, f64> = cortas.iter().filter_map(|&i| alto_letra(src, &rows[i].p).map(|h| (i, h))).collect();
    // el alto fino (en fracciones de píxel, medido igual en la tinta y en lo dibujado): alto_letra se pasa 1-2 px (cuenta
    // la coma, la barra de una fecha y las filas suavizadas) y el cuerpo salía un 10-20 % grande; el afinado, que solo deja
    // mover el cuerpo un 4 %, daba None con casi todas las familias (penalización 3,0 para todas: votación al azar).
    // Ahora el cuerpo sale de comparar el alto de la tinta con el del texto entero dibujado, y el afinado lo deja dentro
    // de ±4 % en vez de descartar la familia. RECREAR_CORTO_ALTO=viejo vuelve a lo de antes
    let alto_viejo = std::env::var("RECREAR_CORTO_ALTO").map_or(false, |v| v == "viejo");
    let finos: std::collections::HashMap<usize, f64> = if alto_viejo { Default::default() } else { cortas.iter().filter(|i| altos.contains_key(i)).filter_map(|&i| alto_tinta_frac(src, &rows[i].p).map(|h| (i, h))).collect() };
    let lim_corto: f64 = std::env::var("RECREAR_CORTO_LIM").ok().and_then(|v| v.parse().ok()).unwrap_or(0.04);
    // el dibujo ajustado a los píxeles (hinting) para comparar familias en cifras pequeñas: el original suele venir así
    // (capturas, PDF rasterizados, Windows: troncos de 2 px justos) y lo dibujado sin ajustar se parece más, a veces, al
    // de otra familia (Tinos ganaba a Arimo en un plano en Arial). Solo en la comparación (la votación), con el cuerpo en
    // pasos de 0,25 px dentro del margen y el origen continuo; la página y lo exportado se dibujan sin ajustar.
    // Apagado por defecto: en entrenamiento empata en la votación por página (74,5 % con y sin) y resta en la pista JPEG
    // (familia 71,2 → 67,8 %); en la reserva también resta (limpia 67,6 → 64,1 %, digital 68,7 → 61,2 %).
    // RECREAR_CORTO_HINTING=1 lo enciende para seguir midiéndolo.
    let con_hint = std::env::var("RECREAR_CORTO_HINTING").map_or(false, |v| v == "1");
    let ajusta_x = |i: usize, fm: &crate::fuentes::Familia, w: u16, comparar: bool| -> Option<crate::afinar::Afinado> {
        let f = rows[i].f.as_ref()?; let cara = fm.cara_estilo(w, false)?; let h = *altos.get(&i)?;
        let r0 = { let b = cara.trazo("0", 100.0, 0.0, 0.0, 0.0).compute_tight_bounds(); b.height() as f64 / 100.0 }; if r0 < 0.3 { return None; }
        let mut size = h / r0;
        let fino = if alto_viejo { None } else { finos.get(&i).copied() };
        if let Some(hf) = fino {
            // dos vueltas: dibujar a ese cuerpo, medir igual y escalar
            size = hf / r0;
            for _ in 0..2 { let hd = alto_dibujado(&cara, &f.text, size)?; size *= hf / hd; }
        }
        let n = f.text.chars().count(); let ns = f.text.trim().chars().filter(|c| *c == ' ').count();
        let c0 = f.cara()?; let ancho = c0.ancho(&f.text, f.size, 0.0) + f.sp * n.saturating_sub(1) as f64 + f.ws * ns as f64;
        let sp = if n > 1 { (ancho - cara.ancho(&f.text, size, 0.0) - f.ws * ns as f64) / (n - 1) as f64 } else { 0.0 };
        if fino.is_none() { return crate::afinar::linea_lim(src, &cara, &f.text, size, sp, f.ws, f.x, f.y, f.ang, &f.fill, &f.bg, 0.25, 0.04, 300); }
        let opc = crate::afinar::Opc { sujetar: true, ..Default::default() };
        let a = crate::afinar::linea_opc(src, &cara, &f.text, size, sp, f.ws, f.x, f.y, f.ang, &f.fill, &f.bg, 0.25, lim_corto, 300, &opc)?;
        let tam = fino.unwrap_or(0.0) / 0.72;
        if !comparar || !con_hint || !(9.0..=20.0).contains(&tam) { return Some(a); }
        let (lo, hi) = ((size * (1.0 - lim_corto)).max(a.size - 0.75), (size * (1.0 + lim_corto)).min(a.size + 0.75));
        let wl = cara.ancho(&f.text, a.size, 0.0) + a.sp * n.saturating_sub(1) as f64 + a.ws * ns as f64;
        let tr = |s: f64, sp: f64, ws: f64| cara.trazo_hint(&f.text, s, sp, ws, 0.0, 0.0);
        let mut mejor: Option<crate::afinar::Afinado> = None;
        for k in (lo * 4.0).ceil() as i64..=(hi * 4.0).floor() as i64 {
            let p = k as f64 / 4.0;
            let spp = if n > 1 { (wl - cara.ancho(&f.text, p, 0.0) - a.ws * ns as f64) / (n - 1) as f64 } else { 0.0 };
            let o = crate::afinar::Opc { sujetar: true, solo_xy: true, trazo: Some(&tr) };
            if let Some(b) = crate::afinar::linea_opc(src, &cara, &f.text, p, spp, a.ws, a.x, a.y, a.ang, &f.fill, &f.bg, 0.25, lim_corto, 150, &o) {
                if mejor.as_ref().map_or(true, |m| b.err < m.err) { mejor = Some(b); }
            }
        }
        Some(mejor.unwrap_or(a))
    };
    let ajusta = |i: usize, fm: &crate::fuentes::Familia, w: u16| ajusta_x(i, fm, w, true);
    let cerca = |fm: &crate::fuentes::Familia, w: i32| fm.pesos.iter().copied().min_by_key(|x| (*x as i32 - w).abs());
    // la votación: las más grandes (hasta 10), cada familia en su grosor normal; cuenta lo que dibuja peor que la mejor
    let mut muestra: Vec<usize> = cortas.iter().copied().filter(|i| altos.contains_key(i)).collect();
    muestra.sort_by(|&a, &b| altos[&b].partial_cmp(&altos[&a]).unwrap()); muestra.truncate(10);
    if muestra.is_empty() { return; }
    // la diferencia relativa (partida por lo que pesan la tinta y lo dibujado): con la diferencia a secas una familia de
    // trazo fino fallaba menos píxeles que la buena (Courier New ganaba a Arial en Windows; Tinos a Arimo).
    // RECREAR_CORTO_ABSOLUTO vuelve a la diferencia a secas
    // (en medida: la de siempre hasta que la batería de cifras diga cuál vale más; RECREAR_CORTO_MEDIDA=rel o borrosa)
    let modo = std::env::var("RECREAR_CORTO_MEDIDA").unwrap_or_default();
    let medida = |a: &crate::afinar::Afinado| match modo.as_str() { "rel" => a.rel, "borrosa" => a.borr, _ => a.err };
    // RECREAR_CORTO_VOLCADO=archivo: las tres medidas de cada familia en su grosor normal y en negrita, por línea de la
    // muestra (para medir la votación aparte con la batería de cifras)
    if let Some(v) = std::env::var_os("RECREAR_CORTO_VOLCADO") {
        let filas: Vec<serde_json::Value> = muestra.par_iter().map(|&i| {
            let una = |w: i32| -> Vec<serde_json::Value> { cand.iter().map(|fam| match cerca(&fam.f, w).and_then(|wt| ajusta(i, &fam.f, wt).map(|a| (wt, a))) {
                Some((wt, a)) => serde_json::json!([wt, a.err, a.rel, a.borr, a.size]), None => serde_json::Value::Null }).collect() };
            serde_json::json!({"texto": rows[i].f.as_ref().map(|f| f.text.clone()), "alto": altos.get(&i), "normal": una(400), "negrita": una(700)}) }).collect();
        let l = serde_json::json!({"w": src.w, "h": src.h, "cortas": cortas.iter().filter_map(|&i| rows[i].f.as_ref().map(|f| f.text.clone())).collect::<Vec<_>>(),
            "cand": cand.iter().map(|f| f.f.nombre.clone()).collect::<Vec<_>>(), "lineas": filas,
            "letras": rows.iter().filter_map(|r| r.f.as_ref()).filter(|f| letras(&f.text) >= 8).map(|f| (f.fam.nombre.clone(), letras(&f.text))).collect::<Vec<_>>()});
        use std::io::Write; if let Ok(mut fh) = std::fs::OpenOptions::new().create(true).append(true).open(&v) { let _ = writeln!(fh, "{l}"); }
    }
    let tabla: Vec<Vec<Option<f64>>> = muestra.par_iter().map(|&i| cand.iter().map(|fam| cerca(&fam.f, 400).and_then(|w| ajusta(i, &fam.f, w)).map(|a| medida(&a))).collect()).collect();
    let nota_de = |tabla: &Vec<Vec<Option<f64>>>, k: usize| -> Option<f64> {
        let mut s = 0.0; let mut n = 0; for fila in tabla { let mejor = fila.iter().flatten().cloned().fold(f64::MAX, f64::min); if mejor == f64::MAX { continue; }
            s += fila[k].map_or(3.0, |e| e / mejor.max(1e-9)); n += 1; }
        (n > 0).then(|| s / n as f64) };
    // lo más probable cuando la medida no decide: con cifras de 18 px el original suele estar ajustado a los píxeles (el
    // hinting de Windows) y lo que dibujamos no, y las notas de las familias quedan muy juntas (1,8 a 2,1 en un plano en
    // Arimo, donde ganaba Tinos). En planos, formularios y documentos de oficina lo más frecuente es Arial y sus iguales;
    // luego Calibri y Times. Solo pesa si la medida no distingue: una serifa de verdad sigue ganando por mucho
    // y antes que nada, la familia de las líneas con letras del mismo documento: sus cifras suelen ir en la misma fuente
    let mut del_doc: Vec<(String, usize)> = vec![];
    for r in rows.iter() { if let Some(f) = &r.f { let n = letras(&f.text); if n >= 8 { match del_doc.iter_mut().find(|q| q.0 == f.fam.nombre) { Some(q) => q.1 += n, None => del_doc.push((f.fam.nombre.clone(), n)) } } } }
    del_doc.sort_by(|a, b| b.1.cmp(&a.1));
    let principal = del_doc.first().map(|q| q.0.clone());
    let previa = |n: &str| if principal.as_deref() == Some(n) { 0.7 } else { match n { "Arimo" | "Liberation Sans" | "Arial" | "Helvetica" => 0.8, "Carlito" | "Calibri" | "Tinos" | "Liberation Serif" | "Times New Roman" | "Segoe UI" => 0.9, _ => 1.0 } };
    let mut nota: Vec<(f64, usize)> = (0..cand.len()).filter_map(|k| nota_de(&tabla, k).map(|n| (n * previa(&cand[k].f.nombre), k))).collect();
    nota.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    let Some(&(n0, k0)) = nota.first() else { return };
    let gana = &cand[k0];
    // el grosor: normal o negrita, el que dibuja mejor las de la muestra (a igualdad, el normal)
    let (wn, wb) = (cerca(&gana.f, 400).unwrap_or(400), cerca(&gana.f, 700).unwrap_or(700));
    let suma = |w: u16| -> f64 { muestra.iter().map(|&i| ajusta(i, &gana.f, w).map_or(1e9, |a| medida(&a))).sum() };
    let w = if wb != wn && suma(wb) < 0.95 * suma(wn) { wb } else { wn };
    if dep { eprintln!("  lo corto: {} líneas sin letras; familia de todas {} {w} ({:.3}); siguientes {:?}", cortas.len(), gana.f.nombre, n0, nota.iter().skip(1).take(8).map(|(n, k)| (cand[*k].f.nombre.clone(), (n * 1000.0).round() / 1000.0)).collect::<Vec<_>>()); }
    let cambios: Vec<(usize, Option<crate::afinar::Afinado>)> = cortas.par_iter().map(|&i| {
        let f = rows[i].f.as_ref().unwrap();
        let e0 = errs.get(i).copied().flatten().or_else(|| crate::afinar::error_tal_cual(src, f)).unwrap_or(f64::MAX);
        // en unas cifras la diferencia entre familias es sobre todo ruido: la común gana salvo que dibuje mucho peor
        let x = ajusta_x(i, &gana.f, w, false).filter(|a| a.err <= 3.0 * e0);
        if dep { eprintln!("  lo corto «{}» {} {} {:.1}px e0 {e0:.1} → {}", f.text, f.fam.nombre, f.wt, f.size, x.as_ref().map_or("se queda".into(), |a| format!("{} {w} {:.1}px err {:.1}", gana.f.nombre, a.size, a.err))); }
        (i, x) }).collect();
    for (i, x) in cambios { let Some(a) = x else { continue }; let Some(f) = rows[i].f.as_mut() else { continue };
        f.fam = gana.f.clone(); f.wt = w; f.it = false; f.esc = 1.0; f.x = a.x; f.y = a.y; f.size = a.size; f.sp = a.sp; f.ang = a.ang; f.ws = a.ws;
        if let Some(c) = f.cara() { if let Some(col) = crate::afinar::color_texto(src, &c, f) { f.fill = col; } } }
}

pub fn armonizar_nativo(src: &Img, rows: &mut [Fila], todas: &[Fam], errs: &[Option<f64>]) {
    use rayon::prelude::*;
    let mut peso: std::collections::HashMap<String, f64> = Default::default(); let mut total = 0.0;
    for r in rows.iter() { if let Some(f) = &r.f { let n = f.text.chars().filter(|c| c.is_alphanumeric()).count() as f64; *peso.entry(f.fam.nombre.clone()).or_default() += n; total += n; } }
    if total < 20.0 { return; }
    let mut orden: Vec<(String, f64)> = peso.into_iter().collect(); orden.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap().then(a.0.cmp(&b.0)));
    // nativo: en una página degradada (escaneo, foto, JPEG: las líneas dibujan peor, la diferencia por píxel de línea
    // mediana pasa de 0,02; en el BOE limpio es 0,004) las diferencias entre familias parecidas son ruido y la criba de
    // cada línea se reparte entre muchas (Exo, Raleway, Jost… en una página en Arimo): el documento manda más. Familias
    // del documento, solo las que llevan un 25 % de las letras, y una línea pasa a una de ellas si dibuja hasta un 12 % peor
    // (en vez del 15 % y el 3 %). RECREAR_SIN_ARMONIA_FUERTE lo quita.
    let dens: Vec<f64> = rows.iter().zip(errs.iter()).filter_map(|(r, e)| { let f = r.f.as_ref()?; let w = f.cara()?.ancho(&f.text, f.size, f.sp); let e = (*e)?; (w > 0.0).then(|| e / (w * f.size.max(1.0))) }).collect();
    let degradada = med(&dens) > 0.02 && std::env::var_os("RECREAR_SIN_ARMONIA_FUERTE").is_none();
    let (minimo, margen) = if degradada { (0.25, 1.12) } else { (0.15, 1.03) };
    let dom: Vec<String> = orden.iter().take(3).filter(|(_, w)| *w >= minimo * total).map(|(n, _)| n.clone()).collect();
    if std::env::var_os("RECREAR_DEPURA_ARMONIA").is_some() { eprintln!("  armonía: familias del documento {dom:?} de {orden:?} (degradada {degradada}, densidad mediana {:.4})", med(&dens)); }
    if dom.is_empty() { return; }
    let sub: Vec<Fam> = todas.iter().filter(|f| dom.contains(&f.f.nombre)).cloned().collect();
    if sub.is_empty() { return; }
    rows.par_iter_mut().zip(errs.par_iter()).for_each(|(r, e)| {
        let Some(f) = r.f.as_mut() else { return };
        // la diferencia de la línea; si el afinado no la dio (no encontró cara mejor), la de la línea tal cual
        let dep = std::env::var_os("RECREAR_DEPURA_ARMONIA").is_some();
        let e0 = match e { Some(v) => *v, None => match crate::afinar::error_tal_cual(src, f) { Some(v) => v, None => { if dep { eprintln!("  armonía «{}»: sin diferencia que medir", f.text); } return } } };
        let e0 = &e0;
        if dom.contains(&f.fam.nombre) { return; }
        let caja = [r.p.cx, r.p.cy, r.p.w, r.p.h, r.p.ang];
        if let Some((fam, wt, it, a)) = crate::afinar::elegir_en(src, f, &sub, Some(caja)) {
            if dep { eprintln!("  armonía «{}» {} e0 {e0:.1}: con las del documento {} {} {} err {:.1}", f.text, f.fam.nombre, fam.nombre, wt, it, a.err); }
            // elegir_en prueba siempre también la cara que ya tenía la línea: solo vale si la elegida es del documento (si
            // no, la línea «cambiaba» a su propia familia y no se probaba la escala: el ministerio en Barlow Condensed)
            if dom.contains(&fam.nombre) && a.err <= margen * e0 {
                f.fam = fam; f.wt = wt; f.it = it; f.x = a.x; f.y = a.y; f.size = a.size; f.sp = a.sp; f.ang = a.ang; f.ws = a.ws;
                if let Some(c) = f.cara() { if let Some(col) = crate::afinar::color_texto(src, &c, f) { f.fill = col; } }
                return;
            }
        }
        // nativo: una familia del documento estrechada o ensanchada (el BOE pone el ministerio en Arimo al 62,5 % y la
        // criba, que no escala, elige una condensada): gana si dibuja claramente mejor (un 10 % menos de diferencia).
        // RECREAR_SIN_ESCALA_H lo quita.
        if std::env::var_os("RECREAR_SIN_ESCALA_H").is_none() && f.text.chars().filter(|c| c.is_alphanumeric()).count() >= 4 {
            let pe = crate::afinar::probar_escala(src, f, &sub);
            if std::env::var_os("RECREAR_DEPURA_ARMONIA").is_some() { eprintln!("  armonía «{}» {} e0 {e0:.1}: escala {:?}", f.text, f.fam.nombre, pe.as_ref().map(|p| (p.0.nombre.clone(), p.1, p.3, p.4.err))); }
            if let Some((fam, wt, it, k, a)) = pe {
                if a.err <= 0.9 * e0 {
                    f.fam = fam; f.wt = wt; f.it = it; f.esc = k; f.x = a.x; f.y = a.y; f.size = a.size; f.sp = a.sp; f.ang = a.ang; f.ws = a.ws;
                    if let Some(c) = f.cara() { if let Some(col) = crate::afinar::color_texto(src, &c, f) { f.fill = col; } }
                }
            }
        }
    });
}
/// nativo: una línea con palabras de otro estilo (afinar::tramos_estilo: «Primera. Objeto.», «ad personam») se parte
/// en una línea por tramo, cada una con su cara, en su sitio y reajustada: así cada tramo se edita con su estilo.
fn partir_estilos(src: &Img, rows: &mut Vec<Fila>) {
    use rayon::prelude::*;
    let partes: Vec<Option<Vec<Fila>>> = rows.par_iter().map(|r| {
        let f = r.f.as_ref()?;
        let tramos = crate::afinar::tramos_estilo(src, f)?;
        let cara = f.cara()?;
        let chars: Vec<char> = f.text.chars().collect();
        let (c, s) = (f.ang.cos(), f.ang.sin());
        // el centro de la caja leída, en el marco de la línea (desde su origen)
        let (uc0, vc0) = ((r.p.cx - f.x) * c + (r.p.cy - f.y) * s, -(r.p.cx - f.x) * s + (r.p.cy - f.y) * c); let _ = uc0;
        let mut out = vec![];
        for (a, b, wt, it) in tramos {
            let texto: String = chars[a..b].iter().collect();
            let (_, xa, xb) = cara.trazo_sin_tramo(&f.text, f.size, f.sp, f.ws, a, b)?;
            let cara_t = f.fam.cara_estilo(wt, it)?.escalada(f.esc);
            let mut g = f.clone(); g.text = texto.clone(); g.wt = wt; g.it = it; g.x = f.x + c * xa; g.y = f.y + s * xa;
            if let Some(af) = crate::afinar::linea(src, &cara_t, &g.text, g.size, g.sp, g.ws, g.x, g.y, g.ang, &g.fill, &g.bg) { g.x = af.x; g.y = af.y; g.size = af.size; g.sp = af.sp; g.ang = af.ang; g.ws = af.ws; }
            let uc = (xa + xb) / 2.0;
            let p = Prop { text: texto.clone(), cx: f.x + c * uc - s * vc0, cy: f.y + s * uc + c * vc0, w: (xb - xa).max(1.0), words: None, gaps: vec![], narrow: vec![], alt: None, ..r.p.clone() };
            out.push(Fila { p, i: r.i, f: Some(g), fs: None, text: texto, read_text: None, variant: None, kept_read: None });
        }
        Some(out)
    }).collect();
    for (k, parte) in partes.into_iter().enumerate().rev() { if let Some(v) = parte { rows.splice(k..k + 1, v); } }
}
pub fn doc_fit(src: &Img, rows: &mut Vec<Fila>, todas: &[Fam], d: &mut DocLog) {
    crate::lienzo::con_sk(src, || {
    use rayon::prelude::*;
    let mut t = std::time::Instant::now();
    let mut cands: Vec<usize> = (0..rows.len()).filter(|&i| rows[i].p.conf >= 80.0 && nch(&rows[i].text) >= 5 && RE_L2.is_match(&rows[i].text)).collect();
    cands.sort_by(|&a, &b| rows[b].p.h.partial_cmp(&rows[a].p.h).unwrap());
    let mut refs: Vec<usize> = Vec::new();
    for &i in &cands { if refs.len() < 6 && !refs.iter().any(|&q| (rows[q].p.h / rows[i].p.h).ln().abs() < 0.12) { refs.push(i); } }
    let mut c2 = cands.clone(); c2.sort_by(|&a, &b| { let va = rows[a].p.h * 24f64.min(nch(&rows[a].text) as f64); let vb = rows[b].p.h * 24f64.min(nch(&rows[b].text) as f64); vb.partial_cmp(&va).unwrap() });
    for i in c2 { if refs.len() < 8 && !refs.contains(&i) { refs.push(i); } }
    // las de referencia, en paralelo (cada una por separado; se suman en su orden)
    let res: Vec<(usize, Prop, Option<Fuente>, bool)> = refs.par_iter().map(|&i| { let mut r = Fila { p: rows[i].p.clone(), i, f: None, fs: None, text: rows[i].text.clone(), read_text: None, variant: None, kept_read: None };
        let (f, s) = fit_ref(src, &mut r, todas); (i, r.p, f, s) }).collect();
    tiempo(&format!("referencias ({})", refs.len()), &mut t);
    let mut pool: Vec<(String, f64)> = Vec::new(); let mut ref_sc = Vec::new(); let mut ref_sg: Vec<(f64, f64)> = Vec::new();
    for (i, p, f, s) in res { rows[i].p = p;
        if !s { rows[i].f = f.clone(); take_text(&mut rows[i]); }
        if let Some(f) = &f { for c in f.cand.iter().take(3) { if let Some(e) = pool.iter_mut().find(|e| e.0 == c.0) { e.1 += c.2; } else { pool.push((c.0.clone(), c.2)); } } ref_sc.push(f.sc); ref_sg.push((f.sc, f.sg_px)); } }
    { let top = ref_sg.iter().map(|x| x.0).fold(0.0, f64::max); let good: Vec<f64> = ref_sg.iter().filter(|x| x.0 >= 0.8 * top && x.1.is_finite()).map(|x| x.1).collect();
      d.sigma_px = if good.is_empty() { None } else { Some((med(&good) * 1e4).round() / 1e4) }; }
    let sg = d.sigma_px;
    let fpool: Vec<Fam> = todas.iter().filter(|f| pool.iter().any(|e| e.0 == f.f.nombre) || DOC_SCRIPT.is_match(&f.f.nombre)).cloned().collect();
    let rf = med(&ref_sc);
    let todo: Vec<usize> = (0..rows.len()).filter(|&i| rows[i].f.is_none()).collect();
    let res: Vec<(usize, Prop, Option<Fuente>, Option<Fuente>)> = todo.par_iter().map(|&i| { let mut r = Fila { p: rows[i].p.clone(), i, f: None, fs: None, text: rows[i].text.clone(), read_text: None, variant: None, kept_read: None };
        let (f, fs) = fit_row(src, &mut r, &fpool, sg, rf, todas); (i, r.p, f, fs) }).collect();
    for (i, p, f, fs) in res { rows[i].p = p; rows[i].f = f; rows[i].fs = fs; take_text(&mut rows[i]); }
    tiempo(&format!("filas ({}, reserva de {} familias)", todo.len(), fpool.len()), &mut t);
    style_vote(src, rows, if fpool.is_empty() { todas } else { &fpool }, sg, todas);
    tiempo("style_vote", &mut t);
    harmonize(src, rows, todas);
    tiempo("harmonize", &mut t);
    weight_check(src, rows, d, todas);
    tiempo("weight_check", &mut t);
    variant_pass(src, rows, d, todas);
    tiempo("variant_pass", &mut t);
    // nativo: cada línea, afinada al subpíxel con su fuente ya elegida (origen, cuerpo, espaciado y giro).
    // (prueba, RECREAR_CON_DESENFOQUE) con la página claramente borrosa (la sigma de la lectura desde 0,8 px), lo dibujado
    // se desenfoca igual antes de compararlo. Medido en una página digital del BOE: el grosor empeora (83,7 → 62,8 %) y el
    // tiempo casi se dobla, así que va apagado; RECREAR_DESENFOQUE=sigma fuerza una sigma para probar.
    let sigma_doc = d.sigma_px.filter(|s| *s >= 0.8 && std::env::var_os("RECREAR_CON_DESENFOQUE").is_some()).map(|s| (s * s - 0.25).sqrt()).unwrap_or(0.0);
    if DEPURA_TIEMPOS.load(std::sync::atomic::Ordering::Relaxed) { eprintln!("  desenfoque del documento: sigma de la lectura {:?} → {sigma_doc:.2} px", d.sigma_px); }
    if std::env::var_os("RECREAR_SIN_AFINAR").is_none() { crate::lienzo::con_desenfoque(src, sigma_doc, || {
        let errs = afinar_documento(src, rows, todas);
        tiempo("afinar", &mut t);
        if std::env::var_os("RECREAR_SIN_ARMONIA").is_none() { armonizar_nativo(src, rows, todas, &errs); }
        tiempo("armonizar_nativo", &mut t);
        fuente_de_lo_corto(src, rows, todas, &errs);
        tiempo("fuente de lo corto", &mut t);
        partir_estilos(src, rows);
        tiempo("tramos de estilo", &mut t);
    }) }
    if DEPURA_TIEMPOS.load(std::sync::atomic::Ordering::Relaxed) { let v: Vec<u64> = T_AFINAR.iter().map(|a| a.load(std::sync::atomic::Ordering::Relaxed) / 1000).collect(); eprintln!("  tiempo afinar por paso (ms): elegir {} lectura {} color {} primera {} confusiones {}", v[0], v[1], v[2], v[3], v[4]);
        let e: Vec<u64> = crate::afinar::T_ELEGIR.iter().map(|a| a.load(std::sync::atomic::Ordering::Relaxed)).collect();
        eprintln!("  tiempo elegir_en (ms): candidatas {} ({}) criba {} ({}) cortos {} ({}) largos {} ({})", e[0] / 1000, e[4], e[1] / 1000, e[5], e[2] / 1000, e[6], e[3] / 1000, e[7]); }
})
}
