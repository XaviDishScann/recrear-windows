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
