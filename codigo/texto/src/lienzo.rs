//! Lo poco de un lienzo 2D que necesita el texto: pasar el Original a otra escala o girado (drawImage con calidad alta),
//! leer y escribir píxeles y dibujar texto en negro sobre transparente para medirlo.
use skia_safe::{surfaces, images, AlphaType, Color, ColorType, CubicResampler, Data, FilterMode, ImageInfo, Matrix, MipmapMode, Paint, Path, Rect, SamplingOptions, Surface};

/// Las imágenes grandes que se están recortando muchas veces (una página entera mientras se detectan o miden sus
/// líneas): cada recorte dibujaba la página entera copiándola a Skia y rehaciendo sus mipmaps, y en una página de
/// 70 Mpx eso eran horas. Mientras dura `con_sk` la copia de Skia (con sus mipmaps, los mismos que Skia haría al
/// dibujar) se hace una sola vez. La clave es la dirección de los píxeles: mientras dura `con_sk` la imagen está
/// prestada, así que nadie puede cambiarla ni liberarla. RECREAR_SIN_CACHE_SK lo apaga.
static SK_CACHE: std::sync::RwLock<Vec<(usize, usize, usize, usize, usize, skia_safe::Image)>> = std::sync::RwLock::new(Vec::new());
fn clave_sk(i: &Img) -> (usize, usize, usize, usize) { (i.rgba.as_ptr() as usize, i.rgba.len(), i.w, i.h) }
fn sk_guardada(i: &Img) -> Option<skia_safe::Image> {
    let k = clave_sk(i); let c = SK_CACHE.read().ok()?;
    c.iter().find(|e| (e.0, e.1, e.2, e.3) == k).map(|e| e.5.clone())
}
/// El desenfoque de cada imagen mientras se mide (nativo): un escaneo o una foto mediocre tiene los bordes de las letras
/// blandos, y comparar con ellos letras dibujadas nítidas premia las caras más gruesas o más anchas (la tinta borrosa
/// ocupa más). doc_fit lo pone con `con_desenfoque` (el que mide la lectura en las líneas de referencia) y el afinado y
/// la criba desenfocan cada dibujo igual antes de compararlo. Misma clave que la copia de Skia.
static DESENFOQUE: std::sync::RwLock<Vec<((usize, usize, usize, usize), f64)>> = std::sync::RwLock::new(Vec::new());
/// El desenfoque (sigma gaussiana, en píxeles) que hay que aplicar a lo dibujado para compararlo con `src`; 0 si ninguno.
pub fn desenfoque(src: &Img) -> f64 {
    if let Ok(v) = std::env::var("RECREAR_DESENFOQUE") { return v.parse().unwrap_or(0.0); }
    let k = clave_sk(src); DESENFOQUE.read().ok().and_then(|c| c.iter().find(|e| e.0 == k).map(|e| e.1)).unwrap_or(0.0)
}
/// Ejecuta `f` con el desenfoque `sigma` puesto para `src` (y lo quita al acabar).
pub fn con_desenfoque<R>(src: &Img, sigma: f64, f: impl FnOnce() -> R) -> R {
    if !(sigma > 0.0) { return f(); }
    let k = clave_sk(src);
    DESENFOQUE.write().unwrap().push((k, sigma));
    struct Quita((usize, usize, usize, usize));
    impl Drop for Quita { fn drop(&mut self) { let mut c = DESENFOQUE.write().unwrap_or_else(|e| e.into_inner()); if let Some(j) = c.iter().position(|e| e.0 == self.0) { c.swap_remove(j); } } }
    let _g = Quita(k);
    f()
}
/// Desenfoque gaussiano aproximado (tres pasadas de caja, coste fijo por píxel) de un alfa de 0 a 255, en 0..1.
pub fn desenfocar(a: &[u8], w: usize, h: usize, sigma: f64, out: &mut Vec<f32>) {
    out.clear(); out.extend(a.iter().map(|&v| v as f32 / 255.0));
    if sigma < 0.3 || w == 0 || h == 0 { return; }
    // el radio de cada caja para que tres seguidas den esa sigma: sigma² = 3 · ((2r+1)² − 1) / 12
    let r = (((4.0 * sigma * sigma + 1.0).sqrt() - 1.0) / 2.0).round().max(1.0) as usize;
    let mut tmp = vec![0f32; w.max(h)];
    let caja = |v: &mut [f32], n: usize, paso: usize, tmp: &mut [f32]| {
        for _ in 0..3 {
            let mut suma = 0f32; let k = (2 * r + 1) as f32;
            for i in 0..=r.min(n - 1) { suma += v[i * paso]; }
            for i in 0..n {
                tmp[i] = suma / k;
                if i + r + 1 < n { suma += v[(i + r + 1) * paso]; }
                if i >= r { suma -= v[(i - r) * paso]; }
            }
            for i in 0..n { v[i * paso] = tmp[i]; }
        }
    };
    for y in 0..h { caja(&mut out[y * w..(y + 1) * w], w, 1, &mut tmp); }
    for x in 0..w { let col = &mut out[x..]; caja(col, h, w, &mut tmp); }
}

/// Ejecuta `f` con la copia de Skia de `src` guardada (solo si es grande: desde 1 Mpx).
pub fn con_sk<R>(src: &Img, f: impl FnOnce() -> R) -> R {
    if src.w * src.h < 1_000_000 || std::env::var_os("RECREAR_SIN_CACHE_SK").is_some() { return f(); }
    let k = clave_sk(src);
    {
        let mut c = SK_CACHE.write().unwrap();
        if let Some(e) = c.iter_mut().find(|e| (e.0, e.1, e.2, e.3) == k) { e.4 += 1; } else {
            let info = ImageInfo::new((src.w as i32, src.h as i32), ColorType::RGBA8888, AlphaType::Unpremul, None);
            let im = images::raster_from_data(&info, Data::new_copy(&src.rgba), src.w * 4).expect("imagen");
            let im = im.with_default_mipmaps().unwrap_or(im);
            c.push((k.0, k.1, k.2, k.3, 1, im));
        }
    }
    struct Suelta((usize, usize, usize, usize));
    impl Drop for Suelta { fn drop(&mut self) {
        let mut c = SK_CACHE.write().unwrap_or_else(|e| e.into_inner());
        if let Some(j) = c.iter().position(|e| (e.0, e.1, e.2, e.3) == self.0) { c[j].4 -= 1; if c[j].4 == 0 { c.swap_remove(j); } }
    } }
    let _g = Suelta(k);
    f()
}

/// Una imagen RGBA sin premultiplicar (como getImageData).
#[derive(Clone)]
pub struct Img { pub w: usize, pub h: usize, pub rgba: Vec<u8> }

impl Img {
    pub fn nueva(w: usize, h: usize) -> Img { Img { w, h, rgba: vec![0; w * h * 4] } }
    pub fn blanca(w: usize, h: usize) -> Img { Img { w, h, rgba: vec![255; w * h * 4] } }
    pub fn sk(&self) -> skia_safe::Image {
        if let Some(i) = sk_guardada(self) { return i; }
        let info = ImageInfo::new((self.w as i32, self.h as i32), ColorType::RGBA8888, AlphaType::Unpremul, None);
        images::raster_from_data(&info, Data::new_copy(&self.rgba), self.w * 4).expect("imagen")
    }
    #[inline] pub fn px(&self, x: usize, y: usize) -> [u8; 4] { let j = (y * self.w + x) * 4; [self.rgba[j], self.rgba[j + 1], self.rgba[j + 2], self.rgba[j + 3]] }
    /// getImageData de un rectángulo (lo que cae fuera, transparente).
    pub fn recorte(&self, x0: i64, y0: i64, w: usize, h: usize) -> Img {
        let mut o = Img::nueva(w, h);
        for y in 0..h { let sy = y0 + y as i64; if sy < 0 || sy >= self.h as i64 { continue; }
            for x in 0..w { let sx = x0 + x as i64; if sx < 0 || sx >= self.w as i64 { continue; }
                let j = (sy as usize * self.w + sx as usize) * 4; let k = (y * w + x) * 4; o.rgba[k..k + 4].copy_from_slice(&self.rgba[j..j + 4]); } }
        o
    }
}

fn superficie(w: usize, h: usize) -> Surface {
    surfaces::raster(&ImageInfo::new((w.max(1) as i32, h.max(1) as i32), ColorType::RGBA8888, AlphaType::Premul, None), None, None).expect("lienzo")
}
fn leer(s: &mut Surface, w: usize, h: usize) -> Img {
    let info = ImageInfo::new((w as i32, h as i32), ColorType::RGBA8888, AlphaType::Unpremul, None);
    let mut o = Img::nueva(w, h);
    if w > 0 && h > 0 { let _ = s.read_pixels(&info, &mut o.rgba, w * 4, (0, 0)); }
    o
}
/// El muestreo de imageSmoothingQuality = 'high' de Chrome: cúbico (Catmull-Rom) al ampliar, lineal con mipmaps al reducir.
fn muestreo(m: &Matrix) -> SamplingOptions {
    let sx = (m.scale_x() as f64).hypot(m.skew_y() as f64);
    let sy = (m.skew_x() as f64).hypot(m.scale_y() as f64);
    if sx.min(sy) < 1.0 { SamplingOptions::new(FilterMode::Linear, MipmapMode::Linear) } else { SamplingOptions::from(CubicResampler::catmull_rom()) }
}

/// Un lienzo de W×H relleno de `fondo` (o transparente) con `src` dibujado con la transformación M (setTransform + drawImage).
pub fn dibujar(src: &Img, w: usize, h: usize, m: [f64; 6], fondo: Option<[u8; 3]>) -> Img {
    let mut s = superficie(w, h);
    let c = s.canvas();
    c.clear(match fondo { Some(f) => Color::from_rgb(f[0], f[1], f[2]), None => Color::TRANSPARENT });
    let mm = Matrix::new_all(m[0] as f32, m[2] as f32, m[4] as f32, m[1] as f32, m[3] as f32, m[5] as f32, 0.0, 0.0, 1.0);
    c.set_matrix(&mm.into());
    let img = src.sk();
    c.draw_image_rect_with_sampling_options(&img, None, Rect::from_wh(src.w as f32, src.h as f32), muestreo(&mm), &Paint::default());
    leer(&mut s, w, h)
}
/// drawImage(src, sx, sy, sw, sh, 0, 0, dw, dh) con calidad alta sobre un lienzo transparente de dw×dh.
pub fn recortar_escalar(src: &Img, sx: f64, sy: f64, sw: f64, sh: f64, dw: usize, dh: usize) -> Img {
    let mut s = superficie(dw, dh);
    let c = s.canvas();
    c.clear(Color::TRANSPARENT);
    let img = src.sk();
    let m = Matrix::scale(((dw as f64 / sw) as f32, (dh as f64 / sh) as f32));
    c.draw_image_rect_with_sampling_options(&img, Some((&Rect::from_xywh(sx as f32, sy as f32, sw as f32, sh as f32), skia_safe::canvas::SrcRectConstraint::Fast)), Rect::from_wh(dw as f32, dh as f32), muestreo(&m), &Paint::default());
    leer(&mut s, dw, dh)
}

/// Un lienzo para dibujar texto en negro y leer su alfa (como renderC de la web), reutilizable.
pub struct Tinta { s: Surface, pub w: usize, pub h: usize, pub alfa: Vec<u8> }
impl Tinta {
    pub fn nueva(w: usize, h: usize) -> Tinta {
        let s = surfaces::raster(&ImageInfo::new((w.max(1) as i32, h.max(1) as i32), ColorType::Alpha8, AlphaType::Premul, None), None, None).expect("tinta");
        Tinta { s, w, h, alfa: vec![0; w * h] }
    }
    pub fn medida(&mut self, w: usize, h: usize) { if w != self.w || h != self.h { *self = Tinta::nueva(w, h); } }
    /// Dibuja el trazo (relleno, con suavizado) y deja el alfa en `self.alfa`.
    pub fn pintar(&mut self, p: &Path) -> &[u8] {
        let c = self.s.canvas();
        c.clear(Color::TRANSPARENT);
        let mut pt = Paint::default(); pt.set_anti_alias(true); pt.set_color(Color::BLACK);
        c.draw_path(p, &pt);
        let info = ImageInfo::new((self.w as i32, self.h as i32), ColorType::Alpha8, AlphaType::Premul, None);
        if self.w > 0 && self.h > 0 { let _ = self.s.read_pixels(&info, &mut self.alfa, self.w, (0, 0)); }
        &self.alfa
    }
    /// Varios trazos, uno tras otro (cada uno como un fillText: el alfa se compone encima).
    pub fn pintar_varios(&mut self, ps: &[Path]) -> &[u8] {
        let c = self.s.canvas();
        c.clear(Color::TRANSPARENT);
        let mut pt = Paint::default(); pt.set_anti_alias(true); pt.set_color(Color::BLACK);
        for p in ps { c.draw_path(p, &pt); }
        let info = ImageInfo::new((self.w as i32, self.h as i32), ColorType::Alpha8, AlphaType::Premul, None);
        if self.w > 0 && self.h > 0 { let _ = self.s.read_pixels(&info, &mut self.alfa, self.w, (0, 0)); }
        &self.alfa
    }
}

/// Un lienzo RGBA para componer recortes (el de la lectura de una línea): rellenar, dibujar el Original con una
/// transformación, tapar con polígonos y leer sus píxeles.
pub struct Lienzo { s: Surface, pub w: usize, pub h: usize }
impl Lienzo {
    pub fn nuevo(w: usize, h: usize) -> Lienzo { Lienzo { s: superficie(w, h), w: w.max(1), h: h.max(1) } }
    pub fn rellenar(&mut self, c: [u8; 3]) { self.s.canvas().clear(Color::from_rgb(c[0], c[1], c[2])); }
    /// setTransform(m) + drawImage(src, 0, 0) con calidad alta; la transformación vuelve a la identidad después.
    pub fn imagen(&mut self, src: &Img, m: [f64; 6]) {
        let mm = Matrix::new_all(m[0] as f32, m[2] as f32, m[4] as f32, m[1] as f32, m[3] as f32, m[5] as f32, 0.0, 0.0, 1.0);
        let c = self.s.canvas(); c.save(); c.set_matrix(&mm.into());
        c.draw_image_rect_with_sampling_options(&src.sk(), None, Rect::from_wh(src.w as f32, src.h as f32), muestreo(&mm), &Paint::default());
        c.restore();
    }
    pub fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, col: [u8; 3]) {
        let mut p = Paint::default(); p.set_anti_alias(true); p.set_color(Color::from_rgb(col[0], col[1], col[2]));
        self.s.canvas().draw_rect(Rect::from_xywh(x as f32, y as f32, w as f32, h as f32), &p);
    }
    /// Rellena los polígonos (regla nonzero) solo fuera de la franja horizontal [yc, yc+hc] (clip evenodd del lienzo entero y la franja).
    pub fn poligonos_fuera_de_franja(&mut self, polys: &[Vec<(f64, f64)>], yc: f64, hc: f64, col: [u8; 3]) {
        let (w, h) = (self.w as f32, self.h as f32);
        let mut clip = skia_safe::PathBuilder::new();
        clip.add_rect(Rect::from_wh(w, h), None, None); clip.add_rect(Rect::from_xywh(0.0, yc as f32, w, hc as f32), None, None);
        let mut clip = clip.detach(); clip.set_fill_type(skia_safe::PathFillType::EvenOdd);
        let mut pb = skia_safe::PathBuilder::new();
        for q in polys { if q.is_empty() { continue; } pb.move_to((q[0].0 as f32, q[0].1 as f32)); for t in &q[1..] { pb.line_to((t.0 as f32, t.1 as f32)); } pb.close(); }
        let path = pb.detach();
        let mut p = Paint::default(); p.set_anti_alias(true); p.set_color(Color::from_rgb(col[0], col[1], col[2]));
        let c = self.s.canvas(); c.save(); c.clip_path(&clip, skia_safe::ClipOp::Intersect, true); c.draw_path(&path, &p); c.restore();
    }
    pub fn leer(&mut self) -> Img { let (w, h) = (self.w, self.h); leer(&mut self.s, w, h) }
}
