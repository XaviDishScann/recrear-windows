//! Piloto de 5 talleres y 6 pares por taller. Sin datos personales, imágenes ni rutas de trabajos.
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};
pub(super) const TOTAL: usize = 30;
pub(super) const MAX_MS: u64 = 365 * 24 * 3600 * 1000;

#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub(super) struct Caso {
    pub recrear_ms: u64,
    pub habitual_ms: u64,
    pub ajustes_recrear: u32,
    pub ajustes_habitual: u32,
    pub fuera: u64,
    pub protegidos: u64,
    pub verificado: bool,
    pub aprobado: bool,
    pub retorno: bool,
    pub fuente_archivo: bool,
}
impl Caso {
    pub fn completo(&self) -> bool {
        self.aprobado && self.habitual_ms > 0 && self.recrear_ms > 0 && self.verificado
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub(super) struct Datos {
    pub version: u8,
    pub seleccion: usize,
    pub casos: [Caso; TOTAL],
    pub pago: [Option<bool>; 5],
}
impl Default for Datos {
    fn default() -> Self {
        Self {
            version: 1,
            seleccion: 0,
            casos: Default::default(),
            pago: [None; 5],
        }
    }
}
pub(super) struct Resumen {
    pub pares: usize,
    pub habitual: f64,
    pub recrear: f64,
    pub ahorro: Option<f64>,
    pub retornos: usize,
    pub incidencias: usize,
    pub aceptan: usize,
    pub cumple: Option<bool>,
}
fn mediana_doble(mut m: Vec<u64>) -> u64 {
    if m.is_empty() {
        return 0;
    }
    m.sort_unstable();
    m[m.len() / 2] + m[(m.len() - 1) / 2]
}
pub(super) fn primero(i: usize) -> &'static str {
    if (i + i / 6) % 2 == 0 {
        "Recrear"
    } else {
        "Habitual"
    }
}
impl Datos {
    pub fn validar(&self) -> Result<(), String> {
        if self.version != 1
            || self.seleccion >= TOTAL
            || self.casos.iter().any(|c| {
                c.habitual_ms > MAX_MS
                    || c.recrear_ms > MAX_MS
                    || (c.fuente_archivo && !c.verificado)
            })
        {
            return Err("Registro del piloto no compatible o con valores fuera de rango.".into());
        }
        Ok(())
    }
    pub fn resumen(&self) -> Resumen {
        let pares: Vec<_> = self.casos.iter().filter(|c| c.completo()).collect();
        let h = mediana_doble(pares.iter().map(|c| c.habitual_ms).collect());
        let r = mediana_doble(pares.iter().map(|c| c.recrear_ms).collect());
        let ahorro = (h != 0).then(|| 100. * (h as f64 - r as f64) / h as f64);
        let incidencias = self
            .casos
            .iter()
            .filter(|c| c.verificado && (c.fuera != 0 || c.protegidos != 0))
            .count();
        let retornos = self.casos.iter().filter(|c| c.retorno).count();
        let aceptan = self.pago.iter().filter(|s| **s == Some(true)).count();
        let respuestas = self.pago.iter().all(Option::is_some);
        let cumple = (pares.len() == TOTAL && respuestas)
            .then_some(100 * r <= 70 * h && incidencias == 0 && aceptan >= 3);
        Resumen {
            pares: pares.len(),
            habitual: h as f64 / 2000.,
            recrear: r as f64 / 2000.,
            ahorro,
            retornos,
            incidencias,
            aceptan,
            cumple,
        }
    }
    pub fn csv(&self) -> Vec<u8> {
        use std::fmt::Write;
        let mut b = String::from(
            "\u{feff}taller,trabajo,primero,recrear_ms,habitual_ms,correcciones_recrear,correcciones_habitual,fuera_px,protegidos_px,revision,aprobado,retorno,acepta_pago,par_completo\r\n",
        );
        let dato = |v: u64| if v == 0 { String::new() } else { v.to_string() };
        let si = |b: bool| if b { "si" } else { "no" };
        for (i, c) in self.casos.iter().enumerate() {
            let ver = |v: u64| {
                if c.verificado {
                    v.to_string()
                } else {
                    String::new()
                }
            };
            let modo = if !c.verificado {
                "pendiente"
            } else if c.fuente_archivo {
                "archivo"
            } else {
                "manual"
            };
            let _ = write!(
                b,
                "{},{},{},{},{},{},{},{},{},{},{},{},{},{}\r\n",
                1 + i / 6,
                1 + i % 6,
                primero(i),
                dato(c.recrear_ms),
                dato(c.habitual_ms),
                c.ajustes_recrear,
                c.ajustes_habitual,
                ver(c.fuera),
                ver(c.protegidos),
                modo,
                si(c.aprobado),
                si(c.retorno),
                self.pago[i / 6].map_or("pendiente", si),
                si(c.completo())
            );
        }
        b.into_bytes()
    }
}
pub(super) fn directorio() -> Result<PathBuf, String> {
    if let Some(v) = std::env::var_os("RECREAR_PILOTO").filter(|s| !s.is_empty()) {
        return Ok(v.into());
    }
    let root = std::env::var_os("LOCALAPPDATA").ok_or("No se encuentra el perfil local.")?;
    Ok(PathBuf::from(root).join("Recrear").join("Piloto"))
}
fn error(e: std::io::Error) -> String {
    format!("No se pudo acceder al registro del piloto. {e}")
}
pub(super) fn leer(dir: &Path) -> Result<Option<Datos>, String> {
    let p = dir.join("registro.json");
    let archivo = match File::open(&p) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(error(e)),
    };
    let mut bytes = vec![];
    archivo
        .take(1_048_577)
        .read_to_end(&mut bytes)
        .map_err(error)?;
    if bytes.len() > 1_048_576 {
        return Err("El registro es demasiado grande.".into());
    }
    let datos: Datos = serde_json::from_slice(&bytes)
        .map_err(|_| "Registro dañado. Se conserva el archivo anterior.")?;
    datos.validar()?;
    Ok(Some(datos))
}
pub(super) fn guardar(dir: &Path, anterior: Option<&Datos>, datos: &Datos) -> Result<(), String> {
    datos.validar()?;
    fs::create_dir_all(dir).map_err(error)?;
    let lock = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(false)
        .open(dir.join("registro.lock"))
        .map_err(error)?;
    lock.try_lock()
        .map_err(|_| "Otra ventana está guardando. Intenta de nuevo.")?;
    if leer(dir)?.as_ref() != anterior {
        return Err("El registro cambió en otra ventana. Exporta esta versión a CSV antes de volver a cargar.".into());
    }
    let bytes = serde_json::to_vec_pretty(datos).map_err(|e| e.to_string())?;
    let tmp = dir.join(format!("registro-{}.tmp", std::process::id()));
    let mut f = File::create(&tmp).map_err(error)?;
    f.write_all(&bytes).map_err(error)?;
    f.sync_all().map_err(error)?;
    drop(f);
    if fs::read(&tmp).map_err(error)? != bytes {
        return Err("La comprobación del registro falló.".into());
    }
    fs::rename(&tmp, dir.join("registro.json")).map_err(error)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn umbrales_en_el_limite_y_faltantes() {
        let mut d = Datos::default();
        let a = d.resumen();
        assert_eq!((a.ahorro, a.cumple, a.aceptan), (None, None, 0));
        for (n, c) in d.casos.iter_mut().enumerate() {
            c.recrear_ms = 7000;
            c.habitual_ms = 10000;
            c.aprobado = true;
            c.verificado = true;
            c.retorno = n == 3;
        }
        d.casos[3].recrear_ms = 50000;
        d.pago = [Some(true), Some(true), Some(true), Some(false), None];
        assert_eq!(d.resumen().cumple, None);
        d.pago[4] = Some(false);
        let r = d.resumen();
        assert_eq!(r.pares, 30);
        assert_eq!(r.retornos, 1);
        assert_eq!(r.ahorro, Some(30.0));
        assert_eq!(r.cumple, Some(true));
        d.casos[3].protegidos = 1;
        assert_eq!(d.resumen().cumple, Some(false));
        d.casos[3].protegidos = 0;
        d.casos[3].fuera = 1;
        assert_eq!(d.resumen().cumple, Some(false));
        d.casos[3].fuera = 0;
        d.casos[3].verificado = false;
        assert_eq!(d.resumen().cumple, None);
        d.casos[3].verificado = true;
        d.pago[0] = Some(false);
        assert_eq!(d.resumen().cumple, Some(false));
        d.pago[0] = Some(true);
        for c in &mut d.casos[..15] {
            c.recrear_ms = 7001;
        }
        assert_eq!(d.resumen().cumple, Some(false));
        d.casos[0].aprobado = false;
        assert_eq!(d.resumen().cumple, None);
    }
    #[test]
    fn orden_y_exportacion_sin_evidencia_inventada() {
        let d = Datos::default();
        for t in 0..5 {
            let n = (0..6).filter(|i| primero(6 * t + i) == "Recrear").count();
            assert_eq!(n, 3);
        }
        let s = String::from_utf8(d.csv()).unwrap();
        assert_eq!(s.lines().count(), 31);
        for l in s.lines().skip(1) {
            let fila: Vec<_> = l.split(',').collect();
            assert_eq!(fila.len(), 14);
            assert_eq!(
                (fila[3], fila[4], fila[7], fila[8], fila[9], fila[12]),
                ("", "", "", "", "pendiente", "pendiente")
            );
        }
    }
    #[test]
    fn rechaza_conflicto_y_corrupcion_sin_reemplazar() {
        let dir = std::env::temp_dir().join(format!(
            "recrear-ensayo-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let original = Datos::default();
        guardar(&dir, None, &original).unwrap();
        let mut cambios = original.clone();
        cambios.casos[0].recrear_ms = 750;
        guardar(&dir, Some(&original), &cambios).unwrap();
        assert!(guardar(&dir, Some(&original), &original).is_err());
        assert_eq!(leer(&dir).unwrap(), Some(cambios));
        let p = dir.join("registro.json");
        fs::write(&p, b"{").unwrap();
        assert!(leer(&dir).is_err());
        assert!(guardar(&dir, None, &original).is_err());
        assert_eq!(fs::read(&p).unwrap(), b"{");
        fs::remove_file(p).unwrap();
        fs::remove_file(dir.join("registro.lock")).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
