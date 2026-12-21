//! Relleno de lo de detrás de las letras con una red: MI-GAN de Picsart AI Research (MIT, ONNX de sus autores), con
//! tract (Rust puro, sin DLL ni red). Sustituye a la copia de parches (PatchMatch) en los trozos del hueco que tienen
//! dibujo o textura (fotos, ilustraciones); lo liso sigue con la continuación armónica, exacta en fondos planos.
//! La red ve un cuadrado de la imagen alrededor del hueco, con contexto (el doble del hueco, al menos 256 px), a
//! 512 × 512, y solo se toma lo que da dentro del hueco.
//! Medido en OTR (texto superpuesto a fotos, frente a la foto limpia, la misma máscara): pruebas/benchmarks-texto/fase1.
//!
//! Archivo: migan.onnx en la carpeta «modelos» (la de lector_nn). Sin él, la copia de parches de siempre.
//! RECREAR_SIN_RELLENO_NN=1 lo apaga.
use std::path::Path;
use std::sync::OnceLock;
use tract_onnx::prelude::*;

type Plan = SimplePlan<TypedFact, Box<dyn TypedOp>, Graph<TypedFact, Box<dyn TypedOp>>>;

pub struct RellenoNn { plan: Plan }

/// El lado de la entrada de la red.
const S: usize = 512;

static GLOBAL: OnceLock<Option<RellenoNn>> = OnceLock::new();

/// El relleno del programa (se carga la primera vez). None si no está el modelo, está apagado o no pasa su autoprueba.
pub fn global() -> Option<&'static RellenoNn> {
    if std::env::var_os("RECREAR_SIN_RELLENO_NN").is_some_and(|v| v != "0") { return None; }
    GLOBAL.get_or_init(|| RellenoNn::cargar(&crate::lector_nn::carpeta()).ok().filter(|r| r.autoprueba())).as_ref()
}

impl RellenoNn {
    pub fn cargar(dir: &Path) -> Result<RellenoNn, String> {
        let bytes = std::fs::read(dir.join("migan.onnx")).map_err(|e| format!("sin el modelo de relleno en «{}»: {e}", dir.display()))?;
        let onnx = tract_onnx::onnx();
        let mut proto = onnx.proto_model_for_read(&mut std::io::Cursor::new(bytes)).map_err(|e| format!("modelo de relleno dañado: {e}"))?;
        if let Some(g) = proto.graph.as_mut() {
            g.value_info.clear();
            // tract no conoce «pytorch_half_pixel» en Resize; con salidas de más de 1 px es lo mismo que «half_pixel»
            for n in g.node.iter_mut().filter(|n| n.op_type == "Resize") {
                for at in n.attribute.iter_mut() { if at.name == "coordinate_transformation_mode" && at.s == b"pytorch_half_pixel" { at.s = b"half_pixel".to_vec(); } }
            }
        }
        let model = onnx.model_for_proto_model(&proto).map_err(|e| format!("modelo de relleno dañado: {e:?}"))?
            .with_input_fact(0, u8::fact([1, 3, S, S]).into()).map_err(|e| e.to_string())?
            .with_input_fact(1, u8::fact([1, 1, S, S]).into()).map_err(|e| e.to_string())?;
        let plan = model.into_optimized().map_err(|e| e.to_string())?.into_runnable().map_err(|e| e.to_string())?;
        crate::lector_nn::limpiar_avx();
        Ok(RellenoNn { plan })
    }

    /// Autoprueba: un fondo liso con grano y un hueco en medio tiene que salir del color del fondo. Con la versión de tract
    /// que llevaba la app (0.21.10, la que admiten wgpu y egui) la red devolvía ceros: lo de detrás de un texto editado salía
    /// negro en cuanto el fondo tenía textura (un plano escaneado, un JPEG). Si no la pasa, no se usa (va la copia de parches).
    pub fn autoprueba(&self) -> bool {
        let (w, h) = (96usize, 96usize); let base = [200u8, 182, 150];
        let mut s = 12345u32; let mut azar = || { s ^= s << 13; s ^= s >> 17; s ^= s << 5; (s % 7) as i32 - 3 };
        let rgba: Vec<u8> = (0..w * h).flat_map(|_| { let d = azar(); [(base[0] as i32 + d) as u8, (base[1] as i32 + d) as u8, (base[2] as i32 + d) as u8, 255] }).collect();
        let hueco: Vec<u8> = (0..w * h).map(|i| { let (x, y) = (i % w, i / w); (x >= 36 && x < 60 && y >= 40 && y < 56) as u8 }).collect();
        let Some(r) = self.rellenar(&rgba, w, h, &hueco) else { return false };
        let (mut m, mut n) = ([0f64; 3], 0f64);
        for i in 0..w * h { if hueco[i] != 0 { for c in 0..3 { m[c] += r[3 * i + c] as f64; } n += 1.0; } }
        let ok = n > 0.0 && (0..3).all(|c| (m[c] / n - base[c] as f64).abs() <= 25.0);
        if !ok { eprintln!("relleno MI-GAN: no pasa la autoprueba (hueco {:.0} {:.0} {:.0} donde el fondo es {:?}); se usa la copia de parches", m[0] / n.max(1.0), m[1] / n.max(1.0), m[2] / n.max(1.0), base); }
        ok
    }

    /// Rellena el hueco (`hueco[i] != 0`) de una ventana RGBA `w` × `h`: devuelve la ventana en RGB (f32), igual fuera del
    /// hueco y con lo que da la red dentro. None si la red no pudo.
    pub fn rellenar(&self, rgba: &[u8], w: usize, h: usize, hueco: &[u8]) -> Option<Vec<f32>> {
        if w < 2 || h < 2 || rgba.len() < w * h * 4 || hueco.len() < w * h { return None; }
        let (sx, sy) = (w as f64 / S as f64, h as f64 / S as f64);
        let mut xi = tract_ndarray::Array4::<u8>::zeros((1, 3, S, S));
        let mut xm = tract_ndarray::Array4::<u8>::zeros((1, 1, S, S));
        for v in 0..S {
            let (ya, yb) = ((v as f64 * sy).floor() as usize, (((v + 1) as f64 * sy).ceil() as usize).min(h).max((v as f64 * sy).floor() as usize + 1));
            for u in 0..S {
                let (xa, xb) = ((u as f64 * sx).floor() as usize, (((u + 1) as f64 * sx).ceil() as usize).min(w).max((u as f64 * sx).floor() as usize + 1));
                // la media de lo conocido del área (al reducir) o el píxel de debajo (al ampliar); el área es hueco si toca hueco
                let (mut s, mut n, mut hay_hueco) = ([0u32; 3], 0u32, false);
                for y in ya..yb.min(h) { for x in xa..xb.min(w) { let i = y * w + x; if hueco[i] != 0 { hay_hueco = true; continue; } for c in 0..3 { s[c] += rgba[4 * i + c] as u32; } n += 1; } }
                if n > 0 { for c in 0..3 { xi[[0, c, v, u]] = ((s[c] + n / 2) / n) as u8; } }
                xm[[0, 0, v, u]] = if hay_hueco { 0 } else { 255 };
            }
        }
        let r = self.plan.run(tvec!(xi.into_tensor().into(), xm.into_tensor().into()));
        crate::lector_nn::limpiar_avx();
        let r = r.ok()?;
        let o = r[0].to_array_view::<u8>().ok()?;
        if o.shape() != [1, 3, S, S] { return None; }
        let mut out: Vec<f32> = (0..w * h).flat_map(|i| [rgba[4 * i] as f32, rgba[4 * i + 1] as f32, rgba[4 * i + 2] as f32]).collect();
        for y in 0..h { for x in 0..w {
            let i = y * w + x; if hueco[i] == 0 { continue; }
            let (fu, fv) = ((x as f64 + 0.5) / sx - 0.5, (y as f64 + 0.5) / sy - 0.5);
            let (u0, v0) = (fu.floor().clamp(0.0, (S - 1) as f64) as usize, fv.floor().clamp(0.0, (S - 1) as f64) as usize);
            let (u1, v1) = ((u0 + 1).min(S - 1), (v0 + 1).min(S - 1));
            let (au, av) = ((fu - u0 as f64).clamp(0.0, 1.0), (fv - v0 as f64).clamp(0.0, 1.0));
            for c in 0..3 {
                let g = |u: usize, v: usize| o[[0, c, v, u]] as f64;
                out[3 * i + c] = (g(u0, v0) * (1.0 - au) * (1.0 - av) + g(u1, v0) * au * (1.0 - av) + g(u0, v1) * (1.0 - au) * av + g(u1, v1) * au * av) as f32;
            }
        } }
        Some(out)
    }
}

/// El cuadrado de contexto para un hueco con caja [x0, y0, x1, y1) en una imagen `iw` × `ih`: el doble del hueco y al
/// menos 256 px de lado (o la imagen entera si es más pequeña), centrado en el hueco y dentro de la imagen.
pub fn ventana(caja: [i64; 4], iw: usize, ih: usize) -> [i64; 4] {
    let (hw, hh) = (caja[2] - caja[0], caja[3] - caja[1]);
    let lado = ((hw.max(hh) as f64 * 2.0).max(256.0) as i64).min(iw.max(ih) as i64);
    let (lw, lh) = (lado.min(iw as i64), lado.min(ih as i64));
    let (cx, cy) = ((caja[0] + caja[2]) / 2, (caja[1] + caja[3]) / 2);
    let x0 = (cx - lw / 2).clamp(0, iw as i64 - lw); let y0 = (cy - lh / 2).clamp(0, ih as i64 - lh);
    [x0, y0, x0 + lw, y0 + lh]
}
