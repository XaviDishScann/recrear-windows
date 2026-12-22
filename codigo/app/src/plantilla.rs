//! Fondo estimado de capturas con idéntica escala y orientación.
//! Solo traslaciones enteras. Nunca sintetizar colores ni rellenar huecos sin consenso.
use crate::trabajo;
use rayon::prelude::*;
use std::path::PathBuf;

pub struct Fondo {
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<u8>,
    pub offsets: Vec<(i32, i32)>,
    pub sin_acuerdo: usize,
}

fn diferencia(a: &[u8], b: &[u8]) -> u8 {
    a[0].abs_diff(b[0])
        .max(a[1].abs_diff(b[1]))
        .max(a[2].abs_diff(b[2]))
}
fn alinear(w: usize, h: usize, a: &[u8], b: &[u8]) -> Result<(i32, i32), String> {
    let r = 16.min(w.min(h) / 6);
    if r < 3 {
        return Err("Las capturas son demasiado pequeñas.".into());
    }
    let mut puntos = Vec::new();
    let mut esquinas = Vec::new();
    // Los blancos de los márgenes no votan. Comparar en bordes del primer documento.
    let salto = ((w * h / 1_000_000) as f64).sqrt().ceil().max(1.) as usize;
    for y in (r..h - r - 1).step_by(salto) {
        for x in (r..w - r - 1).step_by(salto) {
            let k = 4 * (y * w + x);
            if diferencia(&a[k..], &a[k + 4..]).max(diferencia(&a[k..], &a[k + 4 * w..])) >= 24 {
                puntos.push(k);
                if diferencia(&a[k..], &a[k + 4..]).min(diferencia(&a[k..], &a[k + 4 * w..])) >= 24
                {
                    esquinas.push(k);
                }
            }
        }
    }
    // Priorizar esquinas frente a bordes rectos que repiten la misma señal.
    if esquinas.len() >= 96 {
        puntos = esquinas;
    }
    if puntos.len() < 48 {
        return Err("Faltan bordes para comprobar el registro.".into());
    }
    let cada = puntos.len().div_ceil(3072);
    let puntos: Vec<_> = puntos.into_iter().step_by(cada).collect();
    let r = r as i32;
    let mut costes: Vec<_> = (-r..=r)
        .into_par_iter()
        .flat_map_iter(|dy| {
            let puntos = &puntos;
            (-r..=r).map(move |dx| {
                let salto = (dy as isize * w as isize + dx as isize) * 4;
                let mut suma = 0u32;
                let mut buenos = 0usize;
                for &i in puntos {
                    let j = (i as isize + salto) as usize;
                    // Comprobar los dos lados del borde. Un color común en el
                    // fondo no puede votar por una alineación sin el mismo borde.
                    let d = diferencia(&a[i..], &b[j..])
                        .max(diferencia(&a[i + 4..], &b[j + 4..]))
                        .max(diferencia(&a[i + 4 * w..], &b[j + 4 * w..]));
                    suma += d.min(48) as u32;
                    buenos += usize::from(d <= 16);
                }
                (suma, (dx, dy), buenos)
            })
        })
        .collect();
    costes.sort_unstable();
    let (error, offset, n) = costes[0];
    // Exigir además mayoría sobre una retícula independiente que incluye el fondo.
    let mut aciertos = 0;
    let mut total = 0;
    for y in (r as usize..h - r as usize).step_by((h / 70).max(1)) {
        for x in (r as usize..w - r as usize).step_by((w / 70).max(1)) {
            let i = 4 * (w * y + x);
            let j = 4 * (w * (y as i32 + offset.1) as usize + (x as i32 + offset.0) as usize);
            aciertos += usize::from(diferencia(&a[i..], &b[j..]) <= 16);
            total += 1;
        }
    }
    if aciertos * 2 <= total
        || n * 5 <= puntos.len()
        || costes[1].0 <= error + puntos.len() as u32 / 2
    {
        return Err(
            "No hay un desplazamiento único y fiable. Revisa escala, giro y contenido.".into(),
        );
    }
    Ok(offset)
}

pub fn estimar(w: usize, h: usize, paginas: &[Vec<u8>]) -> Result<Fondo, String> {
    if !(3..=9).contains(&paginas.len())
        || w == 0
        || h == 0
        || w.checked_mul(h)
            .and_then(|p| p.checked_mul(4))
            .is_none_or(|n| paginas.iter().any(|p| p.len() != n))
    {
        return Err("Se necesitan de 3 a 9 copias del mismo tamaño.".into());
    }
    let mut offsets = vec![(0, 0)];
    for b in &paginas[1..] {
        offsets.push(alinear(w, h, &paginas[0], b)?)
    }
    let mut rgba = vec![0u8; w * h * 4];
    rgba.par_chunks_exact_mut(4)
        .enumerate()
        .for_each(|(i, out)| {
            let mut colores = [[0u8; 3]; 9];
            let mut n = 0;
            for (p, &(dx, dy)) in paginas.iter().zip(&offsets) {
                let x = (i % w) as i32 + dx;
                let y = (i / w) as i32 + dy;
                if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
                    continue;
                }
                let j = (y as usize * w + x as usize) * 4;
                colores[n].copy_from_slice(&p[j..j + 3]);
                n += 1;
            }
            // Medoide con mayoría absoluta sobre el conjunto completo.
            let mut mejor = 0;
            let mut coste = u32::MAX;
            for c in &colores[..n] {
                let mut votos = 0;
                let mut total = 0;
                for q in &colores[..n] {
                    let d = diferencia(c, q);
                    votos += usize::from(d <= 6);
                    total += d.min(12) as u32;
                }
                if votos > mejor || votos == mejor && total < coste {
                    mejor = votos;
                    coste = total;
                    out[..3].copy_from_slice(c);
                }
                if votos == n && total == 0 {
                    break;
                }
            }
            if mejor > paginas.len() / 2 {
                out[3] = 255
            } else {
                out.fill(0)
            }
        });
    let sin_acuerdo = rgba.chunks_exact(4).filter(|p| p[3] == 0).count();
    Ok(Fondo {
        w,
        h,
        rgba,
        offsets,
        sin_acuerdo,
    })
}

pub fn cargar(archivos: &[PathBuf]) -> Result<Fondo, String> {
    if !(3..=9).contains(&archivos.len()) {
        return Err("Selecciona de 3 a 9 imágenes.".into());
    }
    let mut paginas = Vec::new();
    let mut tam = None;
    for path in archivos {
        let d = trabajo::abrir(path)?;
        let dimensiones = (d.im.w, d.im.h);
        if d.paginas != 1 || tam.is_some_and(|t| t != dimensiones) {
            return Err("Usa capturas de una página con idénticas dimensiones.".into());
        }
        if d.im.rgba.len() * (archivos.len() + 1) > 768 * 1024 * 1024 {
            return Err("El lote ocupa más de 768 MiB. Reduce el número de capturas.".into());
        }
        tam = Some(dimensiones);
        paginas.push(d.im.rgba);
    }
    let (w, h) = tam.unwrap();
    estimar(w, h, &paginas)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recupera_fondo_y_rechaza_sin_evidencia() {
        let w = 144;
        let h = 112;
        let fondo: Vec<_> = (0..w * h)
            .flat_map(|i| {
                let c = ((i * 31 + i * i * 5 + i / 73) % 251) as u8;
                [c, c, c, 255]
            })
            .collect();
        let mut capturas = Vec::new();
        let offsets = [(0, 0), (3, -2), (-5, 1), (2, 3), (-1, -4)];
        for (i, (dx, dy)) in offsets.iter().copied().enumerate() {
            let mut p = vec![255; w * h * 4];
            for y in 8..h - 8 {
                for x in 8..w - 8 {
                    let j = (y * w + x) * 4;
                    let k = (((y as i32 + dy) as usize) * w + (x as i32 + dx) as usize) * 4;
                    p[k..k + 4].copy_from_slice(&fondo[j..j + 4]);
                    if (x / 20) % 5 == i {
                        p[k..k + 3].fill(0)
                    }
                    if x == 45 && y == 45 {
                        p[k..k + 3].fill(i as u8 * 45)
                    }
                }
            }
            capturas.push(p);
        }
        let r = estimar(w, h, &capturas).unwrap();
        assert_eq!(r.offsets, offsets);
        for y in 8..h - 8 {
            for x in 8..w - 8 {
                let k = (y * w + x) * 4;
                if x == 45 && y == 45 {
                    assert_eq!(r.rgba[k + 3], 0)
                } else {
                    assert_eq!(r.rgba[k..k + 4], fondo[k..k + 4])
                }
            }
        }
        assert!(estimar(w, h, &vec![vec![255; w * h * 4]; 3]).is_err());
    }
}
