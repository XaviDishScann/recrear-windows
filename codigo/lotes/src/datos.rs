//! Fase 8: «Generación por lotes» de la app web, la parte de datos: leer el archivo (lotText, lotCSVRows, lotSep,
//! lotJSONRows, lotUnzip, lotXLSX, lotTable, lotRead), conectar columnas con variables (lotNorm, lotAuto, lotTxtOk,
//! lotCol, lotTf, lotVal, lotData), nombrar archivos (lotName) y elegir filas (lotParseRange, lotRangeText).
//! Copia literal; las rarezas de JavaScript que cambian el resultado están imitadas (orden de claves, propiedades de
//! Object.prototype, mensajes de error de V8, Number(), toPrecision, fechas en UTC).
//!
//! Diferencias que quedan: una variable que se llame `__proto__` (en la web contamina Object.prototype) y XML mal
//! formado dentro de un .xlsx (en Chrome sale lo leído hasta el primer error; aquí también, pero sin comprobar).

use crate::js::{self, de_prototipo, es_ws, num_str, Obj, J};
use regex::Regex;
use std::sync::OnceLock;
use unicode_normalization::UnicodeNormalization;

// ---------- leer el texto: UTF-16 con BOM, UTF-8 o Windows-1252
pub fn lot_text(b: &[u8]) -> String {
    if b.len() >= 2 && b[0] == 0xFF && b[1] == 0xFE { return encoding_rs::UTF_16LE.decode_with_bom_removal(&b[2..]).0.into_owned(); }
    if b.len() >= 2 && b[0] == 0xFE && b[1] == 0xFF { return encoding_rs::UTF_16BE.decode_with_bom_removal(&b[2..]).0.into_owned(); }
    let s = if b.len() >= 3 && b[..3] == [0xEF, 0xBB, 0xBF] { &b[3..] } else { b };
    let (t, mal) = encoding_rs::UTF_8.decode_with_bom_removal(s);
    if !mal { return t.into_owned(); }
    encoding_rs::WINDOWS_1252.decode_without_bom_handling(s).0.into_owned()
}

/// lotCSVRows: RFC 4180 con el separador dado.
pub fn csv_rows(t: &str, sep: char) -> Vec<Vec<String>> {
    let c: Vec<char> = t.chars().collect();
    let mut out: Vec<Vec<String>> = Vec::new(); let mut row: Vec<String> = Vec::new(); let mut f = String::new();
    let (mut q, mut any) = (false, false);
    let mut i = 0;
    while i < c.len() {
        let ch = c[i];
        if q { if ch == '"' { if c.get(i + 1) == Some(&'"') { f.push('"'); i += 1; } else { q = false; } } else { f.push(ch); } i += 1; continue; }
        if ch == '"' && f.is_empty() { q = true; any = true; i += 1; continue; }
        if ch == sep { row.push(std::mem::take(&mut f)); any = true; i += 1; continue; }
        if ch == '\n' || ch == '\r' { if ch == '\r' && c.get(i + 1) == Some(&'\n') { i += 1; } row.push(std::mem::take(&mut f)); out.push(std::mem::take(&mut row)); any = false; i += 1; continue; }
        f.push(ch); any = true; i += 1;
    }
    if any || !f.is_empty() || !row.is_empty() { row.push(f); out.push(row); }
    out.into_iter().filter(|r| r.iter().any(|v| !js::trim(v).is_empty())).collect()
}

/// lotSep: el separador que da el mismo número de campos en más líneas (de las 30 primeras con algo).
pub fn sep(t: &str) -> char {
    let mut lineas: Vec<&str> = Vec::new();
    let mut resto = t;
    loop {
        match resto.find('\n') {
            Some(p) => { let l = &resto[..p]; lineas.push(l.strip_suffix('\r').unwrap_or(l)); resto = &resto[p + 1..]; }
            None => { lineas.push(resto); break; }
        }
    }
    let lineas: Vec<&str> = lineas.into_iter().filter(|l| !js::trim(l).is_empty()).take(30).collect();
    let (mut best, mut bs) = (',', -1i64);
    for s in [',', ';', '\t', '|'] {
        let n: Vec<i64> = lineas.iter().map(|l| { let (mut k, mut q) = (0, false); for c in l.chars() { if c == '"' { q = !q; } else if c == s && !q { k += 1; } } k }).collect();
        if n.is_empty() || n[0] == 0 { continue; }
        let same = n.iter().filter(|&&k| k == n[0]).count() as i64; let sc = same * 100 + n[0];
        if sc > bs { bs = sc; best = s; }
    }
    best
}

/// Una tabla de registros: los nombres de columna y cada fila como un objeto de JavaScript.
#[derive(Clone, Debug, PartialEq)]
pub struct Tabla { pub cols: Vec<String>, pub rows: Vec<Obj<String>> }

fn obj_es_registro(v: &J) -> bool { matches!(v, J::Obj(_) | J::Lista(_)) }
fn a_cadena(v: &J) -> String {
    match v {
        J::Nulo => "null".into(), J::Bool(b) => b.to_string(), J::Num(n) => num_str(*n), J::Txt(s) => js::u16_a_texto(s),
        J::Lista(a) => a.iter().map(|x| match x { J::Nulo => String::new(), x => a_cadena(x) }).collect::<Vec<_>>().join(","),
        J::Obj(_) => "[object Object]".into(),
    }
}
fn entradas(v: &J) -> Vec<(String, &J)> {
    match v { J::Obj(o) => o.pares().map(|(k, v)| (k.clone(), v)).collect(), J::Lista(a) => a.iter().enumerate().map(|(i, v)| (i.to_string(), v)).collect(), _ => Vec::new() }
}
/// Hasta dónde llega la recursión de `flat` antes de «Maximum call stack size exceeded» (calibrado con Node 22).
const TOPE_PILA: usize = 3613;
fn aplana(o: &J, p: &str, r: &mut Obj<String>, prof: usize) -> Result<(), String> {
    if prof > TOPE_PILA { return Err("Maximum call stack size exceeded".into()); }
    for (k, v) in entradas(o) {
        let n = if p.is_empty() { k } else { format!("{p}.{k}") };
        match v {
            J::Obj(_) => aplana(v, &n, r, prof + 1)?,
            _ => {
                let s = match v {
                    J::Lista(a) => { let mut partes = Vec::new(); for x in a { partes.push(match x {
                        J::Obj(_) | J::Lista(_) => { let mut u = Vec::new(); js::stringify_tope(x, &mut u, prof)?; js::u16_a_texto(&u) }
                        J::Nulo => String::new(), x => a_cadena(x),
                    }); } partes.join(", ") }
                    J::Nulo => String::new(),
                    x => a_cadena(x),
                };
                // r["__proto__"] = cadena: el setter no hace nada
                if n != "__proto__" { r.pon(n, s); }
            }
        }
    }
    Ok(())
}

/// lotJSONRows (en un hilo con pila grande: el árbol puede venir muy anidado)
pub fn json_rows(t: &str) -> Result<Tabla, String> {
    let t = t.to_string();
    std::thread::Builder::new().stack_size(1 << 30).spawn(move || json_rows_en(&t)).map_err(|e| e.to_string())?.join().unwrap_or_else(|_| Err("Maximum call stack size exceeded".into()))
}
fn json_rows_en(t: &str) -> Result<Tabla, String> {
    let t = t.strip_prefix('\u{FEFF}').unwrap_or(t);
    let u: Vec<u16> = t.encode_utf16().collect();
    let mut d = js::parse(&u)?;
    if let J::Obj(o) = &d {
        let arr = o.pares().map(|(_, v)| v).find(|v| matches!(v, J::Lista(a) if !a.is_empty() && a.iter().all(obj_es_registro))).cloned();
        if let Some(a) = arr { d = a; }
        else if o.pares().all(|(_, v)| matches!(v, J::Obj(_))) {
            d = J::Lista(o.pares().map(|(k, v)| {
                let mut n: Obj<J> = Obj::nuevo(); n.pon("id".into(), J::Txt(k.encode_utf16().collect()));
                if let J::Obj(vo) = v { for (kk, vv) in vo.pares() { n.pon(kk.clone(), vv.clone()); } }
                J::Obj(n)
            }).collect());
        } else { d = J::Lista(vec![d.clone()]); }
    }
    let lista = match d { J::Lista(a) => a, _ => return Err("el JSON no trae una lista de registros".into()) };
    let mut rows: Vec<Obj<String>> = Vec::new();
    for x in lista.iter().filter(|x| !matches!(x, J::Nulo)) {
        if obj_es_registro(x) { let mut r = Obj::nuevo(); aplana(x, "", &mut r, 0)?; rows.push(r); }
        else { let mut r = Obj::nuevo(); r.pon("valor".into(), a_cadena(x)); rows.push(r); }
    }
    let mut cols: Vec<String> = Vec::new();
    for r in &rows { for k in r.claves() { if !cols.contains(k) { cols.push(k.clone()); } } }
    let rows = rows.iter().map(|r| {
        let mut o = Obj::nuevo();
        for c in &cols { let v = match r.get(c) { Some(v) => v.clone(), None => de_prototipo(c).filter(|_| c != "__proto__").unwrap_or_default() }; o.pon(c.clone(), v); }
        o
    }).collect();
    Ok(Tabla { cols, rows })
}

/// lotTable: filas de celdas (None = hueco) a registros, con la primera fila de nombres o con «Columna A».
pub fn table(grid: &[Vec<Option<String>>], head: bool) -> Tabla {
    let w = grid.iter().map(|r| r.len()).max().unwrap_or(0);
    let letra = |i: usize| { let mut s = String::new(); let mut i = i as u64 + 1; while i > 0 { let m = (i - 1) % 26; s.insert(0, (65 + m as u8) as char); i = (i - m - 1) / 26; } format!("Columna {s}") };
    let h = if head && !grid.is_empty() { Some(&grid[0]) } else { None };
    let mut cols: Vec<String> = Vec::new();
    for i in 0..w {
        let mut n = match h { Some(h) => js::trim(h.get(i).and_then(|x| x.as_deref()).unwrap_or("")).to_string(), None => String::new() };
        if n.is_empty() { n = letra(i); }
        let (mut m, mut k) = (n.clone(), 2);
        while cols.contains(&m) { m = format!("{n} ({k})"); k += 1; }
        cols.push(m);
    }
    let rows = grid.iter().skip(if h.is_some() { 1 } else { 0 }).map(|r| {
        let mut o = Obj::nuevo();
        for (i, c) in cols.iter().enumerate() { o.pon(c.clone(), r.get(i).and_then(|x| x.clone()).unwrap_or_default()); }
        o
    }).collect();
    Tabla { cols, rows }
}

// ---------- conectar variables y columnas
/// lotNorm: sin acentos, sin mayúsculas, sin signos.
pub fn norm(s: &str) -> String {
    let d: String = s.nfd().filter(|c| !('\u{300}'..='\u{36F}').contains(c)).collect();
    d.to_lowercase().chars().filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit()).collect()
}

/// Una conexión: una columna, un texto que combina columnas o nada; con su transformación.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Mapa { pub kind: String, pub col: Option<String>, pub txt: Option<String>, pub tf: Option<String> }

fn re_ref() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"\{\{[\t\n\x0B\x0C\r \x{A0}\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}\x{FEFF}]*([^{}]+?)[\t\n\x0B\x0C\r \x{A0}\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}\x{FEFF}]*\}\}").unwrap())
}
/// lotTxtOk: cada {{columna}} del texto existe.
pub fn txt_ok(txt: &str, cols: &[String]) -> bool {
    let nc: std::collections::HashSet<String> = cols.iter().map(|c| norm(c)).collect();
    re_ref().captures_iter(txt).all(|m| nc.contains(&norm(&m[1])))
}

const SINONIMOS: &[&[&str]] = &[&["nombre", "name", "titular", "nombrecompleto", "fullname", "cliente", "nombreapellidos"], &["cargo", "puesto", "title", "jobtitle", "position", "rol", "role", "profesion", "ocupacion"], &["empresa", "company", "compania", "organizacion", "organization", "negocio", "marca"], &["telefono", "tel", "phone", "movil", "celular", "mobile", "whatsapp", "tlf"], &["correo", "email", "mail", "correoelectronico", "emailaddress"], &["web", "website", "sitio", "sitioweb", "url", "pagina", "paginaweb"], &["direccion", "address", "domicilio", "calle", "ubicacion"], &["id", "codigo", "code", "numero", "ref", "referencia"]];

/// lotAuto: cada variable con la columna que se llama igual o casi igual, o con la de la última vez (`guardados`).
pub fn auto(vars: &[String], cols: &[String], guardados: &std::collections::HashMap<String, Mapa>) -> Vec<(String, Mapa)> {
    let mut m: Vec<(String, Mapa)> = Vec::new();
    let mut used: std::collections::HashSet<String> = std::collections::HashSet::new();
    let nc: Vec<String> = cols.iter().map(|c| norm(c)).collect();
    let bi = |s: &str| -> std::collections::HashSet<String> { let b = s.as_bytes(); let mut r = std::collections::HashSet::new(); if b.len() >= 2 { for i in 0..b.len() - 1 { r.insert(s[i..i + 2].to_string()); } } r };
    let dice = |a: &str, b: &str| -> f64 { let (aa, bb) = (bi(a), bi(b)); if aa.is_empty() || bb.is_empty() { return if a == b { 1.0 } else { 0.0 }; } let k = aa.iter().filter(|x| bb.contains(*x)).count(); 2.0 * k as f64 / (aa.len() + bb.len()) as f64 };
    for v in vars {
        let s = guardados.get(v);
        if let Some(s) = s { if s.kind == "col" { if let Some(c) = &s.col { if cols.contains(c) { m.push((v.clone(), s.clone())); used.insert(c.clone()); continue; } } } }
        if let Some(s) = s { if s.kind == "txt" { if let Some(t) = &s.txt { if !t.is_empty() && txt_ok(t, cols) { m.push((v.clone(), s.clone())); continue; } } } }
        let nv = norm(v); let last = norm(v.split('.').next_back().unwrap_or(""));
        let syn = SINONIMOS.iter().find(|g| g.contains(&nv.as_str()) || g.contains(&last.as_str()));
        let (mut best, mut bs): (i64, f64) = (-1, 0.0);
        for (i, c) in nc.iter().enumerate() {
            if used.contains(&cols[i]) { continue; }
            let sc = if *c == nv { 1.0 } else if *c == last { 0.97 } else if syn.is_some_and(|g| g.contains(&c.as_str())) { 0.9 }
                else if !c.is_empty() && (c.contains(last.as_str()) || last.contains(c.as_str())) && c.len().min(last.len()) >= 3 { 0.8 } else { dice(c, &last) * 0.85 };
            if sc > bs { bs = sc; best = i as i64; }
        }
        let tf = s.and_then(|s| s.tf.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| "none".into());
        if best >= 0 && bs >= 0.6 { let c = cols[best as usize].clone(); m.push((v.clone(), Mapa { kind: "col".into(), col: Some(c.clone()), txt: None, tf: Some(tf) })); used.insert(c); }
        else { m.push((v.clone(), Mapa { kind: "none".into(), col: None, txt: None, tf: Some(tf) })); }
    }
    m
}

/// lotCol: `name in row` (también lo heredado de Object.prototype) o la columna con el mismo nombre normalizado.
pub fn col(row: &Obj<String>, name: &str) -> Option<String> {
    if let Some(v) = row.get(name) { return Some(v.clone()); }
    if let Some(p) = de_prototipo(name) { return Some(p); }
    let n = norm(name);
    row.pares().find(|(k, _)| norm(k) == n).map(|(_, v)| v.clone())
}

/// lotTf
pub fn tf(s: &str, tf: &str) -> String {
    match tf {
        "trim" => { let mut o = String::new(); let mut en = false; for c in s.chars() { if es_ws(c) { if !en { o.push(' '); en = true; } } else { o.push(c); en = false; } } js::trim(&o).to_string() }
        "upper" => s.to_uppercase(),
        "lower" => s.to_lowercase(),
        "title" => {
            let l: Vec<char> = s.to_lowercase().chars().collect();
            let mut o = String::new();
            for (j, &c) in l.iter().enumerate() {
                let tras = j == 0 || { let p = l[j - 1]; es_ws(p) || matches!(p, '-' | '\'' | '’' | '(' | '«' | '"') };
                if tras && es_letra(c) { o.extend(c.to_uppercase()); } else { o.push(c); }
            }
            o
        }
        _ => s.to_string(),
    }
}
/// \p{L}: categorías Lu, Ll, Lt, Lm y Lo.
fn es_letra(c: char) -> bool {
    static R: OnceLock<Regex> = OnceLock::new();
    let r = R.get_or_init(|| Regex::new(r"^\p{L}$").unwrap());
    let mut b = [0u8; 4]; r.is_match(c.encode_utf8(&mut b))
}

/// lotVal: el valor de una variable en un registro (None = undefined).
pub fn val(m: Option<&Mapa>, row: &Obj<String>) -> Option<String> {
    let m = m?;
    if m.kind == "none" { return None; }
    let (mut refs, mut full) = (0, 0);
    let s: Option<String> = if m.kind == "col" { col(row, m.col.as_deref().unwrap_or("undefined")) } else {
        let t = m.txt.clone().unwrap_or_default();
        Some(re_ref().replace_all(&t, |c: &regex::Captures| { refs += 1; let v = col(row, &c[1]).unwrap_or_default(); if !js::trim(&v).is_empty() { full += 1; } v }).into_owned())
    };
    let mut s = s?;
    if m.kind == "txt" && refs > 0 && full == 0 { return Some(String::new()); }
    if m.kind == "txt" {
        static R1: OnceLock<Regex> = OnceLock::new();
        s = R1.get_or_init(|| Regex::new(r"[ \t]{2,}").unwrap()).replace_all(&s, " ").into_owned();
        let quita = |c: char| es_ws(c) || matches!(c, ',' | ';' | '·' | '|' | '/' | '-');
        s = s.trim_matches(quita).to_string();
    }
    let tfm = m.tf.clone().filter(|t| !t.is_empty()).unwrap_or_else(|| "none".into());
    let base = if m.tf.as_deref() == Some("trim") { s } else if js::trim(&s).is_empty() { String::new() } else { s };
    Some(tf(&base, &tfm))
}

/// Los datos de un registro como los lee la plantilla: cadenas o grupos (con puntos en el nombre).
#[derive(Clone, Debug, PartialEq)]
pub enum Dato { Txt(String), Grupo(Obj<Dato>) }
/// Qué poner cuando falta un dato (opción «missing» de la web) y el texto de «fill».
pub struct Opciones { pub missing: String, pub fill: String }

/// lotData: los datos de un registro y las variables que faltan.
pub fn data(row: &Obj<String>, vars: &[String], mapa: &std::collections::HashMap<String, Mapa>, o: &Opciones) -> (Obj<Dato>, Vec<String>) {
    let mut d: Obj<Dato> = Obj::nuevo(); let mut miss = Vec::new();
    for v in vars {
        let mut s = val(mapa.get(v), row);
        if s.as_deref().is_none_or(|x| js::trim(x).is_empty()) {
            miss.push(v.clone());
            s = Some(match o.missing.as_str() { "hide" => String::new(), "keep" => format!("{{{{{v}}}}}"), "fill" => o.fill.clone(), _ => String::new() });
        }
        let s = s.unwrap();
        let ps: Vec<&str> = v.split('.').collect();
        pon_en(&mut d, &ps, s);
    }
    (d, miss)
}
fn pon_en(t: &mut Obj<Dato>, ps: &[&str], s: String) {
    let p = ps[0];
    if ps.len() == 1 { if p != "__proto__" { t.pon(p.to_string(), Dato::Txt(s)); } return; }
    if !matches!(t.get(p), Some(Dato::Grupo(_))) { t.pon(p.to_string(), Dato::Grupo(Obj::nuevo())); }
    // el borrow: sacar, rellenar y volver a poner (mismo sitio)
    let mut g = match t.get(p) { Some(Dato::Grupo(g)) => g.clone(), _ => unreachable!() };
    pon_en(&mut g, &ps[1..], s);
    t.pon(p.to_string(), Dato::Grupo(g));
}

/// tbVal: el valor de `key` (con puntos) en los datos; None si no hay o es un grupo.
pub fn tb_val(d: &Obj<Dato>, key: &str) -> Option<String> {
    enum V<'a> { G(&'a Obj<Dato>), T(String), Proto, F(String) }
    let mut v = V::G(d);
    for k in key.split('.') {
        v = match v {
            V::G(g) => match g.get(k) { Some(Dato::Grupo(h)) => V::G(h), Some(Dato::Txt(s)) => V::T(s.clone()), None => match k { "__proto__" => V::Proto, _ => match de_prototipo(k) { Some(f) => V::F(f), None => return None } } },
            V::Proto => match de_prototipo(k) { Some(f) if k != "__proto__" => V::F(f), _ => return None },
            _ => return None,
        };
    }
    match v { V::T(s) => Some(s), V::F(f) => Some(f), _ => None }
}

/// Lo que necesita lotName de la página.
pub struct Nombre<'a> { pub pattern: &'a str, pub safe: bool, pub head: bool, pub json: bool, pub hoy: (i32, u32, u32) }

/// lotName: el nombre de cada archivo.
pub fn name(i: usize, n: usize, total: usize, ext: &str, row: &Obj<String>, d: &Obj<Dato>, o: &Nombre) -> String {
    let pad = total.to_string().len();
    let num = |n: usize| format!("{:0>pad$}", n);
    let pat = if o.pattern.is_empty() { "{{n}}" } else { o.pattern };
    let mut s = re_ref().replace_all(pat, |c: &regex::Captures| {
        let k = &c[1]; let kk = norm(k);
        if kk == "n" || kk == "num" || kk == "orden" { return num(n); }
        if kk == "fila" || kk == "row" { return (i + if o.head && !o.json { 2 } else { 1 }).to_string(); }
        if kk == "fecha" || kk == "date" { return format!("{}-{:02}-{:02}", o.hoy.0, o.hoy.1, o.hoy.2); }
        if let Some(v) = tb_val(d, k) { if !v.starts_with("{{") { return v; } }
        col(row, k).unwrap_or_default()
    }).into_owned();
    s = s.chars().fold((String::new(), false), |(mut o, en), c| { if matches!(c, '\r' | '\n' | '\t') { if !en { o.push(' '); } (o, true) } else { o.push(c); (o, false) } }).0;
    static RE: OnceLock<Regex> = OnceLock::new();
    s = RE.get_or_init(|| Regex::new(r"(?i)\.(pdf|png|svg|zip)$").unwrap()).replace(&s, "").into_owned();
    if o.safe {
        let d: String = s.nfd().filter(|c| !('\u{300}'..='\u{36F}').contains(c)).collect();
        let mut t = String::new(); let mut en = false;
        for c in d.chars() { if c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-' { t.push(c); en = false; } else if !en { t.push('_'); en = true; } }
        s = t;
    }
    let mut t = String::new(); let mut en = false;
    for c in s.chars() { if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || (c as u32) < 0x20 { if !en { t.push('-'); } en = true; } else { t.push(c); en = false; } }
    let mut u = String::new(); let mut en = false;
    for c in t.chars() { if es_ws(c) { if !en { u.push(' '); } en = true; } else { u.push(c); en = false; } }
    let quita = |c: char| es_ws(c) || matches!(c, '.' | '-' | '_');
    let v = u.trim_matches(quita);
    // slice(0, 120) en unidades UTF-16; un par cortado deja un suplente suelto, que al guardar es U+FFFD
    let cu: Vec<u16> = v.encode_utf16().take(120).collect();
    let mut r = String::from_utf16_lossy(&cu);
    if r.is_empty() { r = num(n); }
    format!("{r}.{ext}")
}

/// lotParseRange: «todas» o «1-10, 15, 20-»; los registros elegidos en el orden en que se nombran.
pub fn parse_range(t: &str, n: usize) -> Vec<usize> {
    let t = js::trim(t).to_lowercase();
    if t.is_empty() || t.starts_with("tod") || t == "*" { return (0..n).collect(); }
    let mut s: Vec<usize> = Vec::new(); let mut vistos = std::collections::HashSet::new();
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"^([0-9]*)[\t\n\x0B\x0C\r \x{A0}\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}\x{FEFF}]*[-–a][\t\n\x0B\x0C\r \x{A0}\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}\x{FEFF}]*([0-9]*)$").unwrap());
    let mut add = |k: usize, s: &mut Vec<usize>| { if vistos.insert(k) { s.push(k); } };
    for part in t.split(|c: char| c == ',' || c == ';' || es_ws(c)) {
        if let Some(m) = re.captures(part) {
            if !m[1].is_empty() || !m[2].is_empty() {
                let a1 = js::numero(&m[1]); let a = (if a1 == 0.0 || a1.is_nan() { 1.0 } else { a1 }).max(1.0);
                let b1 = js::numero(&m[2]); let b = (if b1 == 0.0 || b1.is_nan() { n as f64 } else { b1 }).min(n as f64);
                let mut k = a; while k <= b { add(k as usize - 1, &mut s); k += 1.0; }
                continue;
            }
        }
        if !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()) { let k = js::numero(part); if k >= 1.0 && k <= n as f64 { add(k as usize - 1, &mut s); } }
    }
    s
}

/// lotRangeText
pub fn range_text(sel: &[usize], n: usize) -> String {
    let mut a: Vec<usize> = sel.to_vec(); a.sort(); a.dedup();
    if a.len() == n { return "todas".into(); }
    let mut out = Vec::new(); let mut k = 0;
    while k < a.len() { let mut j = k; while j + 1 < a.len() && a[j + 1] == a[j] + 1 { j += 1; } out.push(if j > k { format!("{}-{}", a[k] + 1, a[j] + 1) } else { format!("{}", a[k] + 1) }); k = j + 1; }
    out.join(", ")
}

// ---------- .xlsx: zip, XML y celdas
const DV: &str = "Offset is outside the bounds of the DataView";
fn u16le(b: &[u8], i: i64) -> Result<u32, String> { if i < 0 || i + 2 > b.len() as i64 { return Err(DV.into()); } Ok(u16::from_le_bytes([b[i as usize], b[i as usize + 1]]) as u32) }
fn u32le(b: &[u8], i: i64) -> Result<u32, String> { if i < 0 || i + 4 > b.len() as i64 { return Err(DV.into()); } let i = i as usize; Ok(u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])) }
fn sub(b: &[u8], a: i64, z: i64) -> &[u8] { let n = b.len() as i64; let a = a.clamp(0, n); let z = z.clamp(0, n).max(a); &b[a as usize..z as usize] }

/// lotUnzip: el índice central del zip; cada archivo con su método y sus bytes.
pub struct Zip<'a> { pub archivos: std::collections::HashMap<String, (u32, &'a [u8])> }
pub fn unzip(b: &[u8]) -> Result<Zip<'_>, String> {
    let n = b.len() as i64; let mut e: i64 = -1;
    let mut i = n - 22;
    while i >= 0.max(n - 65558) { if u32le(b, i)? == 0x06054b50 { e = i; break; } i -= 1; }
    if e < 0 { return Err("no es un .xlsx (no encuentro su índice de zip)".into()); }
    let mut p = u32le(b, e + 16)? as i64; let cuenta = u16le(b, e + 10)?;
    let mut out = std::collections::HashMap::new();
    for _ in 0..cuenta {
        if u32le(b, p)? != 0x02014b50 { break; }
        let meth = u16le(b, p + 10)?; let csz = u32le(b, p + 20)? as i64; let nl = u16le(b, p + 28)? as i64; let xl = u16le(b, p + 30)? as i64; let cl = u16le(b, p + 32)? as i64; let lo = u32le(b, p + 42)? as i64;
        let name = encoding_rs::UTF_8.decode_with_bom_removal(sub(b, p + 46, p + 46 + nl)).0.into_owned();
        let d0 = lo + 30 + u16le(b, lo + 26)? as i64 + u16le(b, lo + 28)? as i64;
        let name = name.strip_prefix('/').map(|s| s.to_string()).unwrap_or(name);
        out.insert(name, (meth, sub(b, d0, d0 + csz)));
        p += 46 + nl + xl + cl;
    }
    Ok(Zip { archivos: out })
}
/// pako.inflateRaw (1.x), con el mismo inflate que zlib (pako es una copia de zlib): un flujo cortado da lo que salga;
/// vacío o roto, error (pako lanza una cadena: e.message es undefined).
fn inflate_raw(src: &[u8]) -> Result<Vec<u8>, String> {
    if src.is_empty() { return Err("undefined".into()); }
    let mut z = zlib_rs::Inflate::new(false, 15);
    let mut out: Vec<u8> = Vec::new();
    let mut trozo = vec![0u8; 1 << 16];
    loop {
        let (i0, o0) = (z.total_in(), z.total_out());
        let r = z.decompress(&src[i0 as usize..], &mut trozo, zlib_rs::InflateFlush::NoFlush);
        let hecho = (z.total_out() - o0) as usize; out.extend_from_slice(&trozo[..hecho]);
        match r {
            Ok(zlib_rs::Status::StreamEnd) => return Ok(out),
            Ok(_) => if z.total_in() == i0 && z.total_out() == o0 { return Ok(out); },
            Err(_) => return Err("undefined".into()),
        }
    }
}
impl Zip<'_> {
    pub fn text(&self, n: &str) -> Result<Option<String>, String> {
        let Some(&(meth, data)) = self.archivos.get(n) else { return Ok(None) };
        let d: Vec<u8> = match meth { 0 => data.to_vec(), 8 => inflate_raw(data)?, _ => return Err("compresión del .xlsx desconocida".into()) };
        Ok(Some(encoding_rs::UTF_8.decode_with_bom_removal(&d).0.into_owned()))
    }
}

pub use crate::xml::{Doc, Nodo};
use crate::xml;

/// Una hoja: su nombre y sus filas (None = celda sin escribir).
#[derive(Clone, Debug, PartialEq)]
pub struct Hoja { pub name: String, pub grid: Vec<Vec<Option<String>>> }
const TOPE_CELDAS: f64 = 50_000_000.0;
const TOPE_COLS: f64 = 1_048_576.0;

/// toPrecision(15) y vuelta a número.
fn precision15(n: f64) -> f64 {
    if n == 0.0 || !n.is_finite() { return n; }
    use num_bigint::BigUint;
    let neg = n < 0.0; let a = n.abs();
    let bits = a.to_bits(); let ex = ((bits >> 52) & 0x7ff) as i32; let mut m = bits & ((1u64 << 52) - 1);
    let e2 = if ex == 0 { -1074 } else { m |= 1u64 << 52; ex - 1075 };
    // a = m·2^e2 = D · 10^-k
    let (dig, k): (String, i64) = if e2 >= 0 { ((BigUint::from(m) << e2 as usize).to_string(), 0) } else { ((BigUint::from(m) * BigUint::from(5u32).pow((-e2) as u32)).to_string(), (-e2) as i64) };
    let e10 = dig.len() as i64 - 1 - k;
    let mut d15: Vec<u8> = dig.bytes().take(15).map(|c| c - b'0').collect();
    while d15.len() < 15 { d15.push(0); }
    let mut e10 = e10;
    let resto = &dig.as_bytes()[dig.len().min(15)..];
    if resto.first().is_some_and(|&c| c >= b'5') {
        let mut j = 14; loop { if d15[j] == 9 { d15[j] = 0; if j == 0 { d15.insert(0, 1); d15.pop(); e10 += 1; break; } j -= 1; } else { d15[j] += 1; break; } }
    }
    let s: String = d15.iter().map(|d| (d + b'0') as char).collect();
    let v: f64 = format!("{}.{}e{}", &s[..1], &s[1..], e10).parse().unwrap();
    if neg { -v } else { v }
}
/// num(): el número de una celda como lo escribe la web.
fn num_celda(v: &str) -> String {
    let n = js::numero(v);
    if !n.is_finite() { return v.to_string(); }
    let r = precision15(n);
    if r.fract() == 0.0 && r.abs() < 1e21 { recrear_nucleo::jsm::to_fixed(r, 0) } else { num_str(r) }
}
/// Fecha de Excel (días desde 1899-12-30, o 1904) a día/mes/año [hora:min], en UTC.
fn fecha(v: f64, d1904: bool) -> String {
    let ms = recrear_nucleo::jsm::round((v + if d1904 { 1462.0 } else { 0.0 } - 25569.0) * 864e5);
    if !ms.is_finite() || ms.abs() > 8.64e15 { return "NaN/NaN/NaN".into(); }
    let ms = ms as i64;
    let dia = ms.div_euclid(86_400_000); let en_dia = ms.rem_euclid(86_400_000);
    let (hh, mm) = (en_dia / 3_600_000, (en_dia / 60_000) % 60);
    // días desde 1970-01-01 a fecha civil (proléptica gregoriana)
    let z = dia + 719_468; let era = z.div_euclid(146_097); let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365; let y = yoe + era * 400; let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153; let d = doy - (153 * mp + 2) / 5 + 1; let mo = if mp < 10 { mp + 3 } else { mp - 9 }; let y = if mo <= 2 { y + 1 } else { y };
    let p = |n: i64| format!("{:0>2}", n);
    let mut s = format!("{}/{}/{}", p(d), p(mo), y);
    if hh != 0 || mm != 0 { s.push_str(&format!(" {}:{}", p(hh), p(mm))); }
    s
}
fn col_n(s: &str) -> f64 { let mut n = 0.0f64; for c in s.encode_utf16() { n = n * 26.0 + c as f64 - 64.0; } n - 1.0 }

/// lotXLSX
pub fn xlsx(buf: &[u8]) -> Result<Vec<Hoja>, String> {
    let z = unzip(buf)?;
    let wb = match z.text("xl/workbook.xml")? { Some(t) if !t.is_empty() => t, _ => return Err("no es un libro de Excel (.xlsx)".into()) };
    let rels_t = z.text("xl/_rels/workbook.xml.rels")?.filter(|t| !t.is_empty()).unwrap_or_else(|| "<r/>".into());
    let rels = xml::parse(&rels_t);
    let mut rid: std::collections::HashMap<Option<String>, Option<String>> = std::collections::HashMap::new();
    for r in rels.kids(rels.raiz_doc(), "Relationship") { rid.insert(rels.attr(r, "Id"), rels.attr(r, "Target")); }
    let mut ss: Vec<String> = Vec::new();
    if let Some(sst) = z.text("xl/sharedStrings.xml")?.filter(|t| !t.is_empty()) {
        let x = xml::parse(&sst);
        for si in x.kids(x.raiz_doc(), "si") {
            let rph = x.kids(si, "rPh");
            let t: String = x.kids(si, "t").into_iter().filter(|&t| !rph.iter().any(|&p| x.contiene(p, t))).map(|t| x.texto(t)).collect();
            ss.push(t);
        }
    }
    let mut date_x: std::collections::HashSet<usize> = std::collections::HashSet::new();
    if let Some(st) = z.text("xl/styles.xml")?.filter(|t| !t.is_empty()) {
        let x = xml::parse(&st);
        // Map con claves numéricas (NaN incluido)
        let mut custom: Vec<(f64, String)> = Vec::new();
        for f in x.kids(x.raiz_doc(), "numFmt") {
            let id = js::numero_attr(x.attr(f, "numFmtId")); let code = x.attr(f, "formatCode").filter(|s| !s.is_empty()).unwrap_or_default();
            match custom.iter_mut().find(|(k, _)| k == &id || (k.is_nan() && id.is_nan())) { Some(e) => e.1 = code, None => custom.push((id, code)) }
        }
        let busca = |id: f64| custom.iter().find(|(k, _)| *k == id || (k.is_nan() && id.is_nan())).map(|(_, c)| c.clone());
        static QUITA: OnceLock<Regex> = OnceLock::new();
        let quita = QUITA.get_or_init(|| Regex::new(r#"\[[^\]]*\]|"[^"]*""#).unwrap());
        if let Some(&xfs) = x.kids(x.raiz_doc(), "cellXfs").first() {
            for (i, xf) in x.kids(xfs, "xf").into_iter().enumerate() {
                let id = js::numero_attr(x.attr(xf, "numFmtId"));
                let code = busca(id).unwrap_or_default();
                let tiene = busca(id).is_some();
                let hay = quita.replace_all(&code, "").chars().any(|c| matches!(c, 'd' | 'm' | 'y' | 'h' | 'D' | 'M' | 'Y' | 'H'));
                if (14.0..=22.0).contains(&id) || (45.0..=47.0).contains(&id) || (tiene && hay) { date_x.insert(i); }
            }
        }
    }
    static D1904: OnceLock<Regex> = OnceLock::new();
    let d1904 = D1904.get_or_init(|| Regex::new(r#"date1904="(1|true)""#).unwrap()).is_match(&wb);
    let mut hojas: Vec<Hoja> = Vec::new();
    let wbx = xml::parse(&wb);
    for sh in wbx.kids(wbx.raiz_doc(), "sheet") {
        let id = wbx.attr(sh, "r:id").or_else(|| wbx.attr_local(sh, "id"));
        let Some(Some(tg)) = rid.get(&id).cloned() else { continue };
        if tg.is_empty() { continue; }
        let path = if let Some(r) = tg.strip_prefix('/') { r.to_string() } else { format!("xl/{}", tg.strip_prefix("./").unwrap_or(&tg)) };
        let Some(xs) = z.text(&path)?.filter(|t| !t.is_empty()) else { continue };
        let x = xml::parse(&xs);
        // filas por índice (las que no son un índice de array no salen nunca)
        let mut grid: std::collections::BTreeMap<usize, Vec<Option<String>>> = std::collections::BTreeMap::new();
        let mut largo: f64 = 0.0;
        let mut celdas = 0.0f64;
        for r in x.kids(x.raiz_doc(), "row") {
            let rv = js::numero_attr(x.attr(r, "r"));
            let ri = (if rv == 0.0 || rv.is_nan() { largo + 1.0 } else { rv }) - 1.0;
            let es_ind = ri >= 0.0 && ri.fract() == 0.0 && ri < 4_294_967_295.0;
            let mut fila: Vec<Option<String>> = if es_ind { grid.remove(&(ri as usize)).unwrap_or_default() } else { Vec::new() };
            if es_ind && ri + 1.0 > largo { largo = ri + 1.0; }
            let mut ci: f64 = 0.0;
            for c in x.kids(r, "c") {
                if let Some(rf) = x.attr(c, "r") { if !rf.is_empty() { let letras: String = rf.chars().filter(|c| !c.is_ascii_digit()).collect(); ci = col_n(&letras); } }
                let t = x.attr(c, "t"); let s = js::numero_attr(x.attr(c, "s")); let s = if s == 0.0 || s.is_nan() { 0.0 } else { s };
                let vn = x.kids(c, "v").first().copied(); let v = vn.map(|n| x.texto(n)).unwrap_or_default();
                let val = match t.as_deref() {
                    Some("s") => { let k = js::numero(&v); if k >= 0.0 && k.fract() == 0.0 && (k as usize) < ss.len() { ss[k as usize].clone() } else { String::new() } }
                    Some("inlineStr") => x.kids(c, "t").into_iter().map(|q| x.texto(q)).collect(),
                    Some("b") => if v == "1" { "VERDADERO".into() } else { "FALSO".into() },
                    Some("str") | Some("e") => v.clone(),
                    _ => if !v.is_empty() { if s >= 0.0 && s.fract() == 0.0 && date_x.contains(&(s as usize)) { fecha(js::numero(&v), d1904) } else { num_celda(&v) } } else { String::new() },
                };
                if ci >= 0.0 && ci.fract() == 0.0 && ci < 4_294_967_295.0 {
                    // Excel llega a 16 384 columnas; una columna absurda dejaría la página colgada en la web
                    if ci >= TOPE_COLS { return Err("el libro tiene demasiadas columnas".into()); }
                    let k = ci as usize; if fila.len() <= k { fila.resize(k + 1, None); } fila[k] = Some(val);
                }
                ci += 1.0;
                celdas += 1.0; if celdas > TOPE_CELDAS { return Err("el libro es demasiado grande".into()); }
            }
            if es_ind { grid.insert(ri as usize, fila); }
        }
        let rows: Vec<Vec<Option<String>>> = grid.into_values().filter(|r| r.iter().flatten().any(|v| !js::trim(v).is_empty())).collect();
        let name = wbx.attr(sh, "name").filter(|s| !s.is_empty()).unwrap_or_else(|| format!("Hoja {}", hojas.len() + 1));
        hojas.push(Hoja { name, grid: rows });
    }
    if hojas.is_empty() { return Err("el libro no tiene hojas con datos".into()); }
    Ok(hojas)
}

/// Lo leído: un libro, una tabla de JSON o el texto de un CSV (que se separa después).
#[derive(Debug)]
pub enum Leido { Xlsx(Vec<Hoja>), Json(Tabla), Csv(String) }

/// lotRead
pub fn read(buf: &[u8], nombre: &str) -> Result<Leido, String> {
    let name = if nombre.is_empty() { "datos" } else { nombre };
    let ext = match name.rfind('.') { Some(p) if p + 1 < name.len() => name[p + 1..].to_lowercase(), _ => String::new() };
    let pk = buf.len() >= 2 && buf[0] == 0x50 && buf[1] == 0x4B;
    if ext == "xls" && !pk { return Err("el formato .xls antiguo no se puede leer: guárdalo en Excel como .xlsx o .csv".into()); }
    if pk { return Ok(Leido::Xlsx(xlsx(buf)?)); }
    let t = lot_text(buf);
    let parece = js::trim_ini(&t).starts_with(['[', '{']);
    if ext == "json" || parece {
        match json_rows(&t) { Ok(tb) => return Ok(Leido::Json(tb)), Err(e) => if ext == "json" { return Err(format!("el JSON no se puede leer: {e}")); } }
    }
    Ok(Leido::Csv(t))
}

/// La hoja con más filas (la primera si empatan).
pub fn hoja_mayor(h: &[Hoja]) -> usize { let mut b = 0; for (i, s) in h.iter().enumerate() { if s.grid.len() > h[b].grid.len() { b = i; } } b }

/// Separadores por nombre, como en la web.
pub fn sep_de(s: &str, texto: &str) -> char { match s { "auto" => sep(texto), "tab" => '\t', x => x.chars().next().unwrap_or(',') } }

/// Para depurar y comparar: cada celda de una hoja sin huecos.
pub fn _sin_huecos(g: &[Vec<Option<String>>]) -> Vec<Vec<String>> { g.iter().map(|r| r.iter().map(|c| c.clone().unwrap_or_default()).collect()).collect() }

pub use js::numero;

/// TB_VAR: las variables {{así}} de un texto (letras, números, `_`, `.` y `-`), en orden y sin repetir.
pub fn tb_vars(t: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for m in re_tb_var().captures_iter(t) { let v = m[1].to_string(); if !out.contains(&v) { out.push(v); } }
    out
}
fn re_tb_var() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"\{\{[\t\n\x0B\x0C\r \x{A0}\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}\x{FEFF}]*([\p{L}\p{N}_.\-]+)[\t\n\x0B\x0C\r \x{A0}\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}\x{FEFF}]*\}\}").unwrap())
}
/// qrText: lo que lleva un QR ahora (texto, variables sin dato, si usa los datos).
pub fn qr_text(plantilla: &str, d: Option<&Obj<Dato>>, preview: bool) -> (String, Vec<String>, bool) {
    let vs = tb_vars(plantilla);
    if vs.is_empty() { return (plantilla.to_string(), Vec::new(), false); }
    let vacio = Obj::nuevo(); let dd = d.unwrap_or(&vacio);
    let falta: Vec<String> = vs.iter().filter(|v| d.is_none() || tb_val(dd, v).is_none()).cloned().collect();
    let usa = preview || falta.is_empty();
    let t = if usa { re_tb_var().replace_all(plantilla, |c: &regex::Captures| match d.and_then(|d| tb_val(d, &c[1])) { Some(v) => v, None => c[0].to_string() }).into_owned() } else { plantilla.to_string() };
    (t, falta, usa)
}
