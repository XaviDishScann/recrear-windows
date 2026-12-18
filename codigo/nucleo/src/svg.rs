//! El SVG de la escena fiel, igual que sceneSVG/elSVG/vpD de index.html (ventana = imagen entera, X0 = Y0 = 0).
use crate::jsm;
use crate::nucleo::Result_;

/// n2 = v => String(Math.round(v * 100) / 100)
pub fn n2(v: f64) -> String { jsm::num_str(jsm::round(v * 100.0) / 100.0) }

fn hexok(s: &str) -> bool { s.len() == 7 && s.as_bytes()[0] == b'#' && s[1..].bytes().all(|c| c.is_ascii_hexdigit()) }

pub fn scene_svg(r: &Result_) -> String {
    let mut v: Vec<u8> = Vec::new(); scene_svg_en(r, &mut v).unwrap();
    String::from_utf8(v).unwrap()
}

/// El mismo SVG, escrito pieza a pieza en `out` (un archivo): una foto grande da más de 1 GB de SVG y así no se
/// guarda entero en memoria (ni dos veces). Mismos bytes que scene_svg.
pub fn scene_svg_en<W: std::io::Write>(r: &Result_, out: &mut W) -> std::io::Result<()> {
    let (w, h) = (r.w as f64, r.h as f64);
    let bg = r.background.to_uppercase();
    write!(out, "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\">\n<rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"{}\"/>\n",
        n2(w), n2(h), jsm::num_str(w), jsm::num_str(h), n2(w), n2(h), bg)?;
    let mut primera = true;
    let mut d = String::new();
    for (i, e) in r.elements.iter().enumerate() {
        // recreateFiel: subtrazados con ≥3 nodos finitos; la pieza sin ninguno se quita; validateScene: color HEX
        let paths: Vec<_> = e.paths.iter().filter(|sp| sp.len() >= 3 && sp.iter().all(|q| q.x.is_finite() && q.y.is_finite())).collect();
        if paths.is_empty() { continue; }
        let fill = e.fill.to_uppercase();
        if !hexok(&fill) { continue; }
        d.clear();
        for sp in paths {
            // +0: vpNode(q.x + X0, …) convierte -0 en 0
            let p = |k: usize| (sp[k].x + 0.0, sp[k].y + 0.0);
            let (x0, y0) = p(0);
            d.push('M'); d.push_str(&n2(x0)); d.push(' '); d.push_str(&n2(y0));
            for k in 1..sp.len() { let (x, y) = p(k); d.push('L'); d.push_str(&n2(x)); d.push(' '); d.push_str(&n2(y)); }
            d.push('L'); d.push_str(&n2(x0)); d.push(' '); d.push_str(&n2(y0)); d.push('Z');
        }
        // las piezas van separadas por un salto de línea, como parts.join('\n')
        if !primera { out.write_all(b"\n")?; } primera = false;
        write!(out, "<path id=\"e{}\" fill-rule=\"evenodd\" fill=\"{}\" d=\"{}\"/>", i + 1, fill, d)?;
    }
    out.write_all(b"\n</svg>\n")
}
