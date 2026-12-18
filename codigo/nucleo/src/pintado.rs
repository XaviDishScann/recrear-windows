//! rasterBrowser de workers/nucleo.js: la cobertura tal como la pinta Skia (OffscreenCanvas 2D del navegador).
//! Comprobado contra Chrome 153: 300 de 300 casos aleatorios iguales píxel a píxel (pruebas/fase-1/pintado-skia).
//! El lienzo del núcleo crece y nunca encoge dentro de un análisis, y su tamaño cambia el antialiasing en el borde
//! inferior y derecho. Por eso cada llamada recibe el tamaño que tendría el lienzo en ese momento (el máximo de
//! los anchos y altos pedidos hasta ella, en el orden del núcleo): así el resultado no depende del hilo que la pinte.
use skia_safe::{surfaces, AlphaType, Color, ColorType, ImageInfo, Paint, PathBuilder, PathFillType, Rect, Surface};
use std::cell::RefCell;

thread_local! { static L: RefCell<Option<(Surface, i32, i32)>> = const { RefCell::new(None) }; }
static NB: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(8);

/// Cuántas iteraciones con el pintado (8 como el navegador, 0 como node).
pub fn empezar(nb: usize) { NB.store(nb, std::sync::atomic::Ordering::Relaxed); }
pub fn nb() -> usize { NB.load(std::sync::atomic::Ordering::Relaxed) }

/// (sw, sh): tamaño del lienzo del navegador en esta llamada (≥ w, h).
pub fn raster_browser(loops: &[Vec<[f64; 2]>], w: usize, h: usize, sw: usize, sh: usize) -> Vec<f32> {
    let (w, h, sw, sh) = (w as i32, h as i32, sw as i32, sh as i32);
    L.with(|cell| {
        let mut g = cell.borrow_mut();
        if g.as_ref().map_or(true, |l| l.1 != sw || l.2 != sh) { *g = Some((surfaces::raster_n32_premul((sw, sh)).expect("lienzo"), sw, sh)); }
        let l = g.as_mut().unwrap();
        let cv = l.0.canvas(); cv.reset_matrix();
        let mut wp = Paint::default(); wp.set_color(Color::WHITE); cv.draw_rect(Rect::from_wh(w as f32, h as f32), &wp);
        let mut pb = PathBuilder::new();
        for lp in loops { if lp.is_empty() { continue; } pb.move_to((lp[0][0] as f32, lp[0][1] as f32)); for q in &lp[1..] { pb.line_to((q[0] as f32, q[1] as f32)); } pb.close(); }
        let mut p = pb.detach(); p.set_fill_type(PathFillType::EvenOdd);
        let mut pa = Paint::default(); pa.set_anti_alias(true); pa.set_color(Color::BLACK);
        cv.draw_path(&p, &pa);
        let info = ImageInfo::new((w, h), ColorType::RGBA8888, AlphaType::Unpremul, None);
        let mut buf = vec![0u8; (w * h * 4) as usize];
        assert!(l.0.read_pixels(&info, &mut buf, (w * 4) as usize, (0, 0)));
        (0..(w * h) as usize).map(|i| (1.0f64 - buf[4 * i] as f64 / 255.0) as f32).collect()
    })
}
