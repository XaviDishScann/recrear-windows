//! Composición con acceso de escritura limitado y cotejo sin tolerancia.
//! La máscara permitida se decide antes de generar el texto y no se expande.
use super::{
    estricto_codec::FuenteRaster,
    fondo::{Fondo, ajustar},
};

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
    pub fn contiene(self, x: usize, y: usize) -> bool {
        (self.x0..self.x1).contains(&x) && (self.y0..self.y1).contains(&y)
    }
    pub fn contiene_zona(self, otra: Zona) -> bool {
        otra.x0 < otra.x1
            && otra.y0 < otra.y1
            && self.contiene(otra.x0, otra.y0)
            && self.contiene(otra.x1 - 1, otra.y1 - 1)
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
                if !z.contiene(x, y) {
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

/// Lee el anillo fuente. No escribe en él ni reduce la profundidad original.
pub(super) fn fondo(f: &FuenteRaster, z: Zona) -> Result<Fondo, String> {
    let (w, h) = (f.ancho as usize, f.alto as usize);
    z.revisar(w, h)?;
    if z.x0 == 0 || z.y0 == 0 || z.x1 == w || z.y1 == h {
        return Err("Deja al menos un píxel de fondo alrededor del texto.".into());
    }
    let max = if f.profundidad == 16 { 65535 } else { 255 };
    let mut muestras = Vec::with_capacity((z.ancho() + z.alto()) * 2 + 4);
    let mut leer = |x: usize, y: usize| -> Result<(), String> {
        let p = &f.muestras[(y * w + x) * 4..][..4];
        if p[3] != max {
            return Err("El fondo alrededor del texto no es opaco.".into());
        }
        muestras.push((x, y, [p[0], p[1], p[2]]));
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
    let origen = [(z.x0 + z.x1 - 1) as f64 / 2., (z.y0 + z.y1 - 1) as f64 / 2.];
    let escala = [(z.ancho() + 1) as f64 / 2., (z.alto() + 1) as f64 / 2.];
    let m=ajustar(&muestras,origen,escala,max)
        .ok_or("El borde no coincide con un fondo uniforme ni con un degradado lineal. Si hay otra figura, selecciona solo el texto; para una textura hace falta una referencia limpia.")?;
    for y in z.y0..z.y1 {
        let fila = &f.muestras[(y * w + z.x0) * 4..(y * w + z.x1) * 4];
        if fila.chunks_exact(4).any(|p| p[3] != max) {
            return Err("Hay transparencia dentro de la selección. No se reemplazó.".into());
        }
    }
    Ok(m)
}

/// El texto es RGBA recto de 8 bits, renderizado solo a tamaño del parche.
pub(super) fn componer(
    f: &FuenteRaster,
    z: Zona,
    viejo: Zona,
    texto: &[u8],
    modelo: Fondo,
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
    if !z.contiene_zona(viejo) {
        return Err("Marca el texto viejo dentro del área de edición.".into());
    }
    let factor = if f.profundidad == 16 { 257 } else { 1 };
    let mut out = f.muestras.clone();
    for (fila, tinta) in texto.chunks_exact(z.ancho() * 4).enumerate() {
        let i = ((z.y0 + fila) * w + z.x0) * 4;
        for (columna, (p, t)) in out[i..i + tinta.len()]
            .chunks_exact_mut(4)
            .zip(tinta.chunks_exact(4))
            .enumerate()
        {
            let (x, y) = (z.x0 + columna, z.y0 + fila);
            let a = u32::from(t[3]);
            if viejo.contiene(x, y) {
                // El usuario autorizó reemplazar toda esta región, incluido el
                // borde tenue de los glifos. No clasificar el contraste como tinta.
                p.copy_from_slice(&modelo.color(x, y));
            } else if a != 0 && p != modelo.color(x, y) {
                return Err(format!(
                    "El texto nuevo toca un píxel protegido en ({x}, {y}). Ajusta su tamaño o posición."
                ));
            }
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
    for (i, t) in texto.chunks_exact(4).enumerate() {
        let (x, y) = (z.x0 + i % z.ancho(), z.y0 + i / z.ancho());
        if !viejo.contiene(x, y) && t[3] == 0 {
            let k = (y * w + x) * 4;
            if out[k..k + 4] != f.muestras[k..k + 4] {
                return Err(format!("Cambió un píxel protegido en ({x}, {y})."));
            }
        }
    }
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
    #[test]
    fn reconstruye_degradado_16_bits_sin_mover_una_muestra_exterior() {
        let (w, h) = (18, 16);
        let z = Zona {
            x0: 3,
            y0: 3,
            x1: 14,
            y1: 13,
        };
        let limpio: Vec<u16> = (0..w * h)
            .flat_map(|i| {
                let (x, y) = ((i % w) as u16, (i / w) as u16);
                [
                    30000 + 380 * x + 392 * y,
                    40000 + 688 * y,
                    44000 + 500 * x,
                    65535,
                ]
            })
            .collect();
        let mut cubierto = limpio.clone();
        cubierto[(7 * w + 8) * 4..(7 * w + 8) * 4 + 3].fill(100);
        let mut b = Vec::new();
        let mut e = png::Encoder::new(&mut b, w as u32, h as u32);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Sixteen);
        let mut wr = e.write_header().unwrap();
        wr.write_image_data(
            &cubierto
                .iter()
                .flat_map(|s| s.to_be_bytes())
                .collect::<Vec<_>>(),
        )
        .unwrap();
        wr.finish().unwrap();
        let f = FuenteRaster::abrir(&b).unwrap();
        let modelo = fondo(&f, z).unwrap();
        assert_eq!(modelo.nombre(), "degradado lineal");
        let out = componer(&f, z, z, &vec![0; z.ancho() * z.alto() * 4], modelo).unwrap();
        assert_eq!(out, limpio);
        assert_eq!(verificar(&cubierto, &out, w, h, z).unwrap(), 1);
    }

    #[test]
    fn limpia_borde_tenue_y_protege_un_adorno_dentro_del_recuadro() {
        let (w, h) = (20usize, 12usize);
        let z = Zona {
            x0: 4,
            y0: 3,
            x1: 16,
            y1: 9,
        };
        let viejo = Zona {
            x0: 6,
            y0: 4,
            x1: 9,
            y1: 7,
        };
        let mut pixeles = vec![230u8; w * h * 3];
        let tenue = 5 * w + 7;
        let adorno = 6 * w + 13;
        pixeles[tenue * 3..tenue * 3 + 3].fill(228);
        pixeles[adorno * 3..adorno * 3 + 3].fill(70);
        let mut bytes = Vec::new();
        let mut e = png::Encoder::new(&mut bytes, w as u32, h as u32);
        e.set_color(png::ColorType::Rgb);
        let mut wr = e.write_header().unwrap();
        wr.write_image_data(&pixeles).unwrap();
        wr.finish().unwrap();
        let f = FuenteRaster::abrir(&bytes).unwrap();
        let m = fondo(&f, z).unwrap();
        let mut tinta = vec![0; z.ancho() * z.alto() * 4];
        let salida = componer(&f, z, viejo, &tinta, m).unwrap();
        let mut esperado = f.muestras.clone();
        esperado[tenue * 4..tenue * 4 + 3].fill(230);
        assert_eq!(salida, esperado);
        let i = ((6 - z.y0) * z.ancho() + 13 - z.x0) * 4;
        tinta[i + 3] = 1;
        assert!(
            componer(&f, z, viejo, &tinta, m)
                .unwrap_err()
                .contains("protegido")
        );
        tinta[i + 3] = 0;
        tinta[i - 1] = 255;
        let salida = componer(&f, z, viejo, &tinta, m).unwrap();
        assert_eq!(&salida[adorno * 4..adorno * 4 + 4], &[70, 70, 70, 255]);
        assert_eq!(&salida[(adorno - 1) * 4..adorno * 4], &[0, 0, 0, 255]);
    }
}

#[cfg(test)]
mod pruebas_degradado_tenue {
    use super::*;

    #[test]
    fn degradado_tenue_admite_tinta_limpia_pero_bloquea_adorno() {
        let z = Zona { x0: 3, y0: 3, x1: 6, y1: 8 };
        let viejo = Zona { x0: 4, y0: 5, x1: 5, y1: 6 };
        for prof in [8, 16] {
            let k = if prof == 16 { 257u16 } else { 1 };
            for adorno in [false, true] {
                let mut muestras: Vec<u16> = (0..100)
                    .flat_map(|i| [(220 + i % 10) * k; 3].into_iter().chain([255 * k]))
                    .collect();
                muestras[216..219].fill(20 * k);
                if adorno {
                    muestras[220..223].fill(170 * k);
                }
                let mut bytes = Vec::new();
                let mut e = png::Encoder::new(&mut bytes, 10, 10);
                e.set_color(png::ColorType::Rgba);
                let data = if prof == 16 {
                    e.set_depth(png::BitDepth::Sixteen);
                    muestras.iter().flat_map(|v| v.to_be_bytes()).collect::<Vec<_>>()
                } else {
                    muestras.iter().map(|&v| v as u8).collect()
                };
                let mut w = e.write_header().unwrap();
                w.write_image_data(&data).unwrap();
                w.finish().unwrap();
                let f = FuenteRaster::abrir(&bytes).unwrap();
                let m = fondo(&f, z).unwrap();
                let mut tinta = [0u8; 60];
                tinta[35] = 255;
                let result = componer(&f, z, viejo, &tinta, m);
                if adorno {
                    assert!(result.unwrap_err().contains("protegido"));
                } else {
                    let mut esperado = muestras;
                    esperado[216..219].fill(224 * k);
                    esperado[220..223].fill(0);
                    assert_eq!(result.unwrap(), esperado);
                }
            }
        }
    }
}
