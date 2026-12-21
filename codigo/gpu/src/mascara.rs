//! Desempaquetado de la respuesta de wgpu. Una palabra contiene 32 píxeles,
//! pero el núcleo espera un byte (0 o 1) por píxel, sin relleno al fin de fila.
const TABLA: [[u8; 8]; 256] = {
    let mut tabla = [[0; 8]; 256];
    let mut n = 0;
    while n < 256 {
        let mut b = 0;
        while b < 8 {
            tabla[n][b] = ((n >> b) & 1) as u8;
            b += 1;
        }
        n += 1;
    }
    tabla
};

pub(super) fn expandir(f: &mut [u8], fila: &[u32]) {
    let completas = f.len() / 32;
    let mut grupos = f.chunks_exact_mut(32);
    for (destino, &palabra) in grupos.by_ref().zip(fila) {
        for (octeto, b) in destino.chunks_exact_mut(8).zip(palabra.to_le_bytes()) {
            octeto.copy_from_slice(&TABLA[b as usize]);
        }
    }
    for (x, dst) in grupos.into_remainder().iter_mut().enumerate() {
        *dst = ((fila[completas] >> x) & 1) as u8;
    }
}

#[cfg(test)]
mod tests {
    use crate::Mascara;
    use rayon::prelude::*;
    use std::{hint::black_box, time::Instant};

    fn crear(w: usize, h: usize) -> Mascara {
        let wpr = w.div_ceil(32);
        let bits = (0..h * wpr)
            .map(|n| (n as u32).wrapping_mul(2654435761))
            .collect();
        Mascara {
            w,
            h,
            wpr,
            bits,
            cuenta: 0,
        }
    }

    fn referencia(m: &Mascara) -> Vec<u8> {
        let (w, wpr) = (m.w, m.wpr);
        let mut salida = vec![0u8; w * m.h];
        if w == 0 {
            return salida;
        }
        salida.par_chunks_mut(w).enumerate().for_each(|(y, f)| {
            let fila = &m.bits[y * wpr..(y + 1) * wpr];
            for x in 0..w {
                f[x] = ((fila[x / 32] >> (x % 32)) & 1) as u8;
            }
        });
        salida
    }

    #[test]
    fn respeta_extremos_y_relleno() {
        for ancho in 0..=129 {
            let m = crear(ancho, 17);
            assert_eq!(m.bytes(), referencia(&m));
        }
        for byte in 0..=255u32 {
            let palabra = byte * 0x01010101;
            let mut fila = [0u8; 32];
            super::expandir(&mut fila, &[palabra]);
            for (i, &b) in fila.iter().enumerate() {
                assert_eq!(b, ((palabra >> i) & 1) as u8);
            }
        }
    }

    #[test]
    #[ignore = "Comparación AB/BA del desempaquetado, sin transferencias"]
    fn medir_expansion() {
        for (w, h) in [
            (300, 300),
            (1023, 512),
            (2049, 1024),
            (3840, 2160),
            (7933, 4452),
        ] {
            let m = crear(w, h);
            assert_eq!(referencia(&m), m.bytes());
            let medir = |f: fn(&Mascara) -> Vec<u8>| {
                let inicio = Instant::now();
                let n = (16_000_000 / (w * h)).max(1);
                for _ in 0..n {
                    black_box(f(black_box(&m)));
                }
                inicio.elapsed().as_secs_f64() * 1000.0 / n as f64
            };
            let mut a = [0.; 8];
            let mut b = [0.; 8];
            for i in 0..8 {
                if i % 2 == 0 {
                    a[i] = medir(referencia);
                    b[i] = medir(Mascara::bytes);
                } else {
                    b[i] = medir(Mascara::bytes);
                    a[i] = medir(referencia);
                }
            }
            eprintln!("expandir {w}x{h} ms antes {a:.5?} ahora {b:.5?}");
        }
    }
}
