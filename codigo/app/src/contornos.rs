//! Partición del plano sin fondo, mapa de bits ni capa superpuesta.
//! Un grupo por zona. Dentro de la zona, los componentes de cada tinta
//! comparten un trazado. Los huecos se describen con la regla par-impar.
use crate::regiones::{etiquetas, seguir};
use std::{collections::HashSet, fmt::Write};

pub struct Particion {
    pub svg: Vec<u8>,
    pub mapa: Vec<u32>,
    pub grupos: usize,
    pub trazados: usize,
    pub aislados: usize,
    pub tintas: usize,
}

fn vecinos(i: usize, w: usize, n: usize) -> impl Iterator<Item = usize> {
    [
        i.wrapping_sub(w),
        i + w,
        if i % w > 0 { i - 1 } else { n },
        if i % w + 1 < w { i + 1 } else { n },
    ]
    .into_iter()
    .filter(move |&j| j < n)
}
fn distancia(a: u32, b: u32) -> u32 {
    let d = |s: u32| ((a >> s) & 255).abs_diff((b >> s) & 255);
    3 * d(16).pow(2) + 6 * d(8).pow(2) + 2 * d(0).pow(2)
}

// Anclar las regiones existentes. Primero se emparejan los vecinos de
// menor contraste. Una vez fijado un par, ninguno de sus miembros vuelve
// a cambiar. Una única región de un píxel solo es posible en un lienzo 1×1.
fn fusionar(c: &mut [u32], z: &[u32], w: usize) {
    let n = c.len();
    let mut fijo = vec![false; n];
    let mut orden = Vec::new();
    for i in 0..n {
        let d = vecinos(i, w, n)
            .filter(|&j| z[i] == z[j])
            .map(|j| distancia(c[i], c[j]))
            .min();
        if let Some(d) = d {
            if d == 0 {
                fijo[i] = true
            } else {
                orden.push((d, i as u32))
            }
        }
    }
    orden.sort_unstable();
    for (_, k) in orden {
        let i = k as usize;
        if fijo[i] {
            continue;
        }
        if let Some(j) = vecinos(i, w, n)
            .filter(|&j| z[i] == z[j])
            .min_by_key(|&j| (distancia(c[i], c[j]), !fijo[j]))
        {
            c[i] = c[j];
            fijo[i] = true;
            fijo[j] = true;
        }
    }
}

pub fn trazar(im: &[u8], w: usize, h: usize, compactar: bool) -> Result<Particion, String> {
    let zonas = etiquetas(im, w, h)?;
    construir(im, w, h, zonas, compactar)
}

/// Colores repetidos en zonas distantes comparten el mismo trazado.
/// Las agrupaciones son de tintas, no de objetos espaciales. El tono exacto
/// permanece en cada trazado. No se cuantizan los píxeles.
pub fn por_tinta(im: &[u8], w: usize, h: usize) -> Result<Particion, String> {
    let n = w.checked_mul(h).ok_or("Dimensiones no válidas")?;
    if n == 0 || n > 5_000_000 || im.len() != 4 * n {
        return Err("El trazado por tintas admite hasta cinco millones de píxeles.".into());
    }
    let zonas = im
        .chunks_exact(4)
        .map(|p| (u32::from(p[0] >> 4) << 8) | (u32::from(p[1] >> 4) << 4) | u32::from(p[2] >> 4))
        .collect();
    construir(im, w, h, zonas, false)
}

fn construir(
    im: &[u8],
    w: usize,
    h: usize,
    zonas: Vec<u32>,
    compactar: bool,
) -> Result<Particion, String> {
    let n = w * h;
    let mut colores: Vec<u32> = im
        .chunks_exact(4)
        .map(|q| u32::from_be_bytes([0, q[0], q[1], q[2]]))
        .collect();
    if compactar {
        fusionar(&mut colores, &zonas, w);
    }
    let tintas = colores.iter().copied().collect::<HashSet<_>>().len();
    let claves: Vec<u64> = zonas
        .into_iter()
        .zip(colores)
        .map(|(z, c)| ((z as u64) << 24) | c as u64)
        .collect();
    let mut bordes = vec![0u8; n];
    let mut orden = Vec::new();
    let mut aislados = 0;
    for (i, &c) in claves.iter().enumerate() {
        let mut b = 0;
        if i < w || claves[i - w] != c {
            b |= 1;
        }
        if i % w + 1 == w || claves[i + 1] != c {
            b |= 2;
        }
        if i + w >= n || claves[i + w] != c {
            b |= 4;
        }
        if i % w == 0 || claves[i - 1] != c {
            b |= 8;
        }
        if b == 15 {
            aislados += 1;
        }
        if b != 0 {
            bordes[i] = b;
            orden.push(i as u32);
        }
    }
    // Orden estable por zona, tinta e índice. Cada lado se consume una vez.
    orden.sort_unstable_by_key(|&i| (claves[i as usize], i));
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">"#
    );
    let (mut grupos, mut trazados) = (0, 0);
    let mut nombres = vec![0u32; n.max(4096)];
    let mut clave = u64::MAX;
    for k in orden {
        let i = k as usize;
        while bordes[i] != 0 {
            let actual = claves[i];
            if actual != clave {
                if trazados != 0 {
                    svg.push_str("\"/>");
                }
                if actual >> 24 != clave >> 24 {
                    if grupos != 0 {
                        svg.push_str("</g>");
                    }
                    grupos += 1;
                    nombres[(actual >> 24) as usize] = grupos as u32;
                    write!(svg, "\n<g id=\"zona{grupos}\">").unwrap();
                }
                trazados += 1;
                write!(
                    svg,
                    "<path fill=\"#{:06X}\" fill-rule=\"evenodd\" d=\"",
                    actual & 0xffffff
                )
                .unwrap();
                clave = actual;
            }
            let dir = bordes[i].trailing_zeros() as usize;
            let puntos = seguir(&mut bordes, &claves, w, h, i, dir)?;
            let [mut x, mut y] = puntos[0];
            write!(svg, "M{} {}", x as u32, y as u32).unwrap();
            for &[a, b] in &puntos[1..] {
                if x != a {
                    write!(svg, "H{}", a as u32).unwrap();
                } else if y != b {
                    write!(svg, "V{}", b as u32).unwrap();
                }
                x = a;
                y = b;
            }
            svg.push('Z');
        }
    }
    svg.push_str("\"/></g>\n</svg>");
    Ok(Particion {
        mapa: claves
            .into_iter()
            .map(|v| nombres[(v >> 24) as usize])
            .collect(),
        svg: svg.into_bytes(),
        grupos,
        trazados,
        aislados,
        tintas,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::{
        nativa::{Cambio, Cambios},
        trabajo::*,
    };
    #[test]
    fn paleta_une_tintas_distantes_sin_mezclar_los_tonos() {
        let p = [
            [255, 255, 255, 255],
            [254, 255, 255, 255],
            [0, 0, 0, 255],
            [255, 255, 255, 255],
        ]
        .concat();
        let r = por_tinta(&p, 4, 1).unwrap();
        assert_eq!(r.trazados, 3);
        assert_eq!(r.grupos, 2);
        assert_eq!(r.mapa[0], r.mapa[3]);
        assert_eq!(r.mapa[0], r.mapa[1]);
        assert_ne!(r.mapa[0], r.mapa[2]);
        assert_eq!(pintar_con_resvg(&r.svg, 4, 1).unwrap(), p);
    }
    #[test]
    fn se_mueve_una_zona_sin_una_segunda_copia_debajo() {
        let (w, h) = (32, 28);
        let mut pix = vec![255; 4 * w * h];
        for y in 4..24 {
            for x in 4..19 {
                if (7..12).contains(&x) && (8..15).contains(&y) {
                    continue;
                }
                let i = 4 * (w * y + x);
                pix[i..i + 3].copy_from_slice(&[120 + (x % 3) as u8, 21, 40]);
            }
        }
        let p = png_rgba(w, h, &pix).unwrap();
        let doc = abrir_bytes("fuente.png", &p, 0).unwrap();
        // El propio motor impone el modo sin corrección.
        let r = recrear(&doc, Motor::Contornos, Modo::Exacta).unwrap();
        assert_eq!(r.pintado, pix);
        assert!(r.exacta.is_none() && r.corregidos == 0 && r.modo == Modo::Formas);
        let Some(Escena::Contornos { mapa, .. }) = &r.escena else {
            panic!()
        };
        let entrada = abrir_bytes_nivel("zonas.svg", &r.svg, 0, 1).unwrap();
        assert_eq!((entrada.im.w, entrada.im.h), (w, h));
        assert_eq!(entrada.im.w * entrada.im.h, mapa.len());
        assert_eq!(entrada.im.rgba, pix);
        let svg = entrada.nativa.unwrap();
        let objetos = svg.objetos().unwrap();
        let seleccionado = mapa[6 * w + 6];
        let id = format!("zona{seleccionado}");
        let i = objetos.iter().position(|o| o.id == id).unwrap();
        let mut cambios = Cambios::new();
        cambios.insert(
            i,
            Cambio {
                dx: 8.,
                dy: 0.,
                texto: None,
            },
        );
        let copia = svg.aplicar(&cambios).unwrap();
        let movida = pintar_con_resvg(&copia, w as u32, h as u32).unwrap();
        let vuelta = abrir_bytes_nivel("copia.svg", &copia, 0, 1).unwrap();
        assert_eq!((vuelta.im.w, vuelta.im.h), (w, h));
        assert_eq!(vuelta.im.rgba, movida);
        // La zona de origen queda vacía y los otros grupos conservan su orden de apilado.
        assert_eq!(&movida[4 * (6 * w + 6)..4 * (6 * w + 6) + 3], &[255; 3]);
        assert_eq!(
            &movida[4 * (6 * w + 14)..4 * (6 * w + 14) + 3],
            &[120, 21, 40]
        );
        assert_eq!(&movida[0..4], &pix[0..4]);
        assert_eq!(svg.original(), &r.svg);
        assert!(zip(&doc, &r).is_some());
    }
    #[test]
    fn sin_huecos_ni_fondo_y_sin_aislados_en_compacto() {
        for (w, h) in [(1, 1), (1, 45), (99, 1), (43, 27), (59, 61)] {
            let im: Vec<u8> = (0..w * h)
                .flat_map(|i| {
                    let tono = if i % 5 == 0 || i % 9 == 1 {
                        0
                    } else {
                        (i * 137 % 251) as u8
                    };
                    [tono, 100, 60, 255]
                })
                .collect();
            for compactar in [false, true] {
                let c = trazar(&im, w, h, compactar).unwrap();
                let v = pintar_con_resvg(&c.svg, w as u32, h as u32).unwrap();
                assert!(c.mapa.iter().all(|&i| i >= 1 && i as usize <= c.grupos));
                if !compactar {
                    assert_eq!(v, im);
                } else if w * h > 1 {
                    assert_eq!(c.aislados, 0);
                }
            }
        }
    }
}
