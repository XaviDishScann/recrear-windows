//! El SVG con el texto editable: lo que se ve (piezas de la recreación y fondo reconstruido) como trazados, y cada caja
//! de texto como <text> de verdad, con su fuente incrustada (@font-face con los mismos archivos que usa la app: el texto
//! necesita un visor compatible con fuentes incrustadas y, si procede, con ejes OpenType). Las letras originales de las líneas que ya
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
// Un alias evita que CSS elija una cara estática del mismo nombre cuando ambas
// aparecen en una página. La fuente de respaldo usa su nombre real.
fn variable(e: &Caja, cat: &Catalogo) -> Option<(f64, f64)> {
    e.peso_fino?;
    cat.familia(&e.font)?.rango_variable(e.it)
}
fn nombre_variable(e: &Caja) -> String { format!("Recrear VF {}", e.font) }
fn peso_base(e: &Caja, cat: &Catalogo) -> (u16, f64) {
    if e.peso_fino.is_some() {
        if let Some(c) = ed::cara_caja(cat, e) { return (c.wt, c.ajuste_em()); }
    }
    (e.wt, 0.0)
}
fn caja_svg(e: &Caja, indice: usize, cat: &Catalogo, out: &mut String) {
    let l = ed::maquetar(e, cat);
    let eje = variable(e, cat);
    let nombre = esc(&e.font.replace('\'', ""));
    let original = cat.familia(&e.font).map_or(e.font.as_str(), |f| f.nombre_original());
    let real = esc(&original.replace('\'', ""));
    let fam = if eje.is_some() { format!("'Recrear VF {nombre}', '{real}'") }
        else if real != nombre { format!("'{nombre}', '{real}'") } else { format!("'{nombre}'") };
    let (base, radio) = peso_base(e, cat);
    let mut num = 0;
    // nativo: con escala horizontal, el texto va escalado a lo ancho desde el origen de la caja: cada tramo se escribe
    // donde, escalado, cae en su sitio, y el espaciado entre letras y palabras dividido por la escala (la escala lo
    // vuelve a multiplicar). Sigue siendo texto editable con su fuente.
    let k = if e.esc > 0.0 && (e.esc - 1.0).abs() > 5e-4 { e.esc } else { 1.0 };
    let xk = |x: f64| e.x + (x - e.x) / k;
    let mut s = String::new();
    for ln in &l.lines { for r in &ln.runs {
        if r.t.trim().is_empty() { continue; }
        let mut atributos = format!("xml:space=\"preserve\" x=\"{}\" y=\"{}\" font-family=\"{fam}\" font-size=\"{}\"", xk(r.x), ln.y - r.shift, r.size);
        let mut estilo = String::new();
        if let Some((min, max)) = eje {
            let peso = n4(e.peso().clamp(min, max));
            let _ = write!(atributos, " font-weight=\"{peso}\"");
            let _ = write!(estilo, "font-variation-settings:'wght' {peso};font-optical-sizing:none;font-synthesis:none;");
        } else if base != 400 || e.peso_fino.is_some() {
            let _ = write!(atributos, " font-weight=\"{base}\"");
        }
        if e.peso_fino.is_some() {
            let _ = write!(atributos, " data-recrear-peso=\"{}\"", n2(e.peso()));
        }
        if e.it { atributos.push_str(" font-style=\"italic\""); }
        if r.tr.abs() > 1e-9 {
            let _ = write!(atributos, " letter-spacing=\"{}\"", r.tr / k);
            estilo.push_str("font-variant-ligatures:none");
        }
        if !estilo.is_empty() { let _ = write!(atributos, " style=\"{estilo}\""); }
        if r.ws.abs() > 1e-9 { let _ = write!(atributos, " word-spacing=\"{}\"", r.ws / k); }
        let tinta = e.fill.to_uppercase();
        let valor = esc(&r.t);
        let ancho = 2.0 * radio.abs() * r.size;
        // Si el radio aporta menos de un nivel de cobertura o ya supera un
        // cuarto de píxel, aplicar el trazo directamente evita cuantizar dos veces.
        let cobertura = (1.0/255.0..=0.25).contains(&(radio.abs()*r.size));
        if cobertura { s.push_str("<g filter=\"url(#recrear-cobertura)\">"); }
        if radio < 0.0 {
            // Una única copia editable del texto alimenta tanto la máscara como el dibujo.
            let id = format!("recrear-peso-{indice}-{num}");
            num += 1;
            let _ = write!(s, "<g data-recrear-trazo=\"interior\"><defs><text id=\"{id}\" {atributos}>{valor}</text><mask id=\"{id}-m\"><rect x=\"-10%\" y=\"-10%\" width=\"120%\" height=\"120%\" fill=\"white\"/><use href=\"#{id}\" fill=\"none\" stroke=\"black\" stroke-width=\"{ancho}\" stroke-linejoin=\"round\"/></mask></defs><use href=\"#{id}\" mask=\"url(#{id}-m)\" fill=\"{tinta}\"/></g>");
        } else {
            if radio > 0.0 {
                let _ = write!(atributos, " data-recrear-trazo=\"exterior\" paint-order=\"stroke fill\" stroke=\"{tinta}\" stroke-width=\"{ancho}\" stroke-linejoin=\"round\"");
            }
            let _ = write!(s, "<text {atributos} fill=\"{tinta}\">{valor}</text>");
        }
        if cobertura { s.push_str("</g>"); }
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
        let Some(f) = cat.familia(&e.font) else { continue };
        if let Some((min, max)) = variable(e, cat) {
            let alias = nombre_variable(e);
            let clave = (alias.clone(), 0, e.it);
            if vistas.contains(&clave) { continue; }
            vistas.push(clave);
            if let Some(bytes) = f.datos_variable(e.it) {
                let tipo = if bytes.starts_with(b"OTTO") { ("otf", "opentype") } else { ("ttf", "truetype") };
                let _ = write!(css, "@font-face{{font-family:'{}';font-weight:{min} {max};font-style:{};src:url(data:font/{};base64,{}) format('{}')}}\n",
                    esc(&alias.replace('\'', "")), if e.it { "italic" } else { "normal" }, tipo.0, base64::engine::general_purpose::STANDARD.encode(bytes.as_slice()), tipo.1);
            }
            continue;
        }
        let (peso, _) = peso_base(e, cat);
        let k = (e.font.clone(), peso, e.it); if vistas.contains(&k) { continue; } vistas.push(k);
        let Some((_w, it, archivos)) = f.archivos_cara(peso, e.it) else { continue };
        for (b, rango) in archivos {
            let fmt = if b.starts_with(b"wOF2") { ("woff2", "woff2") } else if b.starts_with(b"wOFF") { ("woff", "woff") } else if b.starts_with(b"OTTO") { ("otf", "opentype") } else { ("ttf", "truetype") };
            let _ = write!(css, "@font-face{{font-family:'{}';font-weight:{};font-style:{};src:url(data:font/{};base64,{}) format('{}'){}}}\n", esc(&e.font.replace('\'', "")), peso, if e.it && it { "italic" } else { "normal" },
                fmt.0, base64::engine::general_purpose::STANDARD.encode(&b), fmt.1, if rango.is_empty() { String::new() } else { format!(";unicode-range:{rango}") });
        }
    }
    if css.is_empty() { String::new() } else { format!("<style>\n{css}</style>\n") }
}

/// Trazado transitorio para la lectura de texto con relleno y borde del mismo
/// color. El archivo SVG mantiene el texto como única fuente del contenido.
pub fn interpretar_tramo(cara: &crate::fuentes::Cara, texto: &str, size: f64, tr: f64, ws: f64, x: f64, y: f64) -> Option<String> {
    let path = cara.trazo_ws(texto, size, tr, ws, x, y);
    ed::trazado::datos_svg(&path, &skia_safe::Matrix::default())
}

/// El SVG de la escena tal como se ve, con las cajas de texto que no están «limpias» como <text>.
pub fn svg(sc: &EscenaDoc, cat: &Catalogo) -> String {
    construir(sc, cat, false).expect("el texto editable no requiere convertir glifos")
}

/// Contornos a partir de los mismos tramos ya compuestos que usa Estudio.
/// Los grupos siguen siendo seleccionables y no dependen de fuentes locales.
pub fn svg_curvas(sc: &EscenaDoc, cat: &Catalogo) -> Result<String, String> {
    construir(sc, cat, true)
}

fn caja_curvas(e: &Caja, cat: &Catalogo, out: &mut String) -> Result<(), String> {
    if e.segs.iter().all(|s| s.trim().is_empty()) { return Ok(()); }
    let cara = ed::cara_caja(cat, e).ok_or_else(|| format!("Falta la fuente «{}» para convertir el texto a curvas.", e.font))?;
    let matriz = ed::matriz_caja(e);
    let lineas = ed::maquetar(e, cat);
    let _ = writeln!(out, "<g id=\"{}\" data-caja=\"{}\" fill=\"{}\">", esc(&e.id), esc(&e.uid), esc(&e.fill));
    for ln in &lineas.lines {
        for r in &ln.runs {
            if r.t.trim().is_empty() { continue; }
            let p = ed::trazado::tramo(&cara, r, ln.y - r.shift);
            let d = ed::trazado::datos_svg(&p, &matriz)
                .ok_or_else(|| format!("No se obtuvo el contorno del texto en «{}».", e.font))?;
            let _ = writeln!(out, "<path d=\"{d}\"/>");
        }
    }
    out.push_str("</g>\n");
    Ok(())
}

pub fn filtro_cobertura() -> String {
    // La composición en dos pasadas deja un halo semitransparente.
    // Transferencia continua de cobertura junto al blanco y al sólido,
    // con pendiente 1 entre 1/16 y 15/16. No modifica la tinta ni las métricas.
    let tabla = (0..=32).map(|i| match i {
        0 | 1 => String::from("0"), 31 | 32 => String::from("1"),
        _ => (f64::from(i) / 32.).to_string(),
    }).collect::<Vec<_>>().join(" ");
    format!("<filter id=\"recrear-cobertura\" x=\"-25%\" y=\"-50%\" width=\"150%\" height=\"200%\" color-interpolation-filters=\"sRGB\"><feComponentTransfer><feFuncA type=\"table\" tableValues=\"{tabla}\"/></feComponentTransfer></filter>")
}

fn construir(sc: &EscenaDoc, cat: &Catalogo, curvas: bool) -> Result<String, String> {
    let mut els: Vec<(u8, f64, usize, bool)> = sc.piezas.iter().enumerate().filter(|(_, e)| !e.del && e.layer != CAPA_OCULTA).map(|(i, e)| (e.layer, e.z, i, false))
        .chain(sc.cajas.iter().enumerate().filter(|(_, e)| !e.del && !e.doc_clean).map(|(i, e)| (e.layer, e.z, i, true))).collect();
    els.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.partial_cmp(&b.1).unwrap()));
    let cajas: Vec<&Caja> = els.iter().filter(|x| x.3).map(|x| &sc.cajas[x.2]).collect();
    let mut out = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\">\n", n2(sc.w), n2(sc.h), n2(sc.w), n2(sc.h));
    if !curvas {
        out += &fuentes_css(sc, cat, &cajas);
        if cajas.iter().any(|e| peso_base(e, cat).1 != 0.) {
            let _ = writeln!(out, "<defs>{}</defs>", filtro_cobertura());
        }
    }
    let _ = write!(out, "<rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"{}\"/>\n", n2(sc.w), n2(sc.h), sc.background.to_uppercase());
    for (_, _, i, caja) in els {
        if !caja { pieza_svg(&sc.piezas[i], &mut out); }
        else if curvas { caja_curvas(&sc.cajas[i], cat, &mut out)?; }
        else { caja_svg(&sc.cajas[i], i, cat, &mut out); }
    }
    out += "</svg>\n";
    Ok(out)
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
        let Some(f) = cat.familia(&e.font) else { continue };
        let vf = variable(e, cat).is_some();
        let nombre = if vf { nombre_variable(e) } else { e.font.clone() };
        let peso = if vf { 400 } else { peso_base(e, cat).0 };
        let k = (nombre.clone(), peso, e.it); if vistas.contains(&k) { continue; } vistas.push(k);
        let archivos = if vf {
            vec![(f.datos_variable(e.it)?.as_ref().clone(), "")]
        } else {
            let Some((_, _, archivos)) = f.archivos_cara(peso, e.it) else { continue };
            archivos
        };
        for (b, _) in archivos {
            let d = if b.starts_with(b"wOF2") { wuff::decompress_woff2(&b).ok() } else if b.starts_with(b"wOFF") { wuff::decompress_woff1(&b).ok() } else { Some(b) };
            // con el nombre de familia, el grosor y el estilo de la caja (como el @font-face del SVG): el nombre de dentro del
            // archivo puede ser otro («Barlow Condensed Medium»)
            if let Some(d) = d {
                use usvg::fontdb::{FaceInfo, Language, Source, Stretch, Style, Weight, ID};
                db.push_face_info(FaceInfo { id: ID::dummy(), source: Source::Binary(std::sync::Arc::new(d)), index: 0, families: vec![(nombre.clone(), Language::English_UnitedStates)],
                    post_script_name: format!("{}-{}", nombre.replace(' ', ""), peso), style: if e.it { Style::Italic } else { Style::Normal }, weight: Weight(peso), stretch: Stretch::Normal, monospaced: false });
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
