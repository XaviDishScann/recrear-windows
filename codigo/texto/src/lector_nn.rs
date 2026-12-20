//! Segundo lector de texto: PP-OCRv5 latín de PaddleOCR (Apache 2.0) en ONNX, ejecutado con tract (Rust puro, sin DLL
//! ni red). Lee una línea ya localizada (Tesseract sigue diciendo dónde está cada línea). Sus errores son distintos de
//! los de Tesseract (este se come alguna letra suelta; Tesseract falla más en espacios y signos): cuando no coinciden,
//! decide el dibujo de cada lectura sobre la tinta (afinar::otra_lectura). En FontAtlas, alguno de los dos acierta el
//! texto exacto en el 98,7 % de las líneas, frente al 92,7 % de Tesseract solo.
//!
//! Archivos, en la carpeta «modelos» junto al .exe (o en RECREAR_MODELOS): latin_rec.onnx (el modelo tal cual) y
//! latin_dict.txt (su diccionario, un carácter por línea). Sin ellos la app funciona igual, solo con Tesseract.
//! RECREAR_SIN_LECTOR_NN=1 lo apaga.
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use tract_onnx::prelude::*;

type Plan = SimplePlan<TypedFact, Box<dyn TypedOp>, Graph<TypedFact, Box<dyn TypedOp>>>;

/// El lector cargado: el modelo preparado (ancho variable) y su diccionario.
pub struct LectorNn { plan: Plan, dict: Vec<String> }

/// Alto de la entrada del modelo (PP-OCRv5 rec).
const ALTO: usize = 48;
/// Ancho máximo de la entrada (una línea muy larga se lee igual, a menor resolución horizontal).
const ANCHO_MAX: usize = 2400;

/// Dónde están los modelos: RECREAR_MODELOS, o la carpeta «modelos» junto al .exe.
pub fn carpeta() -> PathBuf {
    if let Some(d) = std::env::var_os("RECREAR_MODELOS") { return d.into(); }
    std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("modelos"))).unwrap_or_else(|| PathBuf::from("modelos"))
}

/// Las dimensiones dinámicas de los modelos exportados de PaddlePaddle se llaman «DynamicDimension.N», que tract no
/// acepta como símbolo: se cambian en memoria por «DynamicDimension_N» (mismo largo, así la protobuf no cambia).
pub(crate) fn parchear_dims(bytes: &mut [u8]) {
    let pat = b"DynamicDimension.";
    let mut i = 0;
    while i + pat.len() <= bytes.len() { if &bytes[i..i + pat.len()] == pat { bytes[i + pat.len() - 1] = b'_'; i += pat.len(); } else { i += 1; } }
}

/// tract usa instrucciones AVX y algunos de sus núcleos en ensamblador no limpian la mitad alta de los registros YMM al
/// acabar (VZEROUPPER): el hilo se queda con ese estado «sucio» y todo el código SSE que corra después en él (el núcleo
/// de la recreación, en los hilos de rayon) paga una penalización en cada instrucción. Medido en un Xeon: una
/// recreación de 62 s pasaba de 10 minutos después de leer texto en el mismo hilo. Se limpia tras cada ejecución.
#[inline]
pub(crate) fn limpiar_avx() {
    #[cfg(target_arch = "x86_64")]
    {
        if std::arch::is_x86_feature_detected!("avx") {
            #[target_feature(enable = "avx")]
            unsafe fn vzeroupper() { std::arch::x86_64::_mm256_zeroupper() }
            // SAFETY: la CPU tiene AVX (comprobado justo antes); VZEROUPPER solo pone a cero las mitades altas
            unsafe { vzeroupper() }
        }
    }
}

static GLOBAL: OnceLock<Option<LectorNn>> = OnceLock::new();

/// El lector del programa (se carga la primera vez). None si no están los modelos o está apagado.
pub fn global() -> Option<&'static LectorNn> {
    if std::env::var_os("RECREAR_SIN_LECTOR_NN").is_some_and(|v| v != "0") { return None; }
    GLOBAL.get_or_init(|| LectorNn::cargar(&carpeta()).ok()).as_ref()
}

impl LectorNn {
    pub fn cargar(dir: &Path) -> Result<LectorNn, String> {
        let mut bytes = std::fs::read(dir.join("latin_rec.onnx")).map_err(|e| format!("sin el modelo del lector en «{}»: {e}", dir.display()))?;
        parchear_dims(&mut bytes);
        let mut model = tract_onnx::onnx().model_for_read(&mut std::io::Cursor::new(bytes)).map_err(|e| format!("modelo del lector dañado: {e}"))?;
        let w = model.symbols.sym("W");
        model = model.with_input_fact(0, f32::fact([1.to_dim(), 3.to_dim(), ALTO.to_dim(), w.to_dim()]).into()).map_err(|e| e.to_string())?;
        let plan = model.into_optimized().map_err(|e| e.to_string())?.into_runnable().map_err(|e| e.to_string())?;
        let dict: Vec<String> = std::fs::read_to_string(dir.join("latin_dict.txt")).map_err(|e| format!("sin el diccionario del lector: {e}"))?
            .lines().map(|l| l.trim_end_matches('\r').to_string()).collect();
        if dict.len() < 50 { return Err("diccionario del lector incompleto".into()); }
        crate::lector_nn::limpiar_avx(); // optimizar el modelo también ejecuta núcleos de tract
        Ok(LectorNn { plan, dict })
    }

    /// Lee la línea del rectángulo girado `caja` = [centro x, centro y, ancho, alto, giro en radianes] de una imagen RGBA
    /// de `iw` × `ih`. Devuelve el texto y la confianza media de sus letras (0..1). None si no hay nada que leer.
    pub fn leer_caja(&self, rgba: &[u8], iw: usize, ih: usize, caja: [f64; 5]) -> Option<(String, f32)> {
        let [cx, cy, w, h, ang] = caja;
        if !(w.is_finite() && h.is_finite() && cx.is_finite() && cy.is_finite() && ang.is_finite()) || w < 2.0 || h < 2.0 || iw < 2 || ih < 2 { return None; }
        if rgba.len() < iw * ih * 4 { return None; }
        // margen como en los recortes con que se entrenó: un poco arriba y abajo, algo más a los lados
        let (mw, mh) = (w + 0.6 * h, 1.3 * h);
        let nw = (((ALTO as f64) * mw / mh).ceil() as usize).clamp(16, ANCHO_MAX);
        let (c, s) = (ang.cos(), ang.sin());
        let mut x = tract_ndarray::Array4::<f32>::zeros((1, 3, ALTO, nw));
        let px = |xx: isize, yy: isize, k: usize| -> f64 {
            let (xx, yy) = (xx.clamp(0, iw as isize - 1) as usize, yy.clamp(0, ih as isize - 1) as usize);
            rgba[(yy * iw + xx) * 4 + k] as f64
        };
        for v in 0..ALTO {
            for u in 0..nw {
                let lx = ((u as f64 + 0.5) / nw as f64 - 0.5) * mw; let ly = ((v as f64 + 0.5) / ALTO as f64 - 0.5) * mh;
                let sx = cx + lx * c - ly * s - 0.5; let sy = cy + lx * s + ly * c - 0.5;
                let (x0, y0) = (sx.floor(), sy.floor()); let (fx, fy) = (sx - x0, sy - y0); let (x0, y0) = (x0 as isize, y0 as isize);
                // BGR, como lee las imágenes PaddleOCR (cv2)
                for (canal, k) in [(0usize, 2usize), (1, 1), (2, 0)] {
                    let val = px(x0, y0, k) * (1.0 - fx) * (1.0 - fy) + px(x0 + 1, y0, k) * fx * (1.0 - fy) + px(x0, y0 + 1, k) * (1.0 - fx) * fy + px(x0 + 1, y0 + 1, k) * fx * fy;
                    x[[0, canal, v, u]] = ((val / 255.0 - 0.5) / 0.5) as f32;
                }
            }
        }
        let out = self.plan.run(tvec!(x.into_tensor().into()));
        limpiar_avx();
        let out = out.ok()?;
        let o = out[0].to_array_view::<f32>().ok()?;
        if o.ndim() != 3 { return None; }
        let (t, k) = (o.shape()[1], o.shape()[2]);
        let mut texto = String::new(); let mut confs = Vec::new(); let mut prev = usize::MAX;
        for i in 0..t {
            let mut mejor = 0usize;
            for j in 1..k { if o[[0, i, j]] > o[[0, i, mejor]] { mejor = j; } }
            if mejor != prev && mejor != 0 {
                // el último índice (más allá del diccionario) es el espacio
                texto.push_str(self.dict.get(mejor - 1).map(|s| s.as_str()).unwrap_or(" "));
                confs.push(o[[0, i, mejor]]);
            }
            prev = mejor;
        }
        let texto = texto.split_whitespace().collect::<Vec<_>>().join(" ");
        if texto.is_empty() { return None; }
        Some((texto, confs.iter().sum::<f32>() / confs.len().max(1) as f32))
    }
}
