use super::{Cambios, Objeto};
use roxmltree::{Document, Node};
use std::ops::Range;

fn dibujo(n: Node) -> bool {
    matches!(
        n.tag_name().name(),
        "g" | "use"
            | "text"
            | "tspan"
            | "image"
            | "rect"
            | "path"
            | "circle"
            | "ellipse"
            | "line"
            | "polygon"
            | "polyline"
    ) && !n.ancestors().any(|a| {
        matches!(
            a.tag_name().name(),
            "defs"
                | "clipPath"
                | "mask"
                | "pattern"
                | "marker"
                | "symbol"
                | "foreignObject"
                | "metadata"
        )
    })
}

pub(super) fn procesar(b: &[u8], cambios: &Cambios) -> Result<(Vec<Objeto>, Vec<u8>), String> {
    if let Some(b) = crate::bloques::detectar(b) {
        return b.editar(cambios);
    }
    let xml = std::str::from_utf8(b).map_err(|_| "Se requiere SVG en UTF-8.")?;
    let doc = Document::parse(xml).map_err(|_| "XML no compatible con edición nativa.")?;
    if doc.root_element().tag_name().name() != "svg" {
        return Err("Se esperaba SVG.".into());
    }
    let mut objetos = vec![];
    let mut ediciones: Vec<(Range<usize>, String)> = vec![];
    for n in doc.descendants().filter(|n| n.is_element()) {
        let clase = n.tag_name().name();
        if matches!(clase, "script" | "foreignObject")
            || n.attributes()
                .any(|a| a.name().to_ascii_lowercase().starts_with("on"))
        {
            return Err("Contenido activo. Usa la vista rasterizada.".into());
        }
        if !dibujo(n) {
            continue;
        }
        let texto = n.first_child().filter(|c| {
            matches!(clase, "text" | "tspan") && c.is_text() && c.next_sibling().is_none()
        });
        let valor = texto.and_then(|c| c.text()).map(str::to_owned);
        let i = objetos.len();
        let referencia = n
            .attribute("href")
            .or_else(|| n.attribute(("http://www.w3.org/1999/xlink", "href")))
            .and_then(|a| a.strip_prefix('#'))
            .map(str::to_owned);
        let fuente = n
            .ancestors()
            .find_map(|a| a.attribute("font-family"))
            .map(str::to_owned);
        objetos.push(Objeto {
            clase: clase.to_string(),
            id: n
                .attribute("id")
                .map(str::to_owned)
                .unwrap_or_else(|| format!("@{}", i + 1)),
            texto: valor,
            referencia,
            fuente,
        });
        let Some(c) = cambios.get(&i) else { continue };
        if let Some(s) = &c.texto {
            let t = texto.ok_or("Selecciona un texto simple o su tramo tspan.")?;
            if Some(s.as_str()) != t.text() {
                ediciones.push((
                    t.range(),
                    s.replace('&', "&amp;")
                        .replace('<', "&lt;")
                        .replace('>', "&gt;"),
                ));
            }
        }
        if c.dx != 0. || c.dy != 0. {
            if clase == "tspan"
                || n.attribute("style")
                    .is_some_and(|s| s.to_ascii_lowercase().contains("transform"))
            {
                return Err(
                    "Mueve el texto completo o el grupo que controla la transformación.".into(),
                );
            }
            let mov = format!("translate({} {})", c.dx, c.dy);
            if let Some(a) = n.attribute_node("transform") {
                let k = a.range_value().start;
                ediciones.push((k..k, format!("{mov} ")));
            } else {
                let inicio = n.range().start + 1;
                let k = inicio
                    + xml[inicio..]
                        .find(|c: char| c.is_ascii_whitespace() || c == '>' || c == '/')
                        .ok_or("Etiqueta incompleta.")?;
                ediciones.push((k..k, format!(" transform=\"{mov}\"")));
            }
        }
    }
    if cambios.is_empty() {
        return Ok((objetos, vec![]));
    }
    // Sustituir únicamente los intervalos modificados. Conservar orden, espacios,
    // definiciones, referencias, CSS, recortes y precisión decimal del resto.
    ediciones.sort_unstable_by_key(|(r, _)| r.start);
    let mut salida = String::with_capacity(xml.len());
    let mut cursor = 0;
    for (r, valor) in ediciones {
        salida.push_str(xml.get(cursor..r.start).ok_or("Ediciones solapadas.")?);
        salida.push_str(&valor);
        cursor = r.end;
    }
    salida.push_str(&xml[cursor..]);
    Document::parse(&salida).map_err(|_| "El resultado SVG no es válido.")?;
    Ok((objetos, salida.into_bytes()))
}
