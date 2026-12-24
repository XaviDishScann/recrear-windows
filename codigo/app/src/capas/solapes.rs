//! Puente local de segmentación. El auxiliar solo recibe un PNG de la página
//! decodificada y produce identificadores de región, nunca colores de salida.
use super::{MAX_CAJAS, MAX_CAPAS, Metodo};
use std::{
    fs,
    io::BufWriter,
    path::{Path, PathBuf},
    process::Command,
};

fn ejecutable(nombre: &str) -> Result<PathBuf, String> {
    let ruta = std::env::current_exe().map_err(|e| e.to_string())?;
    let ruta = ruta
        .parent()
        .ok_or("No se encontró la carpeta de Recrear.")?
        .join(nombre)
        .join(format!("{nombre}.exe"));
    if !ruta.is_file() {
        return Err(format!(
            "Falta {nombre}/{nombre}.exe. Abre Recrear con la carpeta completa de la aplicación."
        ));
    }
    Ok(ruta)
}

pub(crate) fn disponible() -> bool {
    ejecutable("motor").is_ok()
}

pub(crate) fn optico_disponible() -> bool {
    ejecutable("optico").is_ok()
}

fn comando(ruta: &Path) -> Command {
    let mut cmd = Command::new(ruta);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd
}

pub(crate) fn abrir_analisis_optico() -> Result<(), String> {
    let ruta = ejecutable("optico")?;
    let mut cmd = comando(&ruta);
    cmd.current_dir(ruta.parent().ok_or("Falta el directorio de Óptico.")?);
    let mut proceso = cmd.spawn().map_err(|e| format!("No se pudo abrir el análisis óptico. {e}"))?;
    std::thread::spawn(move || { let _ = proceso.wait(); });
    Ok(())
}

struct Temporal(PathBuf);

impl Temporal {
    fn nuevo() -> Result<Self, String> {
        let raiz = std::env::temp_dir();
        let marca = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        for intento in 0..16 {
            let carpeta = raiz.join(format!("Recrear-{}-{marca}-{intento}", std::process::id()));
            match fs::create_dir(&carpeta) {
                Ok(()) => return Ok(Self(carpeta)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(format!("No se pudo preparar la carpeta temporal. {e}")),
            }
        }
        Err("No se pudo crear un directorio temporal exclusivo.".into())
    }
}

impl Drop for Temporal {
    fn drop(&mut self) {
        for archivo in ["entrada.png", "regiones.png"] {
            let _ = fs::remove_file(self.0.join(archivo));
        }
        let _ = fs::remove_dir(&self.0);
    }
}

fn guardar(archivo: &Path, pix: &[u8], w: usize, h: usize) -> Result<(), String> {
    let file = fs::File::create_new(archivo).map_err(|e| e.to_string())?;
    let mut buf = BufWriter::new(file);
    let mut enc = png::Encoder::new(&mut buf, w as u32, h as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::Fast);
    let mut rgb = Vec::with_capacity(3 * w * h);
    for p in pix.chunks_exact(4) {
        rgb.extend_from_slice(&p[..3]);
    }
    let mut writer = enc.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(&rgb).map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())?;
    std::io::Write::flush(&mut buf).map_err(|e| e.to_string())
}

pub(super) fn separar(
    pix: &[u8],
    w: usize,
    h: usize,
    maximo: usize,
    solicitado: Metodo,
) -> Result<(Vec<u32>, usize, usize, &'static str), String> {
    let optico = solicitado == Metodo::Optico;
    if optico && (w < 8 || h < 8) {
        return Err("Óptico requiere una imagen de al menos 8 × 8 píxeles.".into());
    }
    if pix.chunks_exact(4).any(|p| p[3] != 255) {
        if optico {
            return Err("Óptico requiere una imagen opaca. Elige Detalle para conservar la transparencia.".into());
        }
        let (m, n, paso) = crate::detalle::separar(pix, w, h, maximo)?;
        return Ok((m, n, paso, "Solapes · Detalle por transparencia"));
    }
    let (carpeta, nombre) = if optico { ("optico", "Óptico") } else { ("motor", "Solapes") };
    let motor = ejecutable(carpeta)?;
    let tmp = Temporal::nuevo()?;
    let entrada = tmp.0.join("entrada.png");
    let salida = tmp.0.join("regiones.png");
    guardar(&entrada, pix, w, h)?;
    let run = comando(&motor)
        .current_dir(&tmp.0).arg(&entrada).arg(&salida)
        .output()
        .map_err(|e| format!("No se pudo iniciar {nombre}. {e}"))?;
    if !run.status.success() {
        return Err(format!(
            "{nombre} no pudo procesar la imagen ({}). Prueba Detalle o comprueba la carpeta {carpeta}.",
            run.status
        ));
    }
    let metodo = identificar(&run.stdout, optico)?;
    let datos = if optico {
        super::comparar::leer_png_optico(&salida, w, h)?
    } else {
        let (datos, paso) = super::comparar::leer_png(&salida, w, h)?;
        if paso != 2 || datos.len() != w * h * 2 {
            return Err("El motor devolvió un formato inesperado.".into());
        }
        datos
    };
    let ids: Vec<u16> = datos
        .chunks_exact(2)
        .map(|p| u16::from_be_bytes([p[0], p[1]]))
        .collect();
    drop(datos);
    let (m, n) = agrupar(&ids, w, h, maximo, MAX_CAJAS)?;
    Ok((m, n, 1, metodo))
}

fn identificar(stdout: &[u8], optico: bool) -> Result<&'static str, String> {
    let mensaje = String::from_utf8_lossy(stdout);
    if optico {
        return match mensaje.trim() {
            "optico" => Ok("Óptico experimental"),
            _ => Err("El auxiliar de Óptico no confirmó el método solicitado.".into()),
        };
    }
    Ok(match mensaje.split_whitespace().next() {
        Some("caras") => "Solapes · caras conectadas",
        Some("contactos") => "Solapes · contactos de color",
        Some("superficie") => "Solapes · superficies e iluminación",
        Some("soportes") => "Solapes · soportes",
        Some("silueta") => "Solapes · siluetas",
        _ => "Solapes · grafo de regiones",
    })
}

#[derive(Clone, Copy, Default)]
struct Caja {
    x: usize,
    y: usize,
    x1: usize,
    y1: usize,
    n: usize,
}
impl Caja {
    fn incluir(self, b: Self) -> Self {
        if self.n == 0 {
            return b;
        }
        if b.n == 0 {
            return self;
        }
        Self {
            x: self.x.min(b.x),
            y: self.y.min(b.y),
            x1: self.x1.max(b.x1),
            y1: self.y1.max(b.y1),
            n: self.n + b.n,
        }
    }
    fn area(self) -> usize {
        (self.x1 - self.x) * (self.y1 - self.y)
    }
}

// Separar primero las piezas grandes. Cuando se agotan las capas se prioriza
// una capa sin contacto con la pieza para preservar sus fronteras visibles.
// La última capa mantiene espacio reservado para los restos del lienzo.
fn agrupar(
    ids: &[u16],
    w: usize,
    h: usize,
    maximo: usize,
    limite: usize,
) -> Result<(Vec<u32>, usize), String> {
    if ids.is_empty() || ids.len() != w * h || !(2..=MAX_CAPAS).contains(&maximo) || limite < w * h
    {
        return Err("Dimensiones o límites de capa incorrectos.".into());
    }
    let total = usize::from(*ids.iter().max().unwrap()) + 1;
    let mut cajas = vec![Caja::default(); total];
    for (i, &id) in ids.iter().enumerate() {
        let a = &mut cajas[usize::from(id)];
        let (x, y) = (i % w, i / w);
        *a = a.incluir(Caja {
            x,
            y,
            x1: x + 1,
            y1: y + 1,
            n: 1,
        });
    }
    let mut orden: Vec<usize> = (0..total).filter(|&i| cajas[i].n > 0).collect();
    orden.sort_unstable_by_key(|&i| (std::cmp::Reverse(cajas[i].n), i));
    let mut tabla = vec![u32::MAX; total];
    if orden.len() <= maximo && orden.iter().map(|&i| cajas[i].area()).sum::<usize>() <= limite {
        for (k, &i) in orden.iter().enumerate() {
            tabla[i] = k as u32;
        }
    } else {
        let mut cabeza = vec![u32::MAX; total];
        let mut sig = Vec::with_capacity(ids.len());
        for (i, &v) in ids.iter().enumerate() {
            sig.push(std::mem::replace(&mut cabeza[usize::from(v)], i as u32));
        }
        let mut grupos = vec![Caja::default(); maximo];
        let mut espacio = limite - w * h;
        for &id in &orden {
            let mut contactos = [0usize; MAX_CAPAS];
            let mut pos = cabeza[id];
            while pos != u32::MAX {
                let i = pos as usize;
                let mut sumar = |j: usize| {
                    let capa = tabla[usize::from(ids[j])];
                    if capa != u32::MAX {
                        contactos[capa as usize] += 1;
                    }
                };
                if i % w > 0 {
                    sumar(i - 1);
                }
                if i % w + 1 < w {
                    sumar(i + 1);
                }
                if i >= w {
                    sumar(i - w);
                }
                if i + w < ids.len() {
                    sumar(i + w);
                }
                pos = sig[i];
            }
            let mut mejor = None;
            for (k, g) in grupos.iter().enumerate() {
                let incremento = g.incluir(cajas[id]).area() - g.area();
                if k + 1 != maximo && incremento > espacio {
                    continue;
                }
                let coste = (contactos[k], g.n != 0, incremento, k);
                if mejor.is_none_or(|c| coste < c) {
                    mejor = Some(coste);
                }
            }
            let (_, _, incremento, k) =
                mejor.ok_or("No hay espacio para distribuir las regiones.")?;
            if k + 1 != maximo {
                espacio -= incremento;
            }
            grupos[k] = grupos[k].incluir(cajas[id]);
            tabla[id] = k as u32;
        }
    }
    Ok((
        ids.iter().map(|&i| tabla[usize::from(i)]).collect(),
        orden.len(),
    ))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn protocolo_optico_exige_confirmacion_del_metodo() {
        assert_eq!(identificar(b"optico\r\n", true).unwrap(), "Óptico experimental");
        assert!(identificar(b"", true).is_err());
        assert!(identificar(b"caras", true).is_err());
        assert!(identificar(b"optico error", true).is_err());
        assert_eq!(identificar(b"caras\n", false).unwrap(), "Solapes · caras conectadas");
        assert_eq!(identificar(b"", false).unwrap(), "Solapes · grafo de regiones");
    }

    #[test]
    fn etiquetas_no_contiguas() {
        let (m, n) = agrupar(&[65535, 0, 300, 300], 2, 2, 3, 16).unwrap();
        assert_eq!(n, 3);
        assert_eq!(m, vec![2, 1, 0, 0]);
    }
    #[test]
    fn contactos_y_presupuesto() {
        let ids: Vec<u16> = (0..21).collect();
        let (m, n) = agrupar(&ids, 7, 3, 2, 42).unwrap();
        assert_eq!(n, 21);
        for i in 0..21 {
            if i % 7 > 0 {
                assert_ne!(m[i], m[i - 1]);
            }
            if i >= 7 {
                assert_ne!(m[i], m[i - 7]);
            }
        }
        assert_eq!(m, agrupar(&ids, 7, 3, 2, 42).unwrap().0);
    }
    #[test]
    fn respeta_limite_de_mascaras() {
        let ids: Vec<u16> = (0..256).map(|i| (i * 7 % 13) as u16).collect();
        let (m, _) = agrupar(&ids, 16, 16, 10, 512).unwrap();
        let mut area = 0;
        for k in 0..10 {
            let mut caja = Caja::default();
            for (i, _) in m.iter().enumerate().filter(|(_, id)| **id == k) {
                caja = caja.incluir(Caja {
                    x: i % 16,
                    y: i / 16,
                    x1: i % 16 + 1,
                    y1: i / 16 + 1,
                    n: 1,
                });
            }
            area += caja.area();
        }
        assert!(area <= 512);
    }
}
