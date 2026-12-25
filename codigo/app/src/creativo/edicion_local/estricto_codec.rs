//! Lectura de las muestras sin convertir el perfil ni premultiplicar alfa.
use image::{DynamicImage, ImageDecoder, metadata::Orientation};
use std::io::{Cursor, Write};

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";
const MAX_META: usize = 8 * 1024 * 1024;
type Bloque = ([u8; 4], Vec<u8>);

pub(super) struct FuenteRaster {
    pub(super) ancho: u32,
    pub(super) alto: u32,
    pub(super) profundidad: u8,
    pub(super) muestras: Vec<u16>,
    gris: bool,
    color: Vec<Bloque>,
}

fn error(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn pixeles(w: u32, h: u32) -> Result<usize, String> {
    (w as usize)
        .checked_mul(h as usize)
        .filter(|&n| n > 0 && n <= 12_000_000 && w <= 24000 && h <= 24000)
        .ok_or_else(|| "Tamaño no admitido: máximo 12 megapíxeles y 24.000 px por lado.".into())
}

fn perfil(icc: &[u8], gris: bool) -> Result<(), String> {
    let espacio = if gris { b"GRAY" } else { b"RGB " };
    if icc.len() > MAX_META || icc.get(16..20) != Some(espacio) || icc.get(36..40) != Some(b"acsp")
    {
        return Err("El perfil ICC no es compatible con esta copia PNG.".into());
    }
    Ok(())
}

// Copia solo bloques que siguen teniendo el mismo significado tras expansión.
fn metadatos(bytes: &[u8]) -> Result<Vec<Bloque>, String> {
    let mut resto = bytes.get(8..).ok_or("PNG incompleto.")?;
    let mut color = Vec::new();
    let mut total = 0usize;
    let mut idat = false;
    while resto.len() >= 12 {
        let n = u32::from_be_bytes(resto[..4].try_into().unwrap()) as usize;
        let k: [u8; 4] = resto[4..8].try_into().unwrap();
        let fin = n.checked_add(12).ok_or("Bloque demasiado grande.")?;
        let d = resto.get(8..fin - 4).ok_or("Bloque incompleto.")?;
        let crc = u32::from_be_bytes(
            resto
                .get(fin - 4..fin)
                .ok_or("Bloque incompleto.")?
                .try_into()
                .unwrap(),
        );
        resto = &resto[fin..];
        match &k {
            b"acTL"|b"fcTL"|b"fdAT" => return Err("PNG animado no admitido.".into()),
            b"sBIT"|b"bKGD" => return Err("El PNG declara profundidad significativa o color de fondo que este modo aún no conserva.".into()),
            b"eXIf" => {
                if Orientation::from_exif_chunk(d).is_some_and(|v|v!=Orientation::NoTransforms) {
                    return Err("No se puede conservar esta orientación EXIF en la copia.".into());
                }
            }
            b"IDAT" => idat=true,
            b"IEND" if idat && n==0 && resto.is_empty() => return Ok(color),
            b"IEND" => return Err("Final PNG no admitido.".into()),
            b"iCCP"|b"sRGB"|b"gAMA"|b"cHRM"|b"cICP"|b"mDCV"|b"cLLI"|b"pHYs" => {
                total=total.saturating_add(n);
                if idat || total>MAX_META || color.iter().any(|(t,_)|t==&k) {
                    return Err("Metadatos de color o resolución duplicados, grandes o fuera de orden.".into());
                }
                let mut c=flate2::Crc::new(); c.update(&k);c.update(d);
                if c.sum()!=crc {return Err("CRC inválido en metadatos PNG.".into());}
                color.push((k,d.to_vec()));
            }
            _=>(),
        }
    }
    Err("Falta el final PNG.".into())
}

impl FuenteRaster {
    pub(super) fn abrir(bytes: &[u8]) -> Result<Self, String> {
        if bytes.starts_with(PNG) {
            Self::png(bytes)
        } else if bytes.starts_with(b"\xff\xd8\xff") {
            Self::jpeg(bytes)
        } else {
            Err("Este modo admite PNG, JPG o JPEG.".into())
        }
    }
    fn png(bytes: &[u8]) -> Result<Self, String> {
        let color = metadatos(bytes)?;
        let mut dec = png::Decoder::new(Cursor::new(bytes));
        dec.set_transformations(png::Transformations::EXPAND);
        let mut r = dec.read_info().map_err(error)?;
        let n = pixeles(r.info().width, r.info().height)?;
        if color.iter().any(|(k, _)| k == b"iCCP") {
            if color.iter().any(|(k, _)| k == b"sRGB") {
                return Err("El PNG contiene dos perfiles de color incompatibles.".into());
            }
            let gray = matches!(
                r.info().color_type,
                png::ColorType::Grayscale | png::ColorType::GrayscaleAlpha
            );
            perfil(
                r.info()
                    .icc_profile
                    .as_deref()
                    .ok_or("Perfil PNG no legible.")?,
                gray,
            )?;
        }
        let mut b = vec![
            0;
            r.output_buffer_size()
                .filter(|&x| x <= n * 8)
                .ok_or("Búfer PNG demasiado grande.")?
        ];
        let i = r.next_frame(&mut b).map_err(error)?;
        r.finish().map_err(error)?;
        let profundidad = match i.bit_depth {
            png::BitDepth::Eight => 8,
            png::BitDepth::Sixteen => 16,
            _ => return Err("Profundidad PNG no admitida.".into()),
        };
        use png::ColorType::*;
        let (gris, canales) = match i.color_type {
            Grayscale => (true, 1),
            GrayscaleAlpha => (true, 2),
            Rgb => (false, 3),
            Rgba => (false, 4),
            _ => return Err("No se pudo expandir la paleta PNG.".into()),
        };
        let (paso, alfa) = if profundidad == 16 {
            (2, 65535)
        } else {
            (1, 255)
        };
        let mut muestras = Vec::with_capacity(n * 4);
        for p in b[..i.buffer_size()].chunks_exact(canales * paso) {
            let m = |j| {
                if paso == 1 {
                    u16::from(p[j])
                } else {
                    u16::from_be_bytes([p[2 * j], p[2 * j + 1]])
                }
            };
            muestras.extend_from_slice(&match canales {
                1 => [m(0), m(0), m(0), alfa],
                2 => [m(0), m(0), m(0), m(1)],
                3 => [m(0), m(1), m(2), alfa],
                _ => [m(0), m(1), m(2), m(3)],
            });
        }
        Ok(Self {
            ancho: i.width,
            alto: i.height,
            profundidad,
            muestras,
            gris,
            color,
        })
    }
    fn jpeg(bytes: &[u8]) -> Result<Self, String> {
        let mut dec = image::codecs::jpeg::JpegDecoder::new(Cursor::new(bytes)).map_err(error)?;
        let (ancho, alto) = dec.dimensions();
        pixeles(ancho, alto)?;
        if dec.orientation().map_err(error)? != Orientation::NoTransforms {
            return Err("Este JPG tiene orientación EXIF no admitida por el modo estricto.".into());
        }
        let gris = dec.color_type() == image::ColorType::L8;
        let mut color = Vec::new();
        if let Some(icc) = dec.icc_profile().map_err(error)? {
            perfil(&icc, gris)?;
            let mut z = flate2::write::ZlibEncoder::new(
                b"Recrear ICC\0\0".to_vec(),
                flate2::Compression::default(),
            );
            z.write_all(&icc).map_err(error)?;
            color.push((*b"iCCP", z.finish().map_err(error)?));
        }
        let muestras = DynamicImage::from_decoder(dec)
            .map_err(error)?
            .into_rgba8()
            .into_raw()
            .into_iter()
            .map(u16::from)
            .collect();
        Ok(Self {
            ancho,
            alto,
            profundidad: 8,
            muestras,
            gris,
            color,
        })
    }
    pub(super) fn codificar(&self, muestras: &[u16]) -> Result<Vec<u8>, String> {
        if muestras.len() != self.muestras.len() {
            return Err("Cambió el número de muestras.".into());
        }
        let mut datos = Vec::with_capacity(muestras.len() * usize::from(self.profundidad / 8));
        for p in muestras.chunks_exact(4) {
            if self.gris && (p[0] != p[1] || p[0] != p[2]) {
                return Err("Usa un texto en gris, negro o blanco para conservar el espacio gris de la fuente.".into());
            }
            let c: &[u16] = if self.gris { &[p[0], p[3]] } else { p };
            for &m in c {
                if self.profundidad == 16 {
                    datos.extend_from_slice(&m.to_be_bytes())
                } else {
                    datos.push(u8::try_from(m).map_err(error)?)
                }
            }
        }
        let mut salida = Vec::new();
        let mut e = png::Encoder::new(&mut salida, self.ancho, self.alto);
        e.set_color(if self.gris {
            png::ColorType::GrayscaleAlpha
        } else {
            png::ColorType::Rgba
        });
        e.set_depth(if self.profundidad == 16 {
            png::BitDepth::Sixteen
        } else {
            png::BitDepth::Eight
        });
        let mut w = e.write_header().map_err(error)?;
        for (k, d) in &self.color {
            w.write_chunk(png::chunk::ChunkType(*k), d).map_err(error)?;
        }
        w.write_image_data(&datos).map_err(error)?;
        w.finish().map_err(error)?;
        Ok(salida)
    }
    pub(super) fn verificar(&self, bytes: &[u8], muestras: &[u16]) -> Result<(), String> {
        if !bytes.starts_with(PNG) {
            return Err("La copia no es PNG.".into());
        }
        let v = Self::abrir(bytes)?;
        if (self.ancho, self.alto, self.profundidad, self.gris)
            != (v.ancho, v.alto, v.profundidad, v.gris)
            || self.color != v.color
            || v.muestras != muestras
        {
            return Err("El PNG reabierto difiere en muestras, color o dimensiones.".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn rgba16_recto_y_metadatos() {
        let f = FuenteRaster {
            ancho: 2,
            alto: 1,
            profundidad: 16,
            muestras: vec![32769, 1301, 93, 0, 65535, 0, 255, 4986],
            gris: false,
            color: vec![
                (*b"sRGB", vec![0]),
                (*b"pHYs", vec![0, 0, 46, 35, 0, 0, 46, 35, 1]),
            ],
        };
        let b = f.codificar(&f.muestras).unwrap();
        f.verificar(&b, &f.muestras).unwrap();
        let mut otra = f.muestras.clone();
        otra[3] = 1;
        assert!(f.verificar(&b, &otra).is_err());
    }
    #[test]
    fn jpeg_reabre_como_png_sin_recomprimir_sus_muestras() {
        let mut jpeg = Vec::new();
        let rgb: Vec<u8> = (0..16 * 16 * 3).map(|x| (x * 31 + x / 9) as u8).collect();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 89)
            .encode(&rgb, 16, 16, image::ExtendedColorType::Rgb8)
            .unwrap();
        let f = FuenteRaster::abrir(&jpeg).unwrap();
        assert_eq!(f.profundidad, 8);
        assert_eq!((f.ancho, f.alto), (16, 16));
        let mut parche = f.muestras.clone();
        parche[0] ^= 1;
        let salida = f.codificar(&parche).unwrap();
        f.verificar(&salida, &parche).unwrap();
        assert!(f.verificar(&salida, &f.muestras).is_err());
    }
}
