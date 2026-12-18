//! «Descargar todo (.zip)» de index.html para la recreación fiel: recreacion.svg, recreacion.html, recrear_cairo.py,
//! plantilla.json, escena.json y recreacion-limpia.svg, con los mismos bytes que da la app web
//! (plantilla.json lleva la hora en que se crea). El informe para agente llega con el motor de comparación.
use crate::jsm;
use crate::nucleo::{Node, Result_};
use crate::{escena, svg};

const PLANTILLA_PY: &str = include_str!("../plantillas/recrear_cairo.py");

/// dpiOf(bytes): la resolución que guarda el PNG (pHYs) o el JPG (JFIF o Exif); 0 si no la hay o no es creíble.
/// Lee como la app, los primeros 262144 bytes del archivo.
pub fn dpi_de(todo: &[u8]) -> u32 {
    let b = &todo[..todo.len().min(262144)];
    let g = |i: usize| -> u32 { b.get(i).copied().unwrap_or(0) as u32 };
    let u16_ = |i: usize, le: bool| if le { g(i) | g(i + 1) << 8 } else { g(i) << 8 | g(i + 1) };
    let u32_ = |i: usize, le: bool| if le { g(i) | g(i + 1) << 8 | g(i + 2) << 16 | g(i + 3) << 24 } else { g(i) << 24 | g(i + 1) << 16 | g(i + 2) << 8 | g(i + 3) };
    let tag = |i: usize| [g(i) as u8, g(i + 1) as u8, g(i + 2) as u8, g(i + 3) as u8];
    let mut d = 0f64;
    if g(0) == 0x89 && g(1) == 0x50 {
        let mut i = 8usize;
        while i + 12 <= b.len() {
            let n = u32_(i, false) as usize; let t = tag(i + 4);
            if &t == b"pHYs" && g(i + 16) == 1 { d = u32_(i + 8, false) as f64 * 0.0254; break; }
            if &t == b"IDAT" { break; }
            i += 12 + n;
        }
    } else if g(0) == 0xFF && g(1) == 0xD8 {
        let mut i = 2usize;
        while i + 4 < b.len() {
            if g(i) != 0xFF { break; }
            let m = g(i + 1); let n = u16_(i + 2, false) as usize;
            if m == 0xE0 && &tag(i + 4) == b"JFIF" { let un = g(i + 11); let x = u16_(i + 12, false) as f64; if un == 1 { d = x; } else if un == 2 { d = x * 2.54; } }
            else if m == 0xE1 && &tag(i + 4) == b"Exif" {
                let o = i + 10; let le = g(o) == 0x49; let ifd = o + u32_(o + 4, le) as usize; let cnt = u16_(ifd, le).min(300) as usize;
                let (mut xr, mut un) = (0f64, 2u32);
                for k in 0..cnt {
                    let e = ifd + 2 + k * 12; if e + 12 > b.len() { break; }
                    let t = u16_(e, le);
                    if t == 0x011A { let p = o + u32_(e + 8, le) as usize; let den = u32_(p + 4, le); xr = u32_(p, le) as f64 / (if den == 0 { 1 } else { den }) as f64; }
                    else if t == 0x0128 { un = u16_(e + 8, le); }
                }
                if xr != 0.0 && d < 100.0 { d = if un == 3 { xr * 2.54 } else { xr }; }
            }
            if m == 0xDA || n <= 1 { break; }
            i += 2 + n;
        }
    }
    let d = jsm::round(d); if (100.0..=20000.0).contains(&d) { d as u32 } else { 0 }
}

/// base(): el nombre sin extensión, lo que no sea letra, número, _, - o vocal con tilde pasa a «-», 60 caracteres.
pub fn base(nombre: &str) -> String {
    let sin = match nombre.rfind('.') { Some(p) if p + 1 < nombre.len() => &nombre[..p], _ => nombre };
    let ok = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-' || "áéíóúñÁÉÍÓÚÑ".contains(c);
    let mut s = String::new(); let mut en_corrida = false;
    for c in sin.chars() { if ok(c) { s.push(c); en_corrida = false; } else if !en_corrida { s.push('-'); en_corrida = true; } }
    // slice(0, 60) cuenta unidades UTF-16
    let mut o = String::new(); let mut u = 0;
    for c in s.chars() { let l = c.len_utf16(); if u + l > 60 { break; } u += l; o.push(c); }
    if o.is_empty() { "diseno".into() } else { o }
}

fn esc_x(t: &str) -> String {
    let mut o = String::with_capacity(t.len());
    for c in t.chars() { match c { '&' => o.push_str("&amp;"), '<' => o.push_str("&lt;"), '>' => o.push_str("&gt;"), '"' => o.push_str("&quot;"), '\'' => o.push_str("&#39;"), c => o.push(c) } }
    o
}

/// recHTML(svg, nombre)
pub fn rec_html(svg: &str, nombre: &str) -> String {
    let cuerpo = match svg.find("<?xml") { Some(p) => match svg[p..].find('>') { Some(q) => format!("{}{}", &svg[..p], &svg[p + q + 1..]), None => svg.to_string() }, None => svg.to_string() };
    format!("<!DOCTYPE html>\n<html lang=\"es\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><title>{}</title>\n<style>html,body{{margin:0;background:#fff}}svg{{display:block;max-width:100%;height:auto}}</style></head>\n<body>\n{}</body></html>\n", esc_x(nombre), cuerpo)
}

/// recPy(rec): el programa de Cairo con la escena dentro
pub fn rec_py(escena_json: &str) -> String { PLANTILLA_PY.replacen("{{ESCENA}}", escena_json, 1) }

fn tpl_num(v: f64) -> f64 { jsm::to_fixed(v, 4).parse::<f64>().unwrap_or(f64::NAN) + 0.0 }

/// tplContract({...escena, preview: false}) de una recreación sin textos ni QR. `creado` = new Date().toISOString().
pub fn plantilla_json(r: &Result_, dpi: u32, creado: &str) -> String { plantilla_wh(r.w as f64, r.h as f64, &r.background.to_uppercase(), dpi, creado) }
/// tplContract de una escena sin textos ni QR cuya ventana es la imagen entera.
pub fn plantilla_wh(w: f64, h: f64, fondo: &str, dpi: u32, creado: &str) -> String {
    use escena::J;
    let dpi_f = dpi as f64;
    escena::texto(&J::O(vec![
        ("format", J::S("recrear-plantilla".into())), ("version", J::N(1.0)), ("generator", J::S("Recrear".into())), ("created", J::S(creado.into())),
        ("canvas", J::O(vec![
            ("viewBox", J::A(vec![J::N(0.0), J::N(0.0), J::N(tpl_num(w)), J::N(tpl_num(h))])), ("width", J::N(tpl_num(w))), ("height", J::N(tpl_num(h))),
            ("unit", J::S("px".into())), ("dpi", J::N(dpi_f)), ("px_to_pt", J::N(72.0 / dpi_f)), ("background", J::S(fondo.into())),
        ])),
        ("variables", J::A(vec![])), ("boxes", J::A(vec![])), ("qrs", J::A(vec![])), ("fonts", J::A(vec![])), ("testData", J::O(vec![])),
        ("expected", J::O(vec![("boxes", J::A(vec![])), ("qrs", J::A(vec![]))])),
    ]))
}

/// Hora UTC como Date.prototype.toISOString: 2026-12-18T11:02:52.985Z
pub fn ahora_iso() -> String {
    let d = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let ms = d.as_millis() as i64; let (s, mil) = (ms.div_euclid(1000), ms.rem_euclid(1000));
    let (dias, seg) = (s.div_euclid(86400), s.rem_euclid(86400));
    // días desde 1970-01-01 a fecha civil (Howard Hinnant)
    let z = dias + 719468; let era = z.div_euclid(146097); let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; let y = yoe + era * 400; let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153; let dd = doy - (153 * mp + 2) / 5 + 1; let mm = if mp < 10 { mp + 3 } else { mp - 9 }; let y = if mm <= 2 { y + 1 } else { y };
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z", y, mm, dd, seg / 3600, seg % 3600 / 60, seg % 60, mil)
}

fn hexok(s: &str) -> bool { s.len() == 7 && s.as_bytes()[0] == b'#' && s[1..].bytes().all(|c| c.is_ascii_hexdigit()) }

/// Las piezas que exporta la app (liveEls): las de escena.json, en su orden, con sus nodos.
fn vivas(r: &Result_) -> Vec<(String, Vec<Vec<Node>>)> {
    let fin = |q: &Node| [q.x, q.y, q.ix, q.iy, q.ox, q.oy].iter().all(|v| v.is_finite());
    r.elements.iter().filter_map(|e| {
        let paths: Vec<Vec<Node>> = e.paths.iter().filter(|sp| sp.len() >= 3 && sp.iter().all(fin))
            .map(|sp| sp.iter().map(|q| Node { x: q.x + 0.0, y: q.y + 0.0, ix: q.ix + 0.0, iy: q.iy + 0.0, ox: q.ox + 0.0, oy: q.oy + 0.0 }).collect()).collect();
        let fill = e.fill.to_uppercase();
        if paths.is_empty() || !hexok(&fill) { None } else { Some((fill, paths)) }
    }).collect()
}

/// tidyScene para subtrazados cerrados: quita nodos repetidos y los que caen en la recta entre sus vecinos.
fn ordenar(n: &mut Vec<Node>) {
    let h = jsm::hypot2;
    let near = |a: &Node, b: &Node| h(a.x - b.x, a.y - b.y) < 0.01;
    let flat_o = |n: &Node| h(n.ox - n.x, n.oy - n.y) < 1e-6; let flat_i = |n: &Node| h(n.ix - n.x, n.iy - n.y) < 1e-6;
    let on_line = |a: &Node, b: &Node, c: &Node| {
        let l = h(c.x - a.x, c.y - a.y); if l < 1e-9 { return false; }
        let d = ((c.x - a.x) * (b.y - a.y) - (c.y - a.y) * (b.x - a.x)).abs() / l;
        let t = ((b.x - a.x) * (c.x - a.x) + (b.y - a.y) * (c.y - a.y)) / (l * l);
        d < 0.01 && t > 0.0 && t < 1.0
    };
    let mut i = n.len().saturating_sub(1);
    while i > 0 { if near(&n[i], &n[i - 1]) { n[i - 1].ox = n[i].ox; n[i - 1].oy = n[i].oy; n.remove(i); } i -= 1; }
    // cerrado: i desde n.length − 1 hasta 0 mientras queden más de 3
    let mut i = n.len() as isize - 1;
    while i >= 0 && n.len() > 3 {
        let m = n.len(); let iu = i as usize;
        let (a, b, c) = (&n[(iu + m - 1) % m], &n[iu], &n[(iu + 1) % m]);
        if flat_o(a) && flat_i(b) && flat_o(b) && flat_i(c) && on_line(a, b, c) { n.remove(iu); }
        i -= 1;
    }
}

/// vpD con n2, subtrazado cerrado
fn vp_d(paths: &[Vec<Node>], d: &mut String) {
    let n2 = svg::n2;
    for sp in paths {
        if sp.is_empty() { continue; }
        d.push('M'); d.push_str(&n2(sp[0].x)); d.push(' '); d.push_str(&n2(sp[0].y));
        let m = sp.len();
        for k in 1..=m {
            if m < 2 && k == m { break; }
            let (a, b) = (&sp[k - 1], &sp[k % m]);
            if a.ox == a.x && a.oy == a.y && b.ix == b.x && b.iy == b.y { d.push('L'); d.push_str(&n2(b.x)); d.push(' '); d.push_str(&n2(b.y)); }
            else { for v in [a.ox, a.oy, b.ix, b.iy, b.x, b.y].iter().enumerate() { d.push(if v.0 == 0 { 'C' } else { ' ' }); d.push_str(&n2(*v.1)); } }
        }
        d.push('Z');
    }
}

/// expSize en milímetros: +(v).toFixed(3)
fn mm(v: f64, dpi: f64) -> String { jsm::num_str(jsm::to_fixed(v / dpi * 25.4, 3).parse::<f64>().unwrap() + 0.0) }

/// cleanSVG(tidyScene(escena).sc, {unit: 'mm', dpi})
pub fn svg_limpio(r: &Result_, dpi: u32) -> String {
    let n2 = svg::n2; let (w, h) = (r.w as f64, r.h as f64); let dpi = dpi as f64;
    let mut o = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}mm\" height=\"{}mm\" viewBox=\"0 0 {} {}\">\n<rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"{}\"/>\n",
        mm(w, dpi), mm(h, dpi), n2(w), n2(h), n2(w), n2(h), r.background.to_uppercase());
    let mut d = String::new();
    for (i, (fill, mut paths)) in vivas(r).into_iter().enumerate() {
        for sp in paths.iter_mut() { ordenar(sp); }
        d.clear(); vp_d(&paths, &mut d);
        if i > 0 { o.push('\n'); }
        o.push_str("<path fill-rule=\"evenodd\" fill=\""); o.push_str(&fill); o.push_str("\" d=\""); o.push_str(&d); o.push_str("\"/>");
    }
    o.push_str("\n</svg>\n");
    o
}

/// zipStore: sin comprimir, nombres UTF-8 (0x0800), fecha 1980-01-01 00:00
pub fn zip_store(archivos: &[(&str, &[u8])]) -> Vec<u8> {
    let mut t = [0u32; 256];
    for n in 0..256u32 { let mut c = n; for _ in 0..8 { c = if c & 1 != 0 { 0xEDB88320 ^ (c >> 1) } else { c >> 1 }; } t[n as usize] = c; }
    let crc = |b: &[u8]| { let mut c = 0xFFFFFFFFu32; for &v in b { c = t[((c ^ v as u32) & 255) as usize] ^ (c >> 8); } c ^ 0xFFFFFFFF };
    let (mut o, mut cen) = (Vec::new(), Vec::new());
    for (nombre, datos) in archivos {
        let (nb, c, l) = (nombre.as_bytes(), crc(datos), datos.len() as u32);
        let off = o.len() as u32;
        for v in [0x04034b50u32.to_le_bytes().to_vec(), 20u16.to_le_bytes().to_vec(), 0x0800u16.to_le_bytes().to_vec(), vec![0, 0, 0, 0], 0x21u16.to_le_bytes().to_vec(),
                  c.to_le_bytes().to_vec(), l.to_le_bytes().to_vec(), l.to_le_bytes().to_vec(), (nb.len() as u16).to_le_bytes().to_vec(), vec![0, 0]] { o.extend(v); }
        o.extend(nb); o.extend(*datos);
        for v in [0x02014b50u32.to_le_bytes().to_vec(), 20u16.to_le_bytes().to_vec(), 20u16.to_le_bytes().to_vec(), 0x0800u16.to_le_bytes().to_vec(), vec![0, 0, 0, 0],
                  0x21u16.to_le_bytes().to_vec(), c.to_le_bytes().to_vec(), l.to_le_bytes().to_vec(), l.to_le_bytes().to_vec(), (nb.len() as u16).to_le_bytes().to_vec(),
                  vec![0; 8], vec![0; 4], off.to_le_bytes().to_vec()] { cen.extend(v); }
        cen.extend(nb);
    }
    let (cs, off) = (cen.len() as u32, o.len() as u32);
    o.extend(&cen);
    for v in [0x06054b50u32.to_le_bytes().to_vec(), vec![0, 0, 0, 0], (archivos.len() as u16).to_le_bytes().to_vec(), (archivos.len() as u16).to_le_bytes().to_vec(),
              cs.to_le_bytes().to_vec(), off.to_le_bytes().to_vec(), vec![0, 0]] { o.extend(v); }
    o
}

/// Nombre del zip: `${base()}-recreacion.zip`
pub fn nombre_zip(nombre: &str) -> String { format!("{}-recreacion.zip", base(nombre)) }

/// El zip entero. `nombre` = nombre del archivo abierto, `dpi` = dpi_de(bytes) (0 = no se sabe → 300).
pub fn zip(r: &Result_, nombre: &str, dpi: u32, creado: &str) -> Vec<u8> {
    let dpi = if dpi == 0 { 300 } else { dpi };
    let svg = svg::scene_svg(r); let esc = escena::escena_json(r);
    let html = rec_html(&svg, &format!("Recreación de {}", if nombre.is_empty() { "mi diseño" } else { nombre }));
    let py = rec_py(&esc); let tpl = plantilla_json(r, dpi, creado); let limpio = svg_limpio(r, dpi);
    zip_store(&[("recreacion.svg", svg.as_bytes()), ("recreacion.html", html.as_bytes()), ("recrear_cairo.py", py.as_bytes()),
                ("plantilla.json", tpl.as_bytes()), ("escena.json", esc.as_bytes()), ("recreacion-limpia.svg", limpio.as_bytes())])
}

/// cleanSVG(tidyScene(escena).sc, {unit: 'mm', dpi}) de una escena del motor anterior.
pub fn svg_limpio_anterior(sc: &crate::escena_ant::Escena, dpi: u32) -> String {
    use crate::escena_ant as ea; let n2 = svg::n2; let t = ea::tidy(sc); let w = t.window; let dpi = dpi as f64;
    let quita = |s: String| { let mut o = String::with_capacity(s.len()); let mut r = &s[..];
        while let Some(p) = r.find(" id=\"") { let q = &r[p + 5..]; if q.starts_with("gr-") { o.push_str(&r[..p + 5]); r = q; continue; } o.push_str(&r[..p]); r = match q.find('"') { Some(k) => &q[k + 1..], None => "" }; }
        o.push_str(r); o };
    let cuerpo: Vec<String> = ea::live_els(&t).into_iter().map(|i| quita(ea::el_svg(&t.elements[i]))).collect();
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}mm\" height=\"{}mm\" viewBox=\"{} {} {} {}\">\n<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\"/>\n{}\n</svg>\n",
        mm(w.w, dpi), mm(w.h, dpi), n2(w.x), n2(w.y), n2(w.w), n2(w.h), n2(w.x), n2(w.y), n2(w.w), n2(w.h), t.background, cuerpo.join("\n"))
}
/// El zip entero de una recreación del motor anterior.
pub fn zip_anterior(sc: &crate::escena_ant::Escena, nombre: &str, dpi: u32, creado: &str) -> Vec<u8> {
    use crate::escena_ant as ea; let dpi = if dpi == 0 { 300 } else { dpi };
    let svg = ea::scene_svg(sc, false); let esc = ea::scene_json(sc);
    let html = rec_html(&svg, &format!("Recreación de {}", if nombre.is_empty() { "mi diseño" } else { nombre }));
    let py = rec_py(&esc); let tpl = plantilla_wh(sc.window.w, sc.window.h, &sc.background, dpi, creado); let limpio = svg_limpio_anterior(sc, dpi);
    zip_store(&[("recreacion.svg", svg.as_bytes()), ("recreacion.html", html.as_bytes()), ("recrear_cairo.py", py.as_bytes()),
                ("plantilla.json", tpl.as_bytes()), ("escena.json", esc.as_bytes()), ("recreacion-limpia.svg", limpio.as_bytes())])
}
