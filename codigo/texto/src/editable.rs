//! La capa editable del documento, como la de index.html: las cajas de texto (tbox) con su maquetación exacta
//! (tbLayK, tbLay), la caja de cada línea leída (ocrBox, ocrAnchors, docAnchors, docParaBox, docRoom), las letras de la
//! recreación que forma cada línea (ocrLetters, ocrHalo, ocrHoles), docMaterialize, docSetVar (con las cuentas en cascada),
//! docSetText, docFitBox, docValidate (las 8 comprobaciones) y docJSON. Lo que no cambias se ve tal cual la recreación
//! (la caja limpia no se pinta); lo que cambias sale con su fuente medida y sus letras viejas pasan a una capa oculta.
//! Los índices son de caracteres (la web usa UTF-16; para el texto latino es lo mismo).
mod cuadricula;
pub(crate) mod estado;
pub use estado::Perfiles;
pub(crate) mod trazado;
pub use trazado::matriz_caja;
use crate::analisis::{num_fmt, Analisis, Linea, NumFmt, Relacion, Tipo};
use crate::fuentes::{Cara, Catalogo};
use crate::texto_norm::norm;
use recrear_nucleo::jsm;
use recrear_nucleo::nucleo::{Node, Result_};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

fn tf(v: f64, d: usize) -> f64 { jsm::to_fixed(v, d).parse().unwrap_or(v) }
fn rgb(h: &str) -> [f64; 3] { if h.len() < 7 { return [0.0; 3]; } [1, 3, 5].map(|i| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(0) as f64) }
fn cdist(p: [f64; 3], q: [f64; 3]) -> f64 { (p[0] - q[0]).abs().max((p[1] - q[1]).abs()).max((p[2] - q[2]).abs()) }
fn med(a: &[f64]) -> f64 { let mut b: Vec<f64> = a.iter().copied().filter(|v| v.is_finite()).collect(); b.sort_by(|p, q| p.partial_cmp(q).unwrap()); if b.is_empty() { 0.0 } else { b[b.len() >> 1] } }
fn nch(s: &str) -> usize { s.chars().count() }
fn sl(s: &str, a: usize, b: usize) -> String { s.chars().skip(a).take(b.saturating_sub(a)).collect() }
fn sl_from(s: &str, a: usize) -> String { s.chars().skip(a).collect() }
fn fmt1(v: f64) -> String { let t = jsm::to_fixed(v, 1); t.replace('.', ",") }

/// docFNV: FNV-1a de 32 bits sobre las unidades UTF-16, en base 36 con 7 cifras.
pub fn fnv(s: &str) -> String {
    let mut h: u32 = 0x811c9dc5;
    for u in s.encode_utf16() { h ^= u as u32; h = h.wrapping_mul(0x01000193); }
    let mut v = h as u64; let mut d = Vec::new();
    if v == 0 { d.push(b'0'); }
    while v > 0 { let r = (v % 36) as u8; d.push(if r < 10 { b'0' + r } else { b'a' + r - 10 }); v /= 36; }
    while d.len() < 7 { d.push(b'0'); }
    d.reverse(); String::from_utf8(d).unwrap()
}

// ------------------------------------------------------------------------------------------------ las cajas de texto
#[derive(Clone, Debug, PartialEq)]
#[derive(serde::Serialize,serde::Deserialize)]
pub struct Giro { pub dx: f64, pub dy: f64, pub rot: f64 }
#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize,serde::Deserialize)]
pub struct Tramo { pub role: String, pub start: usize, pub end: usize, pub variable: String }
#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize,serde::Deserialize)]
pub struct Sem { pub role: String, pub block: String, pub confidence: f64, #[serde(deserialize_with="crate::editable::estado::etiqueta")] pub source: crate::editable::estado::Etiqueta, pub ocr_confidence: f64, pub font_match: f64, pub spans: Vec<Tramo>, pub variables: Vec<String>, #[serde(deserialize_with="crate::editable::estado::opcional")] pub review: Option<crate::editable::estado::Etiqueta> }
#[derive(Clone, Debug)]
#[derive(serde::Serialize,serde::Deserialize)]
pub struct Edicion { pub editable: bool, pub preserve_font: bool, pub preserve_color: bool, pub preserve_position: bool, #[serde(deserialize_with="crate::editable::estado::etiqueta")] pub overflow_policy: crate::editable::estado::Etiqueta, pub locked: bool, pub min_size: Option<f64> }
impl Default for Edicion { fn default() -> Self { Edicion { editable: true, preserve_font: true, preserve_color: true, preserve_position: true, overflow_policy: "review", locked: false, min_size: None } } }
/// El sitio que tiene una caja para crecer (docRoom), en los ejes del documento.
#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize,serde::Deserialize)]
pub struct Sitio { pub left: f64, pub right: f64, pub below: f64, pub u0: f64, pub u1: f64, pub top: f64, pub bot: f64, pub size: f64, pub v1: f64 }
/// La línea medida de la que sale una caja: su caja leída (P) y el tamaño y los colores de su fuente.
#[derive(Clone, Debug)]
#[derive(serde::Serialize,serde::Deserialize)]
pub struct Geo { pub p: [f64; 5], pub size: f64, pub fill: String, pub bg: String }

#[derive(Clone, Debug)]
#[derive(serde::Serialize,serde::Deserialize)]
pub struct Caja {
    pub id: String, pub uid: String, pub z: f64, pub layer: u8, #[serde(deserialize_with="crate::editable::estado::etiqueta")] pub by: crate::editable::estado::Etiqueta, pub del: bool, pub bb: [f64; 4],
    pub x: f64, pub y: f64, #[serde(deserialize_with="crate::editable::estado::etiqueta")] pub anchor: crate::editable::estado::Etiqueta, pub max_width: f64, pub lead: f64, pub font: String, pub wt: u16, pub it: bool,
    /// Centésimas del peso solicitado. None conserva la cara discreta y su perfil de rasterización.
    pub peso_fino: Option<u32>,
    pub size: f64, pub fill: String, pub tracking: f64, pub shift: f64, pub segs: Vec<String>, pub t: Option<Giro>,
    /// nativo: espacio de más tras cada espacio entre palabras, en píxeles al cuerpo de la caja (texto justificado)
    pub ws: f64,
    /// nativo: el ancho de una línea justificada (al cuerpo de la caja); si es > 0, el espacio entre palabras se ajusta
    /// para que el texto, cambiado o no, ocupe ese ancho (como un párrafo justificado)
    pub justo: f64,
    /// nativo: escala horizontal de la fuente (1 = tal cual): la caja mide, maqueta y dibuja con la cara estrechada o
    /// ensanchada, y el SVG la lleva como una transformación del texto (que sigue siendo texto editable)
    pub esc: f64,
    pub(crate) raster: Option<cuadricula::Perfil>,
    #[serde(deserialize_with="crate::editable::estado::opcional")] pub fit: Option<crate::editable::estado::Etiqueta>, pub min_size: f64, pub max_h: f64, #[serde(deserialize_with="crate::editable::estado::opcional")] pub valign: Option<crate::editable::estado::Etiqueta>,
    // lo del documento
    pub sem: Sem, pub edit: Edicion, pub doc_low: bool, pub doc_text: Vec<String>, pub doc_offs: Vec<usize>, pub doc_letters: usize,
    pub doc_room: Option<Sitio>, pub doc_clean: bool, pub doc_sig: String, pub doc_free: bool, pub doc_merged: Option<String>, pub doc_geo: Vec<Geo>, pub is_doc: bool,
}
impl Caja {
    pub fn nueva(x: f64, y: f64, font: &str, wt: u16, size: f64, fill: &str, tracking: f64, text: &str) -> Caja {
        Caja { raster: None, id: String::new(), uid: String::new(), z: 0.0, layer: CAPA_TEXTOS, by: "ocr", del: false, bb: [0.0; 4], x, y, anchor: "left", max_width: 0.0, lead: 1.2,
            font: font.into(), wt, peso_fino: None, it: false, size, fill: fill.into(), tracking, shift: 0.0, segs: vec![text.into()], t: None, ws: 0.0, justo: 0.0, esc: 1.0, fit: None, min_size: 0.0, max_h: 0.0, valign: None,
            sem: Sem::default(), edit: Edicion::default(), doc_low: false, doc_text: vec![], doc_offs: vec![], doc_letters: 0, doc_room: None, doc_clean: false, doc_sig: String::new(),
            doc_free: false, doc_merged: None, doc_geo: vec![], is_doc: false }
    }
    pub fn peso(&self) -> f64 { self.peso_fino.map_or(self.wt as f64, |v| v as f64 / 100.0) }
    pub fn fijar_peso(&mut self, peso: f64) {
        if !peso.is_finite() { return; }
        let unidades = (peso.clamp(1.0, 1000.0) * 100.0).round() as u32;
        self.peso_fino = Some(unidades);
        self.wt = ((unidades + 50) / 100) as u16;
        self.raster = None;
    }
    pub fn plain(&self) -> String { self.segs.concat() }
    /// docSig: lo que, si cambia, hace que la caja deje de ser la línea original
    pub fn sig(&self) -> String {
        format!("{:?}|{:?}|{:?}|{:?}", (self.x, self.y, self.anchor, self.max_width, self.lead, &self.font, self.wt, self.peso_fino, self.it), (self.size, &self.fill, self.tracking, self.shift, self.ws, self.justo,
            self.fit, self.min_size, self.max_h, self.valign), (self.del, &self.segs, self.t.as_ref().filter(|t| !is_id(t))), self.esc)
    }
}
fn is_id(t: &Giro) -> bool { t.dx == 0.0 && t.dy == 0.0 && t.rot == 0.0 }

/// Las fuentes de las cajas: la cara de la familia con su grosor (o el más cercano que tenga).
pub fn cara_de(cat: &Catalogo, font: &str, wt: u16) -> Option<Arc<Cara>> { cara_de_it(cat, font, wt, false) }
/// La cara con su estilo: la cursiva si la caja es cursiva y la familia la tiene (con el grosor más cercano); si no, la normal.
pub fn cara_de_it(cat: &Catalogo, font: &str, wt: u16, it: bool) -> Option<Arc<Cara>> { cat.familia(font)?.cara_cerca(wt, it) }
/// La cara de una caja: su familia, grosor y estilo, con su escala horizontal.
pub fn cara_caja(cat: &Catalogo, e: &Caja) -> Option<Arc<Cara>> {
    let f = cat.familia(&e.font)?;
    let c = if e.peso_fino.is_some() { f.cara_precisa(e.peso(), e.it) } else { f.cara_cerca(e.wt, e.it) }?;
    Some(c.escalada(if e.esc > 0.0 { e.esc } else { 1.0 }))
}

#[derive(Clone, Copy, Debug)]
struct Ch { c: char, seg: usize, i: usize }
#[derive(Clone, Debug)]
pub struct Run { pub t: String, pub seg: usize, pub x: f64, pub w: f64, pub tr: f64, pub n: usize, pub size: f64, pub shift: f64, pub ws: f64 }
fn n_esp(t: &str) -> usize { t.chars().filter(|c| *c == ' ').count() }
#[derive(Clone, Debug)]
pub struct Lin { pub y: f64, pub x0: f64, pub w: f64, pub aw: f64, pub asc: f64, pub desc: f64, pub sz: f64, pub runs: Vec<Run>, q: Vec<Ch>, nl: Option<Ch> }
impl Lin {
    /// El índice (en letras del texto entero) de la primera letra de la línea.
    pub fn primera(&self) -> Option<usize> { self.q.first().map(|c| c.i).or(self.nl.map(|c| c.i)) }
}
#[derive(Clone, Debug)]
pub struct Maq { pub lines: Vec<Lin>, pub n: usize, pub k: f64, pub broke: bool, pub wmax: f64, pub top: f64, pub bot: f64, pub th: f64, pub caja: [f64; 4], pub frame: Option<f64>, pub fit_k: Option<(f64, bool)>, pub texto: String }

struct Medidor { cara: Option<Arc<Cara>>, asc: f64, desc: f64 }
impl Medidor {
    fn de(cat: &Catalogo, e: &Caja) -> Medidor { let cara = cara_caja(cat, e); let (asc, desc) = cara.as_ref().map(|c| c.lineas()).unwrap_or((0.8, 0.2)); Medidor { cara, asc, desc } }
    /// tbW: measureText(t).width a ese tamaño (sin espaciado)
    fn w(&self, t: &str, size: f64) -> f64 { match &self.cara { Some(c) => c.ancho(t, size, 0.0), None => 0.5 * size * nch(t) as f64 } }
}

fn tb_chars(e: &Caja) -> Vec<Ch> { let mut out = vec![]; let mut i = 0; for (k, s) in e.segs.iter().enumerate() { for c in s.chars() { out.push(Ch { c, seg: k, i }); i += 1; } } out }
fn runs_of(arr: &[Ch]) -> Vec<(usize, String, usize)> { let mut r: Vec<(usize, String, usize)> = vec![]; for q in arr { match r.last_mut() { Some(l) if l.0 == q.seg => { l.1.push(q.c); l.2 += 1; } _ => r.push((q.seg, q.c.to_string(), 1)) } } r }

/// tbLayK: maquetar a la escala k, partiendo en espacios si hay ancho máximo W
fn lay_k(e: &Caja, m: &Medidor, ch: &[Ch], k: f64, ww: f64) -> Maq {
    let (size, shift) = if k != 1.0 { (e.size * k, e.shift * k) } else { (e.size, e.shift) };
    let tr = e.tracking / 1000.0 * size; let wsk = e.ws * k;
    let w_of = |arr: &[Ch]| -> f64 { runs_of(arr).iter().map(|r| m.w(&r.1, size) + tr * r.2 as f64 + wsk * n_esp(&r.1) as f64).sum() };
    let sp = |q: &Ch| q.c == ' ' || q.c == '\t';
    let mut lines: Vec<(Vec<Ch>, Option<Ch>)> = vec![]; let mut broke = false;
    let mut wrap = |para: &[Ch], nl: Option<Ch>, lines: &mut Vec<(Vec<Ch>, Option<Ch>)>| {
        let mut toks: Vec<(bool, Vec<Ch>)> = vec![];
        for q in para { let s = sp(q); match toks.last_mut() { Some(l) if l.0 == s => l.1.push(*q), _ => toks.push((s, vec![*q])) } }
        let (mut line, mut lw, mut has): (Vec<Ch>, f64, bool) = (vec![], 0.0, false);
        for (isp, tq) in toks {
            let tw = w_of(&tq);
            if isp { line.extend(tq); lw += tw; continue; }
            if has && lw + tw > ww + 1e-6 { lines.push((std::mem::take(&mut line), None)); lw = 0.0; has = false; }
            if tw > ww + 1e-6 { broke = true; for q in tq { let cw = w_of(&[q]); if has && lw + cw > ww + 1e-6 { lines.push((std::mem::take(&mut line), None)); lw = 0.0; has = false; } line.push(q); lw += cw; has = true; } }
            else { line.extend(tq); lw += tw; has = true; }
        }
        lines.push((line, nl));
    };
    let mut para = vec![]; let mut last: Option<Ch> = None;
    for q in ch { if q.c == '\n' { wrap(&para, Some(*q), &mut lines); para.clear(); } else { para.push(*q); } last = Some(*q); }
    wrap(&para, None, &mut lines);
    let lead = if e.lead > 0.0 { e.lead } else { 1.2 };
    let (ma, md) = (m.asc * size, m.desc * size);
    let mut out = vec![]; let mut y = e.y; let mut wmax = 0f64;
    let _ = last; let nlin = lines.len();
    for (li, (q, nl)) in lines.into_iter().enumerate() {
        // justificar esta línea: en una caja de una línea, siempre; en un párrafo, las que el ancho partió (no la última
        // de cada párrafo)
        let justa = e.justo > 0.0 && (e.max_width <= 0.0 || (nl.is_none() && li + 1 < nlin));
        let rr = runs_of(&q); let (mut sz, mut asc, mut desc) = (0f64, 0f64, 0f64);
        if rr.is_empty() { sz = size; asc = ma; desc = md; }
        for _ in &rr { sz = sz.max(size); asc = asc.max(ma + shift.max(0.0)); desc = desc.max(md - shift.min(0.0)); }
        if li > 0 { y += lead * sz; }
        let mut x = 0.0; let mut runs = vec![];
        // línea justificada: el espacio entre palabras que la deja del ancho de la original (sin espacios al final). Un
        // texto más largo no se mete a la fuerza: el espacio se encoge como mucho un cuarto (como en un párrafo justificado)
        let wsl = if justa { let txt: String = rr.iter().map(|r| r.1.as_str()).collect::<String>(); let t2 = txt.trim_end(); let ne = n_esp(t2.trim_start());
            if ne > 0 { let nat: f64 = m.w(t2, size) + tr * (t2.chars().count().saturating_sub(1)) as f64; ((e.justo * k - nat) / ne as f64).clamp(if std::env::var_os("RECREAR_JUSTO_VIEJO").is_some() { -0.1 * size } else { -0.25 * m.w(" ", size) }, 1.5 * size) } else { wsk } } else { wsk };
        for (seg, t, n) in rr { let w = m.w(&t, size) + tr * n as f64 + wsl * n_esp(&t) as f64; runs.push(Run { t, seg, x, w, tr, n, size, shift, ws: wsl }); x += w; }
        // ancho para alinear: sin los espacios del final ni el espaciado tras la última letra
        let mut aw = 0.0;
        for r in runs.iter().rev() { let keep = r.t.trim_end_matches([' ', '\t']); if keep.is_empty() { continue; } let n = nch(keep); aw = r.x + (if keep.len() == r.t.len() { r.w } else { m.w(keep, size) + r.tr * n as f64 + r.ws * n_esp(keep) as f64 }) - r.tr; break; }
        let x0 = match e.anchor { "center" => e.x - aw / 2.0, "right" => e.x - aw, _ => e.x };
        for r in runs.iter_mut() { r.x += x0; }
        wmax = wmax.max(aw);
        out.push(Lin { y, x0, w: x, aw, asc, desc, sz, runs, q, nl });
    }
    let top = out[0].y - out[0].asc; let l = out.last().unwrap(); let bot = l.y + l.desc;
    Maq { n: ch.len(), k, broke, wmax, top, bot, th: bot - top, lines: out, caja: [0.0; 4], frame: None, fit_k: None, texto: ch.iter().map(|q| q.c).collect() }
}

fn min_of(e: &Caja) -> f64 { if e.min_size > 0.0 { e.min_size.min(e.size) } else { 0.5f64.max(jsm::round(e.size * 50.0) / 100.0) } }

/// tbLay: con el auto-ajuste («una línea» o «caja») y la caja que ocupa
pub fn maquetar(e: &Caja, cat: &Catalogo) -> Maq {
    let m = Medidor::de(cat, e); let ch = tb_chars(e);
    let mw = if e.max_width > 0.0 { e.max_width } else { 0.0 };
    let fit = if mw > 0.0 { e.fit.filter(|f| *f == "line" || *f == "box") } else { None };
    let mut over = false;
    let mut l = match fit {
        None => lay_k(e, &m, &ch, 1.0, if mw > 0.0 { mw } else { f64::INFINITY }),
        Some(fit) => {
            let kmin = (min_of(e) / e.size).min(1.0); let hh = if fit == "box" && e.max_h > 0.0 { e.max_h } else { 0.0 };
            let wrap_w = if fit == "line" { f64::INFINITY } else { mw };
            let ok = |q: &Maq| if fit == "line" { q.wmax <= mw * (1.0 + 1e-12) + 1e-9 } else { !q.broke && (hh == 0.0 || q.th <= hh * (1.0 + 1e-12) + 1e-9) };
            let l1 = lay_k(e, &m, &ch, 1.0, wrap_w); let mut l = l1.clone();
            if !ok(&l) {
                if fit == "line" { let g = mw / l.wmax; if g >= kmin { l = lay_k(e, &m, &ch, g, wrap_w); } else { over = true; l = lay_k(e, &m, &ch, kmin, mw); } }
                else {
                    let lm = lay_k(e, &m, &ch, kmin, wrap_w);
                    if !ok(&lm) { over = true; l = lm; }
                    else {
                        let (mut lo, mut hi, mut best) = (kmin, 1.0, lm);
                        let mut it = 0; while it < 64 && hi - lo > 1e-12 { let md = (lo + hi) / 2.0; let q = lay_k(e, &m, &ch, md, wrap_w); if ok(&q) { lo = md; best = q; } else { hi = md; } it += 1; }
                        if hh > 0.0 && best.th > 0.0 { let g = (lo * hh / best.th).min(1.0); if g > lo { let q = lay_k(e, &m, &ch, g, wrap_w); if ok(&q) && q.lines.len() == best.lines.len() { best = q; } } }
                        l = best;
                    }
                }
            }
            let va = e.valign.unwrap_or(if fit == "box" { "top" } else { "base" });
            let mut dy = 0.0;
            if fit == "box" { let f0 = e.y - m.asc * e.size; dy = (if va == "middle" && hh > 0.0 { f0 + (hh - l.th) / 2.0 } else if va == "bottom" && hh > 0.0 { f0 + hh - l.th } else { f0 }) - l.top; }
            else if l.k != l1.k || l.lines.len() != l1.lines.len() { dy = if va == "middle" { (l1.top + l1.bot - l.top - l.bot) / 2.0 } else if va == "top" { l1.top - l.top } else { 0.0 }; }
            if dy != 0.0 { for q in l.lines.iter_mut() { q.y += dy; } l.top += dy; l.bot += dy; }
            l
        }
    };
    let fl = if mw > 0.0 { Some(match e.anchor { "center" => e.x - mw / 2.0, "right" => e.x - mw, _ => e.x }) } else { None };
    let (mut x0, mut x1) = (f64::INFINITY, f64::NEG_INFINITY);
    for q in &l.lines { x0 = x0.min(q.x0); x1 = x1.max(q.x0 + q.aw.max(0.0)); }
    if let Some(f) = fl { x0 = x0.min(f); x1 = x1.max(f + mw); }
    if !(x1 > x0) { x0 = e.x - match e.anchor { "center" => 0.5, "right" => 1.0, _ => 0.0 }; x1 = x0 + 1.0; }
    let (mut top, mut bot) = (l.top, l.bot);
    if fit == Some("box") { let f0 = e.y - m.asc * e.size; top = top.min(f0); if e.max_h > 0.0 { bot = bot.max(f0 + e.max_h); } }
    l.caja = [x0, top, x1 - x0, (bot - top).max(1e-3)]; l.frame = fl;
    if fit.is_some() { l.fit_k = Some((l.k, over)); }
    l
}

// ------------------------------------------------------------------------------------------------ la escena del documento
pub const CAPA_OCULTA: u8 = 0; pub const CAPA_REC: u8 = 1; pub const CAPA_TEXTOS: u8 = 2;
/// Una pieza de la recreación (vpath): su color, sus curvas, su caja y a qué texto pertenece.
#[derive(Clone, Debug)]
#[derive(serde::Serialize,serde::Deserialize)]
pub struct Pieza { pub id: String, pub uid: String, pub z: f64, pub fill: String, pub paths: Vec<Vec<Node>>, pub bb: [f64; 4], pub layer: u8, pub doc_of: Option<String>, pub del: bool,
    /// p19: una pieza del fondo reconstruido, en tramos de píxeles (x, y, largo), de qué caja es y la capa que tenía antes de esconderse
    pub runs: Option<Vec<i32>>, pub fondo: Option<String>, pub doc_cover: Option<String>, pub doc_layer: Option<u8>, #[serde(deserialize_with="crate::editable::estado::etiqueta")] pub by: crate::editable::estado::Etiqueta,
    /// de la capa «Corrección exacta» («Precisión máxima»): tramos con el color exacto del Original, encima de la recreación
    pub exacta: bool }
#[derive(Clone, Debug)]
#[derive(serde::Serialize,serde::Deserialize)]
pub struct InstDoc { pub uid: String, pub start: usize, pub end: usize, #[serde(deserialize_with="crate::editable::estado::etiqueta")] pub case: crate::editable::estado::Etiqueta, pub label: Option<String>, pub inside: bool, pub template: bool }
#[derive(Clone, Debug)]
#[derive(serde::Serialize,serde::Deserialize)]
pub struct VarDoc { pub name: String, pub role: String, pub value: String, pub original: String, pub shared: bool, pub confidence: f64, pub instances: Vec<InstDoc>, pub changed: bool }
#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize,serde::Deserialize)]
pub struct Aviso { #[serde(deserialize_with="crate::editable::estado::etiqueta")] pub k: crate::editable::estado::Etiqueta, pub uid: String, pub variable: Option<String>, pub over_px: Option<f64>, pub msg: String }
#[derive(Clone, Debug)]
#[derive(serde::Serialize,serde::Deserialize)]
pub struct BloqueDoc { pub id: String, #[serde(deserialize_with="crate::editable::estado::etiqueta")] pub kind: crate::editable::estado::Etiqueta, #[serde(deserialize_with="crate::editable::estado::opcional")] pub align: Option<crate::editable::estado::Etiqueta>, pub lead: Option<f64>, pub lines: Vec<(String, String)> }
#[derive(Clone, Debug)]
#[derive(serde::Serialize,serde::Deserialize)]
pub struct Documento {
    pub th: f64, pub tipo: Tipo, pub blocks: Vec<BloqueDoc>, pub reading_order: Vec<String>, pub tables: Vec<Value>, pub signatures: Vec<(String, String)>,
    pub variables: Vec<VarDoc>, pub relations: Vec<Relacion>, pub report: Vec<Aviso>, pub lines: usize, pub boxes: usize, pub letters: usize, pub ms_apply: f64, pub template: bool,
}
/// Se puede copiar entera (lotes: una copia por registro).
#[derive(Clone)]
#[derive(serde::Serialize,serde::Deserialize)]
pub struct EscenaDoc { pub w: f64, pub h: f64, pub background: String, pub piezas: Vec<Pieza>, pub cajas: Vec<Caja>, pub doc: Option<Documento>,
    /// p19: el Original (RGBA sobre blanco), las máscaras de las letras de cada línea (calculadas una vez) y lo que falta reconstruir
    pub orig: Option<Arc<crate::fondo::Orig>>, pub masc: std::cell::RefCell<HashMap<String, Option<Arc<crate::fondo::Mascara>>>>, pub pend: Vec<(String, Vec<usize>)>, pub n_fondo: u64,
    /// dónde hay texto en el Original según el detector (si está): el hueco de una línea borrada lo cubre siempre
    pub prob_texto: Option<Arc<crate::detector_nn::Mapa>> }

impl EscenaDoc {
    /// La escena de la recreación fiel (la misma que escena.json: subtrazados con ≥3 nodos finitos, color HEX), con sus uid (docUids).
    pub fn de(r: &Result_) -> EscenaDoc {
        let fin = |q: &Node| [q.x, q.y, q.ix, q.iy, q.ox, q.oy].iter().all(|v| v.is_finite());
        let mut piezas = vec![]; let mut seen = HashSet::new();
        for (i, e) in r.elements.iter().enumerate() {
            let paths: Vec<Vec<Node>> = e.paths.iter().filter(|sp| sp.len() >= 3 && sp.iter().all(fin)).cloned().collect();
            if paths.is_empty() { continue; }
            let fill = e.fill.clone();
            if !(fill.len() == 7 && fill.starts_with('#') && fill[1..].chars().all(|c| c.is_ascii_hexdigit())) { continue; }
            let bb = recrear_nucleo::escena::vp_box(&paths);
            let base = format!("u{}", fnv(&format!("vpath|{}|{}|", bb.iter().map(|v| (jsm::round(v * 100.0) as i64).to_string()).collect::<Vec<_>>().join("|"), fill)));
            let mut u = base.clone(); let mut k = 2; while seen.contains(&u) { u = format!("{base}-{k}"); k += 1; } seen.insert(u.clone());
            piezas.push(Pieza { id: format!("e{}", i + 1), uid: u, z: i as f64, fill, paths, bb, layer: CAPA_REC, doc_of: None, del: false, runs: None, fondo: None, doc_cover: None, doc_layer: None, by: "vec", exacta: false });
        }
        EscenaDoc { w: r.w as f64, h: r.h as f64, background: r.background.clone(), piezas, cajas: vec![], doc: None, orig: None, masc: Default::default(), pend: vec![], n_fondo: 0, prob_texto: None }
    }
    /// «Precisión máxima» (pmExacta): las piezas con sus nodos afinados y, encima, la capa «Corrección exacta» de la escena
    /// de precisión (`pe`, hecha desde la misma recreación). Las piezas se casan por su número (e1, e2…).
    pub fn poner_exacta(&mut self, pe: &recrear_nucleo::precision::Escena) {
        let por_id: HashMap<String, usize> = self.piezas.iter().enumerate().map(|(i, e)| (e.id.clone(), i)).collect();
        for q in &pe.piezas { if let Some(&i) = por_id.get(&format!("e{}", q.id)) { self.piezas[i].paths = q.paths.clone(); self.piezas[i].bb = recrear_nucleo::escena::vp_box(&q.paths); } }
        let mut mz = self.piezas.iter().map(|x| x.z).fold(0.0, f64::max);
        for (k, (c, runs)) in pe.exacta.iter().enumerate() {
            let rr: Vec<i32> = runs.iter().map(|&v| v as i32).collect(); if rr.is_empty() { continue; }
            let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
            for t in rr.chunks_exact(3) { x0 = x0.min(t[0]); x1 = x1.max(t[0] + t[2]); y0 = y0.min(t[1]); y1 = y1.max(t[1] + 1); }
            mz += 1.0;
            self.piezas.push(Pieza { id: format!("x{}", k + 1), uid: format!("u{}", fnv(&format!("exacta|{k}"))), z: mz, fill: format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]), paths: vec![],
                bb: [x0 as f64, y0 as f64, (x1 - x0) as f64, (y1 - y0) as f64], layer: CAPA_REC, doc_of: None, del: false, runs: Some(rr), fondo: None, doc_cover: None, doc_layer: None, by: "exacta", exacta: true });
        }
    }
    pub fn caja(&self, uid: &str) -> Option<usize> { self.cajas.iter().position(|x| x.uid == uid && !x.del) }
    fn add(&mut self, mut e: Caja, cat: &Catalogo) -> usize {
        if let Some(t) = &mut e.t { if t.dx != 0.0 || t.dy != 0.0 { e.x = tf(e.x + t.dx, 3); e.y = tf(e.y + t.dy, 3); t.dx = 0.0; t.dy = 0.0; } }
        if e.t.as_ref().map_or(false, is_id) { e.t = None; }
        let num = |s: &str| s.chars().filter(|c| c.is_ascii_digit()).collect::<String>().parse::<f64>().unwrap_or(0.0);
        let mid = self.piezas.iter().map(|x| num(&x.id)).chain(self.cajas.iter().map(|x| num(&x.id))).fold(0.0, f64::max);
        let mz = self.piezas.iter().map(|x| x.z).chain(self.cajas.iter().map(|x| x.z)).fold(0.0, f64::max);
        e.id = format!("e{}", mid as u64 + 1); e.z = mz + 1.0; e.bb = maquetar(&e, cat).caja;
        self.cajas.push(e); self.cajas.len() - 1
    }
}

// ------------------------------------------------------------------------------------------------ cada línea, su caja
/// ocrBox: la caja que reproduce la línea medida
pub fn ocr_box(f: &crate::analisis::Entrada, text: &str, size: f64, sp: f64, anchor: &'static str, cat: &Catalogo) -> Caja {
    let mut e = Caja::nueva(tf(f.x, 3), tf(f.y, 3), &f.fam, f.wt, tf(size, 3), &f.fill, tf(sp / size * 1000.0, 2), text);
    e.it = f.it; e.ws = tf(f.ws * size / f.size.max(1e-9), 3); if f.esc > 0.0 { e.esc = tf(f.esc, 4); }
    if e.ws.abs() > 0.02 * size && std::env::var_os("RECREAR_SIN_JUSTO").is_none() { e.justo = tf(maquetar(&e, cat).lines[0].aw, 3); }
    if anchor != "left" {
        let aw = maquetar(&e, cat).lines[0].aw; let k = if anchor == "right" { 1.0 } else { 0.5 };
        e.anchor = anchor; e.x = tf(f.x + f.ang.cos() * aw * k, 3); e.y = tf(f.y + f.ang.sin() * aw * k, 3);
    }
    let deg = f.ang * 180.0 / std::f64::consts::PI;
    if deg.abs() > 0.05 {
        let bb = maquetar(&e, cat).caja; let (u, v) = (bb[0] + bb[2] / 2.0 - e.x, bb[1] + bb[3] / 2.0 - e.y); let (c, s) = (f.ang.cos(), f.ang.sin());
        e.t = Some(Giro { dx: tf((c * u - s * v) - u, 4), dy: tf((s * u + c * v) - v, 4), rot: tf(deg, 4) });
    }
    e
}

/// ocrAnchors: alineada a la izquierda, a la derecha o al centro según sus vecinas de columna
fn ocr_anchors(l: &[Linea]) -> Vec<&'static str> {
    struct A { ang: f64, v: f64, l: f64, r: f64, m: f64, h: f64, size: f64 }
    let a: Vec<A> = l.iter().map(|x| { let p = x.e.p; let (c, s) = (p[4].cos(), p[4].sin()); let u = c * p[0] + s * p[1]; let v = -s * p[0] + c * p[1];
        A { ang: p[4], v, l: u - p[2] / 2.0, r: u + p[2] / 2.0, m: u, h: p[3].max(x.e.size), size: x.e.size } }).collect();
    (0..a.len()).map(|i| {
        let (mut nl, mut nr, mut nc) = (0, 0, 0);
        for j in 0..a.len() {
            if i == j || (a[i].ang - a[j].ang).abs() > 0.017 { continue; }
            if (a[i].v - a[j].v).abs() > 6.0 * a[i].h.max(a[j].h) { continue; }
            let tol = 1.5f64.max(0.12 * a[i].size.min(a[j].size));
            if (a[i].l - a[j].l).abs() <= tol { nl += 1; } if (a[i].r - a[j].r).abs() <= tol { nr += 1; } if (a[i].m - a[j].m).abs() <= tol { nc += 1; }
        }
        if nr > nl && nr >= nc { "right" } else if nc > nl && nc > nr { "center" } else { "left" }
    }).collect()
}
/// docAnchors: una línea suelta que acaba en el borde derecho de la columna de texto está alineada a la derecha
fn doc_anchors(l: &[Linea], anc: &mut [&'static str]) {
    if l.len() < 4 { return; }
    let longs: Vec<&Linea> = l.iter().filter(|x| x.ch.len() >= 25).collect(); if longs.len() < 2 { return; }
    let mut u1s: Vec<f64> = longs.iter().map(|x| x.u1).collect(); u1s.sort_by(|a, b| b.partial_cmp(a).unwrap());
    let rm = med(&u1s[..2usize.max((longs.len() + 2) / 3).min(u1s.len())]); let lm = l.iter().map(|x| x.u0).fold(f64::INFINITY, f64::min);
    for (k, x) in l.iter().enumerate() {
        if anc[k] != "left" { continue; }
        let tol = 1.5f64.max(0.5 * x.size);
        if (x.u1 - rm).abs() > tol || x.u0 - lm < 0.3 * (rm - lm) { continue; }
        if l.iter().any(|q| !std::ptr::eq(q, x) && (q.u0 - x.u0).abs() <= tol && (q.v - x.v).abs() <= 6.0 * q.size.max(x.size)) { continue; }
        anc[k] = "right";
    }
}

static RE_LL_HY: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"\p{Ll}-$").unwrap());
static RE_LL_START: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r"^\p{Ll}").unwrap());
/// docParaBox: un párrafo de varias líneas en una sola caja con ancho máximo, solo si parte las líneas donde el original
fn para_box(ls: &[&Linea], cat: &Catalogo) -> Option<(Caja, Vec<usize>)> {
    let mut cnt: Vec<(String, usize)> = vec![];
    for l in ls { match cnt.iter_mut().find(|c| c.0 == l.e.fam) { Some(c) => c.1 += l.ch.len(), None => cnt.push((l.e.fam.clone(), l.ch.len())) } }
    let mut cs = cnt.clone(); cs.sort_by(|a, b| b.1.cmp(&a.1)); let fam_m = cs[0].0.clone();
    let mut doms: Vec<&&Linea> = ls.iter().filter(|l| l.e.fam == fam_m).collect(); doms.sort_by(|a, b| b.ch.len().cmp(&a.ch.len())); let dom = &doms[0].e;
    let mut f0 = ls[0].e.clone(); f0.fam = dom.fam.clone(); f0.wt = dom.wt; f0.fill = dom.fill.clone(); f0.size = dom.size; f0.sp = dom.sp;
    if ls.iter().any(|l| l.e.fam != f0.fam || (l.e.wt as f64 - f0.wt as f64).abs() > 100.0 || cdist(rgb(&l.e.fill), rgb(&f0.fill)) > 50.0 || (l.e.size / f0.size - 1.0).abs() > 0.08 || (l.e.ang - f0.ang).abs() > 0.01) { return None; }
    let mine: Vec<&&Linea> = ls.iter().filter(|l| l.e.fam == fam_m).collect();
    let size = med(&mine.iter().map(|l| l.e.size).collect::<Vec<_>>()); let sp = med(&mine.iter().map(|l| l.e.sp).collect::<Vec<_>>());
    let mut text = String::new(); let mut offs = vec![];
    for (i, l) in ls.iter().enumerate() { if i > 0 { if RE_LL_HY.is_match(&ls[i - 1].text) && RE_LL_START.is_match(&l.text) { text.pop(); } else { text.push(' '); } } offs.push(nch(&text)); text += &l.text; }
    let mut e = ocr_box(&f0, &text, size, sp, "left", cat); e.ws = 0.0; e.justo = 0.0;
    let dv: Vec<f64> = (1..ls.len()).map(|i| ls[i].v - ls[i - 1].v).collect(); let lead = med(&dv) / size;
    if !(lead > 0.8 && lead < 3.0) { return None; }
    e.lead = tf(lead, 4);
    let one = |t: &str, e: &Caja| { let mut q = e.clone(); q.segs = vec![t.into()]; q.max_width = 0.0; maquetar(&q, cat).lines[0].aw };
    let lo = ls.iter().map(|l| one(&l.text, &e)).fold(f64::NEG_INFINITY, f64::max); let mut hi = f64::INFINITY;
    for i in 0..ls.len() - 1 { let w1 = ls[i + 1].text.split(' ').next().unwrap_or(""); hi = hi.min(one(&format!("{} {}", ls[i].text, w1), &e)); }
    if !(hi > lo + 0.01) { return None; }
    let want: Vec<String> = ls.iter().map(|l| l.text.trim().trim_end_matches('-').to_string()).collect();
    let ok = |mw: f64, e: &mut Caja| { e.max_width = tf(mw, 3); let l = maquetar(e, cat).lines; l.len() == ls.len() && l.iter().enumerate().all(|(i, ln)| ln.runs.iter().map(|r| r.t.as_str()).collect::<String>().trim().strip_suffix('-').map(|s| s.to_string()).unwrap_or_else(|| ln.runs.iter().map(|r| r.t.as_str()).collect::<String>().trim().to_string()) == want[i]) };
    let mw = if hi.is_finite() { (lo + hi) / 2.0 } else { lo + 0.25 * size };
    if !ok(mw, &mut e) { if !ok(lo + 0.02, &mut e) && !(hi.is_finite() && ok(hi - 0.02, &mut e)) { return None; } }
    let l = maquetar(&e, cat).lines;
    for i in 0..ls.len() { let dvv = (l[i].y - l[0].y) - (ls[i].v - ls[0].v); if dvv.abs() > 0.2 * size + 0.5 { return None; } }
    // nativo: párrafo justificado (las líneas menos la última con espacio de más entre palabras y el borde derecho
    // alineado): el párrafo editado se justifica al mismo ancho de columna
    if ls.len() >= 2 && std::env::var_os("RECREAR_SIN_JUSTO").is_none() {
        let cab = &ls[..ls.len() - 1]; let u0 = ls.iter().map(|l| l.u0).fold(f64::INFINITY, f64::min);
        let r: Vec<f64> = cab.iter().map(|l| l.u1).collect(); let rm = med(&r);
        if cab.iter().all(|l| l.e.ws > 0.03 * l.e.size && (l.u1 - rm).abs() < 0.4 * size) { e.justo = tf(rm - u0, 3); }
    }
    Some((e, offs))
}

/// docRoom: hasta dónde puede crecer cada texto
fn doc_room(u: &[usize], an: &Analisis, ww: &Win) -> Sitio {
    let ll = &an.l; let mine: HashSet<usize> = u.iter().copied().collect();
    let top = u.iter().map(|&k| ll[k].top).fold(f64::INFINITY, f64::min); let bot = u.iter().map(|&k| ll[k].bot).fold(f64::NEG_INFINITY, f64::max);
    let u0 = u.iter().map(|&k| ll[k].u0).fold(f64::INFINITY, f64::min); let u1 = u.iter().map(|&k| ll[k].u1).fold(f64::NEG_INFINITY, f64::max);
    let sz = med(&u.iter().map(|&k| ll[k].size).collect::<Vec<_>>()); let gap = 0.6 * sz;
    let (mut right, mut left, mut below) = (ww.u1 - ww.ml.max(0.0), ww.u0 + ww.ml.max(0.0), ww.v1 - 0.5 * sz);
    for (k, q) in ll.iter().enumerate() {
        if mine.contains(&k) { continue; }
        let ov = bot.min(q.bot) - top.max(q.top);
        if ov > 0.25 * (bot - top).min(q.bot - q.top) { if q.u0 >= u1 - 0.5 * sz { right = right.min(q.u0 - gap); } else if q.u1 <= u0 + 0.5 * sz { left = left.max(q.u1 + gap); } }
        let hov = u1.min(q.u1) - u0.max(q.u0);
        if hov > 0.0 && q.top >= bot - 0.2 * sz { below = below.min(q.top - 0.3 * sz); }
    }
    Sitio { left: left.min(u0), right: right.max(u1), below: below.max(bot), u0, u1, top, bot, size: sz, v1: 0.0 }
}
struct Win { u0: f64, u1: f64, v1: f64, ml: f64 }

/// docExtent: lo que ocupa una caja en los ejes del documento
pub fn extent(e: &Caja, cat: &Catalogo, th: f64) -> (f64, f64, f64, usize) {
    let l = maquetar(e, cat); let (c, s) = (th.cos(), th.sin()); let (mut u0, mut u1, mut v1) = (1e9f64, -1e9f64, -1e9f64);
    for ln in &l.lines { let (x0, x1, yd) = (ln.x0, ln.x0 + ln.aw, ln.y + ln.desc); for (x, yy) in [(x0, ln.y), (x1, ln.y), (x0, yd), (x1, yd)] { let u = c * x + s * yy; let v = -s * x + c * yy; u0 = u0.min(u); u1 = u1.max(u); v1 = v1.max(v); } }
    (u0, u1, v1, l.lines.len())
}

// ------------------------------------------------------------------------------------------------ las letras de cada línea
fn inside_fn(p: [f64; 5], hw: f64, hh: f64) -> impl Fn(f64, f64) -> bool { let (c, s) = ((-p[4]).cos(), (-p[4]).sin()); move |x, y| { let u = c * (x - p[0]) - s * (y - p[1]); let v = s * (x - p[0]) + c * (y - p[1]); u.abs() <= hw && v.abs() <= hh } }
/// ocrLetters: las piezas dentro de la caja (girada) de la línea y del color del texto (o entre el fondo y el texto)
fn ocr_letters(p: [f64; 5], size: f64, fill: &str, bg: &str, sc: &EscenaDoc) -> Vec<usize> {
    let pad = 1.5f64.max(0.12 * size); let (fg, bgc) = (rgb(fill), rgb(bg)); let inside = inside_fn(p, p[2] / 2.0 + pad, p[3] / 2.0 + pad);
    let (mut out, mut bgs) = (vec![], vec![]);
    for (k, e) in sc.piezas.iter().enumerate() {
        if e.del { continue; }
        let [x, y, w, h] = e.bb; if w > p[2] + 2.0 * pad + 1.0 || h > p[3].max(size * 1.6) + 2.0 * pad { continue; }
        if ![[x, y], [x + w, y], [x, y + h], [x + w, y + h]].iter().all(|q| inside(q[0], q[1])) {
            if w.max(h) > 0.6 * size { continue; }
            let mut n = 0; for a in [0.0, 0.5, 1.0] { for b in [0.0, 0.5, 1.0] { if inside(x + a * w, y + b * h) { n += 1; } } }
            if n < 7 { continue; }
        }
        let col = rgb(&e.fill);
        let v = [fg[0] - bgc[0], fg[1] - bgc[1], fg[2] - bgc[2]]; let vv = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
        let t = if vv != 0.0 { ((col[0] - bgc[0]) * v[0] + (col[1] - bgc[1]) * v[1] + (col[2] - bgc[2]) * v[2]) / vv } else { 0.0 };
        let off = cdist(col, [bgc[0] + t * v[0], bgc[1] + t * v[1], bgc[2] + t * v[2]]); let span = vv.sqrt();
        let on_line = t > 0.1 && t < 1.25 && off < 24f64.max(0.3 * span);
        if !(cdist(col, fg) <= 48.0 || on_line) { if cdist(col, bgc) < 10f64.max(0.1 * span) { bgs.push(k); } continue; }
        out.push(k);
    }
    // los huecos de las letras (el ojo de la «o»): piezas del color del fondo encima de una letra que se va
    let in_b = |a: &[f64; 4], b: &[f64; 4]| a[0] >= b[0] - 0.5 && a[1] >= b[1] - 0.5 && a[0] + a[2] <= b[0] + b[2] + 0.5 && a[1] + a[3] <= b[1] + b[3] + 0.5;
    let base = out.clone();
    for k in bgs { if base.iter().any(|&l| l < k && in_b(&sc.piezas[k].bb, &sc.piezas[l].bb)) { out.push(k); } }
    out
}
/// ocrHalo: el borde, la sombra o el resplandor de las letras viejas, pegado a ellas
fn ocr_halo(p: [f64; 5], size: f64, fill: &str, bg: &str, sc: &EscenaDoc, gone: &HashSet<usize>) -> Vec<usize> {
    let pad = 1.5f64.max(0.12 * size); let (fg, bgc) = (rgb(fill), rgb(bg)); let span = cdist(fg, bgc); if span < 20.0 || gone.is_empty() { return vec![]; }
    let inside = inside_fn(p, p[2] / 2.0 + pad, p[3] / 2.0 + pad);
    let g = 1f64.max(0.08 * size); let mut bl: Vec<[f64; 4]> = gone.iter().map(|&k| sc.piezas[k].bb).collect();
    let mut cand = vec![];
    for (k, e) in sc.piezas.iter().enumerate() {
        if e.del || gone.contains(&k) { continue; }
        let [x, y, w, h] = e.bb; if w.max(h) > 0.9 * size || w * h > 0.5 * size * size { continue; }
        let mut n = 0; for a in [0.0, 0.5, 1.0] { for b in [0.0, 0.5, 1.0] { if inside(x + a * w, y + b * h) { n += 1; } } }
        if n < 7 { continue; }
        let col = rgb(&e.fill); if cdist(col, bgc) < 10f64.max(0.05 * span) || cdist(col, bgc) > span + 48.0 { continue; }
        cand.push(k);
    }
    let mut out: Vec<usize> = vec![];
    for _ in 0..2 {
        let near = |b0: &[f64; 4], bl: &[[f64; 4]]| bl.iter().any(|b| b0[0] <= b[0] + b[2] + g && b0[0] + b0[2] >= b[0] - g && b0[1] <= b[1] + b[3] + g && b0[1] + b0[3] >= b[1] - g);
        let add: Vec<usize> = cand.iter().copied().filter(|k| !out.contains(k) && near(&sc.piezas[*k].bb, &bl)).collect();
        if add.is_empty() { break; }
        for &k in &add { bl.push(sc.piezas[k].bb); } out.extend(add);
    }
    out
}
fn poly_area(l: &[[f64; 2]]) -> f64 { let n = l.len(); let mut a = 0.0; let mut j = n.wrapping_sub(1); for i in 0..n { a += (l[j][0] + l[i][0]) * (l[j][1] - l[i][1]); j = i; } a / 2.0 }
/// ocrHoles: los huecos con forma de letra que el fondo deja debajo de cada letra que se va; devuelve cuántos quitó
/// (es_letra: fondoHuecoLetra, un contorno interior solo se cierra si sigue el borde de las letras medidas en el Original)
/// `tinta`: el color del texto de la línea. Los agujeros de una pieza de ese color no se cierran: son los ojos de unas
/// letras (de la «o», la «e», el «9») que no se escondieron con la línea (no eran «suyas»), y al cerrarlos quedaban como
/// manchas macizas debajo del texto nuevo (una coordenada de un plano pegada al borde de su celda).
fn ocr_holes(p: [f64; 5], size: f64, sc: &mut EscenaDoc, gone: &HashSet<usize>, es_letra: Option<&dyn Fn(&[[f64; 2]]) -> bool>, tinta: Option<[f64; 3]>) -> usize {
    let pad = 1.5f64.max(0.12 * size); let hh = p[3].max(1.15 * size) / 2.0 + pad; let hw = p[2] / 2.0 + pad;
    let inside = inside_fn(p, hw, hh); let in0 = inside_fn(p, hw, p[3] / 2.0 + pad);
    let gb: Vec<[f64; 4]> = gone.iter().map(|&k| sc.piezas[k].bb).collect();
    let mine = |l: &[[f64; 2]]| { let (mut x0, mut y0, mut x1, mut y1) = (1e9f64, 1e9f64, -1e9f64, -1e9f64); for q in l { x0 = x0.min(q[0]); y0 = y0.min(q[1]); x1 = x1.max(q[0]); y1 = y1.max(q[1]); }
        gb.iter().any(|b| b[0] < x1 && b[0] + b[2] > x0 && b[1] < y1 && b[1] + b[3] > y0) };
    let (c, s) = ((-p[4]).cos(), (-p[4]).sin()); let ax = c.abs() * hw + s.abs() * hh + 1.0; let ay = s.abs() * hw + c.abs() * hh + 1.0;
    let mut n = 0;
    for (k, e) in sc.piezas.iter_mut().enumerate() {
        if e.del || gone.contains(&k) || e.by == "ocr" || e.runs.is_some() { continue; }
        if let (Some(t), Some(f)) = (tinta, rgb_hex(&e.fill)) { if (f[0] - t[0]).abs().max((f[1] - t[1]).abs()).max((f[2] - t[2]).abs()) < 60.0 { continue; } }
        if e.bb[0] > p[0] + ax || e.bb[0] + e.bb[2] < p[0] - ax || e.bb[1] > p[1] + ay || e.bb[1] + e.bb[3] < p[1] - ay { continue; }
        if e.paths.len() < 2 { continue; }
        let l0: Vec<Vec<[f64; 2]>> = e.paths.iter().map(|sp| sp.iter().flat_map(|q| [[q.x, q.y], [q.ix, q.iy], [q.ox, q.oy]]).collect()).collect();
        let [x, y, w, h] = e.bb; if [[x, y], [x + w, y], [x, y + h], [x + w, y + h]].iter().all(|q| inside(q[0], q[1])) { continue; }
        let (mut big, mut ba) = (0, -1.0);
        for (i, l) in l0.iter().enumerate() { let nodes: Vec<[f64; 2]> = l.iter().step_by(3).copied().collect(); let a = if l.len() >= 3 { poly_area(&nodes).abs() } else { 0.0 }; if a > ba { ba = a; big = i; } }
        let drop: Vec<bool> = l0.iter().enumerate().map(|(i, l)| i != big && !l.is_empty() && l.iter().all(|q| inside(q[0], q[1])) && (l.iter().all(|q| in0(q[0], q[1])) || mine(l))
            && es_letra.map_or(true, |f| { let nodes: Vec<[f64; 2]> = l.iter().step_by(3).copied().collect(); f(&nodes) })).collect();
        let nd = drop.iter().filter(|d| **d).count(); if nd == 0 { continue; }
        n += nd;
        let mut i = 0; e.paths.retain(|_| { let keep = !drop[i]; i += 1; keep });
        e.bb = recrear_nucleo::escena::vp_box(&e.paths);
    }
    n
}

// ------------------------------------------------------------------------------------------------ docMaterialize
/// Las cajas vivas del documento: una por línea (o una por párrafo si lo parte igual), con sus letras, su sitio y sus campos.
pub fn materializar(sc: &mut EscenaDoc, an: &Analisis, cat: &Catalogo) -> bool {
    if an.l.is_empty() { return false; }
    let t0 = std::time::Instant::now();
    let th = an.th; let (c, s) = (th.cos(), th.sin());
    let cs = [[0.0, 0.0], [sc.w, 0.0], [0.0, sc.h], [sc.w, sc.h]];
    let mut ww = Win { u0: cs.iter().map(|p| c * p[0] + s * p[1]).fold(f64::INFINITY, f64::min), u1: cs.iter().map(|p| c * p[0] + s * p[1]).fold(f64::NEG_INFINITY, f64::max),
        v1: cs.iter().map(|p| -s * p[0] + c * p[1]).fold(f64::NEG_INFINITY, f64::max), ml: 0.0 };
    ww.ml = (an.l.iter().map(|l| l.u0).fold(f64::INFINITY, f64::min) - ww.u0).min(ww.u1 - an.l.iter().map(|l| l.u1).fold(f64::NEG_INFINITY, f64::max));
    let mut anc = ocr_anchors(&an.l); doc_anchors(&an.l, &mut anc);
    // nativo: una línea suelta centrada en la página (un título de diapositiva) se ancla al centro, para que al cambiar su
    // texto siga centrada (la web la ancla a la izquierda y el texto nuevo, más largo, se sale por la derecha)
    if std::env::var_os("RECREAR_SIN_CENTRO").is_none() {
        let mc = (ww.u0 + ww.u1) / 2.0; let pw = ww.u1 - ww.u0;
        for k in 0..an.l.len() { if anc[k] != "left" { continue; } let x = &an.l[k]; let m = (x.u0 + x.u1) / 2.0;
            if (m - mc).abs() > (0.012 * pw).max(0.5 * x.size) || x.u0 - ww.u0 < 0.08 * pw { continue; }
            let tol = 1.5f64.max(0.12 * x.size);
            if an.l.iter().enumerate().any(|(j, q)| j != k && (q.u0 - x.u0).abs() <= tol && (q.v - x.v).abs() <= 6.0 * q.size.max(x.size)) { continue; }
            anc[k] = "center"; } }
    let mut taken: HashSet<usize> = HashSet::new();
    struct Unidad { e: Caja, lines: Vec<usize>, offs: Vec<usize>, block: usize, para: bool }
    let mut units = vec![];
    for &bi in &an.o {
        let b = &an.b[bi];
        let para = if b.kind == "paragraph" && b.lines.len() > 1 { para_box(&b.lines.iter().map(|&k| &an.l[k]).collect::<Vec<_>>(), cat) } else { None };
        if let Some((e, offs)) = para { units.push(Unidad { e, lines: b.lines.clone(), offs, block: bi, para: true }); }
        else { for &k in &b.lines { let l = &an.l[k]; let a = if b.align.is_some() && b.lines.len() > 1 { b.align.unwrap() } else { anc[k] };
            units.push(Unidad { e: ocr_box(&l.e, &l.text, l.e.size, l.e.sp, a, cat), lines: vec![k], offs: vec![0], block: bi, para: false }); } }
    }
    let mut uid_of: HashMap<usize, (String, usize)> = HashMap::new(); let mut texts = vec![];
    for u in units {
        let mut e = u.e; e.by = "ocr"; e.layer = CAPA_TEXTOS; e.is_doc = true;
        let mut letters = vec![];
        for &k in &u.lines {
            let l = &an.l[k];
            let mut ls: Vec<usize> = ocr_letters(l.e.p, l.e.size, &l.e.fill, &l.e.bg, sc).into_iter().filter(|x| !taken.contains(x) && sc.piezas[*x].doc_of.is_none()).collect();
            if !ls.is_empty() { let g: HashSet<usize> = ls.iter().copied().collect(); let h: Vec<usize> = ocr_halo(l.e.p, l.e.size, &l.e.fill, &l.e.bg, sc, &g).into_iter().filter(|x| !taken.contains(x) && !ls.contains(x)).collect(); ls.extend(h); }
            for &x in &ls { taken.insert(x); } letters.extend(ls);
        }
        let mut uid = format!("t{}", fnv(&u.lines.iter().map(|&k| { let l = &an.l[k]; format!("{}@{},{}", l.text, jsm::num_str(jsm::round(l.u0)), jsm::num_str(jsm::round(l.v))) }).collect::<Vec<_>>().join("|")));
        while sc.cajas.iter().any(|x| x.uid == uid) || sc.piezas.iter().any(|x| x.uid == uid) { uid.push('x'); }
        e.uid = uid.clone();
        e.doc_geo = u.lines.iter().map(|&k| { let l = &an.l[k]; Geo { p: l.e.p, size: l.e.size, fill: l.e.fill.clone(), bg: if l.e.bg.is_empty() { sc.background.clone() } else { l.e.bg.clone() } } }).collect();
        let conf = u.lines.iter().map(|&k| an.l[k].e.conf).fold(f64::INFINITY, f64::min) / 100.0; let fsc = u.lines.iter().map(|&k| an.l[k].e.sc).fold(f64::INFINITY, f64::min);
        let mut roles: Vec<&str> = vec![]; for &k in &u.lines { if !roles.contains(&an.l[k].role) { roles.push(an.l[k].role); } }
        let cr = u.lines.iter().map(|&k| if an.l[k].conf_role > 0.0 { an.l[k].conf_role } else { 0.6 }).fold(conf, f64::min);
        e.sem = Sem { role: if u.para { "paragraph".into() } else { roles[0].into() }, block: an.b[u.block].id.clone(), confidence: tf(cr, 3), source: if conf >= 0.85 && fsc >= 0.45 { "ocr_verified" } else { "ocr" },
            ocr_confidence: tf(conf, 3), font_match: tf(fsc, 3), spans: vec![], variables: vec![], review: None };
        e.edit = Edicion { overflow_policy: if u.para { "wrap" } else { "review" }, ..Edicion::default() };
        e.doc_low = conf < 0.75 || fsc < 0.25;
        e.doc_text = u.lines.iter().map(|&k| an.l[k].text.clone()).collect(); e.doc_offs = u.offs.clone(); e.doc_letters = letters.len();
        let i = sc.add(e, cat);
        for &x in &letters { sc.piezas[x].doc_of = Some(uid.clone()); }
        let mut r0 = doc_room(&u.lines, an, &ww);
        { let x0 = extent(&sc.cajas[i], cat, th); r0.right = r0.right.max(x0.1); r0.left = r0.left.min(x0.0); r0.below = r0.below.max(x0.2); r0.v1 = x0.2; }
        let e = &mut sc.cajas[i]; e.doc_room = Some(r0);
        for (j, &k) in u.lines.iter().enumerate() { uid_of.insert(an.l[k].i, (uid.clone(), u.offs[j])); }
        e.doc_clean = true; e.doc_sig = e.sig();
        if u.lines.iter().any(|&k| an.l[k].e.conf < 75.0) { e.sem.review = Some("lectura dudosa"); }
        texts.push(i);
    }
    // las variables, con sus apariciones en las cajas
    let vars: Vec<VarDoc> = an.v.iter().map(|v| VarDoc { name: v.name.clone(), role: v.role.into(), value: v.value.clone(), original: v.value.clone(), shared: v.shared, confidence: tf(v.conf, 3), changed: false,
        instances: v.inst.iter().filter_map(|q| uid_of.get(&q.line).map(|(u, off)| InstDoc { uid: u.clone(), start: off + q.a, end: off + q.b, case: q.case, label: q.label.clone(), inside: q.inside, template: false })).collect() })
        .filter(|v| !v.instances.is_empty()).collect();
    for v in &vars { for q in &v.instances { if let Some(e) = sc.cajas.iter_mut().find(|t| t.uid == q.uid) { e.sem.variables.push(v.name.clone()); e.sem.spans.push(Tramo { role: v.role.clone(), start: q.start, end: q.end, variable: v.name.clone() }); } } }
    for &i in &texts { let e = &mut sc.cajas[i]; let mut seen = vec![]; for n in &e.sem.variables { if !seen.contains(n) { seen.push(n.clone()); } } e.sem.variables = seen; e.sem.spans.sort_by_key(|s| s.start); }
    let line_of = |k: usize| { let l = &an.l[k]; (uid_of.get(&l.i).map(|x| x.0.clone()).unwrap_or_default(), l.text.clone()) };
    sc.doc = Some(Documento {
        th: tf(th, 6), tipo: an.tipo.clone(),
        blocks: an.b.iter().map(|b| BloqueDoc { id: b.id.clone(), kind: b.kind, align: b.align, lead: b.lead.map(|v| tf(v, 4)), lines: b.lines.iter().map(|&k| line_of(k)).collect() }).collect(),
        reading_order: an.o.iter().map(|&i| an.b[i].id.clone()).collect(),
        tables: an.t.iter().enumerate().map(|(ti, t)| json!({"id": t.id, "rows": t.rows, "cols": t.cols, "header_row": t.header,
            "cells": an.l.iter().enumerate().filter(|(_, l)| l.cell.as_ref().map_or(false, |c| c.table == ti)).map(|(k, l)| { let c = l.cell.as_ref().unwrap(); json!({"uid": line_of(k).0, "row": c.row, "col": c.col, "text": l.text}) }).collect::<Vec<_>>()})).collect(),
        signatures: an.l.iter().enumerate().filter(|(_, l)| l.role == "signature").map(|(k, _)| line_of(k)).collect(),
        variables: vars, relations: an.r.clone(), report: vec![], lines: an.l.len(), boxes: texts.len(), letters: taken.len(), ms_apply: t0.elapsed().as_secs_f64() * 1000.0, template: false,
    });
    true
}

// ------------------------------------------------------------------------------------------------ cambiar el contenido
/// docReplace: sustituye [a, b) del texto por str dentro del tramo donde empieza
fn replace(e: &mut Caja, a: usize, b: usize, s: &str) {
    let n = e.segs.len(); let mut pos = 0; let mut done = false; let mut out = vec![];
    for (i, sg) in e.segs.iter().enumerate() {
        let (s0, s1) = (pos, pos + nch(sg)); pos = s1; let mut t = sg.clone();
        let (lo, hi) = (a.max(s0), b.min(s1));
        let here = !done && a >= s0 && (a < s1 || i == n - 1 || (a == s1 && b == a));
        if here { t = format!("{}{}{}", sl(sg, 0, a - s0), s, sl_from(sg, (a - s0).max(hi.saturating_sub(s0)))); done = true; }
        else if hi > lo { t = format!("{}{}", sl(sg, 0, lo - s0), sl_from(sg, hi - s0)); }
        out.push(t);
    }
    let m = out.len(); e.segs = out.into_iter().enumerate().filter(|(i, q)| !q.is_empty() || m == 1 || *i == 0).map(|x| x.1).collect();
    if e.segs.is_empty() { e.segs = vec![String::new()]; }
}
const DOC_TRACK: f64 = 25.0;
#[derive(Clone, Debug)]
pub struct Ajuste { pub uid: String, pub ok: bool, pub how: &'static str, pub over: Option<f64>, pub tracking: Option<f64>, pub size: Option<f64>, pub from: Option<f64> }
fn fits(e: &Caja, cat: &Catalogo, th: f64) -> ((f64, f64, f64, usize), bool) { let r = e.doc_room.as_ref().unwrap(); let x = extent(e, cat, th); let ok = x.0 >= r.left - 0.5 && x.1 <= r.right + 0.5 && x.2 <= r.below + 0.5; (x, ok) }
/// docFitBox: ¿cabe? tal cual; si no, con un poco menos de espaciado; si no, lo que diga su regla
fn fit_box(e: &mut Caja, cat: &Catalogo, th: f64) -> Ajuste {
    let mut a = Ajuste { uid: e.uid.clone(), ok: true, how: "sin límites", over: None, tracking: None, size: None, from: None };
    if e.doc_room.is_none() { return a; }
    if fits(e, cat, th).1 { a.how = "cabe"; return a; }
    let tr0 = e.tracking;
    for k in 1..=5 { e.tracking = tf(tr0 - DOC_TRACK * k as f64 / 5.0, 2); if fits(e, cat, th).1 { a.how = "espaciado"; a.tracking = Some(e.tracking); a.from = Some(tr0); return a; } }
    e.tracking = tr0;
    let pol = e.edit.overflow_policy; let sz0 = e.size;
    if pol == "shrink" {
        let min = e.edit.min_size.unwrap_or(0.8 * sz0); let mut sz = sz0 * 0.98;
        while sz >= min - 1e-6 { e.size = tf(sz, 3); if fits(e, cat, th).1 { a.how = "tamaño"; a.size = Some(e.size); a.from = Some(sz0); return a; } sz *= 0.98; }
        e.size = sz0;
    }
    if pol == "wrap" && !(e.max_width > 0.0) {
        let r = e.doc_room.clone().unwrap();
        let room = if e.anchor == "right" { r.u1 - r.left } else if e.anchor == "center" { 2.0 * (r.right - (r.u0 + r.u1) / 2.0).min((r.u0 + r.u1) / 2.0 - r.left) } else { r.right - r.u0 };
        e.max_width = tf(room, 3); if !(e.lead > 0.0) { e.lead = 1.2; } if fits(e, cat, th).1 { a.how = "en dos líneas"; return a; }
        e.max_width = 0.0;
    }
    let (x, _) = fits(e, cat, th); let r = e.doc_room.as_ref().unwrap();
    a.ok = false; a.how = "no cabe"; a.over = Some(tf((x.1 - r.right).max(r.left - x.0).max(x.2 - r.below).max(0.0), 2)); a
}
/// docTouch: al primer cambio, la caja se ve y sus letras pasan a la capa oculta «Letras originales»
pub fn touch(sc: &mut EscenaDoc, i: usize) -> bool {
    if !sc.cajas[i].doc_clean { return false; }
    if sc.cajas[i].sig() == sc.cajas[i].doc_sig { return false; }
    touch_ya(sc, i)
}
/// La caja limpia pasa a ser texto aunque no haya cambiado (exportar todo el texto como editable)
pub fn touch_ya(sc: &mut EscenaDoc, i: usize) -> bool {
    if !sc.cajas[i].doc_clean { return false; }
    sc.cajas[i].doc_clean = false;
    let uid = sc.cajas[i].uid.clone();
    let cand: Vec<usize> = (0..sc.piezas.len()).filter(|&k| sc.piezas[k].doc_of.as_deref() == Some(&uid) && !sc.piezas[k].del && sc.piezas[k].layer != CAPA_OCULTA).collect();
    // p19 (docTouchFin): de sus piezas, solo las que caen sobre sus letras medidas en el Original pasan a la capa oculta
    let geos = sc.cajas[i].doc_geo.clone();
    let gone = if sc.orig.is_some() { crate::fondo::solo_letras(sc, &geos, &cand) } else { cand.clone() };
    if std::env::var_os("RECREAR_DEPURA").is_some() { eprintln!("touch {uid}: cand {} gone {}", cand.len(), gone.len()); for &k in &gone { eprintln!("  gone {} bb {:?} layer {}", sc.piezas[k].id, sc.piezas[k].bb, sc.piezas[k].layer); } }
    for &k in &gone { sc.piezas[k].doc_layer = Some(sc.piezas[k].layer); sc.piezas[k].layer = CAPA_OCULTA; }
    let g: HashSet<usize> = gone.iter().copied().collect();
    let tinta = rgb_hex(&sc.cajas[i].fill);
    for geo in &geos {
        let hl = if sc.orig.is_some() { crate::fondo::hueco_letra(sc, geo) } else { None };
        let t = rgb_hex(&geo.fill).or(tinta);
        match hl { Some(f) => { ocr_holes(geo.p, geo.size, sc, &g, Some(&*f), t); } None => { ocr_holes(geo.p, geo.size, sc, &g, None, t); } }
    }
    // y lo de detrás de las letras viejas, a reconstruir (fondo::al_dia, como «Listo»). También si no se encontró ninguna
    // pieza «suya» (las letras se vectorizaron con otra cosa, como el borde de una celda): el relleno se pone encima de
    // ellas; antes se quedaban a la vista debajo del texto nuevo
    if sc.orig.is_some() { sc.pend.push((uid, gone)); }
    true
}
/// «#RRGGBB» → [r, g, b].
fn rgb_hex(h: &str) -> Option<[f64; 3]> {
    if h.len() < 7 || !h.starts_with('#') { return None; }
    let v = u32::from_str_radix(h.get(1..7)?, 16).ok()?; Some([(v >> 16 & 255) as f64, (v >> 8 & 255) as f64, (v & 255) as f64])
}
fn apply_case(v: &str, k: &str) -> String { if k == "upper" { v.to_uppercase() } else if k == "lower" { v.to_lowercase() } else { v.to_string() } }
/// docNumWrite: el número con el formato del original (separadores, símbolo, decimales)
pub fn num_write(v: f64, f: &NumFmt) -> String {
    let neg = v < 0.0; let s = jsm::to_fixed(v.abs(), f.nd); let mut it = s.split('.'); let ip = it.next().unwrap_or("0").to_string(); let dp = it.next().map(|x| x.to_string());
    let mut i = ip.clone();
    if !f.ths.is_empty() { let d: Vec<char> = ip.chars().collect(); let mut o = String::new(); for (k, c) in d.iter().enumerate() { if k > 0 && (d.len() - k) % 3 == 0 { o += &f.ths; } o.push(*c); } i = o; }
    let mut t = format!("{}{}{}", if neg { "-" } else { "" }, i, dp.map(|d| format!("{}{}", f.dec.unwrap_or('.'), d)).unwrap_or_default());
    if let Some(cur) = &f.cur { t = if f.pre { format!("{}{}{}", cur, if f.sp { " " } else { "" }, t) } else { format!("{}{}{}", t, if f.sp { " " } else { "" }, cur) }; }
    t
}
fn round_by(mode: &str, x: f64) -> f64 {
    match mode { "half_even" => { let f = x.floor(); let d = x - f; if (d - 0.5).abs() < 1e-9 { if f % 2.0 != 0.0 { f + 1.0 } else { f } } else { jsm::round(x) } }
        "down" => (x + 1e-9).floor(), "up" => (x - 1e-9).ceil(), _ => (x + 0.5 + 1e-9).floor() }
}
/// docRelCalc: el resultado de una cuenta, en céntimos enteros
pub fn rel_calc(r: &Relacion, vals: &[f64]) -> f64 {
    let c: Vec<f64> = vals.iter().map(|v| jsm::round(v * 100.0)).collect();
    match r.kind { "percent" => round_by(r.round.unwrap_or("half_up"), c[0] * r.pct.unwrap_or(0.0) / 100.0) / 100.0,
        "product" => { let ai = jsm::round(vals[0] * 1e6) / 1e6; let rest: f64 = if vals.len() > 2 { vals[2..].iter().product() } else { 1.0 }; jsm::round(ai * c[1] * rest + 1e-9) / 100.0 }
        _ => c.iter().sum::<f64>() / 100.0 }
}
#[derive(Clone, Debug, Default)]
pub struct ResVar { pub ok: bool, pub msg: Option<String>, pub boxes: Vec<String>, pub skipped: Vec<(String, &'static str)>, pub fits: Vec<Ajuste>, pub cascade: Vec<(String, String)> }
/// docSetVar: cambia un campo en todos sus sitios y recalcula las cuentas en las que entra
pub fn set_var(sc: &mut EscenaDoc, name: &str, value: &str, cat: &Catalogo, depth: usize) -> ResVar {
    let mut res = ResVar::default();
    let Some(doc) = sc.doc.as_mut() else { res.msg = Some("sin documento".into()); return res; };
    let Some(vi) = doc.variables.iter().position(|q| q.name == name) else { res.msg = Some(format!("no hay campo «{name}»")); return res; };
    let mut touched: Vec<usize> = vec![];
    let ninst = doc.variables[vi].instances.len();
    for qi in 0..ninst {
        let q = sc.doc.as_ref().unwrap().variables[vi].instances[qi].clone();
        let Some(ei) = sc.caja(&q.uid) else { res.skipped.push((q.uid.clone(), "la caja ya no está")); continue; };
        if sc.cajas[ei].edit.locked { res.skipped.push((q.uid.clone(), "bloqueada")); continue; }
        let nv = apply_case(value, q.case); let cur = sl(&sc.cajas[ei].plain(), q.start, q.end);
        if cur == nv { continue; }
        replace(&mut sc.cajas[ei], q.start, q.end, &nv);
        let d = nch(&nv) as isize - (q.end - q.start) as isize; let end0 = q.end;
        let sh = |v: usize| (v as isize + d) as usize;
        let doc = sc.doc.as_mut().unwrap();
        for (wi, w) in doc.variables.iter_mut().enumerate() { for (ri, r) in w.instances.iter_mut().enumerate() { if !(wi == vi && ri == qi) && r.uid == q.uid && r.start >= end0 { r.start = sh(r.start); r.end = sh(r.end); } } }
        for spn in sc.cajas[ei].sem.spans.iter_mut() { if spn.start >= end0 { spn.start = sh(spn.start); spn.end = sh(spn.end); } else if spn.variable == name && spn.start == q.start { spn.end = sh(spn.end); } }
        let qq = &mut doc.variables[vi].instances[qi]; qq.end = sh(qq.end);
        if !touched.contains(&ei) { touched.push(ei); }
    }
    { let v = &mut sc.doc.as_mut().unwrap().variables[vi]; v.value = value.to_string(); v.changed = v.value != v.original; }
    let th = sc.doc.as_ref().unwrap().th;
    for &ei in &touched {
        sc.cajas[ei].bb = maquetar(&sc.cajas[ei], cat).caja;
        let f = fit_box(&mut sc.cajas[ei], cat, th); sc.cajas[ei].bb = maquetar(&sc.cajas[ei], cat).caja;
        let p40 = sl(&sc.cajas[ei].plain(), 0, 40); let uid = sc.cajas[ei].uid.clone();
        let doc = sc.doc.as_mut().unwrap();
        if !f.ok { doc.report.push(Aviso { k: "no_cabe", uid: uid.clone(), variable: Some(name.into()), over_px: f.over, msg: format!("«{p40}» no cabe en su sitio (sobran {} px). La dejé con su fuente y su tamaño: revísala.", fmt1(f.over.unwrap_or(0.0))) }); }
        else if f.how == "espaciado" { doc.report.push(Aviso { k: "espaciado", uid: uid.clone(), variable: Some(name.into()), over_px: None, msg: format!("«{p40}»: junté un poco las letras ({} ‰) para que quepa.", fmt1(f.tracking.unwrap() - f.from.unwrap())) }); }
        else if f.how == "tamaño" { doc.report.push(Aviso { k: "tamaño", uid: uid.clone(), variable: Some(name.into()), over_px: None, msg: format!("«{p40}»: la reduje de {} a {} px, como pide su regla.", fmt1(f.from.unwrap()), fmt1(f.size.unwrap())) }); }
        else if f.how == "en dos líneas" { doc.report.push(Aviso { k: "en dos líneas", uid: uid.clone(), variable: Some(name.into()), over_px: None, msg: format!("«{p40}»: pasa a dos líneas, como pide su regla.") }); }
        res.fits.push(f); res.boxes.push(uid);
        touch(sc, ei);
    }
    // las cuentas: si el campo entra en una relación, el resultado se recalcula con el mismo formato
    if depth < 6 {
        let rels = sc.doc.as_ref().unwrap().relations.clone();
        for r in rels {
            if !r.of.iter().any(|n| n == name) { continue; }
            let doc = sc.doc.as_ref().unwrap();
            let num = |n: &str| doc.variables.iter().find(|q| q.name == n).and_then(|w| num_fmt(&w.value).val);
            let vals: Vec<Option<f64>> = r.of.iter().map(|n| num(n)).collect(); if vals.iter().any(|x| x.is_none()) { continue; }
            let out = rel_calc(&r, &vals.into_iter().map(|x| x.unwrap()).collect::<Vec<_>>());
            let Some(tv) = doc.variables.iter().find(|q| q.name == r.result) else { continue; };
            let nv = num_write(out, &num_fmt(&tv.value));
            if nv != tv.value { let sub = set_var(sc, &r.result, &nv, cat, depth + 1); res.cascade.push((r.result.clone(), nv)); res.cascade.extend(sub.cascade); }
        }
    }
    res.ok = !res.fits.iter().any(|f| !f.ok);
    res
}
/// docSetText: el texto entero de una caja (un párrafo nuevo), con su estilo, su ancho y su interlineado
pub fn set_text(sc: &mut EscenaDoc, uid: &str, text: &str, cat: &Catalogo) -> Ajuste {
    let mut no = Ajuste { uid: uid.into(), ok: false, how: "la caja ya no está", over: None, tracking: None, size: None, from: None };
    let Some(mut ei) = sc.caja(uid) else { return no; };
    if sc.cajas[ei].edit.locked { no.how = "bloqueada"; return no; }
    let mut uid = uid.to_string();
    let blk = sc.doc.as_ref().unwrap().blocks.iter().find(|b| b.id == sc.cajas[ei].sem.block).cloned();
    if let Some(blk) = blk { if blk.kind == "paragraph" && !(sc.cajas[ei].doc_offs.len() > 1) {
        // solo las líneas con su mismo estilo (familia y tamaño): una línea con otra letra no es del mismo párrafo, aunque el lector las juntara
        let (f0, s0) = (sc.cajas[ei].font.clone(), sc.cajas[ei].size);
        let mut mates: Vec<usize> = (0..sc.cajas.len()).filter(|&k| { let o = &sc.cajas[k]; !o.del && o.is_doc && o.sem.block == blk.id && !o.edit.locked && o.font == f0 && (o.size / s0.max(1e-9) - 1.0).abs() <= 0.15 }).collect();
        if mates.len() > 1 {
            mates.sort_by(|a, b| sc.cajas[*a].y.partial_cmp(&sc.cajas[*b].y).unwrap()); let host = mates[0];
            let wmax = mates.iter().flat_map(|&k| sc.cajas[k].doc_geo.iter().map(|g| g.p[2])).fold(f64::NEG_INFINITY, f64::max);
            sc.cajas[host].max_width = tf(1.02 * wmax, 3); if let Some(l) = blk.lead { sc.cajas[host].lead = l; }
            let mut vote: Vec<((String, u16, Option<u32>), usize)> = vec![];
            for &k in &mates { let o = &sc.cajas[k]; let key = (o.font.clone(), o.wt, o.peso_fino); let n = nch(&o.plain()); match vote.iter_mut().find(|v| v.0 == key) { Some(v) => v.1 += n, None => vote.push((key, n)) } }
            vote.sort_by(|a, b| b.1.cmp(&a.1)); let (font, wt, fino) = vote[0].0.clone();
            let same: Vec<usize> = mates.iter().copied().filter(|&k| sc.cajas[k].font == font && sc.cajas[k].wt == wt && sc.cajas[k].peso_fino == fino).collect();
            let size = tf(med(&same.iter().map(|&k| sc.cajas[k].size).collect::<Vec<_>>()), 3); let trk = tf(med(&same.iter().map(|&k| sc.cajas[k].tracking).collect::<Vec<_>>()), 2);
            let mut fc: Vec<(String, usize)> = vec![]; for &k in &same { let o = &sc.cajas[k]; let n = nch(&o.plain()); match fc.iter_mut().find(|v| v.0 == o.fill) { Some(v) => v.1 += n, None => fc.push((o.fill.clone(), n)) } }
            let mut fs = fc.clone(); fs.sort_by(|a, b| b.1.cmp(&a.1));
            { let h = &mut sc.cajas[host]; h.font = font; h.wt = wt; h.peso_fino = fino; h.size = size; h.tracking = trk; h.fill = fs[0].0.clone(); }
            for &k in &mates[1..] {
                sc.cajas[k].segs = vec![String::new()]; sc.cajas[k].doc_free = true; touch(sc, k); sc.cajas[k].del = true; sc.cajas[k].doc_merged = Some(sc.cajas[host].uid.clone());
                let ou = sc.cajas[k].uid.clone(); for v in sc.doc.as_mut().unwrap().variables.iter_mut() { v.instances.retain(|q| q.uid != ou); }
            }
            let hu = sc.cajas[host].uid.clone();
            sc.doc.as_mut().unwrap().report.push(Aviso { k: "parrafo_unido", uid: hu.clone(), msg: format!("Junté las {} líneas del párrafo en una sola caja para escribir el texto nuevo.", mates.len()), ..Default::default() });
            ei = host; uid = hu;
        }
    } }
    sc.cajas[ei].segs = vec![text.to_string()]; sc.cajas[ei].doc_free = true;
    for v in sc.doc.as_mut().unwrap().variables.iter_mut() { v.instances.retain(|q| q.uid != uid); }
    sc.cajas[ei].sem.spans.clear(); sc.cajas[ei].sem.variables.clear();
    let th = sc.doc.as_ref().unwrap().th;
    sc.cajas[ei].bb = maquetar(&sc.cajas[ei], cat).caja; let f = fit_box(&mut sc.cajas[ei], cat, th); sc.cajas[ei].bb = maquetar(&sc.cajas[ei], cat).caja;
    if !f.ok { sc.doc.as_mut().unwrap().report.push(Aviso { k: "no_cabe", uid: uid.clone(), variable: None, over_px: f.over, msg: format!("El texto nuevo de «{}…» no cabe en su sitio (sobran {} px). Lo dejé con su fuente y su tamaño: revísalo.", sl(text, 0, 30), fmt1(f.over.unwrap_or(0.0))) }); }
    touch(sc, ei);
    f
}

// ------------------------------------------------------------------------------------------------ docValidate
#[derive(Clone, Debug)]
pub struct Check { pub k: &'static str, pub ok: bool, pub detail: String }
fn fit_now(e: &Caja, cat: &Catalogo, th: f64) -> bool { if e.doc_room.is_none() { return true; } fits(e, cat, th).1 }
pub fn validar(sc: &EscenaDoc, cat: &Catalogo) -> (bool, Vec<Check>) {
    let mut out = vec![]; let Some(doc) = sc.doc.as_ref() else { return (true, out); };
    let boxes: Vec<&Caja> = sc.cajas.iter().filter(|e| e.is_doc && !e.del).collect();
    // 1 el texto que no es de ningún campo sigue igual
    let mut bad = 0;
    for e in &boxes {
        if e.doc_free { continue; }
        let mut exp: Vec<char> = e.doc_text.join(" ").chars().collect();
        if e.doc_offs.len() > 1 { exp = vec![]; for (i, t) in e.doc_text.iter().enumerate() { if i > 0 && exp.len() < e.doc_offs[i] { exp.push(' '); } exp.truncate(e.doc_offs[i]); exp.extend(t.chars()); } }
        let mut ins: Vec<(&InstDoc, &VarDoc)> = doc.variables.iter().flat_map(|v| v.instances.iter().filter(|q| q.uid == e.uid).map(move |q| (q, v))).collect();
        ins.sort_by(|a, b| b.0.start.cmp(&a.0.start));
        let mut rebuilt: Vec<char> = e.plain().chars().collect();
        for (q, _) in &ins { let (a, b) = (q.start.min(rebuilt.len()), q.end.min(rebuilt.len())); rebuilt.splice(a..b, ['\0']); }
        let mut offs0 = vec![]; let mut acc: isize = 0;
        for (q, v) in ins.iter().rev() { let len0 = nch(&v.original) as isize; let a = q.start as isize - acc; offs0.push((a, a + len0)); acc += (q.end - q.start) as isize - len0; }
        let mut orig = exp;
        for (a, b) in offs0.into_iter().rev() { let (a, b) = ((a.max(0) as usize).min(orig.len()), (b.max(0) as usize).min(orig.len())); let b = b.max(a); orig.splice(a..b, ['\0']); }
        if orig != rebuilt { bad += 1; }
    }
    out.push(Check { k: "texto_conservado", ok: bad == 0, detail: if bad > 0 { format!("{bad} {} fuera de sus campos", if bad == 1 { "caja cambió" } else { "cajas cambiaron" }) } else { "todo lo que no es un campo sigue igual".into() } });
    // 2 cada campo dice lo mismo en todos sus sitios
    let mut inc = vec![];
    for v in &doc.variables { let mut seen = HashSet::new(); for q in &v.instances { let Some(i) = sc.caja(&q.uid) else { continue; }; let t = sl(&sc.cajas[i].plain(), q.start, q.end); seen.insert(if q.template { format!("{{{{{}}}}}", v.name) } else { norm(&t) }); }
        if seen.len() > 1 && !seen.iter().any(|s| s.starts_with("{{")) { inc.push(v.name.clone()); } }
    out.push(Check { k: "campos_coherentes", ok: inc.is_empty(), detail: if !inc.is_empty() { format!("distintos en sus sitios: {}", inc.join(", ")) } else { format!("{} campos, iguales en todos sus sitios", doc.variables.len()) } });
    // 3 bloqueadas intactas
    let lk = boxes.iter().filter(|e| e.edit.locked && e.sig() != e.doc_sig).count();
    out.push(Check { k: "bloqueadas_intactas", ok: lk == 0, detail: if lk > 0 { format!("{lk} cajas bloqueadas cambiaron") } else { "ninguna caja bloqueada cambió".into() } });
    // 4 choques
    let th = doc.th; let ext: Vec<(f64, f64, f64, usize)> = boxes.iter().map(|e| extent(e, cat, th)).collect(); let mut hits: Vec<String> = vec![];
    for (i, e) in boxes.iter().enumerate() {
        if e.doc_clean { continue; } let x = ext[i]; let Some(r) = &e.doc_room else { continue; };
        for (j, o) in boxes.iter().enumerate() { if i == j { continue; } let y = ext[j]; let Some(or) = &o.doc_room else { continue; };
            let ov = x.2.min(or.bot) - r.top.max(or.top); if ov > 0.3 * r.size.min(or.size) && x.1.min(y.1) - x.0.max(y.0) > 0.3 * r.size.min(or.size) { hits.push(format!("{}×{}", e.uid, o.uid)); } }
        if x.1 > r.right + 0.5 || x.0 < r.left - 0.5 || x.2 > r.below + 0.5 { hits.push(format!("{} fuera de su sitio", e.uid)); }
    }
    let mut hs: Vec<String> = vec![]; for h in hits { let mut p: Vec<&str> = h.split('×').collect(); p.sort(); let k = p.join("×"); if !hs.contains(&k) { hs.push(k); } }
    out.push(Check { k: "sin_choques", ok: hs.is_empty(), detail: if !hs.is_empty() { format!("{} {}: {}", hs.len(), if hs.len() == 1 { "choque" } else { "choques" }, hs.iter().take(4).cloned().collect::<Vec<_>>().join(", ")) } else { "ningún texto pisa a otro ni se sale".into() } });
    // 5 completo
    let lost = boxes.iter().filter(|e| !e.doc_clean && sc.piezas.iter().filter(|x| x.doc_of.as_deref() == Some(&e.uid)).count() != e.doc_letters).count();
    let merged = sc.cajas.iter().filter(|e| e.del && e.doc_merged.is_some()).count();
    out.push(Check { k: "contenido_completo", ok: boxes.len() + merged == doc.boxes && lost == 0, detail: format!("{} de {} cajas; letras originales guardadas{}", boxes.len(), doc.boxes, if lost > 0 { format!(", salvo en {lost}") } else { String::new() }) });
    // 6 las cuentas cuadran
    let mut rbad = vec![];
    for r in &doc.relations { let num = |n: &str| doc.variables.iter().find(|q| q.name == n).and_then(|w| num_fmt(&w.value).val); let vals: Vec<Option<f64>> = r.of.iter().map(|n| num(n)).collect(); let res = num(&r.result);
        if vals.iter().any(|x| x.is_none()) || res.is_none() { continue; } let want = rel_calc(r, &vals.into_iter().map(|x| x.unwrap()).collect::<Vec<_>>());
        if jsm::round(want * 100.0) != jsm::round(res.unwrap() * 100.0) { rbad.push(r.result.clone()); } }
    out.push(Check { k: "cuentas", ok: rbad.is_empty(), detail: if !rbad.is_empty() { format!("no cuadran: {}", rbad.join(", ")) } else { format!("{} cuentas cuadran", doc.relations.len()) } });
    // 7 nada duplicado
    let mut dup = 0; for i in 0..boxes.len() { for j in i + 1..boxes.len() { let (a, b) = (boxes[i], boxes[j]); if a.plain() == b.plain() && (a.x - b.x).hypot(a.y - b.y) < 0.3 * a.size { dup += 1; } } }
    out.push(Check { k: "sin_duplicados", ok: dup == 0, detail: if dup > 0 { format!("{dup} cajas repetidas") } else { "ninguna caja repetida".into() } });
    // 8 desbordes pendientes
    let ov = doc.report.iter().filter(|r| r.k == "no_cabe" && sc.caja(&r.uid).map_or(false, |i| !fit_now(&sc.cajas[i], cat, th))).count();
    out.push(Check { k: "desbordes", ok: ov == 0, detail: if ov > 0 { format!("{ov} {}: revísalos", if ov == 1 { "texto no cabe" } else { "textos no caben" }) } else { "todo cabe en su sitio".into() } });
    (out.iter().all(|c| c.ok), out)
}

// ------------------------------------------------------------------------------------------------ pintar y escena.json v2
fn color(hex: &str) -> skia_safe::Color { let v = u32::from_str_radix(hex.get(1..7).unwrap_or("000000"), 16).unwrap_or(0); skia_safe::Color::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8) }
/// Una pieza en el lienzo: sus curvas (par-impar, con suavizado) o, si es del fondo reconstruido, sus tramos de píxeles tal cual
/// (opacos, sin suavizar: como los escribe fondoPinta). zona: solo los tramos de esas filas y columnas
fn pieza(cv: &skia_safe::Canvas, e: &Pieza, zona: Option<[f64; 4]>) {
    use skia_safe::{Paint, PathBuilder, PathFillType, Rect};
    let mut pa = Paint::default(); pa.set_color(color(&e.fill));
    if let Some(r) = &e.runs {
        pa.set_anti_alias(false);
        for t in r.chunks_exact(3) {
            if let Some([x0, y0, w, h]) = zona { let y = t[1] as f64; if y < y0 || y >= y0 + h || (t[0] as f64) >= x0 + w + 2.0 || ((t[0] + t[2]) as f64) <= x0 - 2.0 { continue; } }
            cv.draw_rect(Rect::from_xywh(t[0] as f32, t[1] as f32, t[2] as f32, 1.0), &pa);
        }
        return;
    }
    let mut pb = PathBuilder::new();
    for sp in &e.paths { let n = sp.len(); let pt = |q: &Node| ((q.x + 0.0) as f32, (q.y + 0.0) as f32); pb.move_to(pt(&sp[0]));
        for j in 0..n { let (a, b) = (&sp[j], &sp[(j + 1) % n]); pb.cubic_to((a.ox as f32, a.oy as f32), (b.ix as f32, b.iy as f32), pt(b)); } pb.close(); }
    let mut p = pb.detach(); p.set_fill_type(PathFillType::EvenOdd);
    pa.set_anti_alias(true); cv.draw_path(&p, &pa);
}
/// La pieza tal cual (para pintar con otro color, como fondoSoloLetras)
pub fn pieza_en(cv: &skia_safe::Canvas, e: &Pieza) { pieza(cv, e, None) }
/// fondoPinta: lo que se ve en una zona de la imagen (RGBA, sobre blanco y el fondo de la escena), sin las cajas de texto ni las
/// piezas «fuera»; las de «subir» (letras viejas ya escondidas) se pintan en la capa que tenían
pub fn pintar_zona(sc: &EscenaDoc, x0: i64, y0: i64, w: usize, h: usize, fuera: &dyn Fn(usize) -> bool, subir: Option<&HashSet<usize>>) -> Vec<u8> {
    use skia_safe::{surfaces, AlphaType, ColorType, ImageInfo, Paint, Rect};
    let mut s = surfaces::raster_n32_premul((w as i32, h as i32)).expect("lienzo"); let cv = s.canvas();
    cv.clear(skia_safe::Color::WHITE);
    cv.translate((-x0 as f32, -y0 as f32));
    let mut bg = Paint::default(); bg.set_color(color(&sc.background)); cv.draw_rect(Rect::from_wh(sc.w as f32, sc.h as f32), &bg);
    let z = [x0 as f64, y0 as f64, w as f64, h as f64];
    let mut els: Vec<(u8, f64, usize)> = vec![];
    for (i, e) in sc.piezas.iter().enumerate() {
        let sube = subir.map_or(false, |g| g.contains(&i)); let layer = if sube { e.doc_layer.unwrap_or(e.layer) } else { e.layer };
        if e.del || (!sube && fuera(i)) || layer == CAPA_OCULTA { continue; }
        if e.runs.is_none() { let b = e.bb; if !(b[0] < z[0] + z[2] + 2.0 && b[0] + b[2] > z[0] - 2.0 && b[1] < z[1] + z[3] + 2.0 && b[1] + b[3] > z[1] - 2.0) { continue; } }
        els.push((layer, e.z, i));
    }
    els.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.partial_cmp(&b.1).unwrap()));
    for (_, _, i) in els { pieza(cv, &sc.piezas[i], Some(z)); }
    let info = ImageInfo::new((w as i32, h as i32), ColorType::RGBA8888, AlphaType::Unpremul, None);
    let mut buf = vec![0u8; w * h * 4]; assert!(s.read_pixels(&info, &mut buf, w * 4, (0, 0)));
    buf
}
pub(crate) fn calibrar(cajas: &mut [Caja], src: &crate::lienzo::Img, cat: &Catalogo) {
    cuadricula::calibrar(cajas, src, cat);
}

/// El lienzo parcial y el dibujo completo deben tomar la misma decisión.
pub fn pintar_tramo(cv: &skia_safe::Canvas, e: &Caja, cara: &Cara, r: &Run, y: f64, pa: &skia_safe::Paint) {
    if cuadricula::pintar(cv, e, cara, r, y, pa).is_none() {
        let p = trazado::tramo(cara, r, y);
        if trazado::pintar(cv, &p, pa).is_none() { cv.draw_path(&p, pa); }
    }
}

/// La escena como la pinta el lienzo de la app (paintScene): el fondo, las piezas a la vista y las cajas que ya no son la línea original.
pub fn pintar(sc: &EscenaDoc, cat: &Catalogo, k: f64) -> (usize, usize, Vec<u8>) {
    use skia_safe::{surfaces, AlphaType, ColorType, ImageInfo, Paint, Rect};
    let (w, h) = ((sc.w * k).round() as i32, (sc.h * k).round() as i32);
    let mut s = surfaces::raster_n32_premul((w, h)).expect("lienzo"); let cv = s.canvas();
    let mut bg = Paint::default(); bg.set_color(color(&sc.background)); cv.draw_rect(Rect::from_wh(w as f32, h as f32), &bg);
    cv.scale((k as f32, k as f32));
    let mut els: Vec<(u8, f64, usize, bool)> = sc.piezas.iter().enumerate().filter(|(_, e)| !e.del && e.layer != CAPA_OCULTA).map(|(i, e)| (e.layer, e.z, i, false))
        .chain(sc.cajas.iter().enumerate().filter(|(_, e)| !e.del && !e.doc_clean).map(|(i, e)| (e.layer, e.z, i, true))).collect();
    els.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.partial_cmp(&b.1).unwrap()));
    for (_, _, i, caja) in els {
        if !caja { pieza(cv, &sc.piezas[i], None); } else {
            let e = &sc.cajas[i]; let Some(cara) = cara_caja(cat, e) else { continue; }; let l = maquetar(e, cat);
            cv.save();
            cv.concat(&matriz_caja(e));
            let mut pa = Paint::default(); pa.set_anti_alias(true); pa.set_color(color(&e.fill));
            for ln in &l.lines { for r in &ln.runs { if r.t.trim().is_empty() { continue; } pintar_tramo(cv, e, &cara, r, ln.y - r.shift, &pa); } }
            cv.restore();
        }
    }
    let info = ImageInfo::new((w, h), ColorType::RGBA8888, AlphaType::Unpremul, None);
    let mut buf = vec![0u8; (w * h * 4) as usize]; assert!(s.read_pixels(&info, &mut buf, (w * 4) as usize, (0, 0)));
    (w as usize, h as usize, buf)
}
/// Solo las cajas de texto (sobre transparente), como pinta tests/fondo.js «los textos nuevos»
pub fn pintar_textos(sc: &EscenaDoc, cat: &Catalogo) -> Vec<u8> {
    use skia_safe::{surfaces, AlphaType, ColorType, ImageInfo, Paint};
    let (w, h) = (sc.w.round() as i32, sc.h.round() as i32);
    let mut s = surfaces::raster_n32_premul((w, h)).expect("lienzo"); let cv = s.canvas(); cv.clear(skia_safe::Color::TRANSPARENT);
    let mut els: Vec<&Caja> = sc.cajas.iter().filter(|e| !e.del && !e.doc_clean).collect(); els.sort_by(|a, b| a.z.partial_cmp(&b.z).unwrap());
    for e in els {
        let Some(cara) = cara_caja(cat, e) else { continue; }; let l = maquetar(e, cat);
        cv.save();
        cv.concat(&matriz_caja(e));
        let mut pa = Paint::default(); pa.set_anti_alias(true); pa.set_color(color(&e.fill));
        for ln in &l.lines { for r in &ln.runs { if r.t.trim().is_empty() { continue; } pintar_tramo(cv, e, &cara, r, ln.y - r.shift, &pa); } }
        cv.restore();
    }
    let info = ImageInfo::new((w, h), ColorType::RGBA8888, AlphaType::Unpremul, None);
    let mut buf = vec![0u8; (w * h * 4) as usize]; assert!(s.read_pixels(&info, &mut buf, (w * 4) as usize, (0, 0)));
    buf
}
fn r3(v: f64) -> f64 { jsm::round(v * 1000.0) / 1000.0 }
/// docJSON: lo del documento en escena.json v2
pub fn doc_json(sc: &EscenaDoc, cat: &Catalogo) -> Value {
    let Some(d) = sc.doc.as_ref() else { return json!({}); };
    let mut ids = serde_json::Map::new(); for e in &sc.piezas { if !e.del { ids.insert(e.id.clone(), json!(e.uid)); } } for e in &sc.cajas { if !e.del { ids.insert(e.id.clone(), json!(e.uid)); } }
    let texts: Vec<Value> = sc.cajas.iter().filter(|e| e.is_doc && !e.del).map(|e| { let l = maquetar(e, cat); let s = &e.sem;
        json!({"uid": e.uid, "id": e.id, "text": l.texto, "original_text": e.doc_text.join(if e.doc_offs.len() > 1 { " " } else { "" }), "shows": if e.doc_clean { "letras originales (sin cambios)" } else { "caja de texto" },
            "semantic": {"role": s.role, "variables": s.variables, "spans": s.spans.iter().map(|t| json!({"role": t.role, "start": t.start, "end": t.end, "variable": t.variable})).collect::<Vec<_>>(), "confidence": s.confidence, "source": s.source,
                "ocr_confidence": s.ocr_confidence, "font_match": s.font_match, "review": s.review, "low_confidence": e.doc_low},
            "editing": {"editable": e.edit.editable, "preserve_font": e.edit.preserve_font, "preserve_color": e.edit.preserve_color, "preserve_position": e.edit.preserve_position, "overflow_policy": e.edit.overflow_policy, "locked": e.edit.locked, "min_size": e.edit.min_size},
            "box": {"x": r3(e.x), "y": r3(e.y), "anchor": e.anchor, "maxWidth": r3(e.max_width), "lineHeight": e.lead, "font": e.font, "weight": if e.peso_fino.is_some() { json!(e.peso()) } else { json!(e.wt) }, "italic": e.it, "size": r3(e.size), "color": e.fill, "tracking": e.tracking, "hscale": r3(if e.esc > 0.0 { e.esc } else { 1.0 }),
                "rotation": e.t.as_ref().filter(|t| !is_id(t)).map(|t| r3(t.rot)).unwrap_or(0.0)},
            "letters": sc.piezas.iter().filter(|x| x.doc_of.as_deref() == Some(&e.uid)).map(|x| x.uid.clone()).collect::<Vec<_>>(),
            "room": e.doc_room.as_ref().map(|r| json!({"left": r3(r.left), "right": r3(r.right), "below": r3(r.below), "axis_angle": d.th}))}) }).collect();
    let (ok, checks) = validar(sc, cat);
    json!({"schema": {"name": "recrear-escena", "version": 2, "compatible_with": 1, "extensions": ["uid", "semantic", "editing", "document"], "note": "elements: lo que se dibuja (como en la versión 1). document.texts: cada texto editable con su papel y sus campos"},
        "document": {"type": d.tipo.r#type, "confidence": d.tipo.confidence, "evidence": d.tipo.evidence, "scores": d.tipo.scores, "engine": "local",
            "reading_order": d.reading_order, "blocks": d.blocks.iter().map(|b| json!({"id": b.id, "kind": b.kind, "align": b.align, "lead": b.lead, "lines": b.lines.iter().map(|l| json!({"uid": l.0, "text": l.1})).collect::<Vec<_>>()})).collect::<Vec<_>>(),
            "tables": d.tables, "signatures": d.signatures.iter().map(|l| json!({"uid": l.0, "text": l.1})).collect::<Vec<_>>(),
            "variables": d.variables.iter().map(|v| json!({"name": v.name, "role": v.role, "value": v.value, "original": v.original, "shared": v.shared, "confidence": v.confidence,
                "instances": v.instances.iter().map(|q| json!({"uid": q.uid, "start": q.start, "end": q.end, "case": q.case, "label": q.label})).collect::<Vec<_>>()})).collect::<Vec<_>>(),
            "relations": d.relations.iter().map(|r| json!({"kind": r.kind, "of": r.of, "result": r.result, "pct": r.pct, "round": r.round})).collect::<Vec<_>>(),
            "texts": texts, "element_uids": ids, "report": d.report.iter().map(|r| json!({"k": r.k, "uid": r.uid, "variable": r.variable, "over_px": r.over_px, "msg": r.msg})).collect::<Vec<_>>(),
            "validation": {"ok": ok, "checks": checks.iter().map(|c| json!({"k": c.k, "ok": c.ok, "detail": c.detail})).collect::<Vec<_>>()}}})
}
