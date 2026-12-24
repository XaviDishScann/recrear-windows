//! Contornos de tinta a partir de letras vivas. La lectura solo necesita el
//! XML y los archivos de fuente que contiene. No consulta el proyecto abierto.
use recrear_texto::{fuentes::Familia, svg_editable::interpretar_tramo};
use resvg::usvg::{
    fontdb::{FaceInfo, Source, Style},
    roxmltree::{Document, Node},
};
use std::collections::HashMap;

type Nodo<'a> = Node<'a, 'a>;

fn hijos<'a>(n: Nodo<'a>) -> impl Iterator<Item = Nodo<'a>> {
    n.children().filter(|h| h.is_element())
}

fn escalar(n: Nodo<'_>, atributo: &str) -> Option<f64> {
    let valor: f64 = n.attribute(atributo)?.parse().ok()?;
    (valor.is_finite() && valor.abs() < 1e7).then_some(valor)
}

fn color(n: Nodo<'_>) -> Option<&str> {
    let valor = n.attribute("fill")?;
    let hex = valor.strip_prefix('#')?;
    (hex.len() == 6 && hex.bytes().all(|c| c.is_ascii_hexdigit())).then_some(valor)
}

// Si otro editor ha cambiado la composición, usvg interpretará sus reglas
// normales. Nunca se toma una representación anterior de los caracteres.
fn componentes<'a>(n: Nodo<'a>) -> Option<(Nodo<'a>, &'a str, f64)> {
    let (texto, trazo, tinta, signo) = match n.attribute("data-recrear-trazo")? {
        "exterior" if n.has_tag_name("text") => {
            let tinta = color(n)?;
            if n.attribute("stroke")? != tinta || n.attribute("paint-order")? != "stroke fill" {
                return None;
            }
            (n, n, tinta, 1.)
        }
        "interior" if n.has_tag_name("g") => {
            let [defs, uso]: [_; 2] = hijos(n).collect::<Vec<_>>().try_into().ok()?;
            let [t, mascara]: [_; 2] = hijos(defs).collect::<Vec<_>>().try_into().ok()?;
            let [rect, borde]: [_; 2] = hijos(mascara).collect::<Vec<_>>().try_into().ok()?;
            let id = t.attribute("id")?;
            if !defs.has_tag_name("defs")
                || !uso.has_tag_name("use")
                || !t.has_tag_name("text")
                || !mascara.has_tag_name("mask")
                || !rect.has_tag_name("rect")
                || rect.attribute("fill")? != "white"
                || !borde.has_tag_name("use")
                || borde.attribute("fill")? != "none"
                || borde.attribute("stroke")? != "black"
                || borde.attribute("href")? != format!("#{id}")
                || uso.attribute("href")? != format!("#{id}")
                || mascara.attribute("id")? != format!("{id}-m")
                || uso.attribute("mask")? != format!("url(#{id}-m)")
                || [defs, uso, mascara, rect, borde]
                    .iter()
                    .any(|q| q.has_attribute("transform") || q.has_attribute("style"))
            {
                return None;
            }
            (t, borde, color(uso)?, -1.)
        }
        _ => return None,
    };
    if trazo.attribute("stroke-linejoin")? != "round"
        || texto.children().count() != 1
        || !texto.first_child()?.is_text()
        || [n, texto].iter().any(|q| {
            q.attributes().any(|a| {
                !matches!(
                    a.name(),
                    "id" | "data-recrear-trazo"
                        | "space"
                        | "x"
                        | "y"
                        | "font-family"
                        | "font-size"
                        | "font-weight"
                        | "data-recrear-peso"
                        | "letter-spacing"
                        | "word-spacing"
                        | "style"
                        | "stroke"
                        | "paint-order"
                        | "stroke-width"
                        | "stroke-linejoin"
                        | "fill"
                        | "font-style"
                )
            })
        })
    {
        return None;
    }
    let ancho = escalar(trazo, "stroke-width")?;
    (ancho > 0.).then_some((texto, tinta, signo * ancho))
}

#[derive(Default)]
struct Fuentes {
    familias: HashMap<usize, Familia>,
}

impl Fuentes {
    fn componer(&mut self, n: Nodo<'_>, caras: &[FaceInfo]) -> Option<String> {
        let (t, tinta, ancho) = componentes(n)?;
        let s = t.text()?;
        if s.trim().is_empty() || s.len() > 8192 || s.contains(['\r', '\n', '\t']) {
            return None;
        }
        let size = escalar(t, "font-size")?;
        if !(0.01..=100_000.).contains(&size) {
            return None;
        }
        let peso = escalar(t, "data-recrear-peso")?;
        let wt = escalar(t, "font-weight")?;
        let nombre = t
            .attribute("font-family")?
            .split(',')
            .next()?
            .trim()
            .trim_matches(['\'', '"']);
        let it = match t.attribute("font-style") {
            None | Some("normal") => false,
            Some("italic") => true,
            _ => return None,
        };
        let var = nombre.starts_with("Recrear VF ");
        let mut css = if var {
            format!(
                "font-variation-settings:'wght' {wt};font-optical-sizing:none;font-synthesis:none;"
            )
        } else {
            String::new()
        };
        let espacio = |k| {
            if t.has_attribute(k) {
                escalar(t, k)
            } else {
                Some(0.)
            }
        };
        let tr = espacio("letter-spacing")?;
        if tr != 0. {
            css.push_str("font-variant-ligatures:none");
        }
        if t.attribute("style").unwrap_or("") != css {
            return None;
        }
        let (i, info) = caras.iter().enumerate().find(|(_, f)| {
            f.families.len() == 1
                && f.families[0].0 == nombre
                && (f.style == Style::Italic) == it
                && (var || f64::from(f.weight.0) == wt)
        })?;
        if let std::collections::hash_map::Entry::Vacant(e) = self.familias.entry(i) {
            let Source::Binary(b) = &info.source else {
                return None;
            };
            e.insert(Familia::de_bytes(
                nombre,
                info.weight.0,
                it,
                b.as_ref().as_ref(),
            )?);
        }
        let familia = self.familias.get(&i)?;
        let cara = familia.cara_precisa(peso, it)?;
        // Se exige que el borde XML y la instancia coincidan. Si alguien cambia
        // peso, trazo o ejes en otra aplicación, se respeta el SVG de esa edición.
        if f64::from(cara.wt) != wt
            || (2. * size * cara.ajuste_em() - ancho).abs() > 1e-10
            || !s.chars().all(|c| cara.tiene(c as u32))
        {
            return None;
        }
        let p = interpretar_tramo(
            &cara,
            s,
            size,
            tr,
            espacio("word-spacing")?,
            escalar(t, "x")?,
            escalar(t, "y")?,
        )?;
        Some(format!("<path fill=\"{tinta}\" d=\"{p}\"/>"))
    }
}

/// Las operaciones de unión y erosión se hacen en unidades de fuente antes
/// del suavizado. Una máscara aplicada a píxeles ya suavizados oscurece los bordes.
pub(super) fn componer(doc: &Document<'_>, caras: &[FaceInfo]) -> Result<Option<String>, String> {
    let original = doc.input_text();
    if !original.contains("data-recrear-trazo") {
        return Ok(None);
    }
    // El filtro de dos pasadas solo compensa la composición de un trazo y
    // su relleno independientes. El contorno único ya tiene cobertura propia.
    // Cualquier filtro ajeno o modificado sigue la lectura habitual de SVG.
    let mut filtros = doc
        .descendants()
        .filter(|e| e.attribute("id") == Some("recrear-cobertura"));
    let propio = filtros.next().is_some_and(|f| {
        f.has_tag_name("filter")
            && original.get(f.range())
                == Some(recrear_texto::svg_editable::filtro_cobertura().as_str())
    }) && filtros.next().is_none();
    let mut fuentes = Fuentes::default();
    let mut salida = String::new();
    let mut inicio = 0;
    let mut total = 0usize;
    for n in doc
        .descendants()
        .filter(|n| n.has_attribute("data-recrear-trazo"))
    {
        let mut r = n.range();
        if let Some(g) = n.parent_element().filter(|g| g.has_attribute("filter")) {
            if !propio
                || !g.has_tag_name("g")
                || g.attributes().len() != 1
                || g.attribute("filter") != Some("url(#recrear-cobertura)")
                || hijos(g).count() != 1
            {
                continue;
            }
            r = g.range();
        }
        if r.start < inicio {
            continue;
        }
        if let Some(p) = fuentes.componer(n, caras) {
            total += p.len();
            if total > 64 * 1024 * 1024 {
                return Err("Los contornos del texto SVG exceden el límite de memoria.".into());
            }
            salida.push_str(&original[inicio..r.start]);
            salida.push_str(&p);
            inicio = r.end;
        }
    }
    if inicio == 0 {
        return Ok(None);
    }
    salida.push_str(&original[inicio..]);
    Ok(Some(salida))
}
