//! Fuentes de un SVG al abrirlo y al medir el resultado a escala nativa.
//! El catálogo de fuentes incrustadas vive solo durante la lectura del archivo.
use base64::{Engine, engine::general_purpose::STANDARD};
use recrear_texto::fuentes::Catalogo;
use resvg::usvg::{
    self,
    fontdb::{Database, FaceInfo, Language, Style, Weight},
};
use std::sync::{Arc, OnceLock};

const MAX_CARAS: usize = 128;
const MAX_ARCHIVO: usize = 16 * 1024 * 1024;
const MAX_TOTAL: usize = 64 * 1024 * 1024;

fn sistema() -> Arc<Database> {
    static FUENTES: OnceLock<Arc<Database>> = OnceLock::new();
    FUENTES
        .get_or_init(|| {
            let mut db = Database::new();
            db.load_system_fonts();
            // El catálogo de Estudio distingue variantes ópticas por nombre WWS.
            let mut con_alias = Database::new();
            for mut cara in db.faces().cloned() {
                let wws = db
                    .with_face_data(cara.id, recrear_texto::fuentes::Familia::nombre_wws)
                    .flatten();
                if let Some(nombre) = wws
                    && !cara.families.iter().any(|(n, _)| n == &nombre)
                {
                    cara.families.push((nombre, Language::English_UnitedStates));
                }
                con_alias.push_face_info(cara);
            }
            Arc::new(con_alias)
        })
        .clone()
}

// El alias CSS puede diferir del nombre OpenType. Se conserva también el
// estilo solicitado, incluso con una variable separada para la cursiva.
struct Regla<'a> {
    nombre: &'a str,
    peso: u16,
    cursiva: bool,
    formato: &'a str,
    datos: &'a str,
}

impl<'a> Regla<'a> {
    /// Subconjunto que escribe svg_editable::fuentes_css. Solo datos en línea.
    fn leer(bloque: &'a str) -> Option<Self> {
        let (cabecera, datos) = bloque.split_once("src:")?;
        let propiedad = |nombre: &str| {
            cabecera.split(';').find_map(|par| {
                let (clave, valor) = par.split_once(':')?;
                (clave.trim() == nombre).then(|| valor.trim())
            })
        };
        let nombre = propiedad("font-family")?.trim_matches(['\'', '"']);
        if nombre.is_empty() || nombre.len() > 256 {
            return None;
        }
        let cursiva = propiedad("font-style") == Some("italic");
        let peso = match propiedad("font-weight").unwrap_or("400") {
            "bold" => 700,
            // El valor decimal de wght lo conserva usvg en las variaciones
            // del texto. Aquí solo se selecciona la cara con su alias.
            s if s.contains(' ') => 400,
            s => s.parse::<u16>().unwrap_or(400).clamp(1, 1000),
        };
        let uri = datos
            .trim_start()
            .strip_prefix("url(")?
            .trim_start_matches(['\'', '"']);
        let (formato, cola) = uri.strip_prefix("data:font/")?.split_once(";base64,")?;
        if !matches!(formato, "ttf" | "otf" | "woff" | "woff2") {
            return None;
        }
        let datos = cola.split_once(')')?.0.trim_end_matches(['\'', '"']);
        Some(Self {
            nombre,
            peso,
            cursiva,
            formato,
            datos,
        })
    }

    // WOFF y WOFF2 se descomprimen exclusivamente desde el paquete local,
    // siempre que coincidan byte a byte con la cara del archivo exportado.
    fn del_paquete(&self, datos: &[u8]) -> Option<(Vec<u8>, bool)> {
        static PAQUETE: OnceLock<Catalogo> = OnceLock::new();
        let cat = PAQUETE.get_or_init(|| Catalogo::cargar(&crate::trabajo::carpetas_texto().0));
        let familia = cat.familia(self.nombre)?;
        let (peso, it, partes) = familia.archivos_cara(self.peso, self.cursiva)?;
        if peso != self.peso || it != self.cursiva {
            return None;
        }
        let (local, rango) = partes.into_iter().find(|(b, _)| b == datos)?;
        let tam = u32::from_be_bytes(local.get(16..20)?.try_into().ok()?) as usize;
        if tam > MAX_ARCHIVO {
            return None;
        }
        let bytes = match local.get(..4)? {
            b"wOF2" => wuff::decompress_woff2(&local).ok(),
            b"wOFF" => wuff::decompress_woff1(&local).ok(),
            _ => None,
        }?;
        Some((bytes, rango == recrear_texto::fuentes::LATIN_EXT))
    }

    fn cara(&self, restante: &mut usize) -> Result<Option<(FaceInfo, bool)>, String> {
        if self.datos.len() > (*restante).min(MAX_ARCHIVO).div_ceil(3) * 4 {
            return Err("Una fuente incrustada supera el límite de lectura del SVG.".into());
        }
        let bytes = STANDARD
            .decode(self.datos)
            .map_err(|_| "Fuente SVG en base64 no válida.")?;
        let (datos, extension) = if matches!(self.formato, "woff" | "woff2") {
            let Some(d) = self.del_paquete(&bytes) else {
                return Ok(None);
            };
            d
        } else {
            (bytes, false)
        };
        if datos.len() > MAX_ARCHIVO || datos.len() > *restante {
            return Err("Las fuentes del SVG exceden el límite de memoria.".into());
        }
        *restante -= datos.len();
        // Solo una fuente SFNT autónoma. Evita interpretar como colección
        // un encabezado TTC suministrado por el documento.
        if !matches!(datos.get(..4), Some(b"\0\x01\0\0" | b"OTTO" | b"true")) {
            return Err("Formato de fuente incrustada no admitido en SVG.".into());
        }
        let mut temporal = Database::new();
        temporal.load_font_data(datos);
        let mut cara = temporal
            .faces()
            .next()
            .cloned()
            .ok_or("Fuente SVG dañada o sin nombre.")?;
        cara.families = vec![(self.nombre.to_owned(), Language::English_UnitedStates)];
        cara.weight = Weight(self.peso);
        cara.style = if self.cursiva {
            Style::Italic
        } else {
            Style::Normal
        };
        Ok(Some((cara, extension)))
    }
}

fn incrustadas(
    doc: &usvg::roxmltree::Document<'_>,
    nativo: bool,
) -> Result<(Vec<FaceInfo>, Option<String>), String> {
    let mut caras = Vec::new();
    let mut restante = MAX_TOTAL;
    let mut reglas = 0;
    for estilo in doc.descendants().filter(|n| n.has_tag_name("style")) {
        let Some(css) = estilo.text() else { continue };
        for cuerpo in css.split("@font-face").skip(1) {
            let Some(bloque) = cuerpo
                .trim_start()
                .strip_prefix('{')
                .and_then(|s| s.split_once('}').map(|p| p.0))
            else {
                continue;
            };
            if let Some(regla) = Regla::leer(bloque) {
                reglas += 1;
                if reglas > MAX_CARAS {
                    return Err("Demasiadas fuentes incrustadas en el SVG.".into());
                }
                if let Some((mut cara, extension)) = regla.cara(&mut restante)? {
                    if extension {
                        cara.families.push((
                            format!("RecrearExt{}", caras.len()),
                            Language::English_UnitedStates,
                        ));
                    }
                    caras.push(cara);
                }
            }
        }
    }
    let separado = if nativo && let Some(live) = crate::trazo_svg::componer(doc, &caras)? {
        let d = usvg::roxmltree::Document::parse(&live).map_err(|e| e.to_string())?;
        Some(separar_extensiones(&d, &caras)?.unwrap_or(live))
    } else {
        separar_extensiones(doc, &caras)?
    };
    Ok((caras, separado))
}

// usvg no aplica unicode-range y solo intercambia un glifo ausente si el
// segundo archivo produce tantos glifos como el primero. Distribuir las
// tiradas de texto simple entre los dos archivos antes de componer evita
// perder caracteres que se descomponen en una base y una marca.
fn separar_extensiones(
    doc: &usvg::roxmltree::Document<'_>,
    caras: &[FaceInfo],
) -> Result<Option<String>, String> {
    use recrear_texto::fuentes::{LATIN, LATIN_EXT, rangos};
    if !caras.iter().any(|f| f.families.len() > 1) {
        return Ok(None);
    }
    let latin = rangos(LATIN);
    let ext = rangos(LATIN_EXT);
    let cubre = |r: &[(u32, u32)], c: char| r.iter().any(|&(a, b)| (a..=b).contains(&(c as u32)));
    let extendido = |c: char| c as u32 > 255 && cubre(&ext, c) && !cubre(&latin, c);
    let original = doc.input_text();
    let mut salida = String::new();
    let mut inicio = 0;
    let mut tramos = 0;
    for t in doc.descendants().filter(|n| n.has_tag_name("text")) {
        let Some(hijo) = t
            .first_child()
            .filter(|n| n.is_text() && n.next_sibling().is_none())
        else {
            continue;
        };
        let texto = hijo.text().unwrap_or("");
        if !texto.chars().any(extendido) {
            continue;
        }
        let nombre = t
            .attribute("font-family")
            .unwrap_or("")
            .trim_matches(['\'', '"']);
        let peso = t
            .attribute("font-weight")
            .and_then(|p| p.parse().ok())
            .unwrap_or(400);
        let it = t.attribute("font-style") == Some("italic");
        let Some(cara) = caras.iter().find(|f| {
            f.families.len() > 1
                && f.families[0].0 == nombre
                && f.weight.0 == peso
                && (f.style == Style::Italic) == it
        }) else {
            continue;
        };
        let rango = hijo.range();
        // Evitar CDATA, expansión de entidades y posiciones de texto no literales.
        if rango.start < inicio || original.get(rango.clone()) != Some(texto) {
            continue;
        }
        salida.push_str(&original[inicio..rango.start]);
        inicio = rango.end;
        let mut adicional = false;
        for c in texto.chars() {
            let otro = extendido(c);
            if otro != adicional {
                if otro {
                    tramos += 1;
                    if tramos > 100_000 {
                        return Err("Demasiados cambios de alfabeto en el SVG.".into());
                    }
                    salida.push_str("<tspan font-family=\"");
                    salida.push_str(&cara.families[1].0);
                    salida.push_str("\">");
                } else {
                    salida.push_str("</tspan>")
                }
                adicional = otro;
            }
            salida.push(c);
        }
        if adicional {
            salida.push_str("</tspan>");
        }
    }
    if inicio == 0 {
        return Ok(None);
    }
    salida.push_str(&original[inicio..]);
    Ok(Some(salida))
}
pub(crate) fn analizar(datos: &[u8]) -> Result<usvg::Tree, String> {
    leer(datos, true)
}

pub(crate) fn leer(datos: &[u8], nativo: bool) -> Result<usvg::Tree, String> {
    let opt = usvg::Options::default();
    let xml = std::str::from_utf8(datos)
        .ok()
        .filter(|s| s.contains("@font-face"));
    let doc = xml
        .map(|s| {
            usvg::roxmltree::Document::parse_with_options(
                s,
                usvg::roxmltree::ParsingOptions {
                    nodes_limit: 2_000_000,
                    ..Default::default()
                },
            )
        })
        .transpose()
        .map_err(|e| e.to_string())?;
    let (caras, separado) = match &doc {
        Some(d) => incrustadas(d, nativo)?,
        None => (Vec::new(), None),
    };
    let resolver = usvg::FontdbResolver::new(move || {
        // Los SVG sin texto no activan el cargador. Las caras del documento
        // preceden a cualquier homónima instalada y nunca pasan a la caché.
        let base = sistema();
        if caras.is_empty() {
            return base;
        }
        let mut db = Database::new();
        for cara in caras.into_iter().chain(base.faces().cloned()) {
            db.push_face_info(cara);
        }
        Arc::new(db)
    });
    let res = usvg::Resolvers {
        font: &resolver,
        ..Default::default()
    };
    if let Some(s) = separado {
        return usvg::Tree::from_str(&s, &opt, &res).map_err(|e| e.to_string());
    }
    match doc.as_ref() {
        Some(d) => usvg::Tree::from_xmltree(d, &opt, &res),
        None => usvg::Tree::from_data(datos, &opt, &res),
    }
    .map_err(|e| e.to_string())
}
