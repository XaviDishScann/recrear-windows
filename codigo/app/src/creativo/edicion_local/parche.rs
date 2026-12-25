//! Composición con acceso de escritura limitado y cotejo sin tolerancia.
//! La máscara permitida se decide antes de generar el texto y no se expande.
use super::estricto_codec::FuenteRaster;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Zona {
    pub x0: usize,
    pub y0: usize,
    pub x1: usize,
    pub y1: usize,
}

impl Zona {
    pub fn ancho(self) -> usize {
        self.x1 - self.x0
    }
    pub fn alto(self) -> usize {
        self.y1 - self.y0
    }
    fn revisar(self, w: usize, h: usize) -> Result<(), String> {
        if self.x0 < self.x1 && self.y0 < self.y1 && self.x1 <= w && self.y1 <= h {
            Ok(())
        } else {
            Err("La selección no está dentro de la imagen.".into())
        }
    }
}

pub(super) fn verificar(
    original: &[u16],
    salida: &[u16],
    w: usize,
    h: usize,
    z: Zona,
) -> Result<usize, String> {
    z.revisar(w, h)?;
    let n = w
        .checked_mul(h)
        .and_then(|n| n.checked_mul(4))
        .ok_or("Dimensiones no válidas.")?;
    if original.len() != n || salida.len() != n {
        return Err("Se alteraron las dimensiones o el número de muestras.".into());
    }
    let mut dentro = 0;
    for (y, (a, b)) in original
        .chunks_exact(w * 4)
        .zip(salida.chunks_exact(w * 4))
        .enumerate()
    {
        if a == b {
            continue;
        }
        for (x, (a, b)) in a.chunks_exact(4).zip(b.chunks_exact(4)).enumerate() {
            if a != b {
                if !(z.x0..z.x1).contains(&x) || !(z.y0..z.y1).contains(&y) {
                    return Err(format!(
                        "Exportación bloqueada: cambió color o alfa fuera de la zona en ({x}, {y})."
                    ));
                }
                dentro += 1;
            }
        }
    }
    Ok(dentro)
}

/// Muestra un anillo fuente sin tocarlo. Por ahora no sintetiza texturas:
/// si el borde no es un fondo opaco y casi uniforme, exige otra técnica.
pub(super) fn fondo(f: &FuenteRaster, z: Zona) -> Result<[u16; 4], String> {
    let (w, h) = (f.ancho as usize, f.alto as usize);
    z.revisar(w, h)?;
    if z.x0 == 0 || z.y0 == 0 || z.x1 == w || z.y1 == h {
        return Err(
            "Deja un píxel original alrededor de la selección para estimar el fondo.".into(),
        );
    }
    let max: u16 = if f.profundidad == 16 { 65535 } else { 255 };
    let umbral = if f.profundidad == 16 { 1536 } else { 6 };
    let mut min = [max; 3];
    let mut pico = [0; 3];
    let mut sumas = [0u64; 3];
    let mut n = 0u64;
    let mut leer = |x, y| -> Result<(), String> {
        let k: usize = (y * w + x) * 4;
        let p = &f.muestras[k..k + 4];
        if p[3] != max {
            return Err("El fondo alrededor del texto no es opaco. No se rellenó.".into());
        }
        n += 1;
        for i in 0..3 {
            min[i] = min[i].min(p[i]);
            pico[i] = pico[i].max(p[i]);
            sumas[i] += u64::from(p[i]);
        }
        Ok(())
    };
    for x in z.x0 - 1..=z.x1 {
        leer(x, z.y0 - 1)?;
        leer(x, z.y1)?;
    }
    for y in z.y0..z.y1 {
        leer(z.x0 - 1, y)?;
        leer(z.x1, y)?;
    }
    if (0..3).any(|i| pico[i] - min[i] > umbral) {
        return Err("Hay textura, un borde o tinta fuera de la selección. Este modo solo rellena fondos casi uniformes. No se exportó.".into());
    }
    // Protección adicional: no cubrir transparencia real dentro del parche.
    for y in z.y0..z.y1 {
        if f.muestras[(y * w + z.x0) * 4..(y * w + z.x1) * 4]
            .chunks_exact(4)
            .any(|p| p[3] != max)
        {
            return Err("El área seleccionada tiene transparencia. No se reemplazó.".into());
        }
    }
    let [r, g, b] = [0, 1, 2].map(|i| ((sumas[i] + n / 2) / n) as u16);
    Ok([r, g, b, max])
}

/// El texto es RGBA recto de 8 bits, renderizado solo a tamaño del parche.
pub(super) fn componer(
    f: &FuenteRaster,
    z: Zona,
    texto: &[u8],
    base: [u16; 4],
) -> Result<Vec<u16>, String> {
    let (w, h) = (f.ancho as usize, f.alto as usize);
    z.revisar(w, h)?;
    if z.ancho()
        .checked_mul(z.alto())
        .and_then(|n| n.checked_mul(4))
        != Some(texto.len())
    {
        return Err("El tamaño de la capa de texto no coincide con la selección.".into());
    }
    let factor = if f.profundidad == 16 { 257 } else { 1 };
    let umbral = if f.profundidad == 16 { 768 } else { 3 };
    let mut out = f.muestras.clone();
    for (fila, tinta) in texto.chunks_exact(z.ancho() * 4).enumerate() {
        let i = ((z.y0 + fila) * w + z.x0) * 4;
        for (p, t) in out[i..i + tinta.len()]
            .chunks_exact_mut(4)
            .zip(tinta.chunks_exact(4))
        {
            if (0..3).any(|k| p[k].abs_diff(base[k]) > umbral) {
                p.copy_from_slice(&base);
            }
            let a = u32::from(t[3]);
            if a == 0 {
                continue;
            }
            for k in 0..3 {
                p[k] = ((u32::from(p[k]) * (255 - a) + u32::from(t[k]) * factor * a + 127) / 255)
                    as u16;
            }
        }
    }
    verificar(&f.muestras, &out, w, h, z)?;
    Ok(out)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_nivel_de_alpha_color_y_rgb_oculto_bloquean() {
        let z = Zona {
            x0: 1,
            y0: 0,
            x1: 2,
            y1: 1,
        };
        let original = [32_410u16, 1024, 17, 0, 19, 885, 0, 65535];
        let mut copia = original;
        for canal in [0, 3] {
            copia[canal] += 1;
            assert!(verificar(&original, &copia, 2, 1, z).is_err());
            copia[canal] -= 1;
        }
        copia[4] += 1;
        assert_eq!(verificar(&original, &copia, 2, 1, z).unwrap(), 1);
        assert!(verificar(&original, &copia, 1, 1, z).is_err());
    }
    #[test]
    fn un_fondo_no_uniforme_no_se_sustituye() {
        let mut png = Vec::new();
        let mut e = png::Encoder::new(&mut png, 8, 8);
        e.set_color(png::ColorType::Rgb);
        let mut w = e.write_header().unwrap();
        let mut pixeles = [230u8; 8 * 8 * 3];
        pixeles[(8 + 2) * 3] = 100;
        w.write_image_data(&pixeles).unwrap();
        w.finish().unwrap();
        let f = FuenteRaster::abrir(&png).unwrap();
        assert!(
            fondo(
                &f,
                Zona {
                    x0: 2,
                    y0: 2,
                    x1: 6,
                    y1: 6
                }
            )
            .is_err()
        );
    }
}
