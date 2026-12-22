//! Integración de cobertura por área en un raster intermedio. El tamaño final,
//! los ppp y la escala de la capa de texto son los de la apertura ordinaria.
use rayon::prelude::*;

/// 16 MP permiten una A4 de 200 ppp a 2×. Los 32 bytes presupuestados por
/// muestra incluyen búferes intermedios. No limitan otros recursos del PDF.
const MAX_MUESTRAS: usize = 16_000_000;

pub fn muestreo_predeterminado() -> u8 {
    match std::env::var("RECREAR_SUPERMUESTREO").as_deref() {
        Ok("2") => 2,
        Ok("4") => 4,
        Ok("8") => 8,
        _ => 1,
    }
}

pub(super) fn factor(w: usize, h: usize, pedido: u8) -> u8 {
    if !matches!(pedido, 2 | 4 | 8) {
        return 1;
    }
    let presupuesto = recrear_nucleo::equipo::presupuesto_bytes();
    let libre = recrear_nucleo::equipo::memoria().1 / 4;
    elegir(w, h, pedido, presupuesto.min(libre as usize))
}

fn elegir(w: usize, h: usize, pedido: u8, bytes: usize) -> u8 {
    let tope = MAX_MUESTRAS.min(bytes / 32);
    for s in [8usize, 4, 2] {
        if s <= pedido as usize
            && w.max(h) <= u16::MAX as usize / s
            && w.saturating_mul(h) <= tope / (s * s)
        {
            return s as u8;
        }
    }
    1
}

/// El SVG entra premultiplicado. El PDF ya tiene fondo opaco blanco.
/// Una única división y redondeo por canal al final de cada bloque.
pub(super) fn reducir(datos: Vec<u8>, w: usize, h: usize, factor: u8) -> Result<Vec<u8>, String> {
    let s = factor as usize;
    let pixeles = w.checked_mul(h).filter(|&n| n > 0);
    let tam = pixeles
        .and_then(|n| n.checked_mul(4))
        .ok_or("dimensiones inválidas")?;
    if !matches!(s, 1 | 2 | 4 | 8) || tam.checked_mul(s * s) != Some(datos.len()) {
        return Err("el dibujo intermedio no coincide con la resolución elegida".into());
    }
    if s == 1 {
        return Ok(datos);
    }
    let mut salida = Vec::new();
    salida
        .try_reserve_exact(tam)
        .map_err(|_| "sin memoria para el dibujo final")?;
    salida.resize(tam, 0);
    let area = (s * s) as u32;
    let fila = w * s * 4;
    salida
        .par_chunks_mut(w * 4)
        .zip(datos.par_chunks(fila * s))
        .for_each(|(destino, franja)| {
            for (x, pixel) in destino.chunks_exact_mut(4).enumerate() {
                let mut suma = [0u32; 4];
                for linea in franja.chunks_exact(fila) {
                    for p in linea[x * s * 4..(x + 1) * s * 4].chunks_exact(4) {
                        for k in 0..4 {
                            suma[k] += u32::from(p[k]);
                        }
                    }
                }
                for k in 0..4 {
                    pixel[k] = ((suma[k] + area / 2) / area) as u8;
                }
            }
        });
    Ok(salida)
}
