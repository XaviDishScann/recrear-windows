//! Si el contexto es totalmente monocromático o usa una sola rampa de
//! tinta, proyecta cada predicción de la red sobre esa misma recta RGB.
//! Una sola desviación en la parte visible devuelve el control a la
//! cuantización general. Nunca se consulta el contenido tapado.
type Paleta = (Vec<[u8; 3]>, Vec<i16>);

fn mcd(mut a: i32, mut b: i32) -> i32 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

pub(super) fn paleta(px: &[u8], mascara: &[u8], prediccion: &[f32]) -> Option<Paleta> {
    let visibles = || {
        px.chunks_exact(4)
            .zip(mascara)
            .filter(|(_, m)| **m == 0)
            .map(|(p, _)| p)
    };
    let rgb = |p: &[u8]| [p[0] as i32, p[1] as i32, p[2] as i32];
    let ancla = rgb(visibles().next()?);
    let otro = visibles().map(rgb).find(|&c| c != ancla)?;
    let delta = [0, 1, 2].map(|j| otro[j] - ancla[j]);
    let divisor = delta.iter().fold(0, |a, z| mcd(a, z.abs()));
    let paso = delta.map(|v| v / divisor);
    let eje = paso.iter().position(|&v| v != 0)?;
    let (mut lo, mut hi) = (0, 0);
    let mut usados = [false; 256];
    for p in visibles() {
        let k = (p[eje] as i32 - ancla[eje]) / paso[eje];
        if p[3] != 255 || (0..3).any(|j| p[j] as i32 != ancla[j] + k * paso[j]) {
            return None;
        }
        lo = lo.min(k);
        hi = hi.max(k);
        usados[p[eje] as usize] = true;
    }
    // Evitar inferir una rampa continua entre dos tintas planas.
    let n = usados.iter().filter(|&&v| v).count();
    if n < 32 {
        return None;
    }
    let paleta = (lo..=hi)
        .map(|k| [0, 1, 2].map(|j| (ancla[j] + k * paso[j]) as u8))
        .collect();
    let norma = paso.iter().map(|u| u * u).sum::<i32>() as f64;
    let mut indice = vec![-1; mascara.len()];
    for (i, &m) in mascara.iter().enumerate() {
        if m == 0 {
            continue;
        }
        let t = (0..3)
            .map(|j| (prediccion[i * 3 + j] as f64 - ancla[j] as f64) * paso[j] as f64)
            .sum::<f64>()
            / norma;
        indice[i] = ((t.round() as i32).clamp(lo, hi) - lo) as i16;
    }
    Some((paleta, indice))
}
