//! Compara dos formas de rellenar lo de detrás de un texto borrado con la MISMA máscara, frente a la imagen limpia real:
//! el relleno actual (continuación armónica + parches, fondo::rellena) y MI-GAN (red de Picsart, MIT, ONNX con tract).
//! `sonda_relleno MIGAN.onnx DIR SALIDA.jsonl [N]`: DIR/muestra.json de OTR (archivo con texto y objetivo_img limpia);
//! la máscara son los píxeles en que difieren, con 2 px de margen (lo que habría que reconstruir).
use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;
use tract_onnx::prelude::*;

type Plan = SimplePlan<TypedFact, Box<dyn TypedOp>, Graph<TypedFact, Box<dyn TypedOp>>>;

fn psnr(a: &[f32], b: &[u8], m: &[u8]) -> f64 {
    let (mut s, mut n) = (0f64, 0f64);
    for i in 0..m.len() { if m[i] == 0 { continue; } for c in 0..3 { let d = a[3 * i + c] as f64 - b[4 * i + c] as f64; s += d * d; } n += 3.0; }
    if n == 0.0 || s == 0.0 { 99.0 } else { 10.0 * (255.0f64 * 255.0 / (s / n)).log10() }
}

/// MI-GAN en un recorte cuadrado alrededor del hueco (con contexto), a 512 × 512, y de vuelta solo en el hueco.
fn migan(plan: &Plan, img: &[u8], w: usize, h: usize, m: &[u8]) -> Vec<f32> {
    let mut out: Vec<f32> = (0..w * h).flat_map(|i| [img[4 * i] as f32, img[4 * i + 1] as f32, img[4 * i + 2] as f32]).collect();
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h { for x in 0..w { if m[y * w + x] != 0 { x0 = x0.min(x); y0 = y0.min(y); x1 = x1.max(x); y1 = y1.max(y); } } }
    if x1 < x0 { return out; }
    // lado: el del hueco con la mitad más de contexto por cada lado, al menos 256
    let minimo = std::env::var("RECREAR_RELLENO_LADO_MIN").ok().and_then(|v| v.parse::<f64>().ok()).unwrap_or(256.0);
    let lado = (((x1 - x0 + 1).max(y1 - y0 + 1)) as f64 * 2.0).max(minimo).min(w.max(h) as f64) as usize;
    let (cx, cy) = ((x0 + x1) / 2, (y0 + y1) / 2);
    let rx = (cx as isize - lado as isize / 2).clamp(0, (w as isize - lado as isize).max(0)) as usize;
    let ry = (cy as isize - lado as isize / 2).clamp(0, (h as isize - lado as isize).max(0)) as usize;
    let (rw, rh) = (lado.min(w), lado.min(h));
    const S: usize = 512;
    let mut xi = tract_ndarray::Array4::<u8>::zeros((1, 3, S, S));
    let mut xm = tract_ndarray::Array4::<u8>::zeros((1, 1, S, S));
    for v in 0..S { for u in 0..S {
        let (sx, sy) = (rx + (u * rw / S).min(rw - 1), ry + (v * rh / S).min(rh - 1));
        let i = sy * w + sx;
        for c in 0..3 { xi[[0, c, v, u]] = img[4 * i + c]; }
        xm[[0, 0, v, u]] = if m[i] != 0 { 0 } else { 255 };
    } }
    let Ok(r) = plan.run(tvec!(xi.into_tensor().into(), xm.into_tensor().into())) else { return out };
    let Ok(o) = r[0].to_array_view::<u8>() else { return out };
    for y in ry..ry + rh { for x in rx..rx + rw {
        let i = y * w + x; if m[i] == 0 { continue; }
        // bilineal desde la salida de 512
        let (fu, fv) = (((x - rx) as f64 + 0.5) * S as f64 / rw as f64 - 0.5, ((y - ry) as f64 + 0.5) * S as f64 / rh as f64 - 0.5);
        let (u0, v0) = (fu.floor().clamp(0.0, (S - 1) as f64) as usize, fv.floor().clamp(0.0, (S - 1) as f64) as usize);
        let (u1, v1) = ((u0 + 1).min(S - 1), (v0 + 1).min(S - 1)); let (au, av) = ((fu - u0 as f64).clamp(0.0, 1.0), (fv - v0 as f64).clamp(0.0, 1.0));
        for c in 0..3 {
            let g = |u: usize, v: usize| o[[0, c, v, u]] as f64;
            out[3 * i + c] = (g(u0, v0) * (1.0 - au) * (1.0 - av) + g(u1, v0) * au * (1.0 - av) + g(u0, v1) * (1.0 - au) * av + g(u1, v1) * au * av) as f32;
        }
    } }
    out
}

/// LaMa (big-lama, Apache-2.0; ONNX de Carve, 512 × 512, imagen y máscara en 0..1, máscara 1 = hueco), igual que migan().
fn lama(plan: &Plan, img: &[u8], w: usize, h: usize, m: &[u8]) -> Vec<f32> {
    let mut out: Vec<f32> = (0..w * h).flat_map(|i| [img[4 * i] as f32, img[4 * i + 1] as f32, img[4 * i + 2] as f32]).collect();
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h { for x in 0..w { if m[y * w + x] != 0 { x0 = x0.min(x); y0 = y0.min(y); x1 = x1.max(x); y1 = y1.max(y); } } }
    if x1 < x0 { return out; }
    let minimo = std::env::var("RECREAR_RELLENO_LADO_MIN").ok().and_then(|v| v.parse::<f64>().ok()).unwrap_or(256.0);
    let lado = (((x1 - x0 + 1).max(y1 - y0 + 1)) as f64 * 2.0).max(minimo).min(w.max(h) as f64) as usize;
    let (cx, cy) = ((x0 + x1) / 2, (y0 + y1) / 2);
    let rx = (cx as isize - lado as isize / 2).clamp(0, (w as isize - lado as isize).max(0)) as usize;
    let ry = (cy as isize - lado as isize / 2).clamp(0, (h as isize - lado as isize).max(0)) as usize;
    let (rw, rh) = (lado.min(w), lado.min(h));
    const S: usize = 512;
    let mut xi = tract_ndarray::Array4::<f32>::zeros((1, 3, S, S));
    let mut xm = tract_ndarray::Array4::<f32>::zeros((1, 1, S, S));
    for v in 0..S { for u in 0..S {
        let (sx, sy) = (rx + (u * rw / S).min(rw - 1), ry + (v * rh / S).min(rh - 1));
        let i = sy * w + sx;
        let hu = m[i] != 0;
        for c in 0..3 { xi[[0, c, v, u]] = if hu { 0.0 } else { img[4 * i + c] as f32 / 255.0 }; }
        xm[[0, 0, v, u]] = if hu { 1.0 } else { 0.0 };
    } }
    let Ok(r) = plan.run(tvec!(xi.into_tensor().into(), xm.into_tensor().into())) else { return out };
    let Ok(o) = r[0].to_array_view::<f32>() else { return out };
    let k = if o.iter().fold(0f32, |a, &b| a.max(b)) <= 1.5 { 255.0 } else { 1.0 };
    for y in ry..ry + rh { for x in rx..rx + rw {
        let i = y * w + x; if m[i] == 0 { continue; }
        let (fu, fv) = (((x - rx) as f64 + 0.5) * S as f64 / rw as f64 - 0.5, ((y - ry) as f64 + 0.5) * S as f64 / rh as f64 - 0.5);
        let (u0, v0) = (fu.floor().clamp(0.0, (S - 1) as f64) as usize, fv.floor().clamp(0.0, (S - 1) as f64) as usize);
        let (u1, v1) = ((u0 + 1).min(S - 1), (v0 + 1).min(S - 1)); let (au, av) = ((fu - u0 as f64).clamp(0.0, 1.0), (fv - v0 as f64).clamp(0.0, 1.0));
        for c in 0..3 {
            let g = |u: usize, v: usize| o[[0, c, v, u]] as f64 * k;
            out[3 * i + c] = (g(u0, v0) * (1.0 - au) * (1.0 - av) + g(u1, v0) * au * (1.0 - av) + g(u0, v1) * (1.0 - au) * av + g(u1, v1) * au * av).clamp(0.0, 255.0) as f32;
        }
    } }
    out
}

fn cargar(ruta: &str, dt: DatumType) -> Plan {
    let bytes = std::fs::read(ruta).expect("modelo");
    let onnx = tract_onnx::onnx();
    let mut proto = onnx.proto_model_for_read(&mut std::io::Cursor::new(bytes)).unwrap();
    if let Some(g) = proto.graph.as_mut() {
        g.value_info.clear();
        for n in g.node.iter_mut().filter(|n| n.op_type == "Resize") {
            for at in n.attribute.iter_mut() { if at.name == "coordinate_transformation_mode" && at.s == b"pytorch_half_pixel" { at.s = b"half_pixel".to_vec(); } }
        }
    }
    let model = onnx.model_for_proto_model(&proto).unwrap()
        .with_input_fact(0, InferenceFact::dt_shape(dt, [1, 3, 512, 512])).unwrap()
        .with_input_fact(1, InferenceFact::dt_shape(dt, [1, 1, 512, 512])).unwrap();
    model.into_optimized().unwrap().into_runnable().unwrap()
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let t = std::time::Instant::now();
    let plan_lama = std::env::var("RECREAR_LAMA").ok().map(|r| cargar(&r, f32::datum_type()));
    if plan_lama.is_some() { eprintln!("LaMa cargado en {} ms", t.elapsed().as_millis()); }
    let bytes = std::fs::read(&a[1]).expect("modelo");
    let onnx = tract_onnx::onnx();
    let mut proto = onnx.proto_model_for_read(&mut std::io::Cursor::new(bytes)).unwrap();
    if let Some(g) = proto.graph.as_mut() {
        g.value_info.clear();
        // tract no conoce «pytorch_half_pixel» en Resize; con tamaños de salida mayores que 1 es lo mismo que «half_pixel»
        for n in g.node.iter_mut().filter(|n| n.op_type == "Resize") {
            for at in n.attribute.iter_mut() { if at.name == "coordinate_transformation_mode" && at.s == b"pytorch_half_pixel" { at.s = b"half_pixel".to_vec(); } }
        }
    }
    let model = onnx.model_for_proto_model(&proto).unwrap()
        .with_input_fact(0, u8::fact([1, 3, 512, 512]).into()).unwrap()
        .with_input_fact(1, u8::fact([1, 1, 512, 512]).into()).unwrap();
    let plan = model.into_optimized().unwrap().into_runnable().unwrap();
    let dir = Path::new(&a[2]);
    let m: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(dir.join("muestra.json")).unwrap()).unwrap();
    let n = a.get(4).and_then(|s| s.parse().ok()).unwrap_or(m.len());
    let mut f = std::fs::File::create(&a[3]).unwrap();
    for x in m.iter().take(n) {
        let id = x["image_id"].as_str().unwrap();
        let im = recrear_nucleo::entrada::abrir_archivo(&dir.join(x["archivo"].as_str().unwrap())).unwrap();
        let gt = recrear_nucleo::entrada::abrir_archivo(&dir.join(x["objetivo_img"].as_str().unwrap())).unwrap();
        let (w, h) = (im.w, im.h);
        let m0: Vec<u8> = (0..w * h).map(|i| (im.rgba[4 * i..4 * i + 3] != gt.rgba[4 * i..4 * i + 3]) as u8).collect();
        let mut mk = m0.clone();
        for _ in 0..2 { let prev = mk.clone(); for y in 0..h { for x in 0..w { if prev[y * w + x] != 0 { continue; }
            if (x > 0 && prev[y * w + x - 1] != 0) || (x + 1 < w && prev[y * w + x + 1] != 0) || (y > 0 && prev[(y - 1) * w + x] != 0) || (y + 1 < h && prev[(y + 1) * w + x] != 0) { mk[y * w + x] = 1; } } } }
        let t0 = std::time::Instant::now();
        let a1 = recrear_texto::fondo::rellena(&im.rgba, &mk, None, w, h, None, 8000.0).unwrap_or_default();
        let t1 = t0.elapsed().as_millis();
        let t0 = std::time::Instant::now();
        let a2 = migan(&plan, &im.rgba, w, h, &mk);
        let t2 = t0.elapsed().as_millis();
        let t0 = std::time::Instant::now();
        let a3 = plan_lama.as_ref().map(|p| lama(p, &im.rgba, w, h, &mk));
        let t3 = t0.elapsed().as_millis();
        let entrada: Vec<f32> = (0..w * h).flat_map(|i| [im.rgba[4 * i] as f32, im.rgba[4 * i + 1] as f32, im.rgba[4 * i + 2] as f32]).collect();
        let r = json!({"id": id, "parte": x["parte"], "conjunto": x["conjunto"], "px": mk.iter().filter(|&&v| v != 0).count(),
            "psnr_entrada": psnr(&entrada, &gt.rgba, &mk), "psnr_parches": if a1.is_empty() { 0.0 } else { psnr(&a1, &gt.rgba, &mk) }, "psnr_migan": psnr(&a2, &gt.rgba, &mk), "ms_parches": t1, "ms_migan": t2,
            "psnr_lama": a3.as_ref().map(|t| psnr(t, &gt.rgba, &mk)), "ms_lama": t3});
        writeln!(f, "{r}").unwrap();
        eprintln!("{r}");
        if a.len() > 5 {
            // guarda las tres para mirarlas
            let guarda = |t: &[f32], s: &str| { let px: Vec<u8> = (0..w * h).flat_map(|i| [t[3 * i] as u8, t[3 * i + 1] as u8, t[3 * i + 2] as u8, 255]).collect();
                let img = skia_safe::images::raster_from_data(&skia_safe::ImageInfo::new((w as i32, h as i32), skia_safe::ColorType::RGBA8888, skia_safe::AlphaType::Unpremul, None), skia_safe::Data::new_copy(&px), w * 4).unwrap();
                std::fs::write(format!("{}/{id}_{s}.png", a[5]), img.encode(None, skia_safe::EncodedImageFormat::PNG, None).unwrap().as_bytes()).unwrap(); };
            if !a1.is_empty() { guarda(&a1, "parches"); } guarda(&a2, "migan"); if let Some(t) = &a3 { guarda(t, "lama"); }
        }
    }
}
