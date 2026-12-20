//! Detector de texto: PP-OCRv5 mobile det de PaddleOCR (Apache 2.0, el ONNX oficial de PaddlePaddle), ejecutado con
//! tract (Rust puro, sin DLL ni red). Encuentra las líneas que el análisis de página de Tesseract no ve: letras con
//! contorno o sombra sobre fotos, rótulos de colores, texto suelto por la imagen. El modelo da, por píxel, la
//! probabilidad de ser texto (DB, «binarización diferenciable»); como en PaddleOCR: umbral 0,3, cada mancha da su
//! rectángulo girado mínimo, se descarta si su probabilidad media es menor de 0,6 y se agranda (unclip 1,5) hasta el
//! tamaño de la línea. Lo que encuentra lo lee el segundo lector (lector_nn).
//!
//! Archivo: det.onnx en la carpeta «modelos» (la de lector_nn). Sin él la app funciona igual, solo con lo que ve
//! Tesseract. RECREAR_SIN_DETECTOR_NN=1 lo apaga.
use std::path::Path;
use std::sync::OnceLock;
use tract_onnx::prelude::*;

type Plan = SimplePlan<TypedFact, Box<dyn TypedOp>, Graph<TypedFact, Box<dyn TypedOp>>>;

pub struct DetectorNn { plan: Plan }

/// Una línea encontrada: [centro x, centro y, ancho (a lo largo del texto), alto, giro en radianes] en píxeles de la
/// imagen, y la probabilidad media de texto dentro (0..1).
#[derive(Clone, Copy, Debug)]
pub struct CajaDet { pub caja: [f64; 5], pub prob: f32 }

/// El lado largo con que se mira la imagen: las pequeñas se agrandan hasta él (el texto pequeño se ve mejor) y las
/// grandes se reducen hasta LADO_MAX (el tiempo crece con el área). Medido en OTR (entrenamiento, 302 palabras sobre
/// fotos): a 960 encuentra el 93,1 %, a 1280 el 95,4 % y a 1600 el 96,4 %.
const LADO: usize = 1600;
const LADO_MAX: usize = 1920;
const UMBRAL: f32 = 0.3;
const UMBRAL_CAJA: f32 = 0.6;
const UNCLIP: f64 = 1.5;

static GLOBAL: OnceLock<Option<DetectorNn>> = OnceLock::new();

/// El mapa de probabilidad de texto de una imagen (a la escala del modelo): dónde hay letras, píxel a píxel. Sirve
/// también al borrar: el hueco que se reconstruye cubre el texto aunque el ajuste de la fuente haya fallado.
pub struct Mapa { pub w: usize, pub h: usize, pub iw: usize, pub ih: usize, pub p: Vec<f32> }
impl Mapa {
    /// La probabilidad en el punto (x, y) de la imagen (el píxel del mapa más cercano).
    pub fn en(&self, x: f64, y: f64) -> f32 {
        let u = ((x * self.w as f64 / self.iw as f64).floor() as isize).clamp(0, self.w as isize - 1) as usize;
        let v = ((y * self.h as f64 / self.ih as f64).floor() as isize).clamp(0, self.h as isize - 1) as usize;
        self.p[v * self.w + u]
    }
}

/// El último mapa calculado y la huella de su imagen: detectar y borrar miran la misma imagen, se calcula una vez.
static ULTIMO: std::sync::Mutex<Option<(u64, std::sync::Arc<Mapa>)>> = std::sync::Mutex::new(None);
fn huella(rgba: &[u8], iw: usize, ih: usize) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325 ^ ((iw as u64) << 32 | ih as u64);
    for b in rgba.iter().step_by(61) { h ^= *b as u64; h = h.wrapping_mul(0x100000001b3); }
    h
}

/// El detector del programa (se carga la primera vez). None si no está el modelo o está apagado.
pub fn global() -> Option<&'static DetectorNn> {
    if std::env::var_os("RECREAR_SIN_DETECTOR_NN").is_some_and(|v| v != "0") { return None; }
    GLOBAL.get_or_init(|| DetectorNn::cargar(&crate::lector_nn::carpeta()).ok()).as_ref()
}

impl DetectorNn {
    pub fn cargar(dir: &Path) -> Result<DetectorNn, String> {
        let mut bytes = std::fs::read(dir.join("det.onnx")).map_err(|e| format!("sin el modelo del detector en «{}»: {e}", dir.display()))?;
        crate::lector_nn::parchear_dims(&mut bytes);
        let onnx = tract_onnx::onnx();
        let mut proto = onnx.proto_model_for_read(&mut std::io::Cursor::new(bytes)).map_err(|e| format!("modelo del detector dañado: {e}"))?;
        // las anotaciones de forma de los tensores intermedios traen expresiones («floor(H/2 - 1/2) + 1») que tract no
        // sabe leer; no hacen falta (tract deduce las formas), así que se quitan
        if let Some(g) = proto.graph.as_mut() { g.value_info.clear(); }
        let mut model = onnx.model_for_proto_model(&proto).map_err(|e| format!("modelo del detector dañado: {e:?}"))?;
        // alto y ancho múltiplos de 32 (32·a × 32·b): así tract ve que las salidas de cada reducción a la mitad y las
        // de las ampliaciones del cuello del modelo encajan (con un alto H suelto no lo puede probar)
        let (a, b) = (model.symbols.sym("a"), model.symbols.sym("b"));
        model = model.with_input_fact(0, f32::fact([1.to_dim(), 3.to_dim(), a.to_dim() * 32, b.to_dim() * 32]).into()).map_err(|e| e.to_string())?;
        let plan = model.into_optimized().map_err(|e| e.to_string())?.into_runnable().map_err(|e| e.to_string())?;
        crate::lector_nn::limpiar_avx(); // optimizar el modelo también ejecuta núcleos de tract
        Ok(DetectorNn { plan })
    }

    /// El mapa de probabilidad de texto de una imagen RGBA `iw` × `ih`, a la escala del modelo: (mapa, ancho, alto).
    pub fn mapa(&self, rgba: &[u8], iw: usize, ih: usize) -> Option<(Vec<f32>, usize, usize)> {
        if iw < 2 || ih < 2 || rgba.len() < iw * ih * 4 { return None; }
        let largo = iw.max(ih) as f64;
        // RECREAR_DET_LADO / RECREAR_DET_LADO_MAX: para medir otras escalas (las pruebas)
        let lado = std::env::var("RECREAR_DET_LADO").ok().and_then(|v| v.parse::<f64>().ok()).unwrap_or(LADO as f64);
        let lado_max = std::env::var("RECREAR_DET_LADO_MAX").ok().and_then(|v| v.parse::<f64>().ok()).unwrap_or(LADO_MAX as f64).max(lado);
        let k = if largo < lado { lado / largo } else if largo > lado_max { lado_max / largo } else { 1.0 };
        // múltiplos de 32 (las cinco reducciones a la mitad del modelo)
        let a32 = |v: f64| (((v / 32.0).round() as usize).max(1)) * 32;
        let (mw, mh) = (a32(iw as f64 * k), a32(ih as f64 * k));
        let (sx, sy) = (iw as f64 / mw as f64, ih as f64 / mh as f64);
        // BGR como lee PaddleOCR (cv2), con la media y la desviación de ImageNet en ese orden
        const MEDIA: [f64; 3] = [0.485, 0.456, 0.406];
        const DESV: [f64; 3] = [0.229, 0.224, 0.225];
        let mut x = tract_ndarray::Array4::<f32>::zeros((1, 3, mh, mw));
        let px = |xx: isize, yy: isize, c: usize| -> f64 { rgba[(yy.clamp(0, ih as isize - 1) as usize * iw + xx.clamp(0, iw as isize - 1) as usize) * 4 + c] as f64 };
        for v in 0..mh {
            for u in 0..mw {
                // el píxel de la imagen bajo el centro del píxel del modelo (bilineal; al reducir, la media de su área)
                let (fx, fy) = ((u as f64 + 0.5) * sx - 0.5, (v as f64 + 0.5) * sy - 0.5);
                let val: [f64; 3] = if sx > 1.5 || sy > 1.5 {
                    let (x0, x1) = (((u as f64) * sx).floor() as isize, (((u + 1) as f64) * sx).ceil() as isize);
                    let (y0, y1) = (((v as f64) * sy).floor() as isize, (((v + 1) as f64) * sy).ceil() as isize);
                    let mut s = [0f64; 3]; let mut n = 0f64;
                    for yy in y0..y1.max(y0 + 1) { for xx in x0..x1.max(x0 + 1) { for (c, sc) in s.iter_mut().enumerate() { *sc += px(xx, yy, c); } n += 1.0; } }
                    [s[0] / n, s[1] / n, s[2] / n]
                } else {
                    let (x0, y0) = (fx.floor(), fy.floor()); let (ax, ay) = (fx - x0, fy - y0); let (x0, y0) = (x0 as isize, y0 as isize);
                    let b = |c: usize| px(x0, y0, c) * (1.0 - ax) * (1.0 - ay) + px(x0 + 1, y0, c) * ax * (1.0 - ay) + px(x0, y0 + 1, c) * (1.0 - ax) * ay + px(x0 + 1, y0 + 1, c) * ax * ay;
                    [b(0), b(1), b(2)]
                };
                for (canal, c) in [(0usize, 2usize), (1, 1), (2, 0)] { x[[0, canal, v, u]] = ((val[c] / 255.0 - MEDIA[canal]) / DESV[canal]) as f32; }
            }
        }
        let out = self.plan.run(tvec!(x.into_tensor().into()));
        crate::lector_nn::limpiar_avx();
        let out = out.ok()?;
        let o = out[0].to_array_view::<f32>().ok()?;
        if o.ndim() != 4 || o.shape()[2] != mh || o.shape()[3] != mw { return None; }
        Some((o.iter().copied().collect(), mw, mh))
    }

    /// El mapa de probabilidad de texto de la imagen, del último cálculo si es la misma imagen.
    pub fn mapa_de(&self, rgba: &[u8], iw: usize, ih: usize) -> Option<std::sync::Arc<Mapa>> {
        let k = huella(rgba, iw, ih);
        if let Some((k0, m)) = ULTIMO.lock().ok()?.as_ref() { if *k0 == k { return Some(m.clone()); } }
        let (p, w, h) = self.mapa(rgba, iw, ih)?;
        let m = std::sync::Arc::new(Mapa { w, h, iw, ih, p });
        if let Ok(mut u) = ULTIMO.lock() { *u = Some((k, m.clone())); }
        Some(m)
    }

    /// Las líneas de texto de una imagen RGBA `iw` × `ih`, de arriba abajo.
    pub fn detectar(&self, rgba: &[u8], iw: usize, ih: usize) -> Vec<CajaDet> {
        let Some(mp) = self.mapa_de(rgba, iw, ih) else { return vec![] };
        let (m, mw, mh) = (&mp.p, mp.w, mp.h);
        let (sx, sy) = (iw as f64 / mw as f64, ih as f64 / mh as f64);
        let mut cajas: Vec<CajaDet> = manchas(m, mw, mh).into_iter().filter_map(|pts| {
            let r = rect_min(&pts)?;
            if r.w.min(r.h) < 3.0 { return None; }
            let prob = prob_media(m, mw, mh, &r);
            if prob < UMBRAL_CAJA { return None; }
            // unclip: el contorno agrandado una distancia área × 1,5 / perímetro (en un rectángulo, lo mismo por cada lado)
            let d = r.w * r.h * UNCLIP / (2.0 * (r.w + r.h));
            let r = Rect { w: r.w + 2.0 * d, h: r.h + 2.0 * d, ..r };
            if r.w.min(r.h) < 5.0 { return None; }
            Some(CajaDet { caja: a_imagen(&r, sx, sy), prob })
        }).collect();
        cajas.sort_by(|a, b| a.caja[1].partial_cmp(&b.caja[1]).unwrap().then(a.caja[0].partial_cmp(&b.caja[0]).unwrap()));
        cajas
    }
}

/// La caja para el segundo lector (lector_nn::leer_caja), que añade su margen a las cajas justas de Tesseract (0,3
/// altos arriba y abajo, 0,6 a lo ancho): la del detector ya lo lleva, así que se le quita antes.
pub fn caja_para_lector(c: [f64; 5]) -> [f64; 5] {
    let h = c[3] / 1.3;
    [c[0], c[1], (c[2] - 0.6 * h).max(2.0), h, c[4]]
}

/// Un rectángulo girado en el mapa: centro, lados (w a lo largo de `ang`) y giro.
#[derive(Clone, Copy, Debug)]
struct Rect { cx: f64, cy: f64, w: f64, h: f64, ang: f64 }

/// Los píxeles del borde de cada mancha (8-vecinos) por encima del umbral, en coordenadas del mapa (centros de píxel).
fn manchas(m: &[f32], w: usize, h: usize) -> Vec<Vec<[f64; 2]>> {
    let on = |x: usize, y: usize| m[y * w + x] > UMBRAL;
    let mut etiqueta = vec![u32::MAX; w * h];
    let mut out = Vec::new();
    let mut pila = Vec::new();
    for y0 in 0..h {
        for x0 in 0..w {
            if !on(x0, y0) || etiqueta[y0 * w + x0] != u32::MAX { continue; }
            let id = out.len() as u32; let mut borde = Vec::new();
            etiqueta[y0 * w + x0] = id; pila.push((x0, y0));
            while let Some((x, y)) = pila.pop() {
                let mut es_borde = x == 0 || y == 0 || x + 1 == w || y + 1 == h;
                for (dx, dy) in [(-1isize, -1isize), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                    let (nx, ny) = (x as isize + dx, y as isize + dy);
                    if nx < 0 || ny < 0 || nx >= w as isize || ny >= h as isize { continue; }
                    let (nx, ny) = (nx as usize, ny as usize);
                    if !on(nx, ny) { if dx == 0 || dy == 0 { es_borde = true; } continue; }
                    if etiqueta[ny * w + nx] == u32::MAX { etiqueta[ny * w + nx] = id; pila.push((nx, ny)); }
                }
                if es_borde { borde.push([x as f64, y as f64]); }
            }
            out.push(borde);
            if out.len() >= 1000 { return out; }
        }
    }
    out
}

/// El rectángulo de área mínima que contiene los puntos (envolvente convexa y calibres giratorios), como minAreaRect.
fn rect_min(pts: &[[f64; 2]]) -> Option<Rect> {
    if pts.is_empty() { return None; }
    let mut p: Vec<[f64; 2]> = pts.to_vec();
    p.sort_by(|a, b| a[0].partial_cmp(&b[0]).unwrap().then(a[1].partial_cmp(&b[1]).unwrap()));
    p.dedup();
    let cruz = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
    let mut env: Vec<[f64; 2]> = Vec::new();
    for pasada in 0..2 {
        let base = env.len();
        let it: Box<dyn Iterator<Item = &[f64; 2]>> = if pasada == 0 { Box::new(p.iter()) } else { Box::new(p.iter().rev()) };
        for &q in it { while env.len() >= base + 2 && cruz(env[env.len() - 2], env[env.len() - 1], q) <= 0.0 { env.pop(); } env.push(q); }
        env.pop();
    }
    if env.len() < 3 {
        // una mancha recta: su segmento (con el grosor de un píxel)
        let (a, b) = (p[0], p[p.len() - 1]); let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        return Some(Rect { cx: (a[0] + b[0]) / 2.0, cy: (a[1] + b[1]) / 2.0, w: dx.hypot(dy) + 1.0, h: 1.0, ang: dy.atan2(dx) });
    }
    let mut mejor: Option<(f64, Rect)> = None;
    for i in 0..env.len() {
        let (a, b) = (env[i], env[(i + 1) % env.len()]);
        let ang = (b[1] - a[1]).atan2(b[0] - a[0]); let (c, s) = (ang.cos(), ang.sin());
        let (mut u0, mut u1, mut v0, mut v1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
        for q in &env { let u = c * q[0] + s * q[1]; let v = -s * q[0] + c * q[1]; u0 = u0.min(u); u1 = u1.max(u); v0 = v0.min(v); v1 = v1.max(v); }
        // sobre los centros de los píxeles, como minAreaRect sobre el contorno
        let (w, h) = ((u1 - u0).max(1.0), (v1 - v0).max(1.0));
        let (um, vm) = ((u0 + u1) / 2.0, (v0 + v1) / 2.0);
        let r = Rect { cx: c * um - s * vm, cy: s * um + c * vm, w, h, ang };
        if mejor.as_ref().map_or(true, |m| w * h < m.0) { mejor = Some((w * h, r)); }
    }
    mejor.map(|m| m.1)
}

/// La probabilidad media del mapa dentro del rectángulo (box_score_fast de PaddleOCR).
fn prob_media(m: &[f32], w: usize, h: usize, r: &Rect) -> f32 {
    let (c, s) = (r.ang.cos(), r.ang.sin());
    let ext = (r.w.abs() * c.abs() + r.h.abs() * s.abs()) / 2.0; let ext_y = (r.w.abs() * s.abs() + r.h.abs() * c.abs()) / 2.0;
    let (x0, x1) = ((r.cx - ext).floor().max(0.0) as usize, ((r.cx + ext).ceil() as usize).min(w - 1));
    let (y0, y1) = ((r.cy - ext_y).floor().max(0.0) as usize, ((r.cy + ext_y).ceil() as usize).min(h - 1));
    let (mut sum, mut n) = (0f64, 0usize);
    for y in y0..=y1 { for x in x0..=x1 {
        let (dx, dy) = (x as f64 - r.cx, y as f64 - r.cy);
        if (c * dx + s * dy).abs() <= r.w / 2.0 && (-s * dx + c * dy).abs() <= r.h / 2.0 { sum += m[y * w + x] as f64; n += 1; }
    } }
    if n == 0 { 0.0 } else { (sum / n as f64) as f32 }
}

/// El rectángulo del mapa en píxeles de la imagen ([cx, cy, ancho, alto, giro], con el ancho a lo largo del texto: el
/// lado más largo, y el giro entre -90° y 90°; si es casi cuadrado, el lado más horizontal).
fn a_imagen(r: &Rect, sx: f64, sy: f64) -> [f64; 5] {
    let (c, s) = (r.ang.cos(), r.ang.sin());
    // los dos lados como vectores en la imagen (la escala puede ser algo distinta en x y en y)
    let eu = [c * r.w * sx, s * r.w * sy]; let ev = [-s * r.h * sx, c * r.h * sy];
    let (lu, lv) = (eu[0].hypot(eu[1]), ev[0].hypot(ev[1]));
    let horiz = |e: [f64; 2]| e[1].atan2(e[0]);
    let norm = |mut a: f64| { while a > std::f64::consts::FRAC_PI_2 { a -= std::f64::consts::PI; } while a <= -std::f64::consts::FRAC_PI_2 { a += std::f64::consts::PI; } a };
    let (au, av) = (norm(horiz(eu)), norm(horiz(ev)));
    let usar_u = if (lu - lv).abs() < 0.15 * lu.max(lv) { au.abs() <= av.abs() } else { lu >= lv };
    let (w, h, ang) = if usar_u { (lu, lv, au) } else { (lv, lu, av) };
    [r.cx * sx, r.cy * sy, w, h, ang]
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn rectangulo_minimo_girado() {
        // un rectángulo de 40 × 10 girado 30°, en puntos
        let (c, s) = (30f64.to_radians().cos(), 30f64.to_radians().sin());
        let mut pts = vec![];
        for i in 0..=40 { for j in 0..=10 { let (u, v) = (i as f64 - 20.0, j as f64 - 5.0); pts.push([100.0 + c * u - s * v, 50.0 + s * u + c * v]); } }
        let r = rect_min(&pts).unwrap();
        let (w, h) = if r.w >= r.h { (r.w, r.h) } else { (r.h, r.w) };
        assert!((w - 40.0).abs() < 0.6 && (h - 10.0).abs() < 0.6, "{r:?}");
        assert!((r.cx - 100.0).abs() < 0.5 && (r.cy - 50.0).abs() < 0.5);
        let a = a_imagen(&r, 1.0, 1.0);
        assert!((a[4] - 30f64.to_radians()).abs() < 0.02, "{a:?}");
    }
    #[test]
    fn manchas_separadas() {
        let (w, h) = (20, 10); let mut m = vec![0f32; w * h];
        for y in 2..5 { for x in 2..8 { m[y * w + x] = 0.9; } }
        for y in 6..9 { for x in 12..18 { m[y * w + x] = 0.9; } }
        let v = manchas(&m, w, h);
        assert_eq!(v.len(), 2);
        let r = rect_min(&v[0]).unwrap();
        assert!((prob_media(&m, w, h, &r) - 0.9).abs() < 1e-3);
    }
}
