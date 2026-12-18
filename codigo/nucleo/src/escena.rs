//! escena.json de la recreación fiel, igual que sceneJSON(sc) de index.html para la escena que crea recreateFiel
//! (ventana = imagen entera, sin textos ni documento: eso llega con la fase del texto).
//! JSON.stringify(…, null, 1): sangría de un espacio, números como los escribe JavaScript.
use crate::jsm;
use crate::nucleo::{Node, Result_};

pub enum J { Null, B(bool), N(f64), S(String), A(Vec<J>), O(Vec<(&'static str, J)>) }

fn r3(v: f64) -> f64 { jsm::round(v * 1000.0) / 1000.0 }

/// JSON.stringify de una cadena: comillas, barra, controles; el resto tal cual (UTF-8).
fn cadena(s: &str, o: &mut String) {
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""), '\\' => o.push_str("\\\\"), '\n' => o.push_str("\\n"), '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"), '\u{8}' => o.push_str("\\b"), '\u{c}' => o.push_str("\\f"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
}

fn escribir(v: &J, nivel: usize, o: &mut String) {
    let sang = |o: &mut String, n: usize| { o.push('\n'); for _ in 0..n { o.push(' '); } };
    match v {
        J::Null => o.push_str("null"),
        J::B(b) => o.push_str(if *b { "true" } else { "false" }),
        // JSON.stringify(-0) = "0"; NaN e Infinity salen como null
        J::N(x) => if x.is_finite() { o.push_str(&jsm::num_str(if *x == 0.0 { 0.0 } else { *x })) } else { o.push_str("null") },
        J::S(s) => cadena(s, o),
        J::A(a) => {
            if a.is_empty() { o.push_str("[]"); return; }
            o.push('[');
            for (i, x) in a.iter().enumerate() { if i > 0 { o.push(','); } sang(o, nivel + 1); escribir(x, nivel + 1, o); }
            sang(o, nivel); o.push(']');
        }
        J::O(m) => {
            if m.is_empty() { o.push_str("{}"); return; }
            o.push('{');
            for (i, (k, x)) in m.iter().enumerate() { if i > 0 { o.push(','); } sang(o, nivel + 1); cadena(k, o); o.push_str(": "); escribir(x, nivel + 1, o); }
            sang(o, nivel); o.push('}');
        }
    }
}

pub fn texto(v: &J) -> String { let mut o = String::new(); escribir(v, 0, &mut o); o }

fn hexok(s: &str) -> bool { s.len() == 7 && s.as_bytes()[0] == b'#' && s[1..].bytes().all(|c| c.is_ascii_hexdigit()) }

/// cubicRange de index.html: el tramo que ocupa una curva de Bézier en un eje
fn cubic_range(a: f64, b: f64, c: f64, d: f64) -> (f64, f64) {
    let (mut lo, mut hi) = (a.min(d), a.max(d));
    let aa = -a + 3.0 * b - 3.0 * c + d; let bb = 2.0 * (a - 2.0 * b + c); let cc = b - a;
    let mut ts: Vec<f64> = vec![];
    if aa.abs() < 1e-12 { if bb.abs() > 1e-12 { ts.push(-cc / bb); } }
    else { let dd = bb * bb - 4.0 * aa * cc; if dd >= 0.0 { let q = dd.sqrt(); ts.push((-bb + q) / (2.0 * aa)); ts.push((-bb - q) / (2.0 * aa)); } }
    for t in ts { if t > 0.0 && t < 1.0 { let u = 1.0 - t; let v = u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d; lo = js_min(lo, v); hi = js_max(hi, v); } }
    (lo, hi)
}
// Math.min/Math.max: con NaN dan NaN
fn js_min(a: f64, b: f64) -> f64 { if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) } }
fn js_max(a: f64, b: f64) -> f64 { if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) } }

/// vpBox: caja de los nodos y de cada curva entre ellos (subtrazados cerrados)
pub fn vp_box(paths: &[Vec<Node>]) -> [f64; 4] {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for sp in paths {
        for n in sp { x0 = js_min(x0, n.x); x1 = js_max(x1, n.x); y0 = js_min(y0, n.y); y1 = js_max(y1, n.y); }
        let m = sp.len();
        let segs = (1..m).map(|i| (i - 1, i)).chain(if m > 1 { Some((m - 1, 0)) } else { None });
        for (i, j) in segs {
            let (a, b) = (&sp[i], &sp[j]);
            let (l, h) = cubic_range(a.x, a.ox, b.ix, b.x); let (l2, h2) = cubic_range(a.y, a.oy, b.iy, b.y);
            x0 = js_min(x0, l); x1 = js_max(x1, h); y0 = js_min(y0, l2); y1 = js_max(y1, h2);
        }
    }
    if !x0.is_finite() { return [0.0; 4]; }
    [x0, y0, x1 - x0, y1 - y0]
}

/// La escena de recreateFiel convertida a escena.json (sceneJSON).
pub fn escena_json(r: &Result_) -> String {
    let (w, h) = (r.w as f64, r.h as f64);
    let fin = |q: &Node| [q.x, q.y, q.ix, q.iy, q.ox, q.oy].iter().all(|v| v.is_finite());
    let mut els = vec![]; let mut problemas = vec![];
    for (i, e) in r.elements.iter().enumerate() {
        // recreateFiel: ids e1, e2… antes de quitar nada; subtrazados con ≥3 nodos finitos; vpNode(x + 0) quita el −0
        let paths: Vec<Vec<Node>> = e.paths.iter().filter(|sp| sp.len() >= 3 && sp.iter().all(fin))
            .map(|sp| sp.iter().map(|q| Node { x: q.x + 0.0, y: q.y + 0.0, ix: q.ix + 0.0, iy: q.iy + 0.0, ox: q.ox + 0.0, oy: q.oy + 0.0 }).collect()).collect();
        if paths.is_empty() { continue; }
        let id = format!("e{}", i + 1); let fill = e.fill.to_uppercase();
        // validateScene: lo que no pasa queda en problems y no se exporta (liveEls)
        if !hexok(&fill) { problemas.push(J::O(vec![("id", J::S(id)), ("why", J::S("color no HEX".into()))])); continue; }
        let bb = vp_box(&paths);
        let jp = paths.iter().map(|sp| J::O(vec![
            ("closed", J::B(true)),
            ("nodes", J::A(sp.iter().flat_map(|n| [n.x, n.y, n.ix, n.iy, n.ox, n.oy]).map(|v| J::N(r3(v))).collect())),
            ("smooth", J::S("0".repeat(sp.len()))),
        ])).collect();
        els.push(J::O(vec![
            ("id", J::S(id)), ("z", J::N(i as f64)), ("layer", J::Null), ("group", J::Null), ("type", J::S("vpath".into())), ("fill", J::S(fill)),
            ("alpha", J::N(1.0)), ("ink", J::S(format!("c{}", e.ink))), ("paths", J::A(jp)),
            ("box", J::A(bb.iter().map(|v| J::N(r3(*v))).collect())), ("fit_px", J::O(vec![("mean", J::N(0.0)), ("max", J::N(r3(r.tol)))])),
        ]));
    }
    let fondo = r.background.to_uppercase();
    if !hexok(&fondo) { problemas.insert(0, J::O(vec![("id", J::S("-".into())), ("why", J::S("fondo sin color HEX".into()))])); }
    let paleta = r.inks.iter().enumerate().map(|(i, hx)| J::O(vec![
        ("id", J::S(format!("c{i}"))), ("hex", J::S(hx.to_uppercase())), ("role", J::S(if Some(&i) == r.order.first() { "paper" } else { "ink" }.into())),
    ])).collect();
    texto(&J::O(vec![
        ("format", J::S("recrear-diseno/escena".into())), ("version", J::N(1.0)), ("units", J::S("px".into())), ("origin", J::S("top-left".into())),
        ("angles", J::S("degrees-clockwise".into())), ("canvas", J::O(vec![("w", J::N(w)), ("h", J::N(h))])),
        ("window", J::O(vec![("x", J::N(0.0)), ("y", J::N(0.0)), ("w", J::N(r3(w))), ("h", J::N(r3(h)))])),
        ("background", J::S(fondo)), ("palette", J::A(paleta)),
        ("layers", J::A(vec![J::O(vec![("id", J::Null), ("name", J::S("Recreación".into()))])])),
        ("node_format", J::S("paths[].nodes: x, y, entrada x, entrada y, salida x, salida y por nodo".into())),
        ("constraints", J::A(vec![])), ("elements", J::A(els)), ("score", J::Null), ("problems", J::A(problemas)),
    ]))
}
