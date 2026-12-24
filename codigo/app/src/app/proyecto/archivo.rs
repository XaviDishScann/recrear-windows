//! Contenedor versionado de bloques. No extrae nombres de archivo del proyecto.
//! El temporal se crea en el mismo volumen y se verifica antes del reemplazo.
use flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder};
use serde::{Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{File, OpenOptions},
    io::{BufReader, BufWriter, Read, Write},
    path::{Path, PathBuf},
};
const FIRMA: &[u8; 9] = b"RECREAR\x1a\x01";
const MAX: usize = 2 * 1024 * 1024 * 1024;
pub(super) fn fecha() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
}
fn fallo(e: std::io::Error) -> String {
    if matches!(
        e.kind(),
        std::io::ErrorKind::UnexpectedEof
            | std::io::ErrorKind::InvalidInput
            | std::io::ErrorKind::InvalidData
    ) || e.to_string().contains("deflate")
    {
        return "El archivo de proyecto está truncado o dañado.".into();
    }
    format!("No se pudo leer o escribir el proyecto. {e}")
}
struct Temporal(PathBuf);
impl Drop for Temporal {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
pub(super) struct Escritor {
    z: ZlibEncoder<BufWriter<File>>,
    suma: Sha256,
    total: usize,
}
impl Escritor {
    pub fn poner(&mut self, id: u8, b: &[u8]) -> Result<(), String> {
        if b.len() > MAX - self.total {
            return Err("El proyecto supera los 2 GiB descomprimidos.".into());
        }
        self.total += b.len();
        for parte in [&[id][..], &(b.len() as u64).to_le_bytes()[..], b] {
            self.z.write_all(parte).map_err(fallo)?;
            self.suma.update(parte);
        }
        Ok(())
    }
    pub fn json(&mut self, id: u8, t: &impl Serialize) -> Result<(), String> {
        self.poner(
            id,
            &serde_json::to_vec(t).map_err(|e| format!("Error al guardar el bloque {id}. {e}"))?,
        )
    }
}
pub(super) fn guardar(
    p: &Path,
    f: impl FnOnce(&mut Escritor) -> Result<(), String>,
) -> Result<(), String> {
    let nombre = p.with_file_name(format!(".recrear-{}-{}.tmp", std::process::id(), fecha()));
    let mut archivo = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&nombre)
        .map_err(fallo)?;
    let temporal = Temporal(nombre);
    archivo.write_all(FIRMA).map_err(fallo)?;
    let mut e = Escritor {
        z: ZlibEncoder::new(BufWriter::new(archivo), Compression::fast()),
        suma: Sha256::new(),
        total: 0,
    };
    f(&mut e)?;
    e.z.write_all(&[0]).map_err(fallo)?;
    e.z.write_all(&e.suma.finalize()).map_err(fallo)?;
    let mut a = e.z.finish().map_err(fallo)?;
    a.flush().map_err(fallo)?;
    a.get_ref().sync_all().map_err(fallo)?;
    drop(a);
    leer(&temporal.0, false)?;
    std::fs::rename(&temporal.0, p).map_err(|e| format!("No se pudo sustituir el archivo. {e}"))
}
#[derive(Default)]
pub(super) struct Lector {
    datos: BTreeMap<u8, Vec<u8>>,
}
impl Lector {
    pub fn tiene(&self, id: u8) -> bool {
        self.datos.contains_key(&id)
    }
    pub fn sacar(&mut self, id: u8) -> Result<Vec<u8>, String> {
        self.datos
            .remove(&id)
            .ok_or_else(|| format!("Falta el bloque {id} del proyecto."))
    }
    pub fn json<T: DeserializeOwned>(&mut self, id: u8) -> Result<T, String> {
        serde_json::from_slice(&self.sacar(id)?).map_err(|e| format!("Bloque {id} incorrecto. {e}"))
    }
    pub fn terminar(&self) -> Result<(), String> {
        if self.datos.is_empty() {
            Ok(())
        } else {
            Err("Hay secciones de proyecto incompatibles.".into())
        }
    }
}
pub(super) fn leer(p: &Path, obtener: bool) -> Result<Lector, String> {
    let mut f = File::open(p).map_err(fallo)?;
    let len = f.metadata().map_err(fallo)?.len();
    let mut sig = [0u8; FIRMA.len()];
    f.read_exact(&mut sig).map_err(fallo)?;
    if &sig != FIRMA {
        return Err("El archivo no es un proyecto Recrear compatible.".into());
    }
    let mut z = ZlibDecoder::new(BufReader::new(f));
    let mut lector = Lector::default();
    let mut suma = Sha256::new();
    let mut total = 0usize;
    let mut buffer = vec![0u8; 128 * 1024];
    loop {
        let mut tag = [0];
        z.read_exact(&mut tag).map_err(fallo)?;
        let id = tag[0];
        if id == 0 {
            break;
        }
        if id > 40 || lector.tiene(id) {
            return Err("Bloques incompatibles o repetidos.".into());
        }
        let mut tam = [0; 8];
        z.read_exact(&mut tam).map_err(fallo)?;
        suma.update(tag);
        suma.update(tam);
        let n = u64::from_le_bytes(tam);
        if n > (MAX - total) as u64 {
            return Err("Proyecto demasiado grande.".into());
        }
        total += n as usize;
        let mut faltan = n as usize;
        let mut b = Vec::new();
        while faltan != 0 {
            let m = faltan.min(buffer.len());
            z.read_exact(&mut buffer[..m]).map_err(fallo)?;
            suma.update(&buffer[..m]);
            if obtener {
                b.extend_from_slice(&buffer[..m]);
            }
            faltan -= m;
        }
        lector.datos.insert(id, b);
    }
    let mut esperado = [0; 32];
    z.read_exact(&mut esperado).map_err(fallo)?;
    if z.read(&mut buffer[..1]).map_err(fallo)? != 0
        || z.total_in() + FIRMA.len() as u64 != len
        || suma.finalize()[..] != esperado
    {
        return Err(
            "La comprobación de integridad falló. El archivo está dañado o incompleto.".into(),
        );
    }
    Ok(lector)
}
