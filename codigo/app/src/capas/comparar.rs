//! Comparación de límites discretos sobre la cuadrícula original.

use super::Metodo;
use sha2::{Digest, Sha256};
use std::{fs::File, io::BufReader, path::Path};

/// La referencia es una etiqueta opaca por píxel. Se abre únicamente tras
/// generar la partición completa y no interviene en la elección del método.
pub fn comparar_limites(
    entrada: &Path,
    referencia: &Path,
    salida: &Path,
    maximo: usize,
    nombre: &str,
    pagina: usize,
) -> Result<(), String> {
    comparar_con_escala(entrada, referencia, salida, maximo, nombre, pagina, None)
}

/// Solo una escala declarada, isotrópica y del raster actual permite
/// convertir a milímetros. No se supone el tamaño físico de la pantalla.
pub fn comparar_con_escala(
    entrada: &Path,
    referencia: &Path,
    salida: &Path,
    maximo: usize,
    nombre: &str,
    pagina: usize,
    ppp: Option<f64>,
) -> Result<(), String> {
    if ppp.is_some_and(|v| milimetros_por_pixel(v).is_none()) {
        return Err("La resolución en píxeles por pulgada debe ser positiva y finita.".into());
    }
    let metodo = match nombre.to_lowercase().as_str() {
        "objetos" => Metodo::Objetos,
        "regiones" => Metodo::Regiones,
        "cruces" => Metodo::Cruces,
        "detalle" => Metodo::Detalle,
        "variacional" => Metodo::Variacional,
        "figura" => Metodo::Figura,
        "interiores" => Metodo::Interiores,
        "solapes" => Metodo::Solapes,
        "optico" | "óptico" => Metodo::Optico,
        _ => {
            return Err(
                "Elige solapes, optico, objetos, regiones, cruces, detalle, figura, interiores o variacional."
                    .into(),
            );
        }
    };
    super::medir_con_metodo(
        entrada,
        salida,
        maximo,
        pagina,
        metodo,
        Some((referencia, ppp)),
    )
}

fn milimetros_por_pixel(ppp: f64) -> Option<f64> {
    let factor = 25.4 / ppp;
    (ppp.is_finite() && ppp > 0. && (factor * 60_000.).is_finite()).then_some(factor)
}

pub(super) fn leer_png(ruta: &Path, w: usize, h: usize) -> Result<(Vec<u8>, usize), String> {
    decodificar(ruta, w, h).map(|(b, p, _)| (b, p))
}

pub(super) fn leer_png_optico(ruta: &Path, w: usize, h: usize) -> Result<Vec<u8>, String> {
    // Gris+alfa de 8 bits también ocupa dos bytes, pero no codifica etiquetas u16.
    match decodificar(ruta, w, h)? {
        (datos, 2, 2) => Ok(datos),
        _ => Err("Óptico requiere un mapa PNG en escala de grises de 16 bits sin alfa.".into()),
    }
}

fn decodificar(ruta: &Path, w: usize, h: usize) -> Result<(Vec<u8>, usize, usize), String> {
    let archivo = File::open(ruta).map_err(|e| format!("Error al abrir la referencia. {e}"))?;
    let mut dec = png::Decoder::new(BufReader::new(archivo));
    dec.set_ignore_iccp_chunk(true);
    dec.set_ignore_text_chunk(true);
    // Desplegar paleta, tRNS y muestras empaquetadas sin cuantizar a ocho
    // bits las máscaras de dieciséis ni corregir el color de las etiquetas.
    dec.set_transformations(png::Transformations::EXPAND);
    let error = |e: png::DecodingError| format!("Referencia PNG no válida. {e}");
    let cabecera = dec.read_header_info().map_err(error)?;
    if cabecera.width as usize != w || cabecera.height as usize != h {
        return Err(format!(
            "La referencia debe medir exactamente {w} × {h} píxeles."
        ));
    }
    let mut lector = dec.read_info().map_err(error)?;
    if lector.info().animation_control.is_some() {
        return Err("La referencia debe ser un único PNG estático.".into());
    }
    let tam = lector
        .output_buffer_size()
        .ok_or("Referencia demasiado grande.")?;
    let mut datos = vec![0u8; tam];
    let cuadro = lector.next_frame(&mut datos).map_err(error)?;
    lector.finish().map_err(error)?;
    let bytes = match cuadro.bit_depth {
        png::BitDepth::Eight => 1,
        png::BitDepth::Sixteen => 2,
        _ => return Err("No se pudieron desplegar las etiquetas del PNG.".into()),
    };
    let paso = cuadro.color_type.samples() * bytes;
    if tam != w * h * paso || cuadro.buffer_size() != tam {
        return Err("Tamaño de referencia incorrecto.".into());
    }
    if matches!(
        cuadro.color_type,
        png::ColorType::GrayscaleAlpha | png::ColorType::Rgba
    ) && datos
        .chunks_exact(paso)
        .any(|p| p[paso - bytes..].iter().any(|&v| v != 255))
    {
        return Err("La referencia debe etiquetar todos los píxeles con colores opacos.".into());
    }
    let color = if matches!(
        cuadro.color_type,
        png::ColorType::GrayscaleAlpha | png::ColorType::Rgba
    ) {
        paso - bytes
    } else {
        paso
    };
    Ok((datos, paso, color))
}

/// Cada píxel guarda dos pares de bits, uno hacia la izquierda y otro hacia arriba.
/// En cada par, 0 queda fuera del dominio, 1 es el mismo objeto y 3 indica límite.
/// La máscara solo sirve para evaluar, nunca entra en el cálculo de una propuesta.
fn mascara_interior(datos: &[u8], paso: usize, color: usize, w: usize) -> Vec<u8> {
    let mut mapa = vec![0; datos.len() / paso];
    let valor = |i: usize| &datos[i * paso..i * paso + color];
    for (i, m) in mapa.iter_mut().enumerate() {
        let a = valor(i);
        if a.iter().all(|&b| b == 0) {
            continue;
        }
        let par = |j: usize| {
            let b = valor(j);
            if b.iter().all(|&v| v == 0) {
                0
            } else if a == b {
                1
            } else {
                3
            }
        };
        if i % w != 0 {
            *m |= par(i - 1);
        }
        if i >= w {
            *m |= par(i - w) << 2;
        }
    }
    mapa
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct CuentaInterior {
    pub(crate) tp: u64,
    pub(crate) fp: u64,
    pub(crate) fn_: u64,
}
impl CuentaInterior {
    pub(crate) fn medir(mapa: &[u8], pred: &[u8], w: usize) -> Self {
        let mut c = Self::default();
        for (i, &v) in mapa.iter().enumerate() {
            if v == 0 {
                continue;
            }
            let mut par = |j: usize, es_borde: bool| match (pred[i] != pred[j], es_borde) {
                (true, true) => c.tp += 1,
                (true, false) => c.fp += 1,
                (false, true) => c.fn_ += 1,
                _ => (),
            };
            if v & 1 != 0 && i % w > 0 {
                par(i - 1, v & 2 != 0);
            }
            if v & 4 != 0 && i >= w {
                par(i - w, v & 8 != 0);
            }
        }
        c
    }
    pub(crate) fn porcentaje(self) -> Option<f64> {
        let n = 2 * self.tp + self.fp + self.fn_;
        (n != 0).then(|| 200. * self.tp as f64 / n as f64)
    }
    pub(crate) fn texto(self) -> String {
        let Some(v) = (2_000_000 * self.tp).checked_div(2 * self.tp + self.fp + self.fn_) else {
            return "sin límites evaluables".into();
        };
        format!("{},{:04} %", v / 10_000, v % 10_000)
    }
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct MedicionBordes {
    #[serde(default)]
    pub(crate) interior: Option<CuentaInterior>,
    pub(crate) tp: u64,
    pub(crate) fp: u64,
    pub(crate) omitidos: u64,
    distancias: Option<super::distancias::Distancias>,
    regiones: Option<serde_json::Value>,
    huella: String,
}

impl super::Plano {
    /// La vista aislada, el zoom y el resaltado de bordes no cambian la medición.
    #[cfg(test)]
    pub(crate) fn medir_limites(&self, ruta: &Path) -> Result<MedicionBordes, String> {
        evaluar(ruta, &self.propietarios(None), self.w, self.h)
    }
    pub(crate) fn medir_con_guia(&self, ruta: &Path) -> Result<(MedicionBordes, Vec<u8>), String> {
        con_guia(ruta, &self.propietarios(None), self.w, self.h)
    }
}

pub(super) fn evaluar(
    ruta: &Path,
    pred: &[u8],
    w: usize,
    h: usize,
) -> Result<MedicionBordes, String> {
    con_guia(ruta, pred, w, h).map(|(medida, _)| medida)
}
fn con_guia(
    ruta: &Path,
    pred: &[u8],
    w: usize,
    h: usize,
) -> Result<(MedicionBordes, Vec<u8>), String> {
    let (datos, paso, color) = decodificar(ruta, w, h)?;
    let mapa = mascara_interior(&datos, paso, color, w);
    let interior = Some(CuentaInterior::medir(&mapa, pred, w));
    let etiqueta = |i: usize| &datos[i * paso..(i + 1) * paso];
    let (mut tp, mut fp, mut omitidos) = (0u64, 0u64, 0u64);
    // Cada arista interior cuenta una sola vez. La coincidencia exige los
    // mismos dos vecinos, independientemente del valor de sus etiquetas.
    let mut contar = |i: usize, j: usize| match (pred[i] != pred[j], etiqueta(i) != etiqueta(j)) {
        (true, true) => tp += 1,
        (true, false) => fp += 1,
        (false, true) => omitidos += 1,
        (false, false) => {}
    };
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if x > 0 {
                contar(i, i - 1);
            }
            if y > 0 {
                contar(i, i - w);
            }
        }
    }
    Ok((
        MedicionBordes {
            interior,
            tp,
            fp,
            omitidos,
            distancias: super::distancias::medir(w, h, pred, &datos, paso),
            regiones: super::por_region::medir(w, h, pred, &datos, paso),
            huella: format!("{:x}", Sha256::digest(&datos)),
        },
        mapa,
    ))
}

impl MedicionBordes {
    /// Incluye el fondo y las predicciones sin pareja. La medición
    /// global sigue contando una sola vez cada arista entre etiquetas.
    pub(crate) fn resumen_regiones(&self) -> Option<(usize, usize)> {
        let filas = self.regiones.as_ref()?.get("filas")?.as_array()?;
        let aprobadas = filas
            .iter()
            .filter(|v| v["cumple_98"].as_bool() == Some(true))
            .count();
        Some((aprobadas, filas.len()))
    }
    /// Media simétrica ponderada por número de aristas, HD95 y Hausdorff.
    pub(crate) fn distancias(&self, ppp: Option<f64>) -> Option<[f64; 3]> {
        let d = self.distancias?;
        let factor = match ppp {
            Some(ppp) => milimetros_por_pixel(ppp)?,
            None => 1.,
        };
        Some([d.media_px, d.hd95_px, d.hausdorff_px].map(|v| v * factor))
    }
    fn suma(&self) -> u64 {
        2 * self.tp + self.fp + self.omitidos
    }

    pub(crate) fn cumple_98(&self) -> Option<bool> {
        let suma = self.suma();
        (suma != 0).then_some(200 * self.tp >= 98 * suma)
    }

    /// Truncar el valor de pantalla evita presentar un 97,99999 % como 98 %.
    pub(crate) fn f1_pantalla(&self) -> Option<String> {
        let valor = (2_000_000 * self.tp).checked_div(self.suma())?;
        Some(format!("{},{:04} %", valor / 10_000, valor % 10_000))
    }

    pub(super) fn agregar_metricas(self, informe: &mut serde_json::Value, ppp: Option<f64>) {
        let porcentaje = |a: u64, b: u64| (b != 0).then(|| 100. * a as f64 / b as f64);
        let suma = self.suma();
        let (tp, fp, omitidos) = (self.tp, self.fp, self.omitidos);
        if let Some(c) = self.interior {
            informe["fondo_interior"] = "negro".into();
            informe["tp_int"] = c.tp.into();
            informe["fp_int"] = c.fp.into();
            informe["fn_int"] = c.fn_.into();
            informe["f1_interior_pct"] = c.porcentaje().into();
        }
        informe["tolerancia_px"] = 0.into();
        informe["bordes_ref"] = (tp + omitidos).into();
        informe["bordes_pred"] = (tp + fp).into();
        informe["tp"] = tp.into();
        informe["fp"] = fp.into();
        informe["fn"] = omitidos.into();
        informe["evaluable"] = (suma != 0).into();
        informe["precision_pct"] = porcentaje(tp, tp + fp).into();
        informe["exhaustividad_pct"] = porcentaje(tp, tp + omitidos).into();
        informe["f1_exacto_pct"] = porcentaje(2 * tp, suma).into();
        informe["cumple_98"] = self.cumple_98().into();
        informe["por_region"] = self.regiones.clone().unwrap_or_default();
        informe["distancia_media_px"] = self.distancias.map(|d| d.media_px).into();
        informe["hd95_px"] = self.distancias.map(|d| d.hd95_px).into();
        informe["hausdorff_px"] = self.distancias.map(|d| d.hausdorff_px).into();
        if let Some(v) = ppp {
            let mm = self.distancias(Some(v));
            informe["ppp_declarados"] = v.into();
            informe["distancia_media_mm"] = mm.map(|d| d[0]).into();
            informe["hd95_mm"] = mm.map(|d| d[1]).into();
            informe["hausdorff_mm"] = mm.map(|d| d[2]).into();
        }
        informe["sha256_etiquetas_referencia"] = self.huella.into();
    }
}

#[cfg(test)]
mod interiores {
    use super::*;
    #[test]
    fn fondo_negro_y_contactos_interiores() {
        // Las mismas cuatro etiquetas con opacidad, 16 bits e índices renumerados.
        let grupos = [0u8, 1, 1, 2, 0, 1, 3, 2];
        let previsto = [9u8, 4, 4, 7, 9, 4, 5, 7];
        let mapa = mascara_interior(&grupos, 1, 1, 4);
        let rgba: Vec<u8> = grupos
            .iter()
            .flat_map(|&v| [0, v, 0, 0, 0, 0, 255, 255])
            .collect();
        assert_eq!(mapa, mascara_interior(&rgba, 8, 6, 4));
        let c = CuentaInterior::medir(&mapa, &previsto, 4);
        assert_eq!((c.tp, c.fp, c.fn_), (4, 0, 0));
        assert_eq!(c.porcentaje(), Some(100.0));
        let alterado = [0, 4, 7, 7, 8, 4, 5, 7];
        let c = CuentaInterior::medir(&mapa, &alterado, 4);
        assert_eq!((c.tp, c.fp, c.fn_), (3, 1, 1));
        assert_eq!(c.porcentaje(), Some(75.0));
        assert_eq!(CuentaInterior::default().porcentaje(), None);
    }
}
