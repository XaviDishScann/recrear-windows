//! Controles de integración de la capa paramétrica en el ejecutable.
use super::{Contenido, Taller, escena};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

impl Taller {
    pub(crate) fn comprobar_foto_unica(&self) -> Result<(), String> {
        let capas = &self.obra.capas;
        if capas.len() != 1 || !capas[0].visible || !matches!(&capas[0].arte, Contenido::Foto(_)) {
            return Err("Se esperaba una única imagen visible de referencia.".into());
        }
        Ok(())
    }

    pub(crate) fn comprobar_curva(&self) -> Result<Value, String> {
        let capas = &self.obra.capas;
        if capas.len() != 2
            || capas[0].visible
            || !matches!(&capas[0].arte, Contenido::Foto(_))
            || self.indice != 1
            || !capas[1].visible
        {
            return Err("Falta la curva activa o la referencia oculta.".into());
        }
        let Contenido::Curva(c) = &capas[1].arte else {
            return Err("La capa seleccionada no es una curva paramétrica.".into());
        };
        self.obra.validar()?;
        Ok(json!({"ecuacion": c.ecuacion(), "parametros": c}))
    }

    pub(crate) fn exportar_curva_verificada(
        &self,
        dir: &Path,
        rgba: &[u8],
    ) -> Result<Value, String> {
        let guardar = |ext: &str| -> Result<Vec<u8>, String> {
            let archivo = dir.join(format!("Curva.{ext}"));
            let datos = self.producir(ext)?;
            escena::escribir(&archivo, &datos)?;
            let lectura = fs::read(archivo).map_err(|e| e.to_string())?;
            if lectura != datos {
                return Err(format!("El archivo {ext} cambió al leerlo."));
            }
            Ok(lectura)
        };
        let png = guardar("png")?;
        let im = image::load_from_memory_with_format(&png, image::ImageFormat::Png)
            .map_err(|e| e.to_string())?
            .into_rgba8();
        if im.dimensions() != (self.obra.w as u32, self.obra.h as u32)
            || im.as_raw().as_slice() != rgba
        {
            return Err("El PNG exportado difiere de la composición.".into());
        }
        let svg = guardar("svg")?;
        let xml = std::str::from_utf8(&svg).map_err(|e| e.to_string())?;
        let dom = roxmltree::Document::parse(xml).map_err(|e| e.to_string())?;
        if !dom.root_element().has_tag_name("svg")
            || !dom.descendants().any(|n| {
                n.has_tag_name("path") && n.attribute("d").is_some_and(|d| !d.trim().is_empty())
            })
            || dom.descendants().any(|n| n.has_tag_name("image"))
        {
            return Err("El SVG debe contener un trazado y ninguna imagen incrustada.".into());
        }
        Ok(json!({
            "png": {"bytes": png.len(), "sha256": format!("{:x}", Sha256::digest(&png))},
            "svg": {"bytes": svg.len(), "sha256": format!("{:x}", Sha256::digest(&svg))}
        }))
    }
}
