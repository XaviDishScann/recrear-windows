//! Similitud entre recorte y muestras impresas. La posición en la lista de
//! resultados y el nombre comercial no intervienen en la medida.
use image::{GrayImage, imageops};
use recrear_texto::tess::Lector;
use std::collections::{BTreeMap, BTreeSet};

const LADO: usize = 48;
const MIN_TINTA: u8 = 76;
type Glifo = Vec<u8>;

#[derive(Default)]
pub(super) struct Linea {
    pub lectura: String,
    separados: Vec<Option<Glifo>>,
    simbolos: Vec<Option<Glifo>>,
}

#[derive(Default)]
pub(super) struct Patron(BTreeMap<char, Glifo>);

pub(super) struct Medida {
    pub valor: f64,
    pub letras: String,
    pub total: usize,
}

fn caracteres(s: &str) -> Vec<char> {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

// El píxel de fondo se estima en el perímetro tras componer sobre blanco.
// El módulo de la diferencia RGB admite tinta clara, oscura o de color.
fn tinta(bytes: &[u8]) -> Option<(GrayImage, Vec<u8>)> {
    let mut lector =
        image::ImageReader::with_format(std::io::Cursor::new(bytes), image::ImageFormat::Png);
    let mut limites = image::Limits::default();
    limites.max_image_width = Some(8192);
    limites.max_image_height = Some(2048);
    limites.max_alloc = Some(48 * 1024 * 1024);
    lector.limits(limites);
    let mut img = lector.decode().ok()?.into_rgba8();
    let (w, h) = img.dimensions();
    if w < 2 || h < 6 || w * h > 4_000_000 {
        return None;
    }
    let mut bordes = [Vec::new(), Vec::new(), Vec::new()];
    for (x, y, p) in img.enumerate_pixels_mut() {
        let alpha = u16::from(p[3]);
        p[3] = 255;
        for c in 0..3 {
            p[c] = 255 - (((255 - p[c] as u16) * alpha + 127) / 255) as u8;
            if x == 0 || x + 1 == w || y == 0 || y + 1 == h {
                bordes[c].push(p[c]);
            }
        }
    }
    let fondo = bordes.map(|mut v| {
        let i = v.len() / 2;
        *v.select_nth_unstable(i).1
    });
    let mut hist = [0usize; 256];
    let mut mask = GrayImage::from_fn(w, h, |x, y| {
        let p = img.get_pixel(x, y);
        let v = (0..3)
            .map(|c| p[c].abs_diff(fondo[c]))
            .max()
            .unwrap_or_default();
        hist[v as usize] += 1;
        image::Luma([v])
    });
    let mut suma = 0;
    let nivel = (0..=255).rev().find(|&i| {
        suma += hist[i];
        suma >= ((w * h) as usize / 400).max(8)
    })?;
    if nivel < 20 {
        return None;
    }
    let ruido = nivel / 16;
    for v in mask.as_mut() {
        *v = (((*v as usize).saturating_sub(ruido) * 255) / (nivel - ruido)).min(255) as u8;
    }
    Some((mask, img.into_raw()))
}

fn glifo(m: &GrayImage, a: u32, b: u32, c: u32, d: u32) -> Option<Glifo> {
    let (mut iz, mut der, mut sup, mut inf) = (m.width(), 0, m.height(), 0);
    for y in c..d.min(m.height()) {
        for x in a..b.min(m.width()) {
            if m[(x, y)][0] >= MIN_TINTA {
                iz = iz.min(x);
                der = der.max(x + 1);
                sup = sup.min(y);
                inf = inf.max(y + 1);
            }
        }
    }
    if der <= iz || inf < sup + 5 {
        return None;
    }
    let (w, h) = (der - iz, inf - sup);
    let k = (LADO as f64) / w.max(h) as f64;
    let tam = |n: u32| ((n as f64 * k).round() as u32).clamp(1, LADO as u32);
    let (nw, nh) = (tam(w), tam(h));
    let corte = imageops::crop_imm(m, iz, sup, w, h);
    let escalada = imageops::resize(&*corte, nw, nh, imageops::FilterType::Triangle);
    let mut matriz = vec![0u8; LADO * LADO];
    for (x, y, p) in escalada.enumerate_pixels() {
        let xx = (LADO - nw as usize) / 2 + x as usize;
        let yy = (LADO - nh as usize) / 2 + y as usize;
        matriz[yy * LADO + xx] = p[0];
    }
    Some(matriz)
}

impl Linea {
    pub fn leer(png: &[u8], lector: &mut Lector) -> Option<Self> {
        let (m, original) = tinta(png)?;
        let (w, h) = m.dimensions();
        let mut separados = vec![];
        let mut inicio = None;
        for x in 0..=w {
            let llena = x < w && (0..h).any(|y| m[(x, y)][0] >= MIN_TINTA);
            if llena {
                inicio.get_or_insert(x);
            } else if let Some(i) = inicio.take() {
                separados.push(glifo(&m, i, x, 0, h));
                if separados.len() > 160 {
                    return None;
                }
            }
        }
        if separados.is_empty() {
            return None;
        }
        let rgba: Vec<u8> = m
            .as_raw()
            .iter()
            .flat_map(|&a| [255 - a, 255 - a, 255 - a, 255])
            .collect();
        let mut lectura = String::new();
        let mut simbolos = vec![];
        let mut lineas = lector.leer(&rgba, w as usize, h as usize, 7);
        let contar = |v: &[recrear_texto::tess::Bloque]| {
            v.iter()
                .flat_map(|b| &b.paragraphs)
                .flat_map(|p| &p.lines)
                .flat_map(|l| &l.words)
                .map(|p| p.symbols.len())
                .sum::<usize>()
        };
        // En cifras ornamentales el modo línea puede dividir un glifo en
        // varios. Solo sustituir la lectura si coinciden los cortes de tinta.
        if contar(&lineas) != separados.len() {
            let alternativa = lector.leer(&original, w as usize, h as usize, 3);
            if contar(&alternativa) == separados.len() {
                lineas = alternativa;
            }
        }
        for linea in lineas
            .into_iter()
            .flat_map(|b| b.paragraphs)
            .flat_map(|p| p.lines)
        {
            for letra in linea.words.into_iter().flat_map(|w| w.symbols) {
                let ch = caracteres(&letra.text);
                if ch.len() != 1 {
                    return None;
                }
                if simbolos.len() >= 160 {
                    return None;
                }
                lectura.push(ch[0]);
                let r = letra.bbox;
                simbolos.push(glifo(
                    &m,
                    r.x0 as u32,
                    r.x1 as u32,
                    r.y0 as u32,
                    r.y1 as u32,
                ));
            }
        }
        Some(Self {
            lectura,
            separados,
            simbolos,
        })
    }

    fn piezas(&self, n: usize) -> Option<&[Option<Glifo>]> {
        if n == 0 || n > 160 {
            None
        } else if n == self.separados.len() {
            Some(&self.separados)
        } else if n == self.simbolos.len() {
            Some(&self.simbolos)
        } else {
            None
        }
    }

    pub fn valida(&self, texto: &str) -> bool {
        self.piezas(caracteres(texto).len()).is_some()
    }
}

impl Patron {
    pub fn extraer(pngs: &[Option<Vec<u8>>; 3], lector: &mut Lector) -> Self {
        let mut banco = BTreeMap::new();
        for (png, serie) in pngs.iter().zip([
            "ABCDEFGHIJKLMNOPQRSTUVWXYZ",
            "abcdefghijklmnopqrstuvwxyz",
            "0123456789",
        ]) {
            let Some(linea) = png.as_deref().and_then(|p| Linea::leer(p, lector)) else {
                continue;
            };
            let leidas = caracteres(&linea.lectura);
            let n = leidas.len();
            // Las fichas no especifican el contenido de las imágenes. Exigir
            // que el OCR confirme el orden de la serie antes de asignar letras.
            if n < 4 || n > serie.len() {
                continue;
            }
            let aciertos = leidas
                .iter()
                .copied()
                .zip(serie.chars())
                .filter(|(a, b)| a == b)
                .count();
            if 4 * aciertos < 3 * n {
                continue;
            }
            let Some(piezas) = linea.piezas(n) else {
                continue;
            };
            for ((c, real), g) in serie.chars().zip(leidas).zip(piezas) {
                if c == real
                    && let Some(im) = g
                {
                    banco.insert(c, im.clone());
                }
            }
        }
        Self(banco)
    }

    pub fn vacio(&self) -> bool {
        self.0.is_empty()
    }

    pub fn comparar(&self, linea: &Linea, texto: &str) -> Option<Medida> {
        let original = caracteres(texto);
        let piezas = linea.piezas(original.len())?;
        let mut letras = BTreeMap::<char, (f64, usize)>::new();
        let mut total = BTreeSet::new();
        for (ch, g) in original.into_iter().zip(piezas) {
            if !ch.is_alphanumeric() {
                continue;
            }
            total.insert(ch);
            if let (Some(x), Some(y)) = (g, self.0.get(&ch)) {
                if let Some(s) = similitud(x, y) {
                    let par = letras.entry(ch).or_default();
                    par.0 += s;
                    par.1 += 1;
                }
            }
        }
        if letras.is_empty() {
            return None;
        }
        // Los caracteres repetidos no reciben más peso que los demás.
        let valor =
            letras.values().map(|(v, n)| v / (*n as f64)).sum::<f64>() / letras.len() as f64;
        Some(Medida {
            valor,
            letras: letras.keys().collect(),
            total: total.len(),
        })
    }
}

/// Dice suave. Al sumar cuadrados se evita inflar el parecido con el fondo vacío.
fn similitud(a: &[u8], b: &[u8]) -> Option<f64> {
    if a.len() != b.len() {
        return None;
    }
    let (mut num, mut den) = (0u64, 0u64);
    for (&x, &y) in a.iter().zip(b) {
        let (x, y) = (x as u64, y as u64);
        num += 2 * x * y;
        den += x * x + y * y;
    }
    (den != 0).then(|| num as f64 / den as f64)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_fondo_vacio_no_suma() {
        assert_eq!(similitud(&[0, 0], &[0, 0]), None);
        assert_eq!(similitud(&[1, 0], &[0, 1]), Some(0.0));
        assert_eq!(similitud(&[25, 85], &[25, 85]), Some(1.0));
        assert_eq!(similitud(&[10], &[20]), Some(0.8));
    }

    #[test]
    fn recuento_y_peso_por_letra() {
        let g = Some(vec![1, 0]);
        let o = Linea {
            lectura: String::new(),
            separados: vec![g.clone(); 4],
            simbolos: vec![],
        };
        let p = Patron(BTreeMap::from([('a', vec![1, 0]), ('b', vec![0, 1])]));
        let r = p.comparar(&o, "aabc").unwrap();
        assert_eq!((r.valor, r.letras.as_str(), r.total), (0.5, "ab", 3));
        assert!(p.comparar(&o, "bbbbbb").is_none());
        assert!(p.comparar(&o, "AAAA").is_none());
    }

    #[test]
    #[ignore = "Requiere las seis muestras PNG públicas de la documentación de WhatFontIs"]
    fn muestras_publicas() {
        let dir = std::path::PathBuf::from(std::env::var_os("RECREAR_PRUEBA_WFI").unwrap());
        let mut lector =
            Lector::nuevo(&crate::trabajo::carpetas_texto().1.to_string_lossy(), "eng").unwrap();
        let cargar = |inicio: usize| {
            std::array::from_fn::<_, 3, _>(|i| {
                Some(std::fs::read(dir.join(format!("publica{}.png", inicio + i))).unwrap())
            })
        };
        let a = cargar(0);
        let b = cargar(3);
        let pa = Patron::extraer(&a, &mut lector);
        let pb = Patron::extraer(&b, &mut lector);
        for (actual, propio, alterno) in [(&a, &pa, &pb), (&b, &pb, &pa)] {
            for (idx, png) in actual.iter().enumerate() {
                let l = Linea::leer(png.as_ref().unwrap(), &mut lector).unwrap();
                let texto = match idx {
                    0 if std::ptr::eq(actual, &a) => "ABCDEFGHIJKL",
                    0 => "ABCDEFGHIJKLM",
                    1 => "abcdefghijklm",
                    _ => "0123456789",
                };
                let mismo = propio.comparar(&l, texto).unwrap();
                let otro = alterno.comparar(&l, texto).unwrap();
                println!(
                    "{} {} / {} . {:.3} frente a {:.3}",
                    l.lectura, mismo.letras, otro.letras, mismo.valor, otro.valor
                );
                assert!(mismo.valor > otro.valor && otro.valor >= 0.0);
                assert_eq!(mismo.valor, 1.0);
            }
        }
    }
}
