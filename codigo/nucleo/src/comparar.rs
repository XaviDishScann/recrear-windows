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
    fn sesion<'a>(&'a self, original: &'a [u8], w: usize, h: usize) -> Option<Box<dyn Sesion + 'a>>;
    fn nombre(&self) -> String;
    /// exacta_robusta: 1 si el píxel difiere del Original o algún vecino 3 × 3 tiene otro color en el pintado.
    /// None: va en la CPU.
    fn vecinos(&self, _base: &[u8], _original: &[u8], _w: usize, _h: usize) -> Option<Vec<u8>> { None }
}

static OTRO: OnceLock<Box<dyn Comparador>> = OnceLock::new();

/// Instala un comparador para todo el programa (solo el primero cuenta).
pub fn instalar(c: Box<dyn Comparador>) -> bool { OTRO.set(c).is_ok() }
/// El nombre del comparador instalado, si hay.
pub fn instalado() -> Option<String> { OTRO.get().map(|c| c.nombre()) }

/// La sesión para este Original: la del comparador instalado si la acepta; si no, la de la CPU.
pub fn sesion<'a>(original: &'a [u8], w: usize, h: usize) -> Box<dyn Sesion + 'a> {
    if let Some(c) = OTRO.get() { if let Some(s) = c.sesion(original, w, h) { return s; } }
    Box::new(Cpu { original })
}

/// La máscara de exacta_robusta del comparador instalado, si la da.
pub fn vecinos(base: &[u8], original: &[u8], w: usize, h: usize) -> Option<Vec<u8>> { OTRO.get().and_then(|c| c.vecinos(base, original, w, h)) }

/// La CPU: el código de siempre.
pub struct Cpu<'a> { pub original: &'a [u8] }
impl Sesion for Cpu<'_> {
    fn mapa(&self, px: &[u8], thr: i32) -> (Vec<u8>, usize) {
        let m: Vec<u8> = px.par_chunks(4).zip(self.original.par_chunks(4)).map(|(p, q)| ((0..3).any(|k| (p[k] as i32 - q[k] as i32).abs() > thr)) as u8).collect();
        let n = m.iter().map(|&v| v as usize).sum(); (m, n)
    }
    fn distintos(&self, px: &[u8], thr: i32) -> usize {
        px.par_chunks(4 * 4096).zip(self.original.par_chunks(4 * 4096)).map(|(x, y)| x.chunks(4).zip(y.chunks(4)).filter(|(p, q)| (0..3).any(|k| (p[k] as i32 - q[k] as i32).abs() > thr)).count()).sum()
    }
    fn corregir(&self, rl: &[u8], rs: &[u8]) -> Vec<u8> {
        let o = self.original;
        let igual = |r: &[u8], i: usize| r[i] == o[i] && r[i + 1] == o[i + 1] && r[i + 2] == o[i + 2];
        (0..o.len() / 4).into_par_iter().map(|p| { let i = p * 4; !(igual(rl, i) && igual(rs, i)) as u8 }).collect()
    }
}
