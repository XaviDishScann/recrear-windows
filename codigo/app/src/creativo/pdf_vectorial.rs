//! Exportación híbrida del lienzo. Trabaja con los mismos trazados que se
//! utilizan en pantalla; no vectoriza una captura ni reinterpreta un PDF fuente.
use super::{
    Capa, Contenido, Escena, Foto,
    efectos::{Efectos, Modo},
    salida::Plano,
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use std::fmt::Write as _;

const MAX_SVG: usize = 128 * 1024 * 1024;

fn capas(obra: &Escena) -> impl Iterator<Item = &Capa> {
    obra.capas
        .iter()
        .filter(|c| c.visible && c.fx.opacidad > 0.0)
}

fn plano_local(c: &Capa) -> bool {
    let fx = Efectos {
        opacidad: c.fx.opacidad,
        modo: c.fx.modo,
        semilla: c.fx.semilla,
        ..Default::default()
    };
    c.geo.perspectiva_x != 0.0
        || c.geo.perspectiva_y != 0.0
        || Efectos {
            sombra: if c.fx.sombra.activa {
                c.fx.sombra.clone()
            } else {
                Default::default()
            },
            ..c.fx.clone()
        } != fx
        || c.pincel.tiene_pasadas()
}

pub(super) fn revisar_fusiones(obra: &Escena) -> Result<(), String> {
    if capas(obra).any(|c| c.fx.modo != Modo::Normal) {
        return Err("Esta composición usa modos de fusión que requieren «PDF · Composición en píxeles (300 ppp)». No se cambió ningún modo automáticamente.".into());
    }
    Ok(())
}

pub(super) fn aviso(obra: &Escena) -> Option<String> {
    if revisar_fusiones(obra).is_err() {
        return None;
    }
    let rasterizadas = capas(obra).filter(|c| plano_local(c)).count();
    let texto = capas(obra).any(|c| matches!(c.arte, Contenido::Texto(_)));
    let mut s = String::new();
    if rasterizadas > 0 {
        let _ = writeln!(
            s,
            "{rasterizadas} capas con perspectiva, retoque o efectos se exportarán como imágenes. Las demás conservarán sus curvas."
        );
    }
    if texto {
        s.push_str("El texto de este lienzo se convierte a contornos para conservar su aspecto. No será seleccionable en el PDF. Guarda el .recrear para editarlo.");
    }
    (!s.is_empty()).then_some(s)
}

fn imagen(datos: &[u8], w: usize, h: usize, xml: &mut String) -> Result<(), String> {
    let png = crate::trabajo::png_rgba(w, h, datos)?;
    // Comprobar el tamaño acumulado antes de reservar el texto base64.
    if png
        .len()
        .saturating_mul(4)
        .div_ceil(3)
        .saturating_add(xml.len())
        > MAX_SVG
    {
        return Err(
            "El PDF híbrido supera el límite de imágenes. Reduce las capas de imagen.".into(),
        );
    }
    write!(xml, r#"<image width="{w}" height="{h}" preserveAspectRatio="none" xlink:href="data:image/png;base64,{}"/>"#, STANDARD.encode(png))
        .map_err(|e| e.to_string())
}

fn capa_rasterizada(c: &Capa, obra: &Escena) -> Result<Plano<'static>, String> {
    let (w, h) = (obra.w, obra.h);
    let src = c.fuente(1.)?;
    let mut rgba = vec![0; w * h * 4];
    c.geo.pintar(&src.rgba, src.w, src.h, &mut rgba, w, h, 1.);
    c.fx.aplicar(&mut rgba, w, h, 1.);
    c.pincel.aplicar(&mut rgba, w, h, &c.geo, 1.);
    let mut fondo = vec![0; rgba.len()];
    // Aplica la misma opacidad y sombra que en la escena, en alfa recto.
    c.fx.componer(&mut fondo, &rgba, w, h, 1.);
    Ok(Plano::recortar("", Foto { w, h, rgba: fondo }, true, 255))
}

pub(super) fn producir(obra: &Escena) -> Result<Vec<u8>, String> {
    revisar_fusiones(obra)?;
    let (w, h) = (obra.w, obra.h);
    let mut xml = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="{w}" height="{h}" viewBox="0 0 {w} {h}">"#
    );
    if !obra.transparente {
        let [r, g, b] = obra.papel;
        let _ = write!(
            xml,
            r##"<rect width="{w}" height="{h}" fill="#{r:02x}{g:02x}{b:02x}"/>"##
        );
    }
    for (i, c) in capas(obra).enumerate() {
        if plano_local(c) {
            let p = capa_rasterizada(c, obra)?;
            let _ = write!(xml, r#"<g transform="translate({} {})">"#, p.x, p.y);
            imagen(&p.rgba, p.w, p.h, &mut xml)?;
            xml.push_str("</g>");
        } else {
            let m = c.geo.matriz_svg().ok_or("Transformación PDF no válida.")?;
            let _ = write!(xml, r#"<g transform="{m}" opacity="{}">"#, c.fx.opacidad);
            let (a, b) = (c.geo.ancho, c.geo.alto);
            let _ = write!(
                xml,
                r#"<defs><clipPath id="limite-{i}"><rect width="{a}" height="{b}"/></clipPath></defs><g clip-path="url(#limite-{i})">"#
            );
            match &c.arte {
                Contenido::Foto(f) => {
                    let _ = write!(
                        xml,
                        r#"<g transform="scale({} {})">"#,
                        a / f.w as f32,
                        b / f.h as f32
                    );
                    imagen(&f.rgba, f.w, f.h, &mut xml)?;
                    xml.push_str("</g>");
                }
                _ => xml.push_str(&c.cuerpo(Some(format!("pdf-v{i}-")))),
            }
            xml.push_str("</g></g>");
        }
        if xml.len() > MAX_SVG {
            return Err("La composición supera el límite del exportador PDF híbrido.".into());
        }
    }
    xml.push_str("</svg>");
    convertir_svg(&xml)
}

fn convertir_svg(xml: &str) -> Result<Vec<u8>, String> {
    use svg2pdf::{ConversionOptions, PageOptions, usvg};
    let opciones = usvg::Options {
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: Box::new(|mime, datos, _| {
                (mime == "image/png").then_some(usvg::ImageKind::PNG(datos))
            }),
            resolve_string: Box::new(|_, _| None),
        },
        ..Default::default()
    };
    let arbol = usvg::Tree::from_str(xml, &opciones)
        .map_err(|e| format!("No se pudo preparar el PDF híbrido: {e}"))?;
    svg2pdf::to_pdf(
        &arbol,
        ConversionOptions::default(),
        PageOptions { dpi: 300. },
    )
    .map_err(|e| format!("No se pudo escribir el PDF híbrido: {e}"))
}

/// Comprobación del recorrido de integración: la escena de prueba contiene
/// al menos una foto y un motivo; dibujar toda la página como imagen falla.
pub(super) fn comprobar_mixto(doc: &lopdf::Document) -> Result<bool, String> {
    use lopdf::content::Content;
    fn operaciones(bytes: &[u8]) -> Result<bool, String> {
        let c = Content::decode(bytes).map_err(|e| e.to_string())?;
        Ok(c.operations
            .iter()
            .any(|o| matches!(o.operator.as_str(), "c" | "v" | "y")))
    }
    let paginas = doc.get_pages();
    let Some(id) = paginas.get(&1) else {
        return Ok(false);
    };
    let mut vector = operaciones(
        &doc.get_page_content_with_limit(*id, MAX_SVG)
            .map_err(|e| e.to_string())?,
    )?;
    let mut foto = false;
    for s in doc.objects.values().filter_map(|o| o.as_stream().ok()) {
        match s.dict.get(b"Subtype").and_then(|o| o.as_name()) {
            Ok(b"Image") => foto = true,
            Ok(b"Form") if !vector => {
                vector = operaciones(&s.get_plain_content().map_err(|e| e.to_string())?)?
            }
            _ => {}
        }
    }
    Ok(paginas.len() == 1 && vector && foto)
}
