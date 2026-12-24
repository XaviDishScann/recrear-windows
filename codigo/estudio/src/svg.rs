//! El SVG de la escena del Estudio: el de la edición de texto (`recrear_texto::svg_editable::svg`: sceneSVG + tbSVG de la
//! web) con cada pieza movida dentro de un grupo con su transformación, como elSVG de index.html:
//! `<g id="e5" transform="translate(px+dx py+dy) rotate(giro) scale(sx sy) translate(-px -py)"><path …/></g>`, con el pivote en el
//! centro de su caja y los números como n2 (String(Math.round(v * 100) / 100)). Sin cambios, es byte a byte el de la edición de
//! texto (lo vigila tests/svg.rs). Las piezas borradas no salen (liveEls).
use crate::escena::Estudio;
use recrear_nucleo::svg::n2;
use recrear_texto::fuentes::Catalogo;

/// La transformación de elSVG para una pieza de trazado.
pub fn transformacion(bb: [f64; 4], t: &crate::T) -> String {
    let (px, py) = (bb[0] + bb[2] / 2.0, bb[1] + bb[3] / 2.0);
    let mut s = format!("translate({} {})", n2(px + t.dx), n2(py + t.dy));
    if t.rot != 0.0 { s += &format!(" rotate({})", n2(t.rot)); }
    if t.sx != 1.0 || t.sy != 1.0 { s += &format!(" scale({} {})", fx5(t.sx), fx5(t.sy)); }
    s += &format!(" translate({} {})", n2(-px), n2(-py));
    s
}
/// +v.toFixed(5)
fn fx5(v: f64) -> String { recrear_nucleo::jsm::num_str(recrear_nucleo::jsm::to_fixed(v, 5).parse::<f64>().unwrap_or(v)) }

pub fn svg(e: &Estudio) -> String {
    let vacio = Catalogo { familias: vec![] };
    let cat = e.cat.as_ref().map(|c| c.cat()).unwrap_or(&vacio);
    transformar_piezas(e, recrear_texto::svg_editable::svg(&e.sc, cat))
}

pub fn svg_curvas(e: &Estudio) -> Result<String, String> {
    let vacio = Catalogo { familias: vec![] };
    let cat = e.cat.as_ref().map(|c| c.cat()).unwrap_or(&vacio);
    Ok(transformar_piezas(e, recrear_texto::svg_editable::svg_curvas(&e.sc, cat)?))
}

fn transformar_piezas(e: &Estudio, base: String) -> String {
    let movidas: std::collections::HashMap<&str, String> = e.sc.piezas.iter().filter(|p| !p.del)
        .filter_map(|p| e.tr.get(&p.id).filter(|t| !t.es_id()).map(|t| (p.id.as_str(), transformacion(p.bb, t)))).collect();
    if movidas.is_empty() { return base; }
    let mut out = String::with_capacity(base.len() + movidas.len() * 80);
    for linea in base.split_inclusive('\n') {
        // cada pieza es una línea «<path id="ID" fill-rule="evenodd" fill="#…" d="…"/>»
        if let Some(resto) = linea.strip_prefix("<path id=\"") {
            if let Some(k) = resto.find('"') {
                if let Some(tr) = movidas.get(&resto[..k]) {
                    let id = &resto[..k]; let cuerpo = &resto[k + 1..];
                    let fin = if cuerpo.ends_with('\n') { "\n" } else { "" };
                    out += &format!("<g id=\"{id}\" transform=\"{tr}\"><path{}</g>{fin}", cuerpo.trim_end_matches('\n'));
                    continue;
                }
            }
        }
        out += linea;
    }
    out
}
