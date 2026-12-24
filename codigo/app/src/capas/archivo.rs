//! Bloques RGBA compartidos por el plano, su historial y la corrección en curso.
//! Los índices son locales al archivo. Ningún nombre se interpreta como una ruta.
use super::{Capa, MAX_CAJAS, MAX_CAPAS, MAX_LIENZO, Plano};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{collections::HashMap, sync::Arc};

const FIRMA: &[u8] = b"CAPAS\x01";
const ERROR: &str = "Datos de capas incompletos o incompatibles.";
const MAX_FICHA: usize = 64 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
pub(crate) struct DatosCapa {
    nombre: String,
    visible: bool,
    opacidad: u8,
    posicion: [i32; 2],
    tinta: Option<[u8; 3]>,
    w: usize,
    h: usize,
    pixeles: usize,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct DatosPlano {
    w: usize,
    h: usize,
    capas: Vec<DatosCapa>,
    paso: usize,
    regiones: usize,
    metodo: String,
    referencia: usize,
}

#[derive(Default)]
pub(crate) struct Escritor<'a> {
    indice: HashMap<(*const u8, usize), usize>,
    bloques: Vec<&'a [u8]>,
}
impl<'a> Escritor<'a> {
    pub(crate) fn bloque(&mut self, datos: &'a [u8]) -> usize {
        *self
            .indice
            .entry((datos.as_ptr(), datos.len()))
            .or_insert_with(|| {
                let i = self.bloques.len();
                self.bloques.push(datos);
                i
            })
    }
    pub(crate) fn capas(&mut self, capas: &'a [Capa]) -> Vec<DatosCapa> {
        capas
            .iter()
            .map(|c| DatosCapa {
                nombre: c.nombre.clone(),
                visible: c.visible,
                opacidad: c.opacidad,
                posicion: c.posicion,
                tinta: c.tinta,
                w: c.w,
                h: c.h,
                pixeles: self.bloque(&c.pixeles),
            })
            .collect()
    }
    pub(crate) fn plano(&mut self, p: &'a Plano) -> DatosPlano {
        DatosPlano {
            w: p.w,
            h: p.h,
            capas: self.capas(&p.capas),
            paso: p.paso,
            regiones: p.regiones,
            metodo: p.metodo.clone(),
            referencia: self.bloque(&p.referencia),
        }
    }
    pub(crate) fn terminar(&self, ficha: &impl Serialize) -> Result<Vec<u8>, String> {
        let meta = serde_json::to_vec(ficha).map_err(|e| e.to_string())?;
        if meta.len() > MAX_FICHA {
            return Err("Los ajustes de capas superan 64 MiB.".into());
        }
        let mut salida = Vec::new();
        let largo =
            FIRMA.len() + 4 + meta.len() + self.bloques.iter().map(|b| 4 + b.len()).sum::<usize>();
        salida
            .try_reserve_exact(largo)
            .map_err(|_| "Memoria insuficiente para guardar las capas.")?;
        salida.extend_from_slice(FIRMA);
        for b in std::iter::once(meta.as_slice()).chain(self.bloques.iter().copied()) {
            salida.extend_from_slice(&(b.len() as u32).to_le_bytes());
            salida.extend_from_slice(b);
        }
        Ok(salida)
    }
}
pub(crate) struct Lector {
    bloques: Vec<Arc<[u8]>>,
    medias: HashMap<usize, (usize, [u8; 3])>,
}
impl Lector {
    pub(crate) fn leer<T: DeserializeOwned>(datos: &[u8]) -> Result<(T, Self), String> {
        let mut resto = datos.strip_prefix(FIRMA).ok_or(ERROR)?;
        fn extraer<'a>(s: &mut &'a [u8], max: usize) -> Result<&'a [u8], String> {
            let (n, datos) = s.split_first_chunk::<4>().ok_or(ERROR)?;
            let n = u32::from_le_bytes(*n) as usize;
            if n == 0 || n > max {
                return Err(ERROR.into());
            }
            let (b, cola) = datos.split_at_checked(n).ok_or(ERROR)?;
            *s = cola;
            Ok(b)
        }
        let meta = serde_json::from_slice(extraer(&mut resto, MAX_FICHA)?).map_err(|_| ERROR)?;
        let mut bloques = Vec::new();
        while !resto.is_empty() {
            if bloques.len() > MAX_CAPAS * 34 {
                return Err(ERROR.into());
            }
            bloques.push(Arc::from(extraer(&mut resto, 4 * MAX_CAJAS)?));
        }
        Ok((
            meta,
            Self {
                bloques,
                medias: HashMap::new(),
            },
        ))
    }
    pub(crate) fn bloque(&self, i: usize) -> Result<Arc<[u8]>, String> {
        self.bloques.get(i).cloned().ok_or_else(|| ERROR.into())
    }
    pub(crate) fn capas(&mut self, datos: Vec<DatosCapa>) -> Result<Vec<Capa>, String> {
        if !(1..=MAX_CAPAS).contains(&datos.len()) {
            return Err(ERROR.into());
        }
        let mut area = 0;
        datos
            .into_iter()
            .map(|c| {
                if !(1..=30000).contains(&c.w)
                    || !(1..=30000).contains(&c.h)
                    || c.posicion.iter().any(|v| v.unsigned_abs() > 100_000)
                {
                    return Err(ERROR.into());
                }
                area += c.w * c.h;
                let pixeles = self.bloque(c.pixeles)?;
                if area > MAX_CAJAS || pixeles.len() != 4 * c.w * c.h {
                    return Err(ERROR.into());
                }
                let mut capa = Capa {
                    nombre: c.nombre,
                    visible: c.visible,
                    opacidad: c.opacidad,
                    posicion: c.posicion,
                    tinta: c.tinta,
                    w: c.w,
                    h: c.h,
                    pixeles,
                    area: 0,
                    media: [0; 3],
                };
                // Recalcular una vez por máscara, incluso tras muchos cambios de opacidad.
                let &mut (n, media) = self.medias.entry(c.pixeles).or_insert_with(|| {
                    capa.area = capa.pixeles.chunks_exact(4).filter(|p| p[3] != 0).count();
                    (capa.area, capa.promedio())
                });
                if n == 0 {
                    return Err(ERROR.into());
                }
                capa.area = n;
                capa.media = media;
                Ok(capa)
            })
            .collect()
    }
    pub(crate) fn plano(&mut self, p: DatosPlano, w: usize, h: usize) -> Result<Plano, String> {
        let referencia = self.bloque(p.referencia)?;
        if (w, h) != (p.w, p.h)
            || !(1..=30000).contains(&w)
            || !(1..=30000).contains(&h)
            || w * h > MAX_LIENZO
            || referencia.len() != 4 * w * h
            || p.metodo.len() > 256
            || p.paso > 30000
        {
            return Err(ERROR.into());
        }
        Ok(Plano {
            w,
            h,
            capas: self.capas(p.capas)?,
            referencia,
            metodo: p.metodo,
            paso: p.paso,
            regiones: p.regiones,
        })
    }
}

impl Plano {
    pub(crate) fn guardar_estado(&self) -> Result<Vec<u8>, String> {
        let mut e = Escritor::default();
        let datos = e.plano(self);
        e.terminar(&datos)
    }
    pub(crate) fn abrir_estado(datos: &[u8], w: usize, h: usize) -> Result<Self, String> {
        let (plano, mut lector) = Lector::leer(datos)?;
        lector.plano(plano, w, h)
    }
}
