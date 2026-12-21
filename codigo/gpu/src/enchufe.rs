//! El enchufe con el núcleo: instala la GPU como comparador de «Precisión máxima» (recrear_nucleo::comparar).
use crate::{Gpu, Original};
use recrear_nucleo::comparar::{Comparador, Sesion};
use std::sync::Arc;

mod calibrar;

pub struct EnGpu { pub g: Arc<Gpu>, plan: calibrar::Plan }
struct S<'a> { g: &'a Gpu, o: Original }

impl Comparador for EnGpu {
    fn sesion<'a>(&'a self, original: &'a [u8], w: usize, h: usize) -> Option<Box<dyn Sesion + 'a>> {
        if w == 0 || h == 0 || w.checked_mul(h)? < self.plan.sesion? { return None; }
        Some(Box::new(S { g: &self.g, o: self.g.subir(original, w, h) }))
    }
    fn nombre(&self) -> String { format!("{} · {}", self.g.describe(), self.plan.descripcion()) }
    fn vecinos(&self, base: &[u8], original: &[u8], w: usize, h: usize) -> Option<Vec<u8>> {
        if w == 0 || h == 0 || w.checked_mul(h)? < self.plan.vecinos? { return None; }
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
    let software = std::env::var_os("RECREAR_GPU_SOFTWARE").is_some_and(|v| v != "0");
    let g = Gpu::validada(software)?;
    // El ejecutable ya instala en segundo plano. Hasta finalizar las medidas
    // las sesiones pueden trabajar como siempre en la CPU sin esperar.
    let plan = calibrar::plan(&g)?;
    let comparador = EnGpu { g: Arc::new(g), plan };
    let n = comparador.nombre();
    recrear_nucleo::comparar::instalar(Box::new(comparador)).then_some(n)
}
