//! Las mismas cuentas en la CPU, escritas igual que en el núcleo y en la app: la referencia contra la que se compara la GPU.
use rayon::prelude::*;

/// El mapa `m` de «Precisión máxima» (1 si el canal que más difiere > thr) y cuántos fallan.
pub fn mapa(px: &[u8], original: &[u8], thr: u32) -> (Vec<u8>, usize) {
    let thr = thr as i32;
    let m: Vec<u8> = px.par_chunks(4).zip(original.par_chunks(4)).map(|(p, q)| ((0..3).any(|k| (p[k] as i32 - q[k] as i32).abs() > thr)) as u8).collect();
    let n = m.iter().map(|&v| v as usize).sum(); (m, n)
}

/// Lo que cubre la corrección exacta: 1 si el lienzo o el SVG no tienen el color del Original.
pub fn corregir(original: &[u8], rl: &[u8], rs: &[u8]) -> (Vec<u8>, usize) {
    let igual = |r: &[u8], i: usize| r[i] == original[i] && r[i + 1] == original[i + 1] && r[i + 2] == original[i + 2];
    let m: Vec<u8> = (0..original.len() / 4).into_par_iter().map(|p| { let i = p * 4; !(igual(rl, i) && igual(rs, i)) as u8 }).collect();
    let n = m.iter().map(|&v| v as usize).sum(); (m, n)
}

/// `malo` de exacta_robusta, para cada píxel.
pub fn vecinos(base: &[u8], original: &[u8], w: usize, h: usize) -> Vec<u8> {
    let px = |i: usize| -> u32 { (base[i] as u32) << 16 | (base[i + 1] as u32) << 8 | base[i + 2] as u32 };
    let ori = |i: usize| -> u32 { (original[i] as u32) << 16 | (original[i + 1] as u32) << 8 | original[i + 2] as u32 };
    let malo = |x: usize, y: usize| -> bool {
        let i = (y * w + x) * 4; if px(i) != ori(i) { return true; }
        let c = px(i);
        for dy in -1i64..=1 { for dx in -1i64..=1 {
            let (xx, yy) = (x as i64 + dx, y as i64 + dy);
            if xx < 0 || yy < 0 || xx >= w as i64 || yy >= h as i64 { continue; }
            if px((yy as usize * w + xx as usize) * 4) != c { return true; }
        } }
        false
    };
    (0..w * h).into_par_iter().map(|i| malo(i % w, i / w) as u8).collect()
}

/// trabajo::diferencias de la app, tal cual.
pub fn diferencias(original: &[u8], rec: &[u8]) -> (Vec<u8>, usize) {
    let mut o = rec.to_vec(); let mut n = 0;
    let y = |p: &[u8]| (p[0] as u32 * 77 + p[1] as u32 * 150 + p[2] as u32 * 29) >> 8;
    for ((a, b), q) in original.chunks_exact(4).zip(rec.chunks_exact(4)).zip(o.chunks_exact_mut(4)) {
        if a[..3] == b[..3] {
            for k in 0..3 { q[k] = 255 - ((255 - q[k] as u32) * 3 / 10) as u8; }
            continue;
        }
        n += 1;
        let c: [u8; 3] = if y(a) < y(b) { [229, 36, 59] } else { [0, 150, 205] };
        q[..3].copy_from_slice(&c);
    }
    (o, n)
}
