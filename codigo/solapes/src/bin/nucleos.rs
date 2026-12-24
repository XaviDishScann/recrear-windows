//! Recuperación de tonos a partir de pares de superficies estables.
//! Usa la frecuencia conjunta de vecinos y el intervalo de cuantización.
use std::collections::HashMap;
use std::io::{self, Read, Write};
type C = [u8; 3];
const LIMITE: usize = 160_000;
const K: usize = 8;
#[derive(Default)]
struct Tono {
    n: u32,
    libre: u32,
    vecinos: [(u32, C); K],
}
impl Tono {
    fn votar(&mut self, c: C, peso: u32) {
        let mut pos = 0;
        for k in 0..K {
            if self.vecinos[k].1 == c || self.vecinos[k].0 == 0 {
                self.vecinos[k].0 += peso;
                self.vecinos[k].1 = c;
                return;
            }
            if self.vecinos[k].0 < self.vecinos[pos].0 {
                pos = k;
            }
        }
        self.vecinos[pos] = (peso, c);
    }
    fn ancla(&self) -> bool {
        self.libre >= 2 && u64::from(self.libre) * 100 >= u64::from(self.n)
    }
}
fn lineal(u: f64) -> f64 {
    let x = u.clamp(0., 255.) / 255.;
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}
fn elegir(p: C, info: &Tono, lut: &[[f64; 3]; 256]) -> C {
    if info.ancla() {
        return p;
    }
    let mut ganador = p;
    let mut max = 0.0;
    for (i, &(m, a)) in info.vecinos.iter().enumerate() {
        if m == 0 {
            break;
        }
        if a == p {
            continue;
        }
        for &(n, b) in &info.vecinos[..i] {
            if b == p || a == b {
                continue;
            }
            let (mut inf, mut sup) = (0.0_f64, 1.0_f64);
            let (mut prod, mut norma) = (0.0, 0.0);
            for k in 0..3 {
                let [min, c, max] = lut[p[k] as usize];
                let x = lut[a[k] as usize][1];
                let d = lut[b[k] as usize][1] - x;
                if d == 0.0 {
                    if min > x || max < x {
                        inf = 2.0;
                        break;
                    }
                } else {
                    let (u, v) = ((min - x) / d, (max - x) / d);
                    inf = inf.max(u.min(v));
                    sup = sup.min(u.max(v));
                    prod += d * (c - x);
                    norma += d * d;
                }
            }
            if sup < inf || norma < 1e-6 {
                continue;
            }
            let r = (prod / norma).clamp(inf, sup);
            let calidad = (m as f64) * (n as f64) * (1.0 - (sup - inf));
            if calidad > max {
                ganador = if r < 0.5 { a } else { b };
                max = calidad
            }
        }
    }
    ganador
}
fn limpiar(img: &mut [C], w: usize, h: usize) {
    if w < 2 || h < 2 {
        return;
    }
    let mut hist = HashMap::<C, Tono>::new();
    let mut puro = vec![false; img.len()];
    let mut ultimo = None;
    // Píxeles interiores de mesetas uniformes 2x2.
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let p = img[i];
            if ultimo != Some(p) && hist.len() >= LIMITE {
                return;
            }
            ultimo = Some(p);
            let info = hist.entry(p).or_default();
            info.n += 1;
            if y > 0 && x > 0 && p == img[i - 1] && p == img[i - w] && p == img[i - 1 - w] {
                info.libre += 1;
                for j in [i, i - 1, i - w, i - w - 1] {
                    puro[j] = true
                }
            }
        }
    }
    let tabla: HashMap<_, _> = hist.iter().map(|(&c, t)| (c, t.ancla())).collect();
    // Una pareja que solo aparece en otra parte de la imagen no recibe votos.
    for i in 0..img.len() {
        if puro[i] || tabla[&img[i]] {
            continue;
        }
        let info = hist.get_mut(&img[i]).unwrap();
        let (x, y) = (i % w, i / w);
        for yy in y.saturating_sub(2)..=(y + 2).min(h - 1) {
            for xx in x.saturating_sub(2)..=(x + 2).min(w - 1) {
                let j = yy * w + xx;
                let c = img[j];
                if c != img[i] && (puro[j] || tabla[&c]) {
                    let d = x.abs_diff(xx) + y.abs_diff(yy);
                    info.votar(
                        c,
                        if d == 1 {
                            4
                        } else if d == 2 {
                            2
                        } else {
                            1
                        },
                    );
                }
            }
        }
    }
    let lut = std::array::from_fn(|i| {
        [
            lineal(i as f64 - 0.5005),
            lineal(i as f64),
            lineal(i as f64 + 0.5005),
        ]
    });
    let rec: HashMap<_, _> = hist.iter().map(|(&c, t)| (c, elegir(c, t, &lut))).collect();
    for (i, c) in img.iter_mut().enumerate() {
        if !puro[i] {
            *c = rec[c];
        }
    }
}
fn main() -> io::Result<()> {
    let mut rd = io::stdin().lock();
    let mut b = [0; 8];
    rd.read_exact(&mut b)?;
    let w = u32::from_le_bytes(b[..4].try_into().unwrap()) as usize;
    let h = u32::from_le_bytes(b[4..].try_into().unwrap()) as usize;
    let n = w
        .checked_mul(h)
        .filter(|&v| v > 0 && v <= 100_000_000)
        .ok_or(io::ErrorKind::InvalidInput)?;
    let mut img = vec![[0; 3]; n];
    rd.read_exact(img.as_flattened_mut())?;
    limpiar(&mut img, w, h);
    io::stdout().lock().write_all(img.as_flattened())
}
