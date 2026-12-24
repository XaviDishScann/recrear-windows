//! Original inmutable. La edición se hace sobre los objetos del archivo, no sobre
//! la imagen de referencia. El índice solo tiene sentido con este original y página.
use crate::formatos::Tipo;
use sha2::{Digest, Sha256};
use std::{io::Write, path::Path, sync::Arc};
mod pdf;
mod svg;

#[derive(Clone)]
pub struct Fuente {
    pub tipo: Tipo,
    pub pagina: usize,
    bytes: Arc<[u8]>,
}
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Cambio {
    pub texto: Option<String>,
    pub dx: f64,
    pub dy: f64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Objeto {
    pub clase: String,
    pub id: String,
    pub texto: Option<String>,
    pub referencia: Option<String>,
    pub fuente: Option<String>,
}
pub type Cambios = std::collections::BTreeMap<usize, Cambio>;
/// Solo las instancias SVG que comparten un destino explícito. No deducir
/// enlaces a partir de una similitud visual. Cada copia puede modificarse aparte.
pub fn vinculados(objetos: &[Objeto], i: usize) -> Vec<usize> {
    let Some(o) = objetos.get(i) else {
        return vec![];
    };
    if o.clase != "use" || o.referencia.as_deref().is_none_or(str::is_empty) {
        return vec![i];
    }
    objetos
        .iter()
        .enumerate()
        .filter_map(|(k, p)| (p.clase == "use" && o.referencia == p.referencia).then_some(k))
        .collect()
}
pub fn huella(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

impl Fuente {
    pub fn de(nombre: &str, b: &[u8], pagina: usize) -> Option<Self> {
        if b.len() > 128 * 1024 * 1024 && crate::bloques::detectar(b).is_none() {
            return None;
        }
        let tipo = crate::formatos::tipo(nombre, b)?;
        if !matches!(tipo, Tipo::Svg | Tipo::Pdf) {
            return None;
        }
        let bytes = if tipo == Tipo::Svg && b.starts_with(&[31, 139]) {
            recrear_nucleo::formatos::svgz(b)?.into_bytes().into()
        } else {
            Arc::from(b)
        };
        Some(Self {
            tipo,
            pagina,
            bytes,
        })
    }
    pub fn original(&self) -> &[u8] {
        &self.bytes
    }
    pub fn extension(&self) -> &'static str {
        if self.tipo == Tipo::Pdf { "pdf" } else { "svg" }
    }
    fn procesar(&self, cambios: &Cambios) -> Result<(Vec<Objeto>, Vec<u8>), String> {
        if cambios.values().any(|c| {
            !c.dx.is_finite()
                || !c.dy.is_finite()
                || c.dx.abs() > 1e6
                || c.dy.abs() > 1e6
                || c.texto
                    .as_ref()
                    .is_some_and(|s| s.len() > 65536 || s.chars().any(char::is_control))
        }) {
            return Err("Valor no válido. Usa una sola línea y desplazamientos finitos.".into());
        }
        let (objetos, datos) = match self.tipo {
            Tipo::Svg => svg::procesar(&self.bytes, cambios)?,
            Tipo::Pdf => pdf::procesar(&self.bytes, self.pagina, cambios)?,
            _ => return Err("Formato sin escena nativa.".into()),
        };
        if cambios.keys().any(|&i| i >= objetos.len()) {
            return Err("El objeto no pertenece a este original.".into());
        }
        Ok((objetos, datos))
    }
    pub fn objetos(&self) -> Result<Vec<Objeto>, String> {
        Ok(self.procesar(&Cambios::new())?.0)
    }
    pub fn aplicar(&self, cambios: &Cambios) -> Result<Vec<u8>, String> {
        if cambios.is_empty() {
            return Ok(self.bytes.to_vec());
        }
        Ok(self.procesar(cambios)?.1)
    }
}

/// Nunca sustituir un archivo existente, tampoco a través de un enlace.
pub fn guardar_copia(ruta: &Path, datos: &[u8]) -> Result<(), String> {
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(ruta)
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::AlreadyExists {
                "Elige un nombre nuevo. El archivo existente queda intacto.".into()
            } else {
                e.to_string()
            }
        })?;
    f.write_all(datos)
        .and_then(|_| f.sync_all())
        .map_err(|e| format!("La copia quedó incompleta: {e}"))
}
