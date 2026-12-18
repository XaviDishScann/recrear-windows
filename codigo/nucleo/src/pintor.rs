//! paintRec/paintScene de index.html para la escena fiel, sobre Skia: el fondo y cada pieza con sus curvas
//! (bezierCurveTo con los mismos nodos), regla evenodd y antialias, de la tinta de abajo a la de arriba.
//! Y recScore: la nota que enseña la app (% de píxeles con diferencia máxima por canal ≤ tolerancia).
use crate::nucleo::Result_;
use skia_safe::{surfaces, AlphaType, Color, ColorType, ImageInfo, Paint, PathBuilder, PathFillType, Rect};

fn color(hex: &str) -> Color { let v = u32::from_str_radix(&hex[1..], 16).unwrap_or(0); Color::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8) }

/// Devuelve RGBA (w × h) tal como lo deja el lienzo de la app.
pub fn pintar(r: &Result_) -> Vec<u8> { pintar_modo(r, false) }

/// `svg`: como se ve el SVG exportado (coordenadas a 2 decimales y tramos rectos «L»), en vez del lienzo (curvas con todos los decimales).
pub fn pintar_modo(r: &Result_, svg: bool) -> Vec<u8> {
    let (w, h) = (r.w as i32, r.h as i32);
    let mut s = surfaces::raster_n32_premul((w, h)).expect("lienzo");
    let cv = s.canvas();
    let mut bg = Paint::default(); bg.set_color(color(&r.background.to_uppercase())); cv.draw_rect(Rect::from_wh(w as f32, h as f32), &bg);
    for e in &r.elements {
        let paths: Vec<_> = e.paths.iter().filter(|sp| sp.len() >= 3 && sp.iter().all(|q| q.x.is_finite() && q.y.is_finite())).collect();
        if paths.is_empty() { continue; }
        let mut pb = PathBuilder::new();
        for sp in paths {
            let n = sp.len();
            if svg {
                let r2 = |v: f64| (crate::jsm::round(v * 100.0) / 100.0) as f32;
                pb.move_to((r2(sp[0].x), r2(sp[0].y)));
                for k in 1..=n { let b = &sp[k % n]; pb.line_to((r2(b.x), r2(b.y))); }
                pb.close();
            } else {
                let pt = |k: usize| ((sp[k].x + 0.0) as f32, (sp[k].y + 0.0) as f32);
                pb.move_to(pt(0));
                for k in 0..n { let (a, b) = (&sp[k], &sp[(k + 1) % n]); pb.cubic_to((a.ox as f32, a.oy as f32), (b.ix as f32, b.iy as f32), pt((k + 1) % n)); }
                pb.close();
            }
        }
        let mut p = pb.detach(); p.set_fill_type(PathFillType::EvenOdd);
        let mut pa = Paint::default(); pa.set_anti_alias(true); pa.set_color(color(&e.fill.to_uppercase()));
        cv.draw_path(&p, &pa);
    }
    let info = ImageInfo::new((w, h), ColorType::RGBA8888, AlphaType::Unpremul, None);
    let mut buf = vec![0u8; (w * h * 4) as usize];
    assert!(s.read_pixels(&info, &mut buf, (w * 4) as usize, (0, 0)));
    buf
}

/// La nota de la app con tolerancia tol (0–50; por defecto 0) y sin desenfoque.
/// `vista`: la que enseña la cabecera (compute(): umbral tol/100·255, a 0 exige el mismo color exacto).
/// Si no, la de recScore (umbral mínimo 1).
pub fn nota(pintado: &[u8], original: &[u8], tol: f64, vista: bool) -> f64 {
    let thr = if vista { tol / 100.0 * 255.0 } else { (tol / 100.0 * 255.0).max(1.0) }; let n = pintado.len() / 4; let mut ok = 0usize;
    for i in 0..n { let j = 4 * i; let d = (0..3).map(|k| (pintado[j + k] as i32 - original[j + k] as i32).abs()).max().unwrap() as f64; if d <= thr { ok += 1; } }
    ok as f64 / n as f64 * 100.0
}

/// Como la escribe la app: dos decimales truncados, coma decimal, «100» solo si no falla ningún píxel.
pub fn nota_txt(p: f64, fallos: bool) -> String {
    if !fallos || p >= 100.0 { return "100 %".into(); }
    let v = (p.min(99.99) * 100.0).floor() / 100.0; let s = format!("{:.2}", v); let s = s.trim_end_matches('0').trim_end_matches('.'); format!("{} %", s.replace('.', ","))
}
