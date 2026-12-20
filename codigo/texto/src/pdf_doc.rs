//! El documento editable de un PDF de texto (docPdfRows de la app web): cada tramo del PDF es una línea con su texto
//! exacto, su cuerpo y su sitio; su fuente es la incrustada (si trae todas sus letras) o la equivalente métrica por su
//! nombre (Helvetica → Arimo, Times → Tinos…), y su color y si se ve se miden en el Original bajo la forma de sus letras.
use crate::analisis::Entrada;
use crate::fuentes::{Cara, Catalogo, Familia};
use crate::lienzo::{recortar_escalar, Img, Tinta};
use crate::pdf::{Item, TextoPag, Tramo};
use crate::tipografia::{hex, ink_map};
use regex::Regex;
use skia_safe::Matrix;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

fn re(s: &str) -> Regex { Regex::new(&format!("(?i){s}")).unwrap() }
fn jround(v: f64) -> f64 { (v + 0.5).floor() }

/// pdftName: el nombre PostScript («OKAJSW+HelveticaNeueLTStd-BdIt») → familia, grosor, cursiva y anchura.
#[derive(Clone, Debug)]
pub struct NomPdf { pub base: String, pub wt: u16, pub it: bool, pub wd: String, pub raw: String }

static WT: LazyLock<Vec<(Regex, u16)>> = LazyLock::new(|| vec![(re(r"(thin|hairline|th$)"), 100), (re(r"(extra|ultra)\s*light|xlight|xlt"), 200), (re(r"light|lt$|^lt"), 300),
    (re(r"(semi|demi)\s*bold|semibold|demibold|demi|^sb$|^sm$"), 600), (re(r"(extra|ultra)\s*bold|xbold|xbd|heavy|^hv"), 800), (re(r"black|blk|ultra|^ub$"), 900), (re(r"bold|bd"), 700), (re(r"medium|^md|^med"), 500)]);

pub fn nombre_pdf(ps: &str) -> NomPdf {
    static PRE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Z]{6}\+").unwrap());
    static SEP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(.*?)[-,_](.*)$").unwrap());
    static STY: LazyLock<Regex> = LazyLock::new(|| re(r"(Bold|Italic|Oblique|Light|Medium|Black|Semibold|Regular)+$"));
    static MT1: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(PSMT|PS|MT)$").unwrap());
    static MT2: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(PSMT|MT|PS)$").unwrap());
    let raw: String = PRE.replace(ps, "").chars().filter(|c| !c.is_whitespace()).collect();
    let (mut base, mut sty) = (raw.clone(), String::new());
    if let Some(m) = SEP.captures(&raw).filter(|m| !m[1].is_empty()) { base = m[1].to_string(); sty = m[2].to_string(); }
    else if let Some(k) = STY.find(&raw).filter(|k| k.start() > 0) { base = raw[..k.start()].to_string(); sty = k.as_str().to_string(); }
    base = MT1.replace(&base, "").to_string(); sty = MT2.replace(&sty, "").to_string();
    let mut wt = 400; for (r, w) in WT.iter() { if r.is_match(&sty) { wt = *w; break; } }
    static BOLD: LazyLock<Regex> = LazyLock::new(|| re("bold")); static SEMI: LazyLock<Regex> = LazyLock::new(|| re("semi|demi|extra|ultra"));
    if wt == 400 && BOLD.is_match(&raw) && !SEMI.is_match(&raw) { wt = 700; }
    static IT1: LazyLock<Regex> = LazyLock::new(|| re(r"italic|oblique|ita?$|bdit|^it|kursiv")); static IT2: LazyLock<Regex> = LazyLock::new(|| re("italic|oblique"));
    let it = IT1.is_match(&sty) || IT2.is_match(&base);
    static CN1: LazyLock<Regex> = LazyLock::new(|| re("(condensed|cond|cn|narrow|compressed|comp)")); static CN2: LazyLock<Regex> = LazyLock::new(|| re("(condensed|narrow)"));
    static EX: LazyLock<Regex> = LazyLock::new(|| re("(extended|expanded|ext|wide)")); static OU: LazyLock<Regex> = LazyLock::new(|| re("(outline|ou$|shadow|inline)")); static SH: LazyLock<Regex> = LazyLock::new(|| re("shadow"));
    let mut wd = if CN1.is_match(&sty) || CN2.is_match(&base) { "Condensed".to_string() } else if EX.is_match(&sty) { "Expanded".to_string() } else { String::new() };
    if OU.is_match(&sty) { wd = format!("{}{}", if wd.is_empty() { String::new() } else { format!("{wd} ") }, if SH.is_match(&sty) { "Shadow" } else { "Outline" }); }
    static P1: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"([a-z])([A-Z])").unwrap()); static P2: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"([A-Z]+)([A-Z][a-z])").unwrap());
    static P3: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\D)(\d)").unwrap()); static P4: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap()); static DV: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bDeja Vu\b").unwrap());
    let p = P1.replace_all(&base, "${1} ${2}"); let p = P2.replace_all(&p, "${1} ${2}"); let p = P3.replace_all(&p, "${1} ${2}"); let p = P4.replace_all(&p, " "); let p = DV.replace_all(&p, "DejaVu");
    let pretty = p.trim().to_string();
    NomPdf { base: if pretty.is_empty() { "Fuente".into() } else { pretty }, wt, it, wd, raw }
}

/// PDFT_SUB: la equivalente por su nombre (las métricas compatibles primero).
pub fn sustitutas(raw: &str) -> Option<Vec<&'static str>> {
    let l = raw.to_lowercase();
    // helvetica(?!.*neue): alguna «helvetica» sin «neue» detrás
    let helv = l.match_indices("helvetica").any(|(i, _)| !l[i..].contains("neue"));
    static T: LazyLock<Vec<(Regex, Vec<&'static str>)>> = LazyLock::new(|| vec![
        (re(r"arial|liberation ?sans|arimo|nimbus ?sans|swiss|tex ?gyre ?heros"), vec!["Arimo"]), (re(r"times|liberation ?serif|tinos|nimbus ?rom|tex ?gyre ?termes"), vec!["Tinos"]),
        (re(r"courier|liberation ?mono|cousine|nimbus ?mono"), vec!["Cousine"]), (re(r"calibri|carlito"), vec!["Carlito"]), (re(r"cambria|caladea"), vec!["Caladea"]), (re(r"georgia|gelasio"), vec!["Gelasio"]),
        (re(r"franklin"), vec!["Libre Franklin"]), (re(r"garamond"), vec!["EB Garamond", "Cormorant Garamond"]), (re(r"baskerville"), vec!["Libre Baskerville"]), (re(r"futura"), vec!["Jost"]),
        (re(r"helvetica ?neue"), vec!["Arimo", "Inter", "Roboto"]), (re(r"segoe"), vec!["Noto Sans", "Open Sans"]), (re(r"verdana|tahoma|dejavu ?sans"), vec!["Noto Sans", "PT Sans"]),
        (re(r"palatino|book ?antiqua|pagella"), vec!["EB Garamond", "Crimson Text"]), (re(r"century ?gothic|avant"), vec!["Questrial", "Poppins"]), (re(r"gill ?sans"), vec!["Lato", "Cabin"]),
        (re(r"myriad"), vec!["Source Sans 3", "PT Sans"]), (re(r"minion"), vec!["Crimson Text", "Source Serif 4"]), (re(r"roboto"), vec!["Roboto"]), (re(r"open ?sans"), vec!["Open Sans"]), (re(r"lato"), vec!["Lato"])]);
    if helv && !T[0].0.is_match(raw) { return Some(vec!["Arimo"]); }
    T.iter().find(|(r, _)| r.is_match(raw)).map(|(_, v)| v.clone())
}
pub fn pool(raw: &str) -> Vec<&'static str> {
    static MONO: LazyLock<Regex> = LazyLock::new(|| re("mono|courier|consol|code"));
    static SERIF: LazyLock<Regex> = LazyLock::new(|| re("serif|times|roman|garamond|georgia|cambria|minion|baskerville|bodoni|caslon|palatino|antiqua|book"));
    static SANS: LazyLock<Regex> = LazyLock::new(|| re("sans"));
    if MONO.is_match(raw) { vec!["Cousine", "Roboto Mono", "IBM Plex Mono", "Courier Prime"] }
    else if SERIF.is_match(raw) && !SANS.is_match(raw) { vec!["Tinos", "Noto Serif", "Source Serif 4", "Merriweather", "Lora", "PT Serif", "Libre Baskerville", "EB Garamond", "Crimson Text"] }
    else { vec!["Arimo", "Inter", "Roboto", "Open Sans", "Lato", "Source Sans 3", "Noto Sans", "Libre Franklin", "Work Sans", "IBM Plex Sans", "Montserrat", "PT Sans"] }
}

/// Una fuente con la que escribir un tramo: la cara, su familia, grosor, cursiva y de dónde sale ('u' la del PDF, 'g' Google).
#[derive(Clone)]
struct Cfg { cara: Arc<Cara>, fam: String, wt: u16, it: bool, src: char, size: f64, x: f64, y: f64, ang: f64, hs: f64, sp: f64, sc: f64 }

/// pdftMask: el tramo dibujado (solo su opacidad) en el recorte r del Original, a escala k.
fn mascara(w: usize, h: usize, r: [f64; 4], k: f64, c: &Cfg, text: &str, items: &[Item]) -> Vec<f32> {
    let mut m = Matrix::new_identity();
    m.pre_scale((k as f32, k as f32), None); m.pre_translate((-r[0] as f32, -r[1] as f32)); m.pre_translate((c.x as f32, c.y as f32));
    if c.ang != 0.0 { m.pre_rotate((c.ang * 180.0 / std::f64::consts::PI) as f32, None); }
    let mut paths = vec![];
    if !items.is_empty() {
        let hs = if (c.hs - 1.0).abs() > 0.005 { c.hs } else { 1.0 };
        if hs != 1.0 { m.pre_scale((hs as f32, 1.0), None); }
        for q in items {
            let (u, qw) = (q.u / hs, q.w / hs);
            let w0 = c.cara.ancho(&q.s, c.size, 0.0); let ns = q.s.matches(' ').count(); let n = q.s.chars().count(); let d = qw - w0;
            let (mut ls, mut ws) = (0.0, 0.0);
            if d.abs() > 0.3 { if ns > 0 && (d / ns as f64).abs() < 0.6 * c.size { ws = d / ns as f64; } else if n > 1 { ls = d / (n - 1) as f64; } }
            paths.push(c.cara.trazo_ws(&q.s, c.size, ls, ws, u, 0.0));
        }
    } else { paths.push(c.cara.trazo(text, c.size, c.sp, 0.0, 0.0)); }
    let paths: Vec<skia_safe::Path> = paths.into_iter().map(|p| p.with_transform(&m)).collect();
    let mut t = Tinta::nueva(w, h);
    t.pintar_varios(&paths).iter().map(|&a| a as f32 / 255.0).collect()
}

/// La tinta del Original en el recorte, con el color del texto y el del fondo medidos bajo la forma exacta de sus letras.
struct Tin { ink: Vec<f32>, fg: [f64; 3], bg: [f64; 3], caja: Option<[i64; 4]>, contraste: f64 }
fn tinta(src: &Img, r: [f64; 4], k: f64, c: &Cfg, text: &str, items: &[Item]) -> Option<Tin> {
    let w = (jround(r[2] * k) as usize).max(1); let h = (jround(r[3] * k) as usize).max(1);
    let im = recortar_escalar(src, r[0], r[1], r[2], r[3], w, h); let p = &im.rgba;
    let a = mascara(w, h, r, k, c, text, items); let n = w * h;
    // el anillo: lo que no es letra pero está a menos de ~0,15 em de una
    let rr = (jround(0.15 * c.size * k) as i64).max(1);
    let (mut row, mut ring) = (vec![0u8; n], vec![0u8; n]);
    for y in 0..h { let mut run = -1_000_000_000i64; for x in 0..w { if a[y * w + x] > 0.05 { run = x as i64; } if x as i64 - run <= rr { row[y * w + x] = 1; } }
        run = 1_000_000_000; for x in (0..w).rev() { if a[y * w + x] > 0.05 { run = x as i64; } if run - x as i64 <= rr { row[y * w + x] = 1; } } }
    for x in 0..w { let mut run = -1_000_000_000i64; for y in 0..h { if row[y * w + x] == 1 { run = y as i64; } if y as i64 - run <= rr { ring[y * w + x] = 1; } }
        run = 1_000_000_000; for y in (0..h).rev() { if row[y * w + x] == 1 { run = y as i64; } if run - y as i64 <= rr { ring[y * w + x] = 1; } } }
    let (mut fr, mut fg_, mut fb, mut br, mut bg_, mut bb) = (vec![], vec![], vec![], vec![], vec![], vec![]);
    for i in 0..n { let j = i * 4; if a[i] > 0.85 { fr.push(p[j]); fg_.push(p[j + 1]); fb.push(p[j + 2]); } else if a[i] < 0.02 && ring[i] == 1 { br.push(p[j]); bg_.push(p[j + 1]); bb.push(p[j + 2]); } }
    let md = |v: &mut Vec<u8>| -> f64 { if v.is_empty() { return 0.0; } v.sort(); v[v.len() >> 1] as f64 };
    if fr.len() < 3 || br.len() < 3 { return None; }
    let fg = [md(&mut fr), md(&mut fg_), md(&mut fb)]; let bg = [md(&mut br), md(&mut bg_), md(&mut bb)];
    let v = [fg[0] - bg[0], fg[1] - bg[1], fg[2] - bg[2]]; let vv0 = v[0] * v[0] + v[1] * v[1] + v[2] * v[2]; let vv = if vv0 == 0.0 { 1.0 } else { vv0 };
    let mut ink = vec![0f32; n]; let (mut x0, mut y0, mut x1, mut y1) = (w as i64, h as i64, -1i64, -1i64);
    for i in 0..n { let j = i * 4;
        let t = (((p[j] as f64 - bg[0]) * v[0] + (p[j + 1] as f64 - bg[1]) * v[1] + (p[j + 2] as f64 - bg[2]) * v[2]) / vv).clamp(0.0, 1.0);
        ink[i] = if t < 0.06 { 0.0 } else { t as f32 };
        if t > 0.4 && ring[i] == 1 { let (x, y) = ((i % w) as i64, (i / w) as i64); x0 = x0.min(x); x1 = x1.max(x); y0 = y0.min(y); y1 = y1.max(y); } }
    Some(Tin { ink, fg, bg, caja: if x1 < 0 { None } else { Some([x0, y0, x1 + 1, y1 + 1]) }, contraste: vv.sqrt() })
}
/// pdftScore: suma de mínimos / suma de máximos entre la tinta del Original y el tramo dibujado.
fn nota(t: &Tin, w: usize, h: usize, r: [f64; 4], k: f64, c: &Cfg, text: &str, items: &[Item]) -> f64 {
    let a = mascara(w, h, r, k, c, text, items); let (mut mn, mut mx) = (0f64, 0f64);
    for i in 0..t.ink.len().min(a.len()) { let (u, b) = (t.ink[i] as f64, a[i] as f64); if u < b { mn += u; mx += b; } else { mn += b; mx += u; } }
    if mx > 0.0 { mn / mx } else { 0.0 }
}
/// pdftSp: el espaciado que hace que el tramo mida lo mismo que en el PDF.
fn esp(c: &Cfg, text: &str, wpdf: f64) -> f64 { let n = text.chars().count(); let w0 = c.cara.ancho(text, c.size, 0.0); if n > 1 { (wpdf - w0) / (n - 1) as f64 } else { 0.0 } }

/// Lo que se cuenta del PDF para el informe de tipografías (porFuente) y para la prueba.
#[derive(Clone, Debug)]
pub struct PorFuente { pub raw: String, pub base: String, pub wt: u16, pub it: bool, pub emb: Option<(String, u16, bool)>, pub texto: String, pub n: usize }
#[derive(Clone, Debug, Default)]
pub struct LogPdf { pub tramos: usize, pub invisibles: usize, pub incrustada: usize, pub sustituta: usize, pub fuentes: Vec<(String, usize)>, pub por_fuente: Vec<PorFuente>, pub ms: u128 }

fn nch(s: &str) -> usize { s.chars().filter(|c| !c.is_whitespace()).count() }

/// docPdfRows: las filas del documento desde la capa de texto del PDF; None si la página no la tiene.
/// Devuelve también el catálogo con las fuentes incrustadas del PDF añadidas («Familia (PDF)», solo en esta sesión).
pub fn filas(src: &Img, tp: &TextoPag, cat: &Catalogo) -> Option<(Vec<Entrada>, LogPdf, Catalogo)> {
    let t0 = std::time::Instant::now();
    let runs = &tp.tramos;
    if runs.iter().map(|r| nch(&r.text)).sum::<usize>() < 3 { return None; }
    let (wd, hd) = (src.w as f64, src.h as f64);
    let mut cat2 = Catalogo { familias: cat.familias.clone() };
    let mut log = LogPdf { tramos: runs.len(), ..Default::default() };
    // por fuente del PDF: la familia con la que se dibuja (la incrustada, si trae todas las letras de sus tramos)
    let mut by: Vec<(String, Vec<&Tramo>)> = vec![];
    for r in runs { match by.iter_mut().find(|b| b.0 == r.font) { Some(b) => b.1.push(r), None => by.push((r.font.clone(), vec![r])) } }
    by.sort_by_key(|b| std::cmp::Reverse(b.1.iter().map(|r| r.text.chars().count()).sum::<usize>()));
    struct Ch { nm: NomPdf, emb: Option<(Arc<Familia>, u16, bool)>, miss: Vec<char> }
    let mut chosen: HashMap<String, Ch> = HashMap::new();
    let mut usados: Vec<(String, u16, bool, String)> = vec![];
    for (fk, rs) in &by {
        let fo = tp.fuentes.get(fk); let nm = nombre_pdf(fo.map(|f| f.nombre.as_str()).unwrap_or(fk));
        let chars: String = rs.iter().map(|r| r.text.as_str()).collect();
        let mut emb = None;
        if let Some(datos) = fo.and_then(|f| f.datos.as_ref()).filter(|_| !fo.unwrap().type3) {
            let mut fam = format!("{}{} (PDF)", nm.base, if nm.wd.is_empty() { String::new() } else { format!(" {}", nm.wd) });
            // dos subconjuntos con la misma familia y estilo: el segundo, con su propio nombre
            if usados.iter().any(|u| u.0 == fam && u.1 == nm.wt && u.2 == nm.it && u.3 != *fk) {
                let tail = nm.raw.split_once(['-', ',']).map(|x| x.1).unwrap_or(&nm.raw).to_string();
                fam = format!("{}{} {} (PDF)", nm.base, if nm.wd.is_empty() { String::new() } else { format!(" {}", nm.wd) }, tail);
            }
            if let Some(f) = Familia::de_bytes(&fam, nm.wt, nm.it, datos) {
                let f = Arc::new(f); cat2.familias.retain(|x| x.nombre != fam); cat2.familias.push(f.clone());
                usados.push((fam.clone(), nm.wt, nm.it, fk.clone())); emb = Some((f, nm.wt, nm.it));
            }
        }
        // las letras que la incrustada no trae (con su propio mapa de caracteres)
        let miss: Vec<char> = match &emb { Some((f, wt, it)) => { let cara = f.cara_cerca(*wt, *it); let mut v: Vec<char> = vec![]; for c in chars.chars().filter(|c| !c.is_whitespace()) { if !v.contains(&c) && !cara.as_ref().map_or(false, |cr| cr.trozos.iter().any(|t| t.tiene(c as u32))) { v.push(c); } } v } None => vec![] };
        chosen.insert(fk.clone(), Ch { nm, emb, miss });
    }
    log.por_fuente = by.iter().map(|(fk, rs)| { let ch = &chosen[fk]; PorFuente { raw: ch.nm.raw.clone(), base: ch.nm.base.clone(), wt: ch.nm.wt, it: ch.nm.it,
        emb: ch.emb.as_ref().map(|(f, w, i)| (f.nombre.clone(), *w, *i)), texto: rs.iter().map(|r| r.text.as_str()).collect::<Vec<_>>().join(" ").chars().take(6000).collect(), n: rs.iter().map(|r| nch(&r.text)).sum() } }).collect();
    let cfg = |f: &Arc<Familia>, wt: u16, it: bool, src: char, r: &Tramo| -> Option<Cfg> { let cara = f.cara_cerca(wt, it)?; Some(Cfg { cara, fam: f.nombre.clone(), wt, it, src, size: r.size, x: r.x, y: r.y, ang: r.ang, hs: r.hs, sp: 0.0, sc: 0.0 }) };
    let cerca = |f: &Familia, wt: u16| -> u16 { let ws = if f.pesos.is_empty() { f.pesos_it.clone() } else { f.pesos.clone() }; ws.iter().copied().fold(ws.first().copied().unwrap_or(400), |a, b| if (b as i32 - wt as i32).abs() < (a as i32 - wt as i32).abs() { b } else { a }) };
    let mut rows = vec![]; let mut sub_for: HashMap<String, Vec<Arc<Familia>>> = HashMap::new();
    for r in runs {
        // el recorte del tramo
        let (c, s) = (r.ang.cos(), r.ang.sin()); let (asc, des, pad) = (1.0 * r.size, 0.3 * r.size, 0.25 * r.size);
        let pts: Vec<(f64, f64)> = [(-pad, -asc - pad), (r.w + pad, -asc - pad), (-pad, des + pad), (r.w + pad, des + pad)].iter().map(|&(u, v)| (r.x + c * u - s * v, r.y + s * u + c * v)).collect();
        let x0 = pts.iter().map(|p| p.0).fold(f64::MAX, f64::min).floor().max(0.0); let y0 = pts.iter().map(|p| p.1).fold(f64::MAX, f64::min).floor().max(0.0);
        let x1 = pts.iter().map(|p| p.0).fold(f64::MIN, f64::max).ceil().min(wd); let y1 = pts.iter().map(|p| p.1).fold(f64::MIN, f64::max).ceil().min(hd);
        if x1 - x0 < 2.0 || y1 - y0 < 2.0 { continue; }
        let bx = [x0, y0, x1 - x0, y1 - y0];
        let ch = &chosen[&r.font]; let text = &r.text;
        let use_emb = ch.emb.is_some() && !ch.miss.iter().any(|m| text.contains(*m));
        let k = 1f64.min((1.5e6 / (bx[2] * bx[3])).sqrt());
        // las sustitutas de esta fuente (por su nombre; si no, las de su categoría)
        if !sub_for.contains_key(&r.font) {
            let raw = format!("{} {}", ch.nm.raw, ch.nm.base);
            let names = sustitutas(&raw).unwrap_or_else(|| pool(&raw));
            sub_for.insert(r.font.clone(), names.iter().filter_map(|n| cat.familia(n).cloned()).collect());
        }
        let fams = sub_for[&r.font].clone();
        // la letra con la que medir la tinta: la incrustada si vale; si no, la primera equivalente con su estilo
        let probe = if use_emb { let (f, w, i) = ch.emb.as_ref().unwrap(); cfg(f, *w, *i, 'u', r) } else { fams.first().and_then(|f| cfg(f, cerca(f, ch.nm.wt), ch.nm.it, 'g', r)) };
        let Some(mut probe) = probe else { log.invisibles += 1; continue };
        probe.sp = esp(&probe, text, r.w);
        let tw = (jround(bx[2] * k) as usize).max(1); let th = (jround(bx[3] * k) as usize).max(1);
        let mut tt = tinta(src, bx, k, &probe, text, &r.items);
        if tt.as_ref().map_or(true, |t| t.contraste < 40.0) && !use_emb {
            let g = ink_map(src, bx[0], bx[1], bx[2], bx[3], k);
            if let Some(cb) = g.caja { if g.contraste >= 60.0 && (cb[2] - cb[0]) as f64 >= 0.5 * r.w * k { tt = Some(Tin { ink: g.ink, fg: g.fg, bg: g.bg, caja: g.caja, contraste: g.contraste }); } }
        }
        let Some(t) = tt.filter(|t| t.caja.is_some() && t.contraste >= 40.0) else { log.invisibles += 1; continue };
        let mut pick: Option<Cfg> = None;
        if use_emb { let (f, w, i) = ch.emb.as_ref().unwrap(); if let Some(mut c) = cfg(f, *w, *i, 'u', r) { c.sp = esp(&c, text, r.w); c.sc = nota(&t, tw, th, bx, k, &c, text, &r.items); pick = Some(c); } }
        // sin la incrustada (o si coincide fatal), la equivalente; la incrustada solo cede ante una que coincide muchísimo mejor
        if pick.as_ref().map_or(true, |p| p.sc < 0.2) {
            for f in &fams {
                let Some(mut c) = cfg(f, cerca(f, ch.nm.wt), ch.nm.it, 'g', r) else { continue };
                c.sp = esp(&c, text, r.w); c.sc = nota(&t, tw, th, bx, k, &c, text, &r.items);
                if pick.as_ref().map_or(true, |p| c.sc > p.sc + if p.src == 'u' { 0.25 } else { 0.0 }) { pick = Some(c); }
            }
        }
        let Some(pick) = pick else { log.invisibles += 1; continue };
        if pick.src == 'u' { log.incrustada += 1; } else { log.sustituta += 1; }
        let key = format!("{} → {} {}{}", ch.nm.raw, pick.fam, pick.wt, if pick.it { " cursiva" } else { "" });
        match log.fuentes.iter_mut().find(|x| x.0 == key) { Some(x) => x.1 += 1, None => log.fuentes.push((key, 1)) }
        // la caja del tramo: la de su tinta (sin giro), o la de las métricas
        let (mut u0, mut u1, mut v0, mut v1) = (0.0, r.w, -0.72 * r.size, 0.05 * r.size);
        if r.ang.abs() < 0.01 { if let Some(b) = t.caja { u0 = bx[0] + b[0] as f64 / k - r.x; u1 = bx[0] + b[2] as f64 / k - r.x; v0 = bx[1] + b[1] as f64 / k - r.y; v1 = bx[1] + b[3] as f64 / k - r.y; u0 = u0.max(-0.2 * r.size); u1 = u1.min(r.w + 0.2 * r.size); } }
        let (um, vm) = ((u0 + u1) / 2.0, (v0 + v1) / 2.0); let (cx, cy) = (r.x + c * um - s * vm, r.y + s * um + c * vm);
        let wmed = pick.cara.ancho(text, pick.size, 0.0) + pick.sp * text.chars().count().saturating_sub(1) as f64;
        rows.push(Entrada { text: text.clone(), fam: pick.fam.clone(), wt: pick.wt, it: pick.it, size: r.size, sp: pick.sp, x: r.x, y: r.y, ang: r.ang, fill: hex(t.fg), conf: 99.0, sc: pick.sc, w: wmed,
            p: [cx, cy, (u1 - u0).max(1.0), (v1 - v0).max(1.0), r.ang], bg: hex(t.bg), ws: 0.0, esc: 1.0 });
    }
    log.ms = t0.elapsed().as_millis();
    if rows.is_empty() { None } else { Some((rows, log, cat2)) }
}
