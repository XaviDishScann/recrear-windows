//! La lectura de los textos: el Original a la escala del lector, las líneas de Tesseract pasadas a líneas en el
//! Original (con su giro, sus palabras y los huecos que pueden ser espacios), varias lecturas combinadas, los
//! recortes enderezados de cada línea y la medida de su fuente con la comprobación de lo leído contra la tinta.
//! Es la lectura de la app web (ocrCanvas … ocrFitBest) llevada a Rust con Tesseract 5 nativo.
use crate::fuentes::Familia;
use crate::lienzo::{dibujar, Img, Lienzo};
use crate::tess::{Bloque, Caja, Lector};
use crate::tipografia::{self as tp, ink_map_img, jround, Cand, Fam, Mapa};
use regex::Regex;
use std::sync::{Arc, LazyLock};

pub const PI: f64 = std::f64::consts::PI;
pub const D: f64 = PI / 180.0;

fn re(s: &str) -> Regex { Regex::new(s).unwrap() }
static RE_LN2: LazyLock<Regex> = LazyLock::new(|| re(r"[\p{L}\p{N}]{2}"));
static RE_LN: LazyLock<Regex> = LazyLock::new(|| re(r"[\p{L}\p{N}]"));
static RE_SYM: LazyLock<Regex> = LazyLock::new(|| re(r#"^[^\p{L}\p{N}@+(¿¡"'«]$"#));
static RE_DIG5: LazyLock<Regex> = LazyLock::new(|| re(r"^\p{N}{5,}$"));
static RE_TLD: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^(com|org|net|es|mx|co|ar|cl|pe|io|info|edu|gob|gov|uk|de|fr|it|eu|us|ca|br)$"));
static RE_WWW: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^www$"));
static RE_WORD: LazyLock<Regex> = LazyLock::new(|| re(r"^[\p{L}\p{N}-]+$"));
static RE_AT_END: LazyLock<Regex> = LazyLock::new(|| re(r"@[\p{L}\p{N}-]+$"));
static RE_WEB: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)@|^www\.|^https?:"));
static RE_UPPER: LazyLock<Regex> = LazyLock::new(|| re(r"[A-HJ-ZÁÉÍÓÚÑ]"));
static RE_DIGOIL: LazyLock<Regex> = LazyLock::new(|| re(r"^[0-9OoIl]+$"));

pub fn nch(s: &str) -> usize { s.chars().count() }
pub fn n_ln(s: &str) -> usize { RE_LN.find_iter(s).count() }
pub fn med(v: &[f64]) -> f64 { let mut b: Vec<f64> = v.iter().copied().filter(|x| x.is_finite()).collect(); b.sort_by(|a, b| a.partial_cmp(b).unwrap()); if b.is_empty() { 0.0 } else { b[b.len() >> 1] } }
/// slice(a, b) por letras (los índices de la web son de UTF-16, que en el español es lo mismo).
pub fn cs(s: &str, a: usize, b: usize) -> String { s.chars().skip(a).take(b.saturating_sub(a)).collect() }
pub fn cs_from(s: &str, a: usize) -> String { s.chars().skip(a).collect() }
fn char_at(s: &str, i: usize) -> Option<char> { s.chars().nth(i) }

/// Una transformación afín (como las de un lienzo): [a b c d e f] lleva (x, y) a (a·x + c·y + e, b·x + d·y + f).
#[derive(Clone, Copy, Debug)]
pub struct Afin(pub [f64; 6]);
impl Afin {
    pub fn ap(&self, p: [f64; 2]) -> [f64; 2] { let m = &self.0; [m[0] * p[0] + m[2] * p[1] + m[4], m[1] * p[0] + m[3] * p[1] + m[5]] }
    pub fn inv(&self) -> Afin { let m = &self.0; let det = m[0] * m[3] - m[1] * m[2];
        // inv(p) = [(M3·x − M2·y)/det, (−M1·x + M0·y)/det] con x = p0 − M4, y = p1 − M5
        let (a, b, c, d) = (m[3] / det, -m[1] / det, -m[2] / det, m[0] / det);
        Afin([a, b, c, d, -(a * m[4] + c * m[5]), -(b * m[4] + d * m[5])]) }
}

/// Un lienzo del lector: la imagen que se le da, su escala, su giro y cómo volver al Original.
#[derive(Clone)]
pub struct Lienzo2 { pub cv: Img, pub k: f64, pub ang: f64, pub inv: Afin }

/// ocrCanvas(k, ang): el Original a escala k, girado −ang alrededor del centro, sobre blanco.
pub fn canvas(src: &Img, k: f64, ang: f64) -> Lienzo2 {
    let (w, h) = (src.w as f64, src.h as f64); let (c, s) = (ang.cos(), ang.sin());
    let w2 = ((w * c).abs() + (h * s).abs()) * k; let h2 = ((w * s).abs() + (h * c).abs()) * k;
    let (w2, h2) = (w2.ceil() as usize, h2.ceil() as usize);
    let mut m = [k * c, -k * s, k * s, k * c, 0.0, 0.0];
    m[4] = w2 as f64 / 2.0 - (m[0] * w / 2.0 + m[2] * h / 2.0); m[5] = h2 as f64 / 2.0 - (m[1] * w / 2.0 + m[3] * h / 2.0);
    let cv = dibujar(src, w2, h2, m, Some([255, 255, 255]));
    Lienzo2 { cv, k, ang, inv: Afin(m).inv() }
}

#[derive(Clone, Debug)]
pub struct Sim { pub t: String, pub x0: f64, pub x1: f64, pub y0: f64, pub y1: f64, pub h: f64 }
#[derive(Clone, Debug)]
pub struct TPal { pub t: String, pub conf: f64, pub b: Caja, pub s: Vec<Sim>, pub dsp: Vec<usize> }
/// Una línea de Tesseract en el lienzo del lector.
#[derive(Clone, Debug)]
pub struct TLin { pub words: Vec<TPal>, pub conf: f64, pub bb: Caja, pub base: Caja, pub ang: f64, pub k: f64, pub cang: f64, pub inv: Afin }

/// ocrLines: del resultado de Tesseract a líneas (solo las palabras con texto).
pub fn lines(j: &[Bloque], c: &Lienzo2) -> Vec<TLin> {
    let mut out = Vec::new();
    for b in j { for p in &b.paragraphs { for l in &p.lines {
        let words: Vec<TPal> = l.words.iter().filter(|w| !w.text.trim().is_empty()).map(|w| {
            let t = w.text.trim().to_string();
            TPal { s: w.symbols.iter().map(|q| Sim { t: q.text.clone(), x0: q.bbox.x0, x1: q.bbox.x1, y0: q.bbox.y0, y1: q.bbox.y1, h: q.bbox.y1 - q.bbox.y0 }).collect(), dsp: digit_spaces(&c.cv, &w.bbox, &t), t, conf: w.confidence, b: w.bbox }
        }).collect();
        if words.is_empty() { continue; }
        let bl = l.baseline; let a = c.ang + (bl.y1 - bl.y0).atan2((bl.x1 - bl.x0).max(1.0));
        out.push(TLin { words, conf: l.confidence, bb: l.bbox, base: bl, ang: a, k: c.k, cang: c.ang, inv: c.inv });
    } } }
    out
}
/// ocrRead + ocrLines.
pub fn leer(lec: &mut Lector, c: &Lienzo2, psm: i32) -> Vec<TLin> { let j = lec.leer(&c.cv.rgba, c.cv.w, c.cv.h, psm); lines(&j, c) }

/// ocrDigitSpaces: en una tira de cifras leída sin espacios, los saltos claros del blanco entre manchas de tinta.
pub fn digit_spaces(cv: &Img, b: &Caja, t: &str) -> Vec<usize> {
    if !RE_DIG5.is_match(t) { return vec![]; }
    let x0 = (b.x0.floor() - 1.0).max(0.0) as i64; let y0 = b.y0.floor().max(0.0) as i64;
    let w = ((cv.w as f64).min(b.x1.ceil() + 1.0) as i64) - x0; let h = ((cv.h as f64).min(b.y1.ceil()) as i64) - y0;
    if w < 6 || h < 4 { return vec![]; }
    let (w, h) = (w as usize, h as usize); let im = cv.recorte(x0, y0, w, h); let p = &im.rgba;
    let mut bs = [0f64; 3]; let mut bn = 0.0;
    for y in 0..h { for x in [0, w - 1] { let j = (y * w + x) * 4; bs[0] += p[j] as f64; bs[1] += p[j + 1] as f64; bs[2] += p[j + 2] as f64; bn += 1.0; } }
    let bg = [bs[0] / bn, bs[1] / bn, bs[2] / bn]; let mut d = vec![0f32; w * h]; let mut mx = 0f32;
    for i in 0..w * h { let j = i * 4; d[i] = ((p[j] as f64 - bg[0]).powi(2) + (p[j + 1] as f64 - bg[1]).powi(2) + (p[j + 2] as f64 - bg[2]).powi(2)).sqrt() as f32; if d[i] > mx { mx = d[i]; } }
    let thr = 0.4 * mx as f64; let mut col = vec![0f64; w];
    for x in 0..w { let mut m = 0.0; for y in 0..h { let v = d[y * w + x] as f64; if v > thr { m += v; } } col[x] = m; }
    struct B { a: usize, b: usize, m: f64 }
    let mut blobs: Vec<B> = Vec::new(); let mut a: i64 = -1;
    for x in 0..=w { let on = x < w && col[x] > 0.0; if on && a < 0 { a = x as i64; } if !on && a >= 0 { let mut m = 0.0; for k in a as usize..x { m += col[k]; } blobs.push(B { a: a as usize, b: x, m }); a = -1; } }
    let mm = blobs.iter().map(|q| q.m).fold(f64::NEG_INFINITY, f64::max);
    let big: Vec<&B> = blobs.iter().filter(|q| q.m > 0.08 * mm).collect();
    if big.len() != nch(t) { return vec![]; }
    let gap: Vec<f64> = (1..big.len()).map(|i| big[i].a as f64 - big[i - 1].b as f64).collect();
    let mut gs = gap.clone(); gs.sort_by(|a, b| a.partial_cmp(b).unwrap()); let gm = gs[gs.len() >> 1];
    gap.iter().enumerate().filter(|(_, v)| **v >= (1.6 * gm).max(gm + 0.1 * h as f64)).map(|(i, _)| i + 1).collect()
}

/// Más que la web: un punto suelto o pegado dentro de un correo o una web («rventura@ejemplo. com», «WWW . ejemplo. mx») se junta.
/// Se aplica a la línea ya hecha (los huecos de espacio miden posiciones del texto leído, así que van fuera).
pub fn junta_web(t: &str) -> String {
    let mut ws: Vec<String> = t.split(' ').map(|s| s.to_string()).collect();
    {
        let es_web = |w: &str| w.contains('@') || w.to_lowercase().starts_with("www");
        // el dominio aún sin terminación: «ejemplo.» tras la @ o tras «www.» (así «x@y.com. Es» no se junta)
        let sin_tld = |w: &str| { let w = w.trim_end_matches('.'); let d = if let Some(k) = w.find('@') { &w[k + 1..] } else if w.get(..4).map_or(false, |p| p.eq_ignore_ascii_case("www.")) { &w[4..] } else { return false; }; !d.is_empty() && !d.contains('.') };
        let mut i = 0;
        while i < ws.len() {
            if es_web(&ws[i]) {
                while i + 1 < ws.len() {
                    let (cur, nxt) = (ws[i].clone(), ws[i + 1].clone());
                    if nxt == "." && i + 2 < ws.len() && RE_WORD.is_match(ws[i + 2].trim_end_matches('.')) { let m = format!("{}.{}", cur.trim_end_matches('.'), ws[i + 2]); ws.splice(i..i + 3, [m]); continue; }
                    if cur.ends_with('.') && RE_WORD.is_match(nxt.trim_end_matches('.')) && (cur.eq_ignore_ascii_case("www.") || (RE_TLD.is_match(nxt.trim_end_matches('.')) && sin_tld(&cur))) { let m = format!("{cur}{nxt}"); ws.splice(i..i + 2, [m]); continue; }
                    if nxt.len() > 1 && nxt.starts_with('.') && RE_WORD.is_match(nxt[1..].trim_end_matches('.')) && !cur.ends_with('.') { let m = format!("{cur}{nxt}"); ws.splice(i..i + 2, [m]); continue; }
                    break;
                }
                if ws[i].len() > 4 && ws[i].get(..4).map_or(false, |p| p.eq_ignore_ascii_case("www.")) { ws[i] = format!("www.{}", &ws[i][4..]); }
            }
            i += 1;
        }
    }
    ws.join(" ")
}

/// ocrWebCase: correos y webs en minúscula y sin espacios; en un grupo de cifras, la O es un cero y la l o la I un uno.
pub fn web_case(t: &str) -> String {
    let mut ws: Vec<String> = t.split(' ').map(|s| s.to_string()).collect();
    if ws.len() >= 2 && RE_WWW.is_match(&ws[0]) && RE_TLD.is_match(ws.last().unwrap()) && ws.len() <= 4 && ws.iter().all(|w| RE_WORD.is_match(w)) { ws = vec![ws.join(".")]; }
    else { let mut i = 0; while i + 1 < ws.len() { if RE_AT_END.is_match(&ws[i]) && RE_TLD.is_match(&ws[i + 1]) { let m = format!("{}.{}", ws[i], ws[i + 1]); ws.splice(i..i + 2, [m]); } i += 1; } }
    ws = ws.into_iter().map(|w| { let core: String = w.chars().filter(|c| !"()+-.".contains(*c)).collect();
        if core.chars().filter(|c| c.is_ascii_digit()).count() >= 2 && RE_DIGOIL.is_match(&core) && core.chars().any(|c| "OoIl".contains(c)) { w.replace(['O', 'o'], "0").replace(['I', 'l'], "1") } else { w } }).collect();
    ws.into_iter().map(|w| if RE_WEB.is_match(&w) && !RE_UPPER.is_match(&w) { w.replace('I', "l") } else { w }).collect::<Vec<_>>().join(" ")
}

#[derive(Clone, Copy, Debug)]
pub struct Hueco { pub i: usize, pub g: f64 }
#[derive(Clone, Debug)]
pub struct PPal { pub t: String, pub conf: f64, pub a: f64, pub b: f64 }
#[derive(Clone, Debug)]
pub struct Alt { pub text: String, pub x0: f64, pub gr: f64, pub dx: f64, pub gaps: Vec<Hueco>, pub narrow: Vec<Hueco> }
#[derive(Clone, Copy, Debug)]
pub struct Vecina { pub cx: f64, pub cy: f64, pub w: f64, pub h: f64, pub ang: f64 }
#[derive(Clone, Copy, Debug)]
pub struct Desde { pub cx: f64, pub cy: f64, pub du: f64 }

/// Una línea propuesta, en px del Original: texto, seguridad, caja girada (centro, largo, alto, giro) y palabras.
#[derive(Clone, Debug, Default)]
pub struct Prop {
    pub text: String, pub conf: f64, pub cx: f64, pub cy: f64, pub w: f64, pub h: f64, pub ang: f64, pub ang_local: f64,
    pub words: Option<Vec<PPal>>, pub cut: Vec<String>, pub gaps: Vec<Hueco>, pub narrow: Vec<Hueco>, pub alt: Option<Alt>, pub usar: bool,
    pub joined: bool, pub split: bool, pub from: Option<Desde>, pub nbr: Vec<Vecina>, pub cut_l: Option<f64>, pub reread: Option<String>,
    pub found: Option<&'static str>, pub reanchored: bool, pub sparse: bool, pub sym: Option<String>, pub icon: Option<String>, pub fit_read: Option<String>,
}

fn md(a: &[f64]) -> f64 { let mut b = a.to_vec(); b.sort_by(|p, q| p.partial_cmp(q).unwrap()); if b.is_empty() { 0.0 } else { b[b.len() >> 1] } }

/// ocrPropose: una línea de Tesseract → la línea propuesta (sin los signos sueltos de los extremos).
pub fn propose(l: &TLin) -> Prop {
    // nativo: «| want» es «I want» (Tesseract lee la I mayúscula como barra): si la barra no es más alta que las letras
    // de la palabra siguiente, no baja de su línea y esta empieza en minúscula, es la letra
    let mut propias: Vec<TPal> = l.words.clone();
    if propias.len() > 1 && propias[0].t == "|" && propias[1].t.chars().next().map_or(false, |c| c.is_lowercase()) {
        let h0 = propias[0].b.y1 - propias[0].b.y0; let h1 = propias[1].s.iter().map(|q| q.y1 - q.y0).fold(propias[1].b.y1 - propias[1].b.y0, f64::max);
        if h0 <= 1.2 * h1 && propias[0].b.y1 <= propias[1].b.y1 + 0.05 * h1 { propias[0].t = "I".into(); for q in propias[0].s.iter_mut() { if q.t == "|" { q.t = "I".into(); } } }
    }
    let mut ws: Vec<&TPal> = propias.iter().collect(); let mut cut: Vec<String> = Vec::new();
    while ws.len() > 1 && RE_SYM.is_match(&ws[0].t) { cut.push(ws.remove(0).t.clone()); }
    while ws.len() > 1 && RE_SYM.is_match(&ws[ws.len() - 1].t) { cut.push(ws.pop().unwrap().t.clone()); }
    let k = l.k;
    let y0 = ws.iter().map(|w| w.b.y0).fold(f64::INFINITY, f64::min); let y1 = ws.iter().map(|w| w.b.y1).fold(f64::NEG_INFINITY, f64::max);
    let r = l.ang - l.cang; let (rc, rs) = (r.cos(), r.sin()); let uu = |x: f64, y: f64| rc * x + rs * y; let vv = |x: f64, y: f64| -rs * x + rc * y;
    let mut bx: Vec<[f64; 4]> = Vec::new();
    for w in &ws { let ss: Vec<&Sim> = w.s.iter().filter(|q| !q.t.trim().is_empty() && q.y1 > q.y0).collect();
        if !ss.is_empty() { bx.extend(ss.iter().map(|q| [q.x0, q.y0, q.x1, q.y1])); } else { bx.push([w.b.x0, w.b.y0, w.b.x1, w.b.y1]); } }
    let mut sh: Vec<f64> = bx.iter().filter(|b| b[3] - b[1] > 0.0).map(|b| b[3] - b[1]).collect(); sh.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let shm = if sh.is_empty() { 1.0 } else { let v = sh[sh.len() >> 1]; if v == 0.0 { 1.0 } else { v } };
    let keep: Vec<&[f64; 4]> = bx.iter().filter(|b| b[3] - b[1] <= 2.2 * shm).collect();
    let (mut u0, mut u1, mut v0, mut v1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
    for b in &keep { for (x, y) in [(b[0], b[1]), (b[2], b[1]), (b[0], b[3]), (b[2], b[3])] { let u = uu(x, y); let v = vv(x, y); u0 = u0.min(u); u1 = u1.max(u); v0 = v0.min(v); v1 = v1.max(v); } }
    let mut sw: Vec<f64> = bx.iter().map(|b| b[2] - b[0]).collect(); sw.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let swm = if sw.is_empty() { 0.0 } else { sw[bx.len() >> 1] };
    let tv = rs.abs() * swm / 2.0; let tu = rs.abs() * shm / 2.0;
    u0 += tu; u1 -= tu; v0 += tv; v1 -= tv;
    let um = (u0 + u1) / 2.0; let vm = (v0 + v1) / 2.0; let cx = rc * um - rs * vm; let cy = rs * um + rc * vm;
    let p = l.inv.ap([cx, cy]);
    let mut text = web_case(&ws.iter().map(|w| w.t.as_str()).collect::<Vec<_>>().join(" "));
    let lsum: usize = ws.iter().map(|w| nch(&w.t)).sum();
    let conf = ws.iter().map(|w| w.conf * nch(&w.t) as f64).sum::<f64>() / (lsum.max(1) as f64);
    let g = gaps(&ws);
    let mut gp: Vec<Hueco> = g.maybe.iter().map(|q| Hueco { i: q.i, g: q.g / k }).collect();
    let mut narrow: Vec<Hueco> = g.narrow.iter().map(|q| Hueco { i: q.i, g: q.g / k }).collect();
    let mut sure = g.sure.clone(); sure.sort_by(|a, b| b.i.cmp(&a.i));
    for s in &sure { text = format!("{} {}", cs(&text, 0, s.i), cs_from(&text, s.i));
        for q in gp.iter_mut() { if q.i > s.i { q.i += 1; } } for q in narrow.iter_mut() { if q.i >= s.i { q.i += 1; } } }
    let alen = if !ws.is_empty() { nch(&ws[0].t) + 1 } else { 0 };
    let g0 = if ws.len() > 1 { ws[1].b.x0 - ws[0].b.x1 } else { 0.0 };
    let gi: Vec<f64> = (2..ws.len()).map(|j| ws[j].b.x0 - ws[j - 1].b.x1).collect();
    let gr = g0 / (if !gi.is_empty() { md(&gi) } else { 0.3 * (y1 - y0) }).max(1.0);
    let words: Vec<PPal> = ws.iter().map(|w| { let ym = (w.b.y0 + w.b.y1) / 2.0; PPal { t: w.t.clone(), conf: w.conf, a: (uu(w.b.x0, ym) - u0) / k, b: (uu(w.b.x1, ym) - u0) / k } }).collect();
    let alt = if ws.len() > 1 && nch(&ws[0].t) <= 2 {
        let x0 = ws[1].b.x0; let dx = (uu(x0, (ws[1].b.y0 + ws[1].b.y1) / 2.0) - u0) / k;
        Some(Alt { text: cs_from(&text, alen), x0, gr, dx,
            gaps: gp.iter().filter(|q| q.i > alen).map(|q| Hueco { i: q.i - alen, g: q.g }).collect(),
            narrow: narrow.iter().filter(|q| q.i > alen).map(|q| Hueco { i: q.i - alen, g: q.g }).collect() })
    } else { None };
    let usar = conf >= 55.0 && RE_LN2.is_match(&text);
    Prop { text, conf, cx: p[0], cy: p[1], w: (u1 - u0) / k, h: (v1 - v0) / k, ang: l.ang, ang_local: r, words: Some(words), cut, gaps: gp, narrow, alt, usar, ..Default::default() }
}

#[derive(Clone, Copy, Debug)]
pub struct HG { pub i: usize, pub g: f64 }
pub struct Huecos { pub sure: Vec<HG>, pub maybe: Vec<HG>, pub narrow: Vec<HG> }
/// ocrGaps: los huecos dentro de una palabra tan anchos como un espacio, y los espacios mucho más estrechos que los demás.
pub fn gaps(ws: &[&TPal]) -> Huecos {
    let (mut intra, mut inter, mut hs, mut out) = (Vec::new(), Vec::new(), Vec::new(), Vec::<HG>::new());
    let mut off = 0usize;
    for (wi, w) in ws.iter().enumerate() {
        if wi > 0 { inter.push(w.b.x0 - ws[wi - 1].b.x1); }
        let joined: String = w.s.iter().map(|q| q.t.as_str()).collect();
        if !w.s.is_empty() && joined == w.t {
            let mut ci = 0usize;
            for (j, q) in w.s.iter().enumerate() {
                if RE_LN.is_match(&q.t) { hs.push(q.h); }
                if j > 0 { let g = q.x0 - w.s[j - 1].x1; intra.push(g); out.push(HG { i: off + ci, g }); }
                ci += nch(&q.t);
            }
        }
        off += nch(&w.t) + 1;
    }
    if out.is_empty() && inter.is_empty() && !ws.iter().any(|w| !w.dsp.is_empty()) { return Huecos { sure: vec![], maybe: vec![], narrow: vec![] }; }
    let gm = md(&intra.iter().copied().filter(|g| *g > 0.0).collect::<Vec<_>>()).max(1.0);
    let h = { let v = md(&hs); if v == 0.0 { 1.0 } else { v } };
    let lim = (2.0 * gm).max(0.22 * h).max(if !inter.is_empty() { 0.6 * inter.iter().copied().fold(f64::INFINITY, f64::min) } else { 0.0 });
    let im = md(&inter);
    let mut sure: Vec<HG> = if !inter.is_empty() { out.iter().copied().filter(|o| o.g >= (0.85 * im).max(3.0 * gm)).collect() } else { vec![] };
    { let mut o3 = 0usize; for w in ws { for &j in &w.dsp { let i = o3 + j; if !sure.iter().any(|o| o.i == i) { sure.push(out.iter().copied().find(|o| o.i == i).unwrap_or(HG { i, g: 0.0 })); } } o3 += nch(&w.t) + 1; } }
    let mut narrow = Vec::new();
    { let mut o2 = 0usize; for (wi, w) in ws.iter().enumerate() { o2 += nch(&w.t); if wi < ws.len() - 1 { let g = ws[wi + 1].b.x0 - w.b.x1; if if inter.len() > 1 { g < 0.6 * im } else { g < 0.2 * h } { narrow.push(HG { i: o2, g }); } o2 += 1; } } }
    let mut maybe: Vec<HG> = out.iter().copied().filter(|o| o.g >= lim && !sure.iter().any(|s| s.i == o.i && s.g == o.g)).collect();
    maybe.sort_by(|a, b| b.g.partial_cmp(&a.g).unwrap()); maybe.truncate(4);
    Huecos { sure, maybe, narrow }
}

/// ocrMerge: dos lecturas de la misma imagen; de cada grupo de líneas solapadas gana la lectura con más letras seguras.
pub fn merge(a1: Vec<Prop>, a2: Vec<Prop>) -> Vec<Prop> {
    let all: Vec<(Prop, u8)> = a1.into_iter().map(|p| (p, 0)).chain(a2.into_iter().map(|p| (p, 1))).collect();
    let n = all.len(); let mut par: Vec<usize> = (0..n).collect();
    fn find(par: &mut Vec<usize>, i: usize) -> usize { let mut r = i; while par[r] != r { r = par[r]; } let mut j = i; while par[j] != r { let nx = par[j]; par[j] = r; j = nx; } r }
    let ov = |a: &Prop, b: &Prop| { let (c, s) = (a.ang.cos(), a.ang.sin()); let du = c * (b.cx - a.cx) + s * (b.cy - a.cy); let dv = -s * (b.cx - a.cx) + c * (b.cy - a.cy);
        if dv.abs() > 0.5 * a.h.max(b.h) { return false; } let o = (a.w / 2.0).min(du + b.w / 2.0) - (-a.w / 2.0).max(du - b.w / 2.0); o > 0.3 * a.w.min(b.w) };
    for i in 0..n { for j in i + 1..n { if all[i].1 != all[j].1 && ov(&all[i].0, &all[j].0) { let fi = find(&mut par, i); let fj = find(&mut par, j); par[fi] = fj; } } }
    // los grupos en el orden en que aparece su raíz (como un Map de JS)
    let mut orden: Vec<usize> = Vec::new(); let mut grupos: std::collections::HashMap<usize, Vec<usize>> = Default::default();
    for i in 0..n { let r = find(&mut par, i); grupos.entry(r).or_insert_with(|| { orden.push(r); vec![] }).push(i); }
    let val = |ps: &[&Prop]| ps.iter().map(|p| (p.conf / 100.0).powi(2) * n_ln(&p.text) as f64).sum::<f64>();
    let mut out: Vec<Prop> = Vec::new();
    for r in orden { let g = &grupos[&r]; let a: Vec<&Prop> = g.iter().filter(|&&i| all[i].1 == 0).map(|&i| &all[i].0).collect(); let b: Vec<&Prop> = g.iter().filter(|&&i| all[i].1 == 1).map(|&i| &all[i].0).collect();
        let usa_b = !b.is_empty() && (a.is_empty() || val(&b) > val(&a));
        // nativo: la misma línea con las mismas letras («W here» / «Where»): el texto de la que gana, pero la caja que cubre las dos,
        // para que ninguna letra se quede fuera (una letra encima de una imagen puede salir solo en una de las dos lecturas)
        if usa_b && a.len() == 1 && b.len() == 1 && std::env::var_os("RECREAR_SIN_UNION").is_none() {
            let sq = |t: &str| t.chars().filter(|c| !c.is_whitespace()).collect::<String>();
            let (pa, pb) = (a[0], b[0]);
            if sq(&pa.text) == sq(&pb.text) && (pa.ang - pb.ang).abs() < 0.02 {
                let (c, s) = (pb.ang.cos(), pb.ang.sin()); let du = c * (pa.cx - pb.cx) + s * (pa.cy - pb.cy);
                let (l, r) = ((-pb.w / 2.0).min(du - pa.w / 2.0), (pb.w / 2.0).max(du + pa.w / 2.0));
                if l < -pb.w / 2.0 - 0.15 * pb.h || r > pb.w / 2.0 + 0.15 * pb.h {
                    let mut q = pb.clone(); let sh = -pb.w / 2.0 - l; let m = (l + r) / 2.0;
                    q.cx = pb.cx + c * m; q.cy = pb.cy + s * m; q.w = r - l;
                    if let Some(ws) = q.words.as_mut() { for w in ws.iter_mut() { w.a += sh; w.b += sh; } }
                    out.push(q); continue;
                }
            }
        }
        let pick = if usa_b { b } else { a };
        out.extend(pick.into_iter().cloned()); }
    ordenar(&mut out);
    out
}
/// orden de lectura estable (de arriba abajo, luego de izquierda a derecha), como sort((p, q) => p.cy − q.cy || p.cx − q.cx).
pub fn ordenar(v: &mut [Prop]) { v.sort_by(|p, q| { let d = p.cy - q.cy; if d != 0.0 { return d.partial_cmp(&0.0).unwrap(); } (p.cx - q.cx).partial_cmp(&0.0).unwrap() }); }

/// ocrJoin: trozos de una misma línea que el lector separó, seguidos a lo largo del mismo giro, se juntan.
pub fn join(p: Vec<Prop>) -> Vec<Prop> {
    let mut ps = p; let mut again = true;
    while again {
        again = false;
        'f: for i in 0..ps.len() { for j in 0..ps.len() {
            let (a, b) = (&ps[i], &ps[j]); if i == j || (a.ang - b.ang).abs() > 0.035 { continue; }
            let (c, s) = (a.ang.cos(), a.ang.sin()); let du = c * (b.cx - a.cx) + s * (b.cy - a.cy); let dv = -s * (b.cx - a.cx) + c * (b.cy - a.cy);
            let hm = a.h.max(b.h); let gap = du - b.w / 2.0 - a.w / 2.0;
            if du <= 0.0 || gap < -0.2 * hm || gap > 1.2 * hm || dv.abs() > 0.3 * hm || a.h.min(b.h) < 0.65 * hm { continue; }
            let u0 = -a.w / 2.0; let u1 = du + b.w / 2.0; let v0 = (-a.h / 2.0).min(dv - b.h / 2.0); let v1 = (a.h / 2.0).max(dv + b.h / 2.0); let um = (u0 + u1) / 2.0; let vm = (v0 + v1) / 2.0;
            let off = nch(&a.text) + 1; let na = n_ln(&a.text) as f64; let nb = n_ln(&b.text) as f64;
            let sh = |q: &Hueco| Hueco { i: q.i + off, g: q.g };
            let mut m = a.clone();
            m.text = format!("{} {}", a.text, b.text); m.conf = (a.conf * na + b.conf * nb) / (na + nb).max(1.0);
            m.cx = a.cx + c * um - s * vm; m.cy = a.cy + s * um + c * vm; m.w = u1 - u0; m.h = v1 - v0;
            m.gaps = a.gaps.iter().copied().chain(b.gaps.iter().map(sh)).collect();
            m.narrow = a.narrow.iter().copied().chain(if gap < 0.4 * hm { vec![Hueco { i: off - 1, g: gap.max(0.0) }] } else { vec![] }).chain(b.narrow.iter().map(sh)).collect();
            m.cut = a.cut.iter().chain(b.cut.iter()).cloned().collect(); m.joined = true;
            let dd = du - b.w / 2.0 + a.w / 2.0;
            m.words = Some(a.words.clone().unwrap_or_default().into_iter().chain(b.words.clone().unwrap_or_default().into_iter().map(|q| PPal { a: q.a + dd, b: q.b + dd, ..q })).collect());
            if let Some(al) = &m.alt { let n0 = nch(&al.text) + 1; m.alt = Some(Alt { text: format!("{} {}", al.text, b.text), gaps: al.gaps.iter().copied().chain(b.gaps.iter().map(|q| Hueco { i: q.i + n0, g: q.g })).collect(), narrow: al.narrow.iter().copied().chain(b.narrow.iter().map(|q| Hueco { i: q.i + n0, g: q.g })).collect(), ..al.clone() }); }
            m.usar = m.conf >= 55.0 && RE_LN2.is_match(&m.text);
            let (lo, hi) = (i.min(j), i.max(j)); ps.remove(hi); ps[lo] = m; again = true; break 'f;
        } }
    }
    ps
}

/// ocrNormCanvas: el contraste local (|gris − media del entorno|), en negro sobre blanco.
pub fn norm_canvas(mut c: Lienzo2, rr: f64) -> Lienzo2 {
    let (w, h) = (c.cv.w, c.cv.h); let d = &mut c.cv.rgba; let w1 = w + 1;
    let mut ii = vec![0f32; w * h]; for i in 0..w * h { let j = i * 4; ii[i] = (0.299 * d[j] as f64 + 0.587 * d[j + 1] as f64 + 0.114 * d[j + 2] as f64) as f32; }
    let mut s = vec![0f64; w1 * (h + 1)];
    for y in 0..h { let mut r = 0f64; for x in 0..w { r += ii[y * w + x] as f64; s[(y + 1) * w1 + x + 1] = s[y * w1 + x + 1] + r; } }
    let rad = (jround(rr * c.k) as i64).max(2) as usize;
    for y in 0..h { let y0 = y.saturating_sub(rad); let y1 = h.min(y + rad + 1);
        for x in 0..w { let x0 = x.saturating_sub(rad); let x1 = w.min(x + rad + 1);
            let m = (s[y1 * w1 + x1] - s[y0 * w1 + x1] - s[y1 * w1 + x0] + s[y0 * w1 + x0]) / ((x1 - x0) * (y1 - y0)) as f64;
            let v = 255.0 - ((ii[y * w + x] as f64 - m).abs() * 2.5).min(255.0); let j = (y * w + x) * 4; let q = clamp_u8(v); d[j] = q; d[j + 1] = q; d[j + 2] = q; } }
    c
}
/// lo que hace un ImageData al guardar un número: redondea y recorta a 0..255.
#[inline] pub fn clamp_u8(v: f64) -> u8 { if !(v > 0.0) { 0 } else if v >= 255.0 { 255 } else { jround(v) as u8 } }

/// ocrSkew: el giro de los renglones sin leer, por la nitidez de la proyección de los bordes horizontales.
pub fn skew(src: &Img) -> f64 {
    let k = 1f64.min(700.0 / src.w.max(src.h) as f64); let w = (jround(src.w as f64 * k) as usize).max(8); let h = (jround(src.h as f64 * k) as usize).max(8);
    let im = dibujar(src, w, h, [w as f64 / src.w as f64, 0.0, 0.0, h as f64 / src.h as f64, 0.0, 0.0], None);
    let d = &im.rgba; let mut ii = vec![0f32; w * h]; for i in 0..w * h { let j = i * 4; ii[i] = (0.299 * d[j] as f64 + 0.587 * d[j + 1] as f64 + 0.114 * d[j + 2] as f64) as f32; }
    let mut e: Vec<[f64; 3]> = Vec::new();
    for y in 1..h - 1 { for x in 0..w { let v = (ii[(y + 1) * w + x] - ii[(y - 1) * w + x]).abs() as f64; if v > 24.0 { e.push([x as f64 - w as f64 / 2.0, y as f64 - h as f64 / 2.0, v]); } } }
    let nb = ((w as f64).hypot(h as f64)).ceil() as usize + 2;
    let sharp = |a: f64| { let (c, s) = (a.cos(), a.sin()); let mut r = vec![0f64; nb]; for q in &e { let v = -s * q[0] + c * q[1] + nb as f64 / 2.0; r[v as i64 as usize] += q[2]; } let (mut s1, mut s2) = (0.0, 0.0); for q in &r { s1 += q; s2 += q * q; } if s1 != 0.0 { s2 / (s1 * s1) } else { 0.0 } };
    let mut best = 0.0; let mut bs = sharp(0.0);
    for t in -20..=20 { let v = sharp(t as f64 * D); if v > bs { bs = v; best = t as f64 * D; } }
    let c0 = best; let mut t = -0.9f64; while t <= 0.9 { let v = sharp(c0 + t * D); if v > bs { bs = v; best = c0 + t * D; } t += 0.15; }
    best
}

/// Un recorte enderezado de una línea (ocrCrop): su imagen, su tamaño y cómo volver al Original.
pub struct Recorte { pub cv: Img, pub w: usize, pub h: usize, pub pw: f64, pub ph: f64, pub scale: f64, cx: f64, cy: f64, ang: f64 }
impl Recorte {
    pub fn back(&self, x: f64, y: f64) -> [f64; 2] { let u = (x - self.w as f64 / 2.0) / self.scale; let v = (y - self.h as f64 / 2.0) / self.scale; let (c, s) = (self.ang.cos(), self.ang.sin()); [self.cx + c * u - s * v, self.cy + s * u + c * v] }
    pub fn inv(&self) -> Afin { let (c, s) = (self.ang.cos(), self.ang.sin()); let k = 1.0 / self.scale; let (hw, hh) = (self.w as f64 / 2.0, self.h as f64 / 2.0);
        Afin([c * k, s * k, -s * k, c * k, self.cx - c * k * hw + s * k * hh, self.cy - s * k * hw - c * k * hh]) }
    pub fn lienzo(&self, ang: f64) -> Lienzo2 { Lienzo2 { cv: self.cv.clone(), k: self.scale, ang, inv: self.inv() } }
    pub fn mapa(&self) -> Mapa { ink_map_img(&self.cv) }
}
fn mediana_u8(a: &mut Vec<u8>) -> u8 { a.sort(); if a.is_empty() { 255 } else { a[a.len() >> 1] } }
/// ocrCrop(P, padK, scale, padV).
pub fn crop(src: &Img, p: &Prop, pad_k: f64, scale: f64, pad_v: f64) -> Recorte {
    let pw = p.w + 2.0 * p.h * pad_k; let ph = p.h * (1.0 + 2.0 * pad_v);
    let w = (jround(pw * scale) as i64).max(1) as usize; let h = (jround(ph * scale) as i64).max(1) as usize;
    let mut l = Lienzo::nuevo(w, h); l.rellenar([255, 255, 255]);
    let (c, s) = ((-p.ang).cos(), (-p.ang).sin());
    l.imagen(src, [scale * c, scale * s, -scale * s, scale * c, w as f64 / 2.0 - scale * (c * p.cx - s * p.cy), h as f64 / 2.0 - scale * (s * p.cx + c * p.cy)]);
    if let Some(cl) = p.cut_l {
        let xc = jround((p.h * pad_k - cl) * scale);
        if xc > 0.0 { let d = l.leer(); let mut ch = [Vec::new(), Vec::new(), Vec::new()];
            for x in (xc as usize).min(w)..w { for y in [0, h - 1] { let j = (y * w + x) * 4; for k in 0..3 { ch[k].push(d.rgba[j + k]); } } }
            let m = [mediana_u8(&mut ch[0]), mediana_u8(&mut ch[1]), mediana_u8(&mut ch[2])];
            l.rect(0.0, 0.0, xc, h as f64, m); }
    }
    if !p.nbr.is_empty() {
        let d = l.leer(); let mut ch = [Vec::new(), Vec::new(), Vec::new()];
        for x in 0..w { for y in [0, h - 1] { let j = (y * w + x) * 4; for k in 0..3 { ch[k].push(d.rgba[j + k]); } } }
        for y in 0..h { for x in [0, w - 1] { let j = (y * w + x) * 4; for k in 0..3 { ch[k].push(d.rgba[j + k]); } } }
        let m = [mediana_u8(&mut ch[0]), mediana_u8(&mut ch[1]), mediana_u8(&mut ch[2])];
        let fw = |x: f64, y: f64| (w as f64 / 2.0 + scale * (c * (x - p.cx) - s * (y - p.cy)), h as f64 / 2.0 + scale * (s * (x - p.cx) + c * (y - p.cy)));
        let yc = h as f64 / 2.0 - scale * p.h / 2.0; let hc = scale * p.h;
        let polys: Vec<Vec<(f64, f64)>> = p.nbr.iter().map(|q| { let (c2, s2) = (q.ang.cos(), q.ang.sin()); let up = q.h / 2.0 + 0.15 * q.h; let dn = q.h / 2.0 + 0.35 * q.h; let hw = q.w / 2.0 + 0.2 * q.h;
            [(-hw, -up), (hw, -up), (hw, dn), (-hw, dn)].iter().map(|&(u, v)| fw(q.cx + c2 * u - s2 * v, q.cy + s2 * u + c2 * v)).collect() }).collect();
        l.poligonos_fuera_de_franja(&polys, yc, hc, m);
    }
    Recorte { cv: l.leer(), w, h, pw, ph, scale, cx: p.cx, cy: p.cy, ang: p.ang }
}

/// ocrAngle: el giro de la línea que deja su tinta más apilada por filas.
pub fn angle(src: &Img, p: &Prop) -> f64 {
    let k = 0.5f64.max(3f64.min(28.0 / p.h.max(1.0)));
    let sharp = |a: f64| { let mut q = p.clone(); q.ang = a; let t = crop(src, &q, 0.5, k, 0.5).mapa(); let (mut s1, mut s2) = (0.0, 0.0);
        for y in 0..t.h { let mut r = 0.0; for x in 0..t.w { r += t.ink[y * t.w + x] as f64; } s1 += r; s2 += r * r; } if s1 != 0.0 { s2 / (s1 * s1) } else { 0.0 } };
    let mut best = p.ang; let mut bs = sharp(p.ang);
    let mut d = -6.0f64; while d <= 6.0 { if d != 0.0 { let a = p.ang + d * D; let v = sharp(a); if v > bs { bs = v; best = a; } } d += 0.5; }
    let c = best; let mut d = -0.45f64; while d <= 0.45 { let a = c + d * D; let v = sharp(a); if v > bs { bs = v; best = a; } d += 0.075; }
    best
}

/// Nativo: ¿dibuja la línea igual de nítida con el giro de la página que con el suyo? Con un recorte justo (sin las
/// líneas vecinas, que pueden haber decidido el giro propio: un título de un color pegado a texto negro).
pub fn giro_pagina_vale(src: &Img, p: &Prop, a_pag: f64) -> bool {
    let k = 0.5f64.max(3f64.min(28.0 / p.h.max(1.0)));
    let sharp = |a: f64| { let mut q = p.clone(); q.ang = a; let t = crop(src, &q, 0.3, k, 0.08).mapa(); let (mut s1, mut s2) = (0.0, 0.0);
        for y in 0..t.h { let mut r = 0.0; for x in 0..t.w { r += t.ink[y * t.w + x] as f64; } s1 += r; s2 += r * r; } if s1 != 0.0 { s2 / (s1 * s1) } else { 0.0 } };
    sharp(a_pag) >= 0.97 * sharp(p.ang)
}
pub fn fams_de(cat: &[Arc<Familia>]) -> Vec<Fam> { cat.iter().map(Fam::de).collect() }

// ---------------------------------------------------------------- la medida de la fuente de una línea (ocrFit)

const OCR_DIA: &[(char, &str)] = &[('a', "á"), ('e', "é"), ('i', "í"), ('o', "ó"), ('u', "úü"), ('n', "ñ"), ('A', "Á"), ('E', "É"), ('I', "Í"), ('O', "Ó"), ('U', "ÚÜ"), ('N', "Ñ"), ('c', "ç"), ('C', "Ç")];
fn dia(c: char) -> &'static str { OCR_DIA.iter().find(|q| q.0 == c).map(|q| q.1).unwrap_or("") }
/// ocrBase: la letra sin su marca (á → a).
pub fn base_char(c: char) -> String { unicode_base(c) }
fn unicode_base(c: char) -> String {
    match c { 'á'|'à'|'â'|'ä'|'ã'|'å' => "a", 'é'|'è'|'ê'|'ë' => "e", 'í'|'ì'|'î'|'ï' => "i", 'ó'|'ò'|'ô'|'ö'|'õ' => "o", 'ú'|'ù'|'û'|'ü' => "u", 'ñ' => "n", 'ç' => "c", 'ý'|'ÿ' => "y",
        'Á'|'À'|'Â'|'Ä'|'Ã'|'Å' => "A", 'É'|'È'|'Ê'|'Ë' => "E", 'Í'|'Ì'|'Î'|'Ï' => "I", 'Ó'|'Ò'|'Ô'|'Ö'|'Õ' => "O", 'Ú'|'Ù'|'Û'|'Ü' => "U", 'Ñ' => "N", 'Ç' => "C", 'Ý' => "Y",
        _ => return crate::texto_norm::sin_marcas(&c.to_string()) }.to_string()
}
fn is_letter(s: &str) -> bool { s.chars().count() == 1 && s.chars().next().unwrap().is_alphabetic() }

pub fn up(c: &Cand, q: f64) -> Cand { Cand { size: c.size * q, sp: c.sp * q, x: c.x * q, y: c.y * q, ..c.clone() } }
fn with_text(cs0: &[char], i: usize, v: &str) -> String { let mut s: String = cs0[..i].iter().collect(); s.push_str(v); s.extend(cs0[i + 1..].iter()); s }

/// ocrVerify: lo leído contra la tinta con la fuente ya medida (espacios de más y de menos, comas y puntos, ordinales,
/// tildes, mayúsculas y cifras que se confunden por forma).
pub fn verify(c: &Cand, t: &Mapa, text: &str, gaps0: &[Hueco], k: f64, narrow: &[Hueco]) -> (Cand, String) {
    let mut best = c.clone(); let mut cur = text.to_string(); let mut gaps = gaps0.to_vec();
    let mut nr = narrow.to_vec(); nr.sort_by(|a, b| b.i.cmp(&a.i));
    for g in &nr {
        if char_at(&cur, g.i) != Some(' ') { continue; }
        let t2 = format!("{}{}", cs(&cur, 0, g.i), cs_from(&cur, g.i + 1)); let c2 = tp::refine(&best, t, &t2);
        if c2.sc > best.sc + 0.006 { best = c2; cur = t2; for q in gaps.iter_mut() { if q.i > g.i { q.i -= 1; } } }
    }
    let sp_w = tp::ancho(&best, " ", best.size) + best.sp;
    let mut gs = gaps.clone(); gs.sort_by(|a, b| b.i.cmp(&a.i));
    for g in &gs {
        let n = nch(&cur);
        if g.i == 0 || g.i >= n || char_at(&cur, g.i) == Some(' ') || char_at(&cur, g.i - 1) == Some(' ') || g.g * k < 0.55 * sp_w { continue; }
        let t2 = format!("{} {}", cs(&cur, 0, g.i), cs_from(&cur, g.i)); let c2 = tp::refine(&best, t, &t2);
        if c2.sc > best.sc + 0.02 { best = c2; cur = t2; }
    }
    if best.size / k >= 8.0 {
        let sz = best.size; let mut i = 1;
        while i + 1 < nch(&cur) {
            let ch: Vec<char> = cur.chars().collect();
            if (ch[i] == ',' || ch[i] == '.') && ch[i + 1] == ' ' && (ch[i - 1].is_alphanumeric()) {
                let v = if ch[i] == ',' { "." } else { "," }; let t2 = with_text(&ch, i, v);
                let (x0, x1) = tp::char_x(&best, &cur, i); let (y0, y1) = tp::char_x(&best, &t2, i); let a0 = x0.min(y0) - 0.06 * sz; let a1 = x1.max(y1) + 0.06 * sz;
                if tp::local(&best, t, &t2, a0, a1) - tp::local(&best, t, &cur, a0, a1) > 0.06 && tp::score(&best, t, &t2) > best.sc { cur = t2; best = tp::refine(&best, t, &cur); }
            }
            i += 1;
        }
    }
    // ordinales: (\d|N)(\.?)([°º?])( ?)(?=\p{L}|\d|$)
    {
        static RE_ORD: LazyLock<Regex> = LazyLock::new(|| re(r"([0-9]|N)(\.?)([°º?])( ?)"));
        let mut found: Option<(usize, usize)> = None; // en letras: inicio y largo
        for m in RE_ORD.find_iter(&cur) {
            let after = &cur[m.end()..]; let ok = after.is_empty() || after.chars().next().map(|c| c.is_alphabetic() || c.is_ascii_digit()).unwrap_or(false);
            if ok { found = Some((cur[..m.start()].chars().count(), m.as_str().chars().count())); break; }
            // como la búsqueda de JS, sin la marca: con el espacio opcional se prueba también sin él
            let s = m.as_str(); if s.ends_with(' ') { let a2 = &cur[m.end() - 1..]; if a2.chars().next().map(|c| c.is_alphabetic() || c.is_ascii_digit()).unwrap_or(false) { found = Some((cur[..m.start()].chars().count(), s.chars().count() - 1)); break; } }
        }
        if let Some((mi, ml)) = found {
            let pre = cs(&cur, 0, mi + 1); let post = cs_from(&cur, mi + ml);
            let sep: Vec<&str> = if !post.is_empty() && post.chars().next().unwrap().is_alphabetic() { vec![" ", ""] } else { vec![""] };
            let mut top: Option<(String, Cand)> = None;
            for mid in [".º", "º", "°"] { for sp2 in &sep { let t2 = format!("{pre}{mid}{sp2}{post}"); if t2 == cur { continue; } let c2 = tp::refine(&best, t, &t2); if top.as_ref().map(|q| c2.sc > q.1.sc).unwrap_or(true) { top = Some((t2, c2)); } } }
            if let Some((tt, cc)) = top { if cc.sc > best.sc + 0.003 { best = cc; cur = tt; } }
        }
    }
    let mut chars: Vec<char> = cur.chars().collect(); let mut changed = false;
    for i in 0..chars.len() {
        let b = base_char(chars[i]); if !is_letter(&b) { continue; }
        let bc = b.chars().next().unwrap(); let lo = bc.to_lowercase().next().unwrap(); let upc = bc.to_uppercase().next().unwrap();
        let cap = (i == 0 || chars[i - 1] == ' ') && "cosuvwxz".contains(lo) && bc == lo;
        let conf: &str = if best.size / k >= 28.0 && best.sc >= 0.6 { match chars[i] { 'l' => "i", 'i' => "l", 'I' => "l", _ => "" } } else { "" };
        let mut alts: Vec<char> = Vec::new(); let mut push = |c: char, v: &mut Vec<char>| if !v.contains(&c) { v.push(c) };
        push(bc, &mut alts); for c in dia(bc).chars() { push(c, &mut alts); }
        if cap { push(upc, &mut alts); for c in dia(upc).chars() { push(c, &mut alts); } }
        for c in conf.chars() { push(c, &mut alts); }
        if alts.len() < 2 { continue; }
        let joined: String = chars.iter().collect();
        let (x0, x1) = tp::char_x(&best, &joined, i); let pad = 0.08 * best.size; let s0 = tp::local(&best, t, &joined, x0 - pad, x1 + pad);
        let mut top = chars[i]; let mut top_sc = s0;
        let ii = |c: char| "iíIÍ".contains(c);
        for &v in &alts {
            if v == chars[i] { continue; }
            if ii(v) && ii(chars[i]) && best.size / k < 28.0 { continue; }
            let need = if (ii(v) && ii(chars[i])) || conf.contains(v) { if best.size / k >= 40.0 { 0.04 } else { 0.06 } } else { 0.025 };
            let t2 = with_text(&chars, i, &v.to_string()); let (y0, y1) = tp::char_x(&best, &t2, i); let a0 = x0.min(y0) - pad; let a1 = x1.max(y1) + pad;
            let base = if y0 == x0 && y1 == x1 { s0 } else { tp::local(&best, t, &joined, a0, a1) }; let s2 = tp::local(&best, t, &t2, a0, a1);
            if s2 - base > need && s2 - base > top_sc - s0 + 0.0 { top = v; top_sc = s0 + (s2 - base); }
        }
        if top != chars[i] { let t2 = with_text(&chars, i, &top.to_string()); let s1 = tp::score(&best, t, &t2); let c2 = if s1 > best.sc { Cand { sc: s1, ..best.clone() } } else { tp::refine(&best, t, &t2) }; if c2.sc > best.sc { chars[i] = top; best = c2; changed = true; } }
    }
    if best.size / k >= 28.0 && best.sc >= 0.6 {
        for i in 0..chars.len() {
            let alt = match chars[i] { '1' => "+7", '5' => "96", '9' => "5", '6' => "5", '7' => "1", '8' => "3", '3' => "8", '0' => "8", _ => continue };
            if alt.contains('+') && i > 0 && chars[i - 1] != ' ' && chars[i - 1] != '(' { continue; }
            let joined: String = chars.iter().collect(); let (x0, x1) = tp::char_x(&best, &joined, i); let pad = 0.08 * best.size; let mut top = chars[i]; let mut gain = 0.0;
            for v in alt.chars() {
                if v == '+' && !chars.get(i + 1).map(|c| c.is_ascii_digit()).unwrap_or(false) { continue; }
                let t2 = with_text(&chars, i, &v.to_string()); let (y0, y1) = tp::char_x(&best, &t2, i); let a0 = x0.min(y0) - pad; let a1 = x1.max(y1) + pad;
                let d = tp::local(&best, t, &t2, a0, a1) - tp::local(&best, t, &joined, a0, a1); if d > 0.05 && d > gain { gain = d; top = v; }
            }
            if top != chars[i] { let t2 = with_text(&chars, i, &top.to_string()); let s1 = tp::score(&best, t, &t2); let c2 = if s1 > best.sc { Cand { sc: s1, ..best.clone() } } else { tp::refine(&best, t, &t2) }; if c2.sc > best.sc { chars[i] = top; best = c2; changed = true; } }
        }
    }
    if changed { cur = chars.iter().collect(); best = tp::refine(&best, t, &cur); }
    (best, cur)
}

/// Lo que mide ocrFit de una línea, en px del Original.
#[derive(Clone)]
pub struct Fuente { pub fam: Arc<Familia>, pub wt: u16, pub src: char, pub size: f64, pub sp: f64, pub x: f64, pub y: f64, pub ang: f64, pub fill: String, pub sg: f64, pub sg_px: f64,
    pub cand: Vec<(String, u16, f64)>, pub bg: String, pub sc: f64, pub text: String, pub wsc: Option<Vec<f64>>, pub part: Option<String>, pub list: Vec<String>,
    /// cursiva (la decide afinar::elegir; la lectura de la web no la mira)
    pub it: bool,
    /// nativo: espacio de más tras cada espacio entre palabras, en píxeles (texto justificado); 0 en la web
    pub ws: f64,
    /// nativo: escala horizontal de la fuente (1 = tal cual; el Tz de un PDF, la escala horizontal de Photoshop)
    pub esc: f64 }
impl Fuente {
    pub fn nombre(&self) -> &str { &self.fam.nombre }
    /// La cara con la que se dibuja la línea: la familia en su grosor y estilo (o los más cercanos que tenga), con su
    /// escala horizontal.
    pub fn cara(&self) -> Option<Arc<crate::fuentes::Cara>> { self.fam.cara_cerca(self.wt, self.it).map(|c| c.escalada(self.esc)) }
}

#[derive(Clone, Default)]
pub struct OpcFit<'a> { pub fams: Option<&'a [Fam]>, pub sigma_px: Option<f64>, pub nfam: Option<usize>, pub verify: Option<bool>, pub gaps: Option<Vec<Hueco>>, pub narrow: Option<Vec<Hueco>>, pub sub: bool }

pub fn fit(src: &Img, p: &Prop, text0: &str, opt: &OpcFit, todas: &[Fam]) -> Option<Fuente> {
    let fams = opt.fams.unwrap_or(todas);
    let cr = crop(src, p, 0.35, 1.0, 0.35);
    let r = tp::fit_text(&cr.cv, 0.0, 0.0, cr.w as f64, cr.h as f64, text0, fams, false);
    if r.list.is_empty() { return None; }
    let ks = 1f64.max(4f64.min(60.0 / p.h.max(1.0)).min(1400.0 / (cr.w as f64).max(1.0)));
    let cs_ = if ks > 1.01 { crop(src, p, 0.35, ks, 0.35) } else { crop(src, p, 0.35, 1.0, 0.35) };
    let ts = cs_.mapa(); let im = tp::ink_mass(&cs_.cv, &ts); let ink_m = im.m; let qs = ks / r.k;
    let sg = match opt.sigma_px { Some(s) => s * ks, None => tp::sigma(&tp::refine(&up(&r.list[0], qs), &ts, text0), &ts, text0, &im) };
    let fr = im.frac; let mass = |c: &Cand| tp::mass(c, &ts, text0, sg, fr);
    let mut pick: Option<(Cand, f64, f64)> = None; let mut cand: Vec<(String, u16, f64)> = Vec::new();
    let mut fam_order: Vec<Arc<Familia>> = Vec::new(); for c in &r.list { if !fam_order.iter().any(|f| Arc::ptr_eq(f, &c.fam)) { fam_order.push(c.fam.clone()); } }
    for fam in fam_order.iter().take(opt.nfam.unwrap_or(6)) {
        let b0 = up(r.list.iter().find(|c| Arc::ptr_eq(&c.fam, fam)).unwrap(), qs);
        let wts: Vec<u16> = fams.iter().find(|x| Arc::ptr_eq(&x.f, fam)).map(|f| f.wts.clone()).unwrap_or(vec![b0.wt]);
        let mut near: Vec<(u16, f64)> = wts.iter().map(|&wt| (wt, (ink_m / mass(&b0.con_wt(wt)).max(1e-6)).ln().abs())).collect();
        near.sort_by(|x, y| x.1.partial_cmp(&y.1).unwrap()); near.truncate(2);
        let mut fb: Option<(Cand, f64)> = None;
        for n in &near { let c = tp::refine(&b0.con_wt(n.0), &ts, text0); let me = (ink_m / mass(&c).max(1e-6)).ln().abs();
            if fb.as_ref().map(|f| me < f.1 - 0.02 || (me < f.1 + 0.02 && c.sc > f.0.sc)).unwrap_or(true) { fb = Some((c, me)); } }
        let (fc, fme) = fb.unwrap();
        let fsc = if sg > 0.0 { tp::soft(&tp::rendered(&fc, &ts, text0, sg, fr).0, &im.t) } else { fc.sc };
        let v = fsc - (fme - 0.08).max(0.0) * 0.5 + if fc.src == 's' { -0.04 } else { 0.0 };
        cand.push((fam.nombre.clone(), fc.wt, v));
        if pick.as_ref().map(|p| v > p.2).unwrap_or(true) { pick = Some((fc, fme, v)); }
    }
    let (pc, _, _) = pick?;
    let kk = 1f64.max(6f64.min(120.0 / p.h.max(1.0)).min(2400.0 / (cr.w as f64).max(1.0)));
    let cb = if kk > 1.01 { crop(src, p, 0.35, kk, 0.35) } else { crop(src, p, 0.35, 1.0, 0.35) };
    let t = cb.mapa();
    let mut best = tp::refine(&up(&pc, kk / ks), &t, text0);
    if let Some(c0) = r.list.iter().find(|c| Arc::ptr_eq(&c.fam, &pc.fam) && c.wt == pc.wt) { let b2 = tp::refine(&up(c0, kk / r.k), &t, text0); if b2.sc > best.sc { best = b2; } }
    let mut text = text0.to_string();
    if best.sc < 0.5 && !opt.sub { if let Some(ws) = &p.words { if ws.len() >= 2 {
        let cmax = ws.iter().map(|w| w.conf).fold(f64::NEG_INFINITY, f64::max); let ok = |w: &PPal| w.conf >= 90f64.min(cmax - 6.0) && w.conf >= 70.0;
        let mut run: Option<(usize, usize, usize)> = None; let mut i = 0;
        while i < ws.len() { if !ok(&ws[i]) { i += 1; continue; } let mut j = i; while j + 1 < ws.len() && ok(&ws[j + 1]) { j += 1; } let n: usize = ws[i..=j].iter().map(|w| nch(&w.t)).sum(); if run.map(|r| n > r.2).unwrap_or(true) { run = Some((i, j, n)); } i = j + 1; }
        if let Some((ri, rj, rn)) = run { if rn >= 4 && !(ri == 0 && rj == ws.len() - 1) {
            let sub = &ws[ri..=rj]; let st = sub.iter().map(|w| w.t.as_str()).collect::<Vec<_>>().join(" "); let a = sub[0].a; let b = sub[sub.len() - 1].b; let du = (a + b) / 2.0 - p.w / 2.0; let (c, sn) = (p.ang.cos(), p.ang.sin());
            let p1 = Prop { cx: p.cx + c * du, cy: p.cy + sn * du, w: b - a, words: None, gaps: vec![], narrow: vec![], ..p.clone() };
            let o1 = OpcFit { sub: true, verify: Some(false), ..opt.clone() };
            if let Some(f1) = fit(src, &p1, &st, &o1, todas) { if f1.sc > best.sc + 0.1 {
                let pre = ws[..ri].iter().map(|w| w.t.as_str()).collect::<Vec<_>>().join(" ") + if ri > 0 { " " } else { "" };
                let adv = if !pre.is_empty() { f1.fam.cara(f1.wt).map(|k| k.ancho(&pre, f1.size, 0.0)).unwrap_or(0.0) + f1.sp * nch(&pre) as f64 } else { 0.0 };
                return Some(Fuente { text: text0.to_string(), x: f1.x - c * adv, y: f1.y - sn * adv, wsc: None, part: Some(st), ..f1 });
            } }
        } }
    } } }
    if opt.verify != Some(false) {
        let g = opt.gaps.clone().unwrap_or_else(|| p.gaps.clone()); let n = opt.narrow.clone().unwrap_or_else(|| p.narrow.clone());
        let (c2, t2) = verify(&best, &t, &text, &g, kk, &n); best = c2; text = t2;
    }
    let mut wsc = Vec::new();
    { let mut i = 0usize; for w in text.split(' ') { let n = nch(w); if n > 0 { let a = tp::char_x(&best, &text, i).0; let b = tp::char_x(&best, &text, i + n - 1).1; wsc.push(tp::local(&best, &t, &text, a, b)); } i += n + 1; } }
    let size = best.size / kk; let sp = best.sp / kk; let p0 = cb.back(best.x, best.y);
    let mut fg = im.fg;
    if sg > 0.0 { let pk = 0.35f64.max(tp::rendered(&up(&best, ks / kk), &ts, &text, sg, fr).1); if pk < 0.98 { for i in 0..3 { fg[i] = jround(ts.bg[i] + (fg[i] - ts.bg[i]) / pk).clamp(0.0, 255.0); } } }
    cand.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap());
    Some(Fuente { fam: best.fam.clone(), wt: best.wt, src: best.src, size, sp, x: p0[0], y: p0[1], ang: p.ang, fill: tp::hex(fg), sg, sg_px: sg / ks, cand, bg: tp::hex(t.bg), sc: best.sc, text,
        wsc: Some(wsc), part: None, list: r.list.iter().map(|c| format!("{} {}", c.fam.nombre, c.wt)).collect() , it: false, ws: 0.0, esc: 1.0})
}

/// ocrLeadColor: cuánto se aparta el color de la primera palabra del de las demás (un icono suele ir en otro color).
pub fn lead_color(src: &Img, p: &Prop) -> (f64, f64) {
    let Some(w) = &p.words else { return (0.0, 0.0) }; if w.len() < 2 { return (0.0, 0.0); }
    let pad = 0.2; let sc = 1f64.max(3f64.min(30.0 / p.h.max(1.0))); let cr = crop(src, p, pad, sc, 0.15); let t = cr.mapa();
    let px = &cr.cv.rgba; let x0 = p.h * pad; let bg = t.bg;
    let vec_ = |a: f64, b: f64| -> Option<[f64; 3]> {
        let i0 = ((x0 + a) * sc).floor().max(0.0) as usize; let i1 = (((x0 + b) * sc).ceil() as i64).min(cr.w as i64).max(0) as usize; let mut qs: Vec<usize> = Vec::new();
        for y in 0..cr.h { for x in i0..i1 { let q = y * cr.w + x; if t.ink[q] > 0.2 { qs.push(q); } } }
        if qs.len() < 6 { return None; }
        qs.sort_by(|&m, &n| t.ink[n].partial_cmp(&t.ink[m]).unwrap());
        let top = &qs[..4usize.max((qs.len() as f64 * 0.25).ceil() as usize)]; let mut acc = [0f64; 3];
        for &q in top { for c in 0..3 { acc[c] += px[q * 4 + c] as f64 - bg[c]; } }
        Some([acc[0] / top.len() as f64, acc[1] / top.len() as f64, acc[2] / top.len() as f64]) };
    let (Some(a1), Some(b1)) = (vec_(w[0].a, w[0].b), vec_(w[1].a, w[w.len() - 1].b)) else { return (0.0, 0.0) };
    let na = (a1[0] * a1[0] + a1[1] * a1[1] + a1[2] * a1[2]).sqrt(); let nb = (b1[0] * b1[0] + b1[1] * b1[1] + b1[2] * b1[2]).sqrt();
    let csn = (a1[0] * b1[0] + a1[1] * b1[1] + a1[2] * b1[2]) / (na * nb).max(1e-6);
    (((a1[0] - b1[0]).powi(2) + (a1[1] - b1[1]).powi(2) + (a1[2] - b1[2]).powi(2)).sqrt(), csn.clamp(-1.0, 1.0).acos() * 180.0 / PI)
}
fn icon_color(l: (f64, f64)) -> bool { l.1 > 6.0 || l.0 > 30.0 }
static RE_ICON0: LazyLock<Regex> = LazyLock::new(|| re(r"^(?:[^\p{L}\p{N}]+|\p{L}{1,2}|\p{N})$"));
static RE_L2: LazyLock<Regex> = LazyLock::new(|| re(r"\p{L}{2}"));
static RE_N0: LazyLock<Regex> = LazyLock::new(|| re(r"^\p{N}"));

/// ocrFitBest: la medida de la línea y, si empieza por un icono suelto, la de la línea sin él (gana la que encaja).
pub fn fit_best(src: &Img, rp: &mut Prop, text: &str, todas: &[Fam], fams: Option<&[Fam]>, sigma_px: Option<f64>) -> Option<Fuente> {
    let opt = OpcFit { fams, sigma_px, ..Default::default() };
    let f = fit(src, rp, text, &opt, todas);
    if rp.alt.is_none() || text != rp.text || f.is_none() { return f; }
    let f = f.unwrap(); let alt = rp.alt.clone().unwrap();
    let mk_p2 = |rp: &Prop| { let (c, s) = (rp.ang.cos(), rp.ang.sin()); let mut p2 = rp.clone(); p2.w = rp.w - alt.dx; p2.cx = rp.cx + c * alt.dx / 2.0; p2.cy = rp.cy + s * alt.dx / 2.0;
        p2.words = rp.words.as_ref().map(|ws| ws[1..].iter().map(|q| PPal { a: q.a - alt.dx, b: q.b - alt.dx, ..q.clone() }).collect()); p2.cut_l = Some(0.12 * rp.h); p2 };
    let w00 = rp.text.split(' ').next().unwrap_or("").to_string();
    if RE_ICON0.is_match(&w00) && icon_color(lead_color(src, rp)) {
        let p2 = mk_p2(rp); let o2 = OpcFit { gaps: Some(alt.gaps.clone()), narrow: Some(alt.narrow.clone()), ..opt.clone() };
        if let Some(f2) = fit(src, &p2, &alt.text, &o2, todas) {
            // nativo: una letra suelta encima de una imagen («W here» sobre una hoja) no es un icono si la línea con ella dibuja mejor la tinta
            if std::env::var_os("RECREAR_SIN_PRIMERA").is_none() && w00.chars().all(|c| c.is_alphabetic()) && crate::afinar::mejor_texto(src, &f, &f2) == Some(true) { return Some(f); }
            *rp = p2; rp.text = alt.text.clone(); rp.gaps = alt.gaps.clone(); rp.narrow = alt.narrow.clone(); rp.alt = None; rp.icon = Some(w00); return Some(f2); }
    }
    let Some(wsc) = f.wsc.clone() else { return Some(f) }; if wsc.len() < 2 { return Some(f); }
    let mut rest = wsc[1..].to_vec(); rest.sort_by(|a, b| a.partial_cmp(b).unwrap()); let medv = rest[rest.len() >> 1];
    let w0 = w00.clone(); let next = alt.text.clone(); let bad = wsc[0] < 0.7 * medv;
    let sym = !RE_LN.is_match(&w0) && !RE_N0.is_match(&next); let one = nch(&w0) == 1 || !RE_L2.is_match(&w0); let far = alt.gr >= 1.4;
    if !bad && !sym && !(one && far) && !one { return Some(f); }
    let p2 = mk_p2(rp); let o2 = OpcFit { gaps: Some(alt.gaps.clone()), narrow: Some(alt.narrow.clone()), ..opt.clone() };
    let f2 = fit(src, &p2, &alt.text, &o2, todas);
    let Some(f2) = f2 else { return Some(f) };
    if !bad && !sym && !(one && far) && !(f2.sc > f.sc + 0.02) { return Some(f); }
    // nativo: una primera palabra de letras («I», «A») solo se quita si la línea sin ella dibuja mejor la tinta
    if std::env::var_os("RECREAR_SIN_PRIMERA").is_none() && !w0.is_empty() && w0.chars().all(|c| c.is_alphabetic()) && nch(&w0) <= 2 {
        if crate::afinar::mejor_texto(src, &f, &f2) == Some(true) { return Some(f); }
    }
    *rp = p2; rp.text = alt.text.clone(); rp.gaps = alt.gaps.clone(); rp.narrow = alt.narrow.clone(); rp.alt = None; Some(f2)
}

// ---- ocrDetect: la lectura de toda la página (sin el paso de la IA)
fn an(c: char) -> bool { c.is_alphabetic() || c.is_numeric() }
fn n_an(s: &str) -> usize { s.chars().filter(|c| an(*c)).count() }
fn h_of(l0: &[TLin]) -> f64 {
    let mut hs: Vec<f64> = Vec::new();
    for l in l0 { if l.conf > 50.0 { for w in &l.words { let ss: Vec<f64> = w.s.iter().filter(|q| q.t.chars().any(an) && q.h > 0.0).map(|q| q.h).collect();
        if !ss.is_empty() { hs.extend(ss); } else { hs.push(w.b.y1 as f64 - w.b.y0 as f64); } } } }
    hs.sort_by(|a, b| a.partial_cmp(b).unwrap()); if hs.is_empty() { 30.0 } else { hs[hs.len() >> 1] }
}
struct Rico { q: f64, bad: bool, psm: Option<i32> }
fn rich(l0: &[TLin]) -> Rico { let (mut q, mut n1) = (0.0, 0usize);
    for l in l0 { let n: usize = l.words.iter().map(|w| n_an(&w.t)).sum(); if n <= 2 { n1 += 1; } else if l.conf > 50.0 { q += n as f64 * l.conf / 100.0; } }
    Rico { q, bad: !l0.is_empty() && n1 as f64 > 0.5 * l0.len() as f64, psm: None } }
fn props(l: &[TLin]) -> Vec<Prop> { l.iter().map(propose).filter(|p| !p.text.trim().is_empty()).collect() }
pub fn vecinas(p: &[Prop]) -> Vec<Vec<Vecina>> {
    p.iter().enumerate().map(|(i, a)| p.iter().enumerate().filter(|(j, q)| *j != i && (q.cy - a.cy).abs() < 2.5 * a.h.max(q.h) && q.cx + q.w / 2.0 > a.cx - a.w / 2.0 - a.h && q.cx - q.w / 2.0 < a.cx + a.w / 2.0 + a.h)
        .map(|(_, q)| Vecina { cx: q.cx, cy: q.cy, w: q.w, h: q.h, ang: q.ang }).collect()).collect()
}
/// Devuelve las líneas leídas y el k de la lectura.
pub fn detect(src: &Img, lec: &mut Lector) -> (Vec<Prop>, f64) {
    crate::lienzo::con_sk(src, || {
    let big = src.w.max(src.h) as f64; let k1 = 0.5f64.max(2f64.min(2000.0 / big));
    let mut c = canvas(src, k1, 0.0); let mut l = leer(lec, &c, 3);
    let hm = h_of(&l);
    let mut k = k1; if hm < 22.0 && k1 * 30.0 / hm * big <= 6000.0 { k = 4f64.min(k1 * 30.0 / hm); c = canvas(src, k, 0.0); l = leer(lec, &c, 3); }
    let _ = &c;
    let mut p = props(&l);
    let mut angs: Vec<f64> = l.iter().filter(|x| x.conf > 50.0 && x.words.iter().map(|w| nch(&w.t)).sum::<usize>() >= 5).map(|x| x.ang).collect();
    angs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mut am = if angs.is_empty() { 0.0 } else { angs[angs.len() >> 1] };
    if am.abs() <= 0.6 * D && angs.len() < 3 { let sk = skew(src); if sk.abs() > 1.5 * D { am = sk; } }
    let mut a_read = 0.0;
    if am.abs() > 0.6 * D {
        let mut c2 = canvas(src, k, am); let mut l2 = leer(lec, &c2, 3); let mut r2 = rich(&l2);
        if r2.q < 25.0 || r2.bad { for (da, psm) in [(0.5, 3), (-0.5, 3), (0.0, 11)] {
            let c3 = if da != 0.0 { canvas(src, k, am + da * D) } else { Lienzo2 { cv: c2.cv.clone(), k: c2.k, ang: c2.ang, inv: c2.inv.clone() } };
            let l3 = leer(lec, &c3, psm); let r3 = rich(&l3);
            if r3.q > r2.q && !r3.bad { c2 = c3; l2 = l3; r2 = Rico { psm: Some(psm), ..r3 }; }
            if r2.q >= 25.0 && !r2.bad { break; } } }
        let hm2 = h_of(&l2);
        if k == k1 && angs.is_empty() && hm2 < 22.0 && k1 * 30.0 / hm2 * big <= 6000.0 {
            k = 4f64.min(k1 * 30.0 / hm2);
            let c4 = canvas(src, k, c2.ang); let l4 = leer(lec, &c4, r2.psm.unwrap_or(3)); let r4 = rich(&l4); if r4.q >= r2.q { c2 = c4; l2 = l4; }
        }
        p = merge(p, props(&l2)); a_read = c2.ang;
    }
    { let cn = norm_canvas(canvas(src, k, a_read), 20f64.max(0.05 * src.w.min(src.h) as f64));
      let pn: Vec<Prop> = props(&leer(lec, &cn, 3)).into_iter().filter(|q| q.conf >= 70.0 && n_an(&q.text) >= 3).collect();
      if !pn.is_empty() { p = merge(p, pn); } }
    let mut p = join(p);
    let angs: Vec<f64> = { use rayon::prelude::*; p.par_iter().map(|q| angle(src, q)).collect() };
    for (q, a) in p.iter_mut().zip(angs) { q.ang = a; }
    for i in 0..p.len() {
        if p[i].conf >= 80.0 || nch(&p[i].text) < 3 { continue; }
        let pp = p[i].clone(); let sc = 1f64.max(4f64.min(40.0 / pp.h.max(1.0)));
        let mut best: Option<Prop> = None;
        for (ph, pv) in [(0.6, 0.6), (1.2, 0.3)] {
            let cr = crop(src, &pp, ph, sc, pv); let t = cr.mapa(); let mut cn = Img::nueva(cr.w, cr.h);
            for q in 0..t.ink.len() { let v = (255.0 * (1.0 - (t.ink[q] as f64 / 0.75).min(1.0))) as f64; let v = clamp_u8(v); let j = q * 4; cn.rgba[j] = v; cn.rgba[j + 1] = v; cn.rgba[j + 2] = v; cn.rgba[j + 3] = 255; }
            for cv in [&cr.cv, &cn] { for psm in [7, 6] {
                let c3 = Lienzo2 { cv: cv.clone(), k: sc, ang: pp.ang, inv: cr.inv() };
                let l3: Vec<TLin> = leer(lec, &c3, psm).into_iter().filter(|x| !x.words.is_empty()).collect();
                if l3.is_empty() { continue; }
                let dy = |x: &TLin| ((x.bb.y0 as f64 + x.bb.y1 as f64) / 2.0 - cr.h as f64 / 2.0).abs();
                let mut l3b = &l3[0]; for x in &l3[1..] { if dy(x) < dy(l3b) { l3b = x; } }
                if (l3b.bb.y0 as f64) > cr.h as f64 / 2.0 || (l3b.bb.y1 as f64) < cr.h as f64 / 2.0 { continue; }
                let p3 = propose(l3b);
                if !p3.text.trim().is_empty() && nch(&p3.text) as f64 >= 0.6 * nch(&pp.text) as f64 && best.as_ref().map_or(true, |b| p3.conf > b.conf) { best = Some(p3); }
            } }
        }
        if let Some(mut b) = best { if b.conf > pp.conf + 8.0 { b.ang = angle(src, &b); b.reread = Some(pp.text.clone()); p[i] = b; } }
    }
    let nb = vecinas(&p); for (q, n) in p.iter_mut().zip(nb) { q.nbr = n; }
    (p, k)
})
}

#[cfg(test)]
mod pruebas_web {
    use super::junta_web;
    #[test]
    fn junta() {
        assert_eq!(junta_web("rventura@ejemplo. com"), "rventura@ejemplo.com");
        assert_eq!(junta_web("WWW . ejemplo. mx"), "www.ejemplo.mx");
        assert_eq!(junta_web("Correo: ana@x.com. Es urgente"), "Correo: ana@x.com. Es urgente");
        assert_eq!(junta_web("escribe a ana@x .es hoy"), "escribe a ana@x.es hoy");
        assert_eq!(junta_web("Visita www.ejemplo.com"), "Visita www.ejemplo.com");
        assert_eq!(junta_web("Hola. Adiós"), "Hola. Adiós");
    }
}
