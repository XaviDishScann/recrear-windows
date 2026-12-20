//! El SVG con el texto editable: lo que se ve (piezas de la recreación y fondo reconstruido) como trazados, y cada caja
//! de texto como <text> de verdad, con su fuente incrustada (@font-face con los mismos archivos que usa la app: el texto
//! se ve igual en cualquier programa aunque no tenga la fuente instalada). Las letras originales de las líneas que ya
//! son texto van en la capa oculta y no se exportan. Es la exportación sceneSVG + tbSVG de la app web, con todas las
//! líneas como texto si se pide (todo_texto).
use crate::editable::{self as ed, Caja, EscenaDoc, Pieza, CAPA_OCULTA};
use crate::fuentes::Catalogo;
use base64::Engine;
use recrear_nucleo::nucleo::Node;
use std::fmt::Write;

fn n2(v: f64) -> String { let r = (v * 100.0).round() / 100.0; let s = format!("{r}"); if s == "-0" { "0".into() } else { s } }
fn n4(v: f64) -> String { let r = (v * 10000.0).round() / 10000.0; let s = format!("{r}"); if s == "-0" { "0".into() } else { s } }
fn esc(t: &str) -> String { t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;") }

fn vp_d(paths: &[Vec<Node>], d: &mut String) {
    for sp in paths {
        if sp.is_empty() { continue; }
        let _ = write!(d, "M{} {}", n2(sp[0].x), n2(sp[0].y));
        let m = sp.len();
        for k in 1..=m {
            if m < 2 && k == m { break; }
            let (a, b) = (&sp[k - 1], &sp[k % m]);
            if a.ox == a.x && a.oy == a.y && b.ix == b.x && b.iy == b.y { let _ = write!(d, "L{} {}", n2(b.x), n2(b.y)); }
            else { let _ = write!(d, "C{} {} {} {} {} {}", n2(a.ox), n2(a.oy), n2(b.ix), n2(b.iy), n2(b.x), n2(b.y)); }
        }
        d.push('Z');
    }
}
fn pieza_svg(e: &Pieza, out: &mut String) {
    let mut d = String::new();
    if let Some(r) = &e.runs { for t in r.chunks_exact(3) { let _ = write!(d, "M{} {}h{}v1h-{}Z", t[0], t[1], t[2], t[2]); } }
    else { vp_d(&e.paths, &mut d); }
    if d.is_empty() { return; }
    let _ = write!(out, "<path id=\"{}\" fill-rule=\"evenodd\" fill=\"{}\" d=\"{}\"/>\n", esc(&e.id), e.fill.to_uppercase(), d);
}
fn caja_svg(e: &Caja, cat: &Catalogo, out: &mut String) {
    let l = ed::maquetar(e, cat);
    let fam = esc(&e.font);
    // nativo: con escala horizontal, el texto va escalado a lo ancho desde el origen de la caja: cada tramo se escribe
    // donde, escalado, cae en su sitio, y el espaciado entre letras y palabras dividido por la escala (la escala lo
    // vuelve a multiplicar). Sigue siendo texto editable con su fuente.
    let k = if e.esc > 0.0 && (e.esc - 1.0).abs() > 5e-4 { e.esc } else { 1.0 };
    let xk = |x: f64| e.x + (x - e.x) / k;
    let mut s = String::new();
    for ln in &l.lines { for r in &ln.runs {
        if r.t.trim().is_empty() { continue; }
        let _ = write!(s, "<text xml:space=\"preserve\" x=\"{}\" y=\"{}\" font-family=\"'{}'\" font-size=\"{}\"{}{}{} fill=\"{}\">{}</text>", n4(xk(r.x)), n4(ln.y - r.shift), fam, n4(r.size),
            if e.wt != 400 { format!(" font-weight=\"{}\"", e.wt) } else { String::new() }, if e.it { " font-style=\"italic\"" } else { "" },
            // con espaciado entre letras, sin ligaduras (como el lienzo y como lo maqueta la app)
            if r.tr.abs() > 1e-9 { format!(" letter-spacing=\"{}\" style=\"font-variant-ligatures:none\"", n4(r.tr / k)) } else { String::new() }, e.fill.to_uppercase(), esc(&r.t));
        if r.ws.abs() > 1e-9 { if let Some(q) = s.rfind(" fill=\"") { s.insert_str(q, &format!(" word-spacing=\"{}\"", n4(r.ws / k))); } }
    } }
    if s.is_empty() { return; }
    if k != 1.0 { s = format!("<g transform=\"matrix({} 0 0 1 {} 0)\">{}</g>", n4(k), n4(e.x * (1.0 - k)), s); }
    match e.t.as_ref().filter(|t| t.dx != 0.0 || t.dy != 0.0 || t.rot != 0.0) {
        Some(t) => { let (px, py) = (e.bb[0] + e.bb[2] / 2.0, e.bb[1] + e.bb[3] / 2.0);
            let _ = write!(out, "<g id=\"{}\" data-caja=\"{}\" transform=\"translate({} {}) rotate({}) translate({} {})\">{}</g>\n", esc(&e.id), esc(&e.uid), n4(px + t.dx), n4(py + t.dy), n4(t.rot), n4(-px), n4(-py), s); }
        None => { let _ = write!(out, "<g id=\"{}\" data-caja=\"{}\">{}</g>\n", esc(&e.id), esc(&e.uid), s); }
    }
}

/// Las fuentes de las cajas, incrustadas: un @font-face por archivo (con su rango de Unicode).
fn fuentes_css(sc: &EscenaDoc, cat: &Catalogo, cajas: &[&Caja]) -> String {
    let _ = sc;
    let mut vistas: Vec<(String, u16, bool)> = vec![]; let mut css = String::new();
    for e in cajas {
        let k = (e.font.clone(), e.wt, e.it); if vistas.contains(&k) { continue; } vistas.push(k);
        let Some(f) = cat.familia(&e.font) else { continue };
        let Some((_w, it, archivos)) = f.archivos_cara(e.wt, e.it) else { continue };
        for (b, rango) in archivos {
            let fmt = if b.starts_with(b"wOF2") { ("woff2", "woff2") } else if b.starts_with(b"wOFF") { ("woff", "woff") } else if b.starts_with(b"OTTO") { ("otf", "opentype") } else { ("ttf", "truetype") };
            let _ = write!(css, "@font-face{{font-family:'{}';font-weight:{};font-style:{};src:url(data:font/{};base64,{}) format('{}'){}}}\n", e.font.replace('\'', ""), e.wt, if e.it && it { "italic" } else { "normal" },
                fmt.0, base64::engine::general_purpose::STANDARD.encode(&b), fmt.1, if rango.is_empty() { String::new() } else { format!(";unicode-range:{rango}") });
        }
    }
    if css.is_empty() { String::new() } else { format!("<style>\n{css}</style>\n") }
}

/// El SVG de la escena tal como se ve, con las cajas de texto que no están «limpias» como <text>.
pub fn svg(sc: &EscenaDoc, cat: &Catalogo) -> String {
    let mut els: Vec<(u8, f64, usize, bool)> = sc.piezas.iter().enumerate().filter(|(_, e)| !e.del && e.layer != CAPA_OCULTA).map(|(i, e)| (e.layer, e.z, i, false))
        .chain(sc.cajas.iter().enumerate().filter(|(_, e)| !e.del && !e.doc_clean).map(|(i, e)| (e.layer, e.z, i, true))).collect();
    els.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.partial_cmp(&b.1).unwrap()));
    let cajas: Vec<&Caja> = els.iter().filter(|x| x.3).map(|x| &sc.cajas[x.2]).collect();
    let mut out = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\">\n", n2(sc.w), n2(sc.h), n2(sc.w), n2(sc.h));
    out += &fuentes_css(sc, cat, &cajas);
    let _ = write!(out, "<rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"{}\"/>\n", n2(sc.w), n2(sc.h), sc.background.to_uppercase());
    for (_, _, i, caja) in els { if caja { caja_svg(&sc.cajas[i], cat, &mut out); } else { pieza_svg(&sc.piezas[i], &mut out); } }
    out += "</svg>\n"; out
}

/// Todas las líneas del documento como texto editable: cada caja deja de estar «limpia» (sus letras pasan a la capa
/// oculta) y el fondo de detrás se reconstruye. Devuelve cuántas cajas cambió.
pub fn todo_texto(sc: &mut EscenaDoc) -> usize {
    let mut n = 0;
    for k in 0..sc.cajas.len() { if sc.cajas[k].is_doc && !sc.cajas[k].del && sc.cajas[k].doc_clean { sc.cajas[k].doc_free = true; if ed::touch_ya(sc, k) { n += 1; } } }
    crate::fondo::al_dia(sc); n
}

/// Dibuja un SVG con resvg (Rust puro), con las fuentes de las cajas cargadas de los mismos archivos que usa la app
/// (resvg no lee @font-face). Devuelve RGBA sin premultiplicar sobre blanco.
pub fn dibujar_resvg(svg: &str, sc: &EscenaDoc, cat: &Catalogo) -> Option<(usize, usize, Vec<u8>)> {
    use resvg::usvg;
    let mut db = usvg::fontdb::Database::new();
    let mut vistas: Vec<(String, u16, bool)> = vec![];
    for e in sc.cajas.iter().filter(|e| !e.del) {
        let k = (e.font.clone(), e.wt, e.it); if vistas.contains(&k) { continue; } vistas.push(k);
        let Some(f) = cat.familia(&e.font) else { continue };
        let Some((_, _, archivos)) = f.archivos_cara(e.wt, e.it) else { continue };
        for (b, _) in archivos {
            let d = if b.starts_with(b"wOF2") { wuff::decompress_woff2(&b).ok() } else if b.starts_with(b"wOFF") { wuff::decompress_woff1(&b).ok() } else { Some(b) };
            // con el nombre de familia, el grosor y el estilo de la caja (como el @font-face del SVG): el nombre de dentro del
            // archivo puede ser otro («Barlow Condensed Medium»)
            if let Some(d) = d {
                use usvg::fontdb::{FaceInfo, Language, Source, Stretch, Style, Weight, ID};
                db.push_face_info(FaceInfo { id: ID::dummy(), source: Source::Binary(std::sync::Arc::new(d)), index: 0, families: vec![(e.font.clone(), Language::English_UnitedStates)],
                    post_script_name: format!("{}-{}", e.font.replace(' ', ""), e.wt), style: if e.it { Style::Italic } else { Style::Normal }, weight: Weight(e.wt), stretch: Stretch::Normal, monospaced: false });
            }
        }
    }
    let opt = usvg::Options::default();
    let fr = usvg::FontdbResolver::new(move || db);
    let res = usvg::Resolvers { font: &fr, ..Default::default() };
    let tree = usvg::Tree::from_str(svg, &opt, &res).ok()?;
    let (w, h) = (sc.w.round() as u32, sc.h.round() as u32);
    let mut pm = resvg::tiny_skia::Pixmap::new(w, h)?;
    pm.fill(resvg::tiny_skia::Color::WHITE);
    resvg::render(&tree, resvg::tiny_skia::Transform::identity(), &mut pm.as_mut());
    let mut out = pm.data().to_vec();
    for px in out.chunks_exact_mut(4) { let a = px[3] as u32; if a > 0 && a < 255 { for k in 0..3 { px[k] = ((px[k] as u32 * 255 + a / 2) / a).min(255) as u8; } } }
    Some((w as usize, h as usize, out))
}

#[cfg(test)]
mod pruebas_escala {
    use super::*;
    /// Una caja con escala horizontal sale en el SVG como texto (editable) dentro de una transformación que lo estrecha
    /// desde el origen de la caja; el espaciado entre letras va dividido por la escala. Con una fuente del sistema
    /// cualquiera (sin ninguna, la prueba no mira nada).
    #[test]
    fn la_escala_horizontal_va_como_transformacion_del_texto() {
        let fams = Catalogo::sistema(); let Some(fam) = fams.iter().find(|f| f.cara_cerca(400, false).is_some()).cloned() else { return };
        let cat = Catalogo { familias: vec![fam.clone()] };
        let mut e = Caja::nueva(100.0, 200.0, &fam.nombre, 400, 40.0, "#000000", 0.0, "MINISTERIO");
        e.esc = 0.625; e.tracking = 50.0;
        let mut s = String::new(); caja_svg(&e, &cat, &mut s);
        assert!(s.contains("<g transform=\"matrix(0.625 0 0 1 37.5 0)\">"), "{s}");
        assert!(s.contains(">MINISTERIO</text>"), "{s}");
        // sin escala, ninguna transformación
        e.esc = 1.0; let mut s1 = String::new(); caja_svg(&e, &cat, &mut s1);
        assert!(!s1.contains("matrix("), "{s1}");
        // la caja maqueta con la cara estrecha: su ancho es el 62,5 % del de la normal (más el espaciado)
        let (a, b) = (ed::maquetar(&Caja { esc: 1.0, tracking: 0.0, ..e.clone() }, &cat).lines[0].aw, ed::maquetar(&Caja { esc: 0.625, tracking: 0.0, ..e.clone() }, &cat).lines[0].aw);
        assert!((b - 0.625 * a).abs() < 0.01 * a, "{a} {b}");
    }
}
