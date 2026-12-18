//! El informe de tipografías (p16 de la app web, fxInforme): de cada fuente del documento, su nombre exacto, si es
//! libre, del sistema o de pago, si viene incrustada en el PDF y la libre que de verdad se le parece. «Parecido» es el
//! mismo texto del documento, palabra a palabra en el mismo sitio, escrito con la exacta y con la candidata: la parte de
//! la tinta de cada una que cae a ±1 px de la otra (F1). Desde el 98 % no se distinguen.
use crate::fuentes::{Cara, Catalogo};
use crate::lienzo::Tinta;
use crate::pdf_doc::PorFuente;
use regex::Regex;
use std::sync::{Arc, LazyLock};

pub const UMBRAL: f64 = 0.98;
const PX: f64 = 40.0;
const W: usize = 1400;

fn re(s: &str) -> Regex { Regex::new(&format!("(?i){s}")).unwrap() }
static LIBRES: LazyLock<Regex> = LazyLock::new(|| re(r"^(DejaVu|Liberation|Noto|TeX Gyre|Source (Sans|Serif|Code)|Fira|IBM Plex|Ubuntu|Cantarell|Droid|Gentium|Charis|Linux (Libertine|Biolinum)|Latin Modern|Nimbus|URW|Inter)\b"));
static SISTEMA: LazyLock<Regex> = LazyLock::new(|| re(r"^(Arial( Narrow| Black)?|Times( New Roman)?|Courier( New)?|Calibri|Cambria|Candara|Consolas|Constantia|Corbel|Georgia|Verdana|Tahoma|Trebuchet MS|Segoe UI|Garamond|Book Antiqua|Century Gothic|Impact|Lucida (Console|Sans Unicode|Grande)|Palatino( Linotype)?|Helvetica( Neue)?|Avenir( Next)?|Menlo|Monaco|Optima|Futura|Gill Sans|Didot|Baskerville|Hoefler Text|American Typewriter|Aptos|Symbol|ZapfDingbats)$"));

/// fxEstado: libre (Google Fonts o libre conocida), del sistema (viene con Windows o macOS) o de pago.
pub fn estado(fam: &str, cat: &Catalogo) -> (&'static str, &'static str) {
    if cat.familias.iter().any(|f| f.src == 'g' && f.nombre.eq_ignore_ascii_case(fam)) { return ("libre", "Libre (Google Fonts)"); }
    if LIBRES.is_match(fam) { return ("libre", "Libre"); }
    if SISTEMA.is_match(fam) { return ("sistema", "Viene con Windows o macOS"); }
    ("pago", "De pago")
}
fn estandar(nombre: &str) -> Option<&'static str> {
    let l = nombre.to_lowercase();
    if l.starts_with("helvetica") || l.starts_with("arial") { Some("Arimo") } else if l.starts_with("times") { Some("Tinos") } else if l.starts_with("courier") { Some("Cousine") } else { None }
}
fn estilo(wt: u16, it: bool) -> String {
    let g = if wt >= 800 { "extranegrita" } else if wt >= 600 { "negrita" } else if wt >= 500 { "media" } else if wt <= 300 { "fina" } else { "" };
    if it { if g.is_empty() { "cursiva".into() } else { format!("{g} cursiva") } } else if g.is_empty() { "normal".into() } else { g.into() }
}
/// fxPct: el porcentaje con una cifra decimal, truncado (99,96 % → 99,9 %).
pub fn pct(p: f64) -> String { format!("{:.1} %", (p * 1000.0).floor() / 10.0).replace('.', ",") }

/// fxPalabras: las palabras del documento escritas con esa fuente (las más largas y distintas, hasta 60).
pub fn palabras(texto: &str) -> Vec<String> {
    let mut ws: Vec<String> = vec![];
    for w in texto.split_whitespace() {
        let t = w.trim_matches(|c: char| !(c.is_alphabetic() || c.is_numeric()));
        if t.chars().count() >= 2 && t.chars().any(|c| c.is_alphabetic()) && !ws.iter().any(|x| x == t) { ws.push(t.to_string()); }
    }
    ws.sort_by_key(|w| std::cmp::Reverse(w.encode_utf16().count())); ws.truncate(60); ws
}
struct Plan { pos: Vec<(String, f64, f64)>, h: usize }
fn plan(words: &[String], cara: &Cara) -> Plan {
    let (mut x, mut y) = (12.0, PX * 1.25); let mut pos = vec![];
    for w in words { let wd = cara.ancho(w, PX, 0.0); let cell = wd * 1.4 + 24.0; if x + cell > W as f64 && x > 12.0 { x = 12.0; y += PX * 1.7; } pos.push((w.clone(), x, y)); x += cell; }
    Plan { pos, h: (y + PX * 0.6).ceil() as usize }
}
struct Bin { m: Vec<u8>, o: Vec<u8> }
fn binaria(cara: &Cara, p: &Plan) -> Bin {
    let paths: Vec<skia_safe::Path> = p.pos.iter().map(|(w, x, y)| cara.trazo(w, PX, 0.0, *x, *y)).collect();
    let mut t = Tinta::nueva(W, p.h); let a = t.pintar_varios(&paths);
    let n = W * p.h; let m: Vec<u8> = a.iter().map(|&v| (v >= 128) as u8).collect(); let mut o = vec![0u8; n];
    for y in 0..p.h { for x in 0..W { if m[y * W + x] == 0 { continue; }
        for yy in y.saturating_sub(1)..=(y + 1).min(p.h - 1) { for xx in x.saturating_sub(1)..=(x + 1).min(W - 1) { o[yy * W + xx] = 1; } } } }
    Bin { m, o }
}
fn f1(a: &Bin, b: &Bin) -> f64 {
    let (mut ab, mut ba, mut na, mut nb) = (0u64, 0u64, 0u64, 0u64);
    for i in 0..a.m.len() { if a.m[i] == 1 { na += 1; if b.o[i] == 1 { ab += 1; } } if b.m[i] == 1 { nb += 1; if a.o[i] == 1 { ba += 1; } } }
    let p = if nb > 0 { ba as f64 / nb as f64 } else { 0.0 }; let r = if na > 0 { ab as f64 / na as f64 } else { 0.0 };
    if p + r > 0.0 { 2.0 * p * r / (p + r) } else { 0.0 }
}
#[derive(Clone, Debug)]
pub struct Parecida { pub fam: String, pub p: f64, pub q: f64, pub src: &'static str }

/// fxBuscar: la libre que más se parece a la exacta: una criba con 24 palabras y, de las 20 mejores, la medida entera.
pub fn buscar(refc: &Cara, wt: u16, it: bool, texto: &str, cat: &Catalogo) -> Option<Vec<Parecida>> {
    let words = palabras(texto); if words.len() < 2 { return None; }
    let pl = plan(&words, refc); let r = binaria(refc, &pl);
    let corto = plan(&words[..words.len().min(24)], refc); let rc = binaria(refc, &corto);
    let cands: Vec<(Arc<crate::fuentes::Familia>, Arc<Cara>)> = cat.familias.iter().filter(|f| f.src == 'g').filter_map(|f| f.cara_cerca(wt, it).map(|c| (f.clone(), c))).collect();
    use rayon::prelude::*;
    let mut l: Vec<Parecida> = cands.par_iter().map(|(f, c)| Parecida { fam: f.nombre.clone(), q: f1(&rc, &binaria(c, &corto)), p: 0.0, src: "Google Fonts" }).collect();
    l.sort_by(|a, b| b.q.partial_cmp(&a.q).unwrap()); l.truncate(20);
    let by: std::collections::HashMap<&str, &Arc<Cara>> = cands.iter().map(|(f, c)| (f.nombre.as_str(), c)).collect();
    l.par_iter_mut().for_each(|c| c.p = f1(&r, &binaria(by[c.fam.as_str()], &pl)));
    l.sort_by(|a, b| b.p.partial_cmp(&a.p).unwrap());
    // dos nombres que se dibujan con la misma letra cuentan una vez
    let mut vistos = std::collections::HashSet::new();
    Some(l.into_iter().filter(|c| vistos.insert(format!("{:.6}|{:.6}", c.p, c.q))).collect())
}

#[derive(Clone, Debug)]
pub struct Fila { pub nombre: String, pub estilos: String, pub estado: &'static str, pub estado_d: &'static str, pub donde: String, pub incrustada: bool, pub instalada: Option<String>,
    pub sustituta: Option<&'static str>, pub mejor: Option<Parecida>, pub top: Vec<Parecida>, pub dice: String, pub n: usize }

fn veredicto(f: &Fila) -> String {
    if f.estado == "libre" { return "Es libre: no hay que comprar nada.".into(); }
    let Some(m) = &f.mejor else { return String::new() };
    let sig: Vec<String> = f.top.iter().skip(1).map(|c| format!("{} {}", c.fam, pct(c.p))).collect();
    if f.instalada.is_some() { return format!("La tienes instalada y es la misma letra.{}", if m.p >= UMBRAL { format!(" También vale {} ({}).", m.fam, pct(m.p)) } else { String::new() }); }
    if m.p >= UMBRAL { return format!("No hace falta comprarla: {} coincide al {}.", m.fam, pct(m.p)); }
    format!("{} La más parecida es {}, con un {}{}.", if f.estado == "sistema" { "Si no la tienes, ninguna libre llega al 98 %." } else { "Para tenerla exacta hay que comprarla: ninguna libre llega al 98 %." },
        m.fam, pct(m.p), if sig.is_empty() { String::new() } else { format!(" (después: {})", sig.join(", ")) })
}

/// fxInforme de un PDF con texto: una fila por familia (hasta 5), con sus estilos; el parecido, con su estilo más usado.
pub fn de_pdf(por: &[PorFuente], cat: &Catalogo) -> Vec<Fila> {
    let mut fams: Vec<(String, Vec<&PorFuente>)> = vec![];
    for f in por.iter().filter(|f| f.n > 0) { let k = if f.base.is_empty() { f.raw.clone() } else { f.base.clone() }; match fams.iter_mut().find(|x| x.0 == k) { Some(x) => x.1.push(f), None => fams.push((k, vec![f])) } }
    let mut l: Vec<Fila> = fams.into_iter().map(|(nombre, mut fs)| {
        fs.sort_by_key(|q| std::cmp::Reverse(q.n)); let f = fs.iter().find(|q| q.emb.is_some()).copied().unwrap_or(fs[0]);
        let (e, ed) = estado(&nombre, cat);
        let mut est: Vec<String> = vec![]; for q in &fs { let s = estilo(q.wt, q.it); if !est.contains(&s) { est.push(s); } }
        Fila { estilos: est.join(", "), estado: e, estado_d: ed, donde: if f.emb.is_some() { "incrustada en el PDF".into() } else { "no viene en el PDF".into() }, incrustada: f.emb.is_some(), instalada: None,
            sustituta: if f.emb.is_none() { estandar(&nombre) } else { None }, mejor: None, top: vec![], dice: String::new(), n: fs.iter().map(|q| q.n).sum(), nombre }
    }).collect();
    l.sort_by_key(|x| std::cmp::Reverse(x.n)); l.truncate(5);
    for x in l.iter_mut() {
        if x.incrustada && x.estado != "libre" {
            let f = por.iter().filter(|q| q.n > 0 && (q.base == x.nombre || q.raw == x.nombre) && q.emb.is_some()).max_by_key(|q| q.n).unwrap();
            let (fam, wt, it) = f.emb.clone().unwrap();
            if let Some(c) = cat.familia(&fam).and_then(|g| g.cara_cerca(wt, it)) {
                let res = buscar(&c, wt, it, &f.texto, cat).unwrap_or_default();
                x.mejor = res.first().cloned(); x.top = res.into_iter().take(3).collect();
            }
        }
        x.dice = match x.sustituta { Some(s) => format!("No viene en el PDF: Recrear escribe con {s}, que tiene sus mismas medidas."), None => veredicto(x) };
    }
    l
}

/// El texto del informe, como lo muestra la caja «Tipografías» (nombre y estilos; estado y dónde; lo que dice).
pub fn texto(l: &[Fila], nota: bool) -> String {
    let mut s = String::from("Tipografías\n");
    for f in l {
        s += &format!("{} {}\n", f.nombre, f.estilos);
        let mut e = vec![f.estado_d.to_string(), f.donde.clone()]; if let Some(i) = &f.instalada { e.push(if *i != f.nombre { format!("instalada en tu equipo (como «{i}»)") } else { "instalada en tu equipo".into() }); }
        s += &(e.into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ") + "\n");
        if !f.dice.is_empty() { s += &(f.dice.clone() + "\n"); }
    }
    if nota && l.iter().any(|x| x.incrustada && x.estado != "libre") { s += "Parecido: el mismo texto del documento escrito con las dos fuentes, palabra por palabra; cuenta la tinta que coincide a ±1 píxel. Desde el 98 % no se distinguen.\n"; }
    s
}
