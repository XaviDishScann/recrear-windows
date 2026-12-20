//! El lienzo del Estudio (p20_lienzo.js): una superficie Skia del tamaño de la imagen donde se pinta la escena. Al cambiar
//! algo, solo se repinta su zona (recorte en píxeles enteros, sin suavizar el recorte) con las piezas que la tocan, y solo
//! esa zona se vuelve a comparar con el Original. La medida es la de la app nativa: píxeles con algún canal distinto del
//! Original, a tamaño real (tolerancia 0).
//!
//! Cada pieza se pinta exactamente como `recrear_texto::editable::pintar` (la vista de la app y su PNG): sus curvas con la
//! regla par-impar y suavizado, o sus tramos de píxeles sin suavizar; las cajas de texto con su fuente.
use recrear_texto::editable::{self as ed, Caja, Pieza};
use recrear_texto::fuentes::Catalogo;
use skia_safe::{surfaces, AlphaType, Canvas, Color, ColorType, ImageInfo, Paint, Path, PathBuilder, PathFillType, Rect, Surface};

pub fn color(hex: &str) -> Color { let v = u32::from_str_radix(hex.get(1..7).unwrap_or("000000"), 16).unwrap_or(0); Color::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8) }

/// El trazado de una pieza, construido igual que en editable::pieza (mismos f32, mismo orden).
pub fn camino(e: &Pieza) -> Path {
    let mut pb = PathBuilder::new();
    for sp in &e.paths {
        let n = sp.len(); if n == 0 { continue; }
        let pt = |q: &recrear_nucleo::nucleo::Node| ((q.x + 0.0) as f32, (q.y + 0.0) as f32);
        pb.move_to(pt(&sp[0]));
        for j in 0..n { let (a, b) = (&sp[j], &sp[(j + 1) % n]); pb.cubic_to((a.ox as f32, a.oy as f32), (b.ix as f32, b.iy as f32), pt(b)); }
        pb.close();
    }
    let mut p = pb.detach(); p.set_fill_type(PathFillType::EvenOdd); p
}

/// La transformación de una pieza movida (gTr de la web): translate(px+dx, py+dy) rotate(giro) scale(sx, sy) translate(-px, -py),
/// con el pivote en el centro de su caja.
pub fn transformar(cv: &Canvas, bb: [f64; 4], t: &crate::T) {
    let (px, py) = (bb[0] + bb[2] / 2.0, bb[1] + bb[3] / 2.0);
    cv.translate(((px + t.dx) as f32, (py + t.dy) as f32));
    if t.rot != 0.0 { cv.rotate(t.rot as f32, None); }
    if t.sx != 1.0 || t.sy != 1.0 { cv.scale((t.sx as f32, t.sy as f32)); }
    cv.translate(((-px) as f32, (-py) as f32));
}

/// Una pieza en el lienzo. `zona` (x0, y0, x1, y1, en la escena): de los tramos de píxeles solo se pintan los de esas filas
/// (un W-9 a 600 ppp tiene 748.230 tramos de corrección); el resto lo deja fuera el recorte.
pub fn pintar_pieza(cv: &Canvas, e: &Pieza, camino_hecho: Option<&Path>, t: Option<&crate::T>, zona: Option<[f64; 4]>) {
    let mut pa = Paint::default(); pa.set_color(color(&e.fill));
    let movida = t.filter(|t| !t.es_id());
    if let Some(t) = movida { cv.save(); transformar(cv, e.bb, t); }
    if let Some(r) = &e.runs {
        pa.set_anti_alias(false);
        let z = if movida.is_some() { None } else { zona };
        let n = r.len() / 3;
        // los tramos van por filas (y creciente) casi siempre: búsqueda binaria de la primera fila de la zona
        let ordenados = (1..n).all(|j| r[3 * j + 1] >= r[3 * j - 2]);
        let (mut j0, y1) = (0usize, z.map(|z| z[3].ceil() as i32 + 1).unwrap_or(i32::MAX));
        if let (Some(z), true) = (z, ordenados) {
            let y0 = z[1].floor() as i32 - 1; let (mut lo, mut hi) = (0usize, n);
            while lo < hi { let m = (lo + hi) / 2; if r[3 * m + 1] < y0 { lo = m + 1; } else { hi = m; } }
            j0 = lo;
        }
        for j in j0..n {
            let (x, y, l) = (r[3 * j], r[3 * j + 1], r[3 * j + 2]);
            if let Some(z) = z {
                if ordenados && y > y1 { break; }
                let yf = y as f64; if yf < z[1] - 1.0 || yf > z[3] + 1.0 || (x as f64) > z[2] + 2.0 || ((x + l) as f64) < z[0] - 2.0 { continue; }
            }
            cv.draw_rect(Rect::from_xywh(x as f32, y as f32, l as f32, 1.0), &pa);
        }
    } else {
        pa.set_anti_alias(true);
        match camino_hecho { Some(p) => { cv.draw_path(p, &pa); } None => { cv.draw_path(&camino(e), &pa); } }
    }
    if movida.is_some() { cv.restore(); }
}

/// Una caja de texto, como editable::pintar: cada tramo con su fuente, su giro alrededor del centro de su caja.
pub fn pintar_caja(cv: &Canvas, e: &Caja, cat: &Catalogo) {
    let Some(cara) = ed::cara_de_it(cat, &e.font, e.wt, e.it) else { return; };
    let l = ed::maquetar(e, cat);
    cv.save();
    if let Some(t) = e.t.as_ref().filter(|t| t.dx != 0.0 || t.dy != 0.0 || t.rot != 0.0) {
        let (px, py) = (e.bb[0] + e.bb[2] / 2.0, e.bb[1] + e.bb[3] / 2.0);
        cv.translate(((px + t.dx) as f32, (py + t.dy) as f32)); cv.rotate(t.rot as f32, None); cv.translate((-px as f32, -py as f32));
    }
    let mut pa = Paint::default(); pa.set_anti_alias(true); pa.set_color(color(&e.fill));
    for ln in &l.lines { for r in &ln.runs { if r.t.trim().is_empty() { continue; } let p = cara.trazo_ws(&r.t, r.size, r.tr, r.ws, r.x, ln.y - r.shift); cv.draw_path(&p, &pa); } }
    cv.restore();
}

/// El lienzo: lo pintado (RGBA), el Original y qué píxeles difieren.
pub struct Lienzo {
    pub w: usize, pub h: usize,
    s: Surface,
    pub px: Vec<u8>,
    orig: std::sync::Arc<Vec<u8>>,
    malo: Vec<u8>,
    pub n_malo: usize,
    /// zonas repintadas desde la última vez que la interfaz las recogió (x0, y0, x1, y1): para subir solo eso a la GPU
    pub cambios: Vec<[usize; 4]>,
    /// píxeles repintados en total (para medir cuánto trabajo ahorran las zonas)
    pub px_repintados: u64,
}

impl Lienzo {
    /// El color del Original en un píxel de la escena (el cuentagotas), como «#RRGGBB».
    pub fn color_original(&self, x: f64, y: f64) -> Option<String> {
        if !(x >= 0.0 && y >= 0.0) { return None; }
        let (x, y) = (x.floor() as usize, y.floor() as usize);
        if x >= self.w || y >= self.h { return None; }
        let o = (y * self.w + x) * 4; let p = self.orig.get(o..o + 3)?;
        Some(format!("#{:02X}{:02X}{:02X}", p[0], p[1], p[2]))
    }
    pub fn nuevo(w: usize, h: usize, orig: std::sync::Arc<Vec<u8>>) -> Lienzo {
        assert_eq!(orig.len(), w * h * 4, "el Original no mide lo que la escena");
        let s = surfaces::raster_n32_premul((w as i32, h as i32)).expect("lienzo");
        Lienzo { w, h, s, px: vec![0; w * h * 4], orig, malo: vec![0; w * h], n_malo: 0, cambios: vec![], px_repintados: 0 }
    }
    pub fn original(&self) -> &[u8] { &self.orig }

    /// Pinta una zona (x0, y0, x1, y1 en píxeles, x1 e y1 excluidos) con `pinta` y vuelve a medirla. Sin zona: todo.
    pub fn pintar(&mut self, zona: Option<[usize; 4]>, pinta: impl FnOnce(&Canvas)) {
        let z = zona.unwrap_or([0, 0, self.w, self.h]);
        let z = [z[0].min(self.w), z[1].min(self.h), z[2].min(self.w), z[3].min(self.h)];
        if z[2] <= z[0] || z[3] <= z[1] { return; }
        {
            let cv = self.s.canvas();
            // sin recorte: Skia pinta una pieza cortada por un recorte con otra cobertura en el borde suavizado (un nivel de
            // diferencia, medido); las piezas que tocan la zona se pintan enteras, como al pintarlo todo, y solo se lee la zona
            // (lo de fuera de la zona en la superficie no se usa: lo bueno está en `px`)
            pinta(cv);
        }
        let (zw, zh) = (z[2] - z[0], z[3] - z[1]);
        let info = ImageInfo::new((zw as i32, zh as i32), ColorType::RGBA8888, AlphaType::Unpremul, None);
        let mut buf = vec![0u8; zw * zh * 4];
        assert!(self.s.read_pixels(&info, &mut buf, zw * 4, (z[0] as i32, z[1] as i32)));
        for y in 0..zh {
            let fila = (z[1] + y) * self.w;
            self.px[(fila + z[0]) * 4..(fila + z[2]) * 4].copy_from_slice(&buf[y * zw * 4..(y + 1) * zw * 4]);
            for x in z[0]..z[2] {
                let i = fila + x; let j = 4 * i;
                let m = (self.px[j] != self.orig[j] || self.px[j + 1] != self.orig[j + 1] || self.px[j + 2] != self.orig[j + 2]) as u8;
                if m != self.malo[i] { if m == 1 { self.n_malo += 1; } else { self.n_malo -= 1; } self.malo[i] = m; }
            }
        }
        self.px_repintados += (zw * zh) as u64;
        self.cambios.push(z);
    }

    /// El porcentaje de píxeles iguales al Original (100 solo si no difiere ninguno).
    pub fn pct(&self) -> f64 { let n = (self.w * self.h) as f64; if self.n_malo == 0 { 100.0 } else { ((n - self.n_malo as f64) / n * 100.0).min(99.99) } }
    /// ¿Difiere este píxel del Original?
    pub fn malo(&self, x: usize, y: usize) -> bool { self.malo[y * self.w + x] == 1 }
}
