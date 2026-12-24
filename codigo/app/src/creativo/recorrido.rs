//! Instrumentación del ejecutable para comprobar el modelo de edición, sin diálogos.
use super::{Contenido, Taller};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::Path;

impl Taller {
    pub(crate) fn recorrido_listo(&self) -> bool {
        self.vista.is_some()
            && self.dibujada == self.revision
            && self.proceso.is_none()
            && self.ajuste.is_none()
    }

    pub(crate) fn recorrido_grosor(&mut self) -> Result<(), String> {
        let anterior = self.obra.clone();
        let i = self.indice;
        let Some(c) = self.obra.capas.get_mut(i) else {
            return Err("Falta la capa de texto".into());
        };
        let Contenido::Texto(t) = &mut c.arte else {
            return Err("El atajo T no añadió texto".into());
        };
        t.cambiar_grosor(405.)?;
        if t.svg().is_empty() {
            return Err("No se creó el contorno del texto".into());
        }
        self.registrar(anterior, i, false);
        Ok(())
    }

    pub(crate) fn recorrido_vista(&mut self) {
        self.zoom = 1.12;
        self.divisor = 0.36;
        self.pan = egui::vec2(3., -2.);
        self.seleccionar(1);
    }

    pub(crate) fn recorrido_resumen(&self) -> Result<Value, String> {
        let mut grosor = None;
        let mut pinceladas = 0;
        let mut nodos = 0;
        let mut motivos = 0;
        for c in &self.obra.capas {
            match &c.arte {
                Contenido::Texto(t) => {
                    let datos = serde_json::to_value(t).map_err(|e| e.to_string())?;
                    grosor = datos["grosor"].as_f64();
                }
                Contenido::Foto(_) => {
                    let datos = serde_json::to_value(&c.pincel).map_err(|e| e.to_string())?;
                    pinceladas += datos["pasadas"].as_array().map_or(0, Vec::len);
                }
                Contenido::Adorno(_) => motivos += 1,
                Contenido::Pluma(t) => nodos += t.nodos.len(),
                _ => (),
            }
        }
        Ok(
            json!({"ancho":self.obra.w,"alto":self.obra.h,"capas":self.obra.capas.len(),
            "grosor":grosor,"motivos":motivos,"nodos":nodos,"pinceladas":pinceladas,
            "deshacer":self.atras.len(),"rehacer":self.adelante.len(),"seleccion":self.indice,
            "comparar":self.comparar,"divisor":self.divisor,"zoom":self.zoom,"pan":[self.pan.x,self.pan.y]}),
        )
    }

    pub(crate) fn recorrido_huella(&self) -> Result<String, String> {
        Ok(format!("{:x}", Sha256::digest(self.estado()?)))
    }

    pub(crate) fn recorrido_pixeles(&self) -> Result<Vec<u8>, String> {
        Ok(self.obra.render(1.)?.rgba)
    }

    pub(crate) fn recorrido_exportar(
        &self,
        dir: &Path,
        rgba: &[u8],
        completo: bool,
    ) -> Result<Value, String> {
        let (w, h) = (self.obra.w, self.obra.h);
        let mut archivos = serde_json::Map::new();
        for ext in ["png", "pdf", "svg", "psd"] {
            if !completo && ext != "png" {
                continue;
            }
            let bytes = self.producir(ext)?;
            let ruta = dir.join(format!("Composicion.{ext}"));
            super::escena::escribir(&ruta, &bytes)?;
            let lectura = std::fs::read(ruta).map_err(|e| e.to_string())?;
            if lectura != bytes {
                return Err(format!("Lectura distinta de {ext}"));
            }
            let correcta = match ext {
                "png" => {
                    let im = image::load_from_memory(&lectura)
                        .map_err(|e| e.to_string())?
                        .into_rgba8();
                    im.dimensions() == (w as u32, h as u32) && im.as_raw().as_slice() == rgba
                }
                "svg" => {
                    let xml = std::str::from_utf8(&lectura).map_err(|e| e.to_string())?;
                    let doc = roxmltree::Document::parse(xml).map_err(|e| e.to_string())?;
                    doc.root_element().tag_name().name() == "svg"
                        && doc
                            .descendants()
                            .filter(|n| n.attribute("id").is_some_and(|id| id.starts_with("capa-")))
                            .count()
                            >= 3
                }
                "pdf" => {
                    let doc = lopdf::Document::load_mem(&lectura).map_err(|e| e.to_string())?;
                    let im = doc
                        .objects
                        .values()
                        .filter_map(|o| o.as_stream().ok())
                        .find(|s| {
                            s.dict.get(b"ColorSpace").and_then(|v| v.as_name()).ok()
                                == Some(b"DeviceRGB".as_slice())
                        })
                        .ok_or("Falta la imagen RGB del PDF")?;
                    let rgb = im.get_plain_content().map_err(|e| e.to_string())?;
                    doc.get_pages().len() == 1
                        && rgb.len() == w * h * 3
                        && rgb
                            .chunks_exact(3)
                            .zip(rgba.chunks_exact(4))
                            .all(|(a, b)| a == &b[..3])
                }
                "psd" => {
                    let capas = crate::psd_capas::leer_propio(&lectura, w, h)?
                        .ok_or("El PSD no contiene capas")?;
                    capas.len() >= self.obra.capas.len()
                        && self
                            .obra
                            .capas
                            .iter()
                            .all(|c| capas.iter().any(|p| p.nombre == c.nombre))
                }
                _ => false,
            };
            if !correcta {
                return Err(format!("No se verificó la salida {ext}"));
            }
            archivos.insert(
                ext.into(),
                json!({"bytes":bytes.len(),"sha256":format!("{:x}",Sha256::digest(&lectura))}),
            );
        }
        Ok(archivos.into())
    }
}
