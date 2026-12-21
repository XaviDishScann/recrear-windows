//! Comparaciones de píxeles a tamaño real que se pueden hacer fuera de la CPU (fase 5: en la GPU).
//!
//! Por defecto todo va en la CPU, exactamente como antes. Un programa puede instalar otro comparador (el de la GPU,
//! crate recrear-gpu) con `instalar`; solo se usa si se ha comprobado que da lo mismo bit a bit, y cada sesión puede
//! negarse (por ejemplo, en imágenes pequeñas, donde la CPU es más rápida). El resultado nunca depende de cuál se use.
use rayon::prelude::*;
use std::sync::OnceLock;

/// Comparaciones contra un Original fijo (que el comparador puede guardar en la GPU mientras dura la sesión).
pub trait Sesion: Sync {
    /// El mapa de fallos (1 si el canal que más difiere > thr) y cuántos fallan.
    fn mapa(&self, px: &[u8], thr: i32) -> (Vec<u8>, usize);
    /// Cuántos píxeles tienen el canal que más difiere > thr.
    fn distintos(&self, px: &[u8], thr: i32) -> usize;
    /// 1 si el lienzo o el SVG no tienen el color exacto del Original (lo que cubre la corrección exacta).
    fn corregir(&self, lienzo: &[u8], svg: &[u8]) -> Vec<u8>;
}

pub trait Comparador: Send + Sync {
    /// None: esta sesión va en la CPU.
    fn sesion<'a>(&'a self, original: &'a [u8], w: usize, h: usize)
    -> Option<Box<dyn Sesion + 'a>>;
    fn nombre(&self) -> String;
    /// exacta_robusta: 1 si el píxel difiere del Original o algún vecino 3 × 3 tiene otro color en el pintado.
    /// None: va en la CPU.
    fn vecinos(&self, _base: &[u8], _original: &[u8], _w: usize, _h: usize) -> Option<Vec<u8>> {
        None
    }
}

static OTRO: OnceLock<Box<dyn Comparador>> = OnceLock::new();

/// Instala un comparador para todo el programa (solo el primero cuenta).
pub fn instalar(c: Box<dyn Comparador>) -> bool {
    OTRO.set(c).is_ok()
}
/// El nombre del comparador instalado, si hay.
pub fn instalado() -> Option<String> {
    OTRO.get().map(|c| c.nombre())
}

/// La sesión para este Original: la del comparador instalado si la acepta; si no, la de la CPU.
pub fn sesion<'a>(original: &'a [u8], w: usize, h: usize) -> Box<dyn Sesion + 'a> {
    if let Some(c) = OTRO.get() {
        if let Some(s) = c.sesion(original, w, h) {
            return s;
        }
    }
    Box::new(Cpu { original })
}

/// La máscara de exacta_robusta del comparador instalado, si la da.
pub fn vecinos(base: &[u8], original: &[u8], w: usize, h: usize) -> Option<Vec<u8>> {
    OTRO.get().and_then(|c| c.vecinos(base, original, w, h))
}

/// La CPU: el código de siempre.
pub struct Cpu<'a> {
    pub original: &'a [u8],
}
const BLOQUE: usize = 8192;

#[inline]
fn distinto(a: &[u8; 4], b: &[u8; 4], thr: i32) -> u8 {
    let d = a[0]
        .abs_diff(b[0])
        .max(a[1].abs_diff(b[1]))
        .max(a[2].abs_diff(b[2]));
    (i32::from(d) > thr) as u8
}

fn canales(px: &[u8]) -> &[[u8; 4]] {
    let (v, resto) = px.as_chunks::<4>();
    assert!(resto.is_empty(), "píxel incompleto");
    v
}

impl Sesion for Cpu<'_> {
    fn mapa(&self, px: &[u8], thr: i32) -> (Vec<u8>, usize) {
        assert_eq!(self.original.len(), px.len());
        let a = canales(self.original);
        let b = canales(px);
        let mut m = vec![0; a.len()];
        // Los tres recorridos se hacen por franjas contiguas. La suma se
        // acumula en el mismo pase que la escritura sin releer todo el mapa.
        let n = m
            .par_chunks_mut(BLOQUE)
            .zip(a.par_chunks(BLOQUE))
            .zip(b.par_chunks(BLOQUE))
            .map(|((out, x), y)| {
                let mut n = 0u32;
                for ((v, p), q) in out.iter_mut().zip(x).zip(y) {
                    *v = distinto(p, q, thr);
                    n += u32::from(*v);
                }
                n as usize
            })
            .sum();
        (m, n)
    }
    fn distintos(&self, px: &[u8], thr: i32) -> usize {
        assert_eq!(self.original.len(), px.len());
        canales(self.original)
            .par_chunks(BLOQUE)
            .zip(canales(px).par_chunks(BLOQUE))
            .map(|(a, b)| {
                a.iter()
                    .zip(b)
                    .map(|(p, q)| u32::from(distinto(p, q, thr)))
                    .sum::<u32>() as usize
            })
            .sum()
    }
    fn corregir(&self, rl: &[u8], rs: &[u8]) -> Vec<u8> {
        assert_eq!(self.original.len(), rl.len());
        assert_eq!(self.original.len(), rs.len());
        let (o, l, s) = (canales(self.original), canales(rl), canales(rs));
        let mut m = vec![0; o.len()];
        m.par_chunks_mut(BLOQUE)
            .zip(o.par_chunks(BLOQUE))
            .zip(l.par_chunks(BLOQUE))
            .zip(s.par_chunks(BLOQUE))
            .for_each(|(((out, a), b), c)| {
                for (((v, p), q), r) in out.iter_mut().zip(a).zip(b).zip(c) {
                    // Solo el RGB del píxel, independientemente del orden de bytes de la CPU.
                    let rgb = |x: &[u8; 4]| u32::from_le_bytes(*x) & 0x00ff_ffff;
                    *v = ((rgb(p) != rgb(q)) | (rgb(p) != rgb(r))) as u8;
                }
            });
        m
    }
}
#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn mascara_cuenta_y_union_respetan_cada_canal_y_el_ultimo_bloque() {
        for n in [0, 1, BLOQUE - 1, BLOQUE, BLOQUE + 1, 3 * BLOQUE + 7] {
            let a: Vec<u8> = (0..4 * n).map(|i| (i * 127 + i / 11) as u8).collect();
            let mut b = a.clone();
            let mut c = a.clone();
            for i in 0..n {
                b[i * 4 + i % 4] ^= (i / 4) as u8;
                c[i * 4 + (i / 31) % 4] ^= (i / 8) as u8;
            }
            let cpu = Cpu { original: &a };
            for t in [-1, 0, 1, 6, 63, 127, 254, 255, 256] {
                let esperado = (0..n)
                    .map(|i| {
                        (0..3).any(|j| (a[4 * i + j] as i32 - b[4 * i + j] as i32).abs() > t) as u8
                    })
                    .collect::<Vec<_>>();
                let suma = esperado.iter().filter(|&&x| x == 1).count();
                assert_eq!(cpu.mapa(&b, t), (esperado, suma));
                assert_eq!(cpu.distintos(&b, t), suma);
            }
            let u: Vec<_> = (0..n)
                .map(|i| {
                    (0..3).any(|j| {
                        let k = 4 * i + j;
                        a[k] != b[k] || a[k] != c[k]
                    }) as u8
                })
                .collect();
            assert_eq!(cpu.corregir(&b, &c), u);
        }
    }
}
