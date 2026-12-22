use super::{Cambios, Objeto};
use lopdf::{Dictionary, Document, Object, Stream, content::Content};
const MAX: usize = 32 * 1024 * 1024;
fn fallo(e: lopdf::Error) -> String {
    format!("No se pudo editar la página PDF ({e}).")
}

pub(super) fn procesar(
    b: &[u8],
    pagina: usize,
    cambios: &Cambios,
) -> Result<(Vec<Objeto>, Vec<u8>), String> {
    let mut doc = Document::load_mem(b).map_err(fallo)?;
    if doc.was_encrypted()
        || doc.is_encrypted()
        || doc.objects.values().any(|o| {
            o.as_dict().is_ok_and(|d| {
                d.has(b"ByteRange") || matches!(d.get(b"FT").and_then(Object::as_name), Ok(b"Sig"))
            })
        })
    {
        return Err(
            "El PDF está firmado, tiene campos de firma o está cifrado. Solo vista previa.".into(),
        );
    }
    let pages = doc.get_pages();
    let id = *pages
        .get(&(pagina as u32 + 1))
        .ok_or("No se encontró la página PDF.")?;
    let raw = doc.get_page_content_with_limit(id, MAX).map_err(fallo)?;
    let mut content = Content::decode_strict(&raw).map_err(fallo)?;
    let fuentes = doc.get_page_fonts(id).map_err(fallo)?;
    let mut objetos = vec![];
    let mut estado = (Vec::new(), 0i64);
    let mut pila = vec![];
    let mut activos = false;
    let mut codigos = std::collections::HashMap::new();
    // Solo texto del flujo de esta página. F1 y F2 pueden compartir BaseFont
    // y sin embargo ser subconjuntos o tener codificaciones distintas.
    let mut repertorio =
        std::collections::HashMap::<Vec<u8>, std::collections::HashSet<char>>::new();
    let mut necesarios = Vec::new();
    for (indice, op) in content.operations.iter_mut().enumerate() {
        match op.operator.as_str() {
            "q" => pila.push(estado.clone()),
            "Q" => estado = pila.pop().ok_or("Estado de dibujo PDF incompleto.")?,
            "BT" => activos = true,
            "ET" => activos = false,
            "Tr" => {
                estado.1 = op
                    .operands
                    .first()
                    .and_then(|v| v.as_i64().ok())
                    .unwrap_or(-1)
            }
            "Tf" => {
                estado.0 = op
                    .operands
                    .first()
                    .and_then(|v| v.as_name().ok())
                    .unwrap_or_default()
                    .to_vec()
            }
            "BI" => return Err(
                "La página contiene imágenes PDF en línea no compatibles con la edición directa."
                    .into(),
            ),
            "Tj" | "TJ" if activos && (0..=2).contains(&estado.1) => {
                let Some(font) = fuentes.get(&estado.0) else {
                    continue;
                };
                let Ok(tipo) = font.get(b"Subtype").and_then(Object::as_name) else {
                    continue;
                };
                if !matches!(tipo, b"Type1" | b"TrueType" | b"Type0") {
                    continue;
                }
                let Ok(nombre) = font.get(b"BaseFont").and_then(Object::as_name) else {
                    continue;
                };
                let nombre = String::from_utf8_lossy(nombre).into_owned();
                let enc = codigos.entry(estado.0.clone()).or_insert_with(|| {
                    font.get_font_encoding_with_limit(&doc, 4 * 1024 * 1024)
                        .ok()
                });
                let Some(enc) = enc.as_ref() else { continue };
                let Some(operand) = op.operands.first_mut() else {
                    continue;
                };
                let spans = match operand {
                    Object::Array(items) => items.as_mut_slice(),
                    v => std::slice::from_mut(v),
                };
                for (j, obj) in spans.iter_mut().enumerate() {
                    let Ok(bytes) = obj.as_str_mut() else {
                        continue;
                    };
                    let Ok(s) = Document::decode_text(enc, bytes) else {
                        continue;
                    };
                    if s.is_empty()
                        || s.contains('\u{fffd}')
                        || s.chars().any(char::is_control)
                        || Document::encode_text(enc, &s) != *bytes
                    {
                        continue;
                    }
                    let i = objetos.len();
                    if !cambios.is_empty() {
                        repertorio
                            .entry(estado.0.clone())
                            .or_default()
                            .extend(s.chars());
                    }
                    objetos.push(Objeto {
                        clase: op.operator.clone(),
                        id: format!("p{}-op{}-{}", pagina + 1, indice + 1, j + 1),
                        texto: Some(s.clone()),
                        fuente: Some(nombre.clone()),
                        referencia: None,
                    });
                    let Some(c) = cambios.get(&i) else { continue };
                    if c.dx != 0. || c.dy != 0. {
                        return Err(
                            "Este objeto PDF permite sustituir texto en su posición original."
                                .into(),
                        );
                    }
                    if let Some(nuevo) = &c.texto {
                        if nuevo == &s {
                            continue;
                        }
                        // En un subconjunto la codificación puede nombrar glifos que faltan.
                        // Esperar al final de la página. También puede haber
                        // evidencia después del tramo que se está editando.
                        let parcial = nombre.as_bytes().get(6) == Some(&b'+')
                            || tipo == b"Type0"
                            || font.has(b"FontDescriptor");
                        if parcial {
                            necesarios.push((estado.0.clone(), nombre.clone(), nuevo.as_str()));
                        }
                        let cod = Document::encode_text(enc, nuevo);
                        if Document::decode_text(enc, &cod).map_err(fallo)? != *nuevo {
                            return Err(
                                "La fuente no permite representar el texto completo.".into()
                            );
                        }
                        *bytes = cod;
                    }
                }
            }
            _ => {}
        }
    }
    if cambios.is_empty() {
        return Ok((objetos, vec![]));
    }
    for (recurso, nombre, nuevo) in necesarios {
        if !repertorio
            .get(&recurso)
            .is_some_and(|letras| nuevo.chars().all(|c| letras.contains(&c)))
        {
            return Err(format!(
                "«{nombre}» puede ser parcial. Falta al menos un carácter en el texto visible de esta página con ese recurso tipográfico."
            ));
        }
    }
    let nuevo = content.encode().map_err(fallo)?;
    let comprobado = Content::decode_strict(&nuevo).map_err(fallo)?;
    if comprobado.operations.len() != content.operations.len()
        || !comprobado
            .operations
            .iter()
            .zip(&content.operations)
            .all(|(a, b)| a.operator == b.operator && a.operands == b.operands)
    {
        return Err("La escritura alteraría otras instrucciones de la página.".into());
    }
    // Crear un flujo exclusivo incluso cuando dos páginas comparten Contents.
    let mut flujo = Stream::new(Dictionary::new(), nuevo.clone());
    flujo.compress().map_err(fallo)?;
    let nuevo_id = doc.add_object(flujo);
    doc.get_object_mut(id)
        .and_then(Object::as_dict_mut)
        .map_err(fallo)?
        .set("Contents", nuevo_id);
    let mut info = doc
        .trailer
        .get_deref(b"Info", &doc)
        .and_then(Object::as_dict)
        .cloned()
        .unwrap_or_default();
    info.set(
        "Producer",
        Object::string_literal("Recrear - copia editada"),
    );
    let meta = doc.add_object(info);
    doc.trailer.set("Info", meta);
    doc.prune_objects();
    let mut salida = Vec::new();
    doc.save_to(&mut salida).map_err(|e| e.to_string())?;
    let check = Document::load_mem(&salida).map_err(fallo)?;
    let mut nuevo = nuevo;
    nuevo.push(10);
    if check.get_pages() != pages
        || check.get_page_content_with_limit(id, MAX).map_err(fallo)? != nuevo
    {
        return Err("No se pudo comprobar la página modificada.".into());
    }
    Ok((objetos, salida))
}
