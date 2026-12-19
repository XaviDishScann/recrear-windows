//! El enchufe con el núcleo: instala la GPU como comparador de «Precisión máxima» (recrear_nucleo::comparar).
use crate::{Gpu, Original};
use recrear_nucleo::comparar::{Comparador, Sesion};
use std::sync::Arc;

/// Imágenes por debajo de este tamaño van en la CPU: lanzar trabajo a la gráfica cuesta más de lo que ahorra.
/// RECREAR_GPU_MIN_PX lo cambia (0 = siempre GPU, para las pruebas).
fn min_px() -> usize { std::env::var("RECREAR_GPU_MIN_PX").ok().and_then(|v| v.parse().ok()).unwrap_or(2_000_000) }

pub struct EnGpu { pub g: Arc<Gpu>, min: usize }
struct S<'a> { g: &'a Gpu, o: Original }

impl Comparador for EnGpu {
    fn sesion<'a>(&'a self, original: &'a [u8], w: usize, h: usize) -> Option<Box<dyn Sesion + 'a>> {
        if w * h < self.min || w * h == 0 { return None; }
        Some(Box::new(S { g: &self.g, o: self.g.subir(original, w, h) }))
    }
    fn nombre(&self) -> String { self.g.describe() }
    fn vecinos(&self, base: &[u8], original: &[u8], w: usize, h: usize) -> Option<Vec<u8>> {
        if w * h < self.min || w * h == 0 { return None; }
        Some(self.g.vecinos(base, original, w, h).bytes())
    }
}
impl Sesion for S<'_> {
    fn mapa(&self, px: &[u8], thr: i32) -> (Vec<u8>, usize) { let m = self.g.mapa(&self.o, px, thr.max(0) as u32); let n = m.cuenta; (m.bytes(), n) }
    fn distintos(&self, px: &[u8], thr: i32) -> usize { self.g.distintos(&self.o, px, thr.max(0) as u32) }
    fn corregir(&self, lienzo: &[u8], svg: &[u8]) -> Vec<u8> { self.g.corregir(&self.o, lienzo, svg).bytes() }
}

/// Busca la gráfica, la comprueba contra la CPU y, si pasa, la instala en el núcleo. Devuelve su nombre.
/// Una gráfica emulada por software (tipo Cpu, como WARP o llvmpipe) no se usa salvo con RECREAR_GPU_SOFTWARE=1: es más
/// lenta que el código de la CPU.
pub fn instalar() -> Option<String> {
    let g = Gpu::nueva()?;
    if g.tipo == "Cpu" && std::env::var_os("RECREAR_GPU_SOFTWARE").is_none_or(|v| v == "0") { return None; }
    let n = g.describe();
    recrear_nucleo::comparar::instalar(Box::new(EnGpu { g: Arc::new(g), min: min_px() })).then_some(n)
}
