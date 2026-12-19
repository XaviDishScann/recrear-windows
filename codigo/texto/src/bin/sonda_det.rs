//! Las líneas que encuentra el detector de texto (detector_nn) y lo que lee en ellas el segundo lector:
//! `sonda_det IMAGEN [SALIDA.png]` (con RECREAR_MODELOS o la carpeta «modelos» junto al programa). En SALIDA.png, la
//! imagen con cada caja dibujada en rojo.
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let img = recrear_nucleo::entrada::abrir_archivo(std::path::Path::new(&a[1])).expect("imagen");
    let det = recrear_texto::detector_nn::DetectorNn::cargar(&recrear_texto::lector_nn::carpeta()).unwrap_or_else(|e| panic!("detector: {e}"));
    let det = &det;
    let lec = recrear_texto::lector_nn::global();
    let t = std::time::Instant::now();
    let cajas = det.detectar(&img.rgba, img.w, img.h);
    eprintln!("{} cajas en {} ms ({} × {})", cajas.len(), t.elapsed().as_millis(), img.w, img.h);
    let mut px = img.rgba.clone();
    for c in &cajas {
        let [cx, cy, w, h, ang] = c.caja;
        let leido = lec.and_then(|l| l.leer_caja(&img.rgba, img.w, img.h, recrear_texto::detector_nn::caja_para_lector(c.caja)));
        println!("{:.2} [{cx:.1}, {cy:.1}, {w:.1}, {h:.1}, {:.1}°] {:?}", c.prob, ang.to_degrees(), leido);
        let (co, si) = (ang.cos(), ang.sin());
        let esq: Vec<(f64, f64)> = [(-w / 2.0, -h / 2.0), (w / 2.0, -h / 2.0), (w / 2.0, h / 2.0), (-w / 2.0, h / 2.0)].iter().map(|&(u, v)| (cx + co * u - si * v, cy + si * u + co * v)).collect();
        for k in 0..4 {
            let (p, q) = (esq[k], esq[(k + 1) % 4]); let n = ((q.0 - p.0).hypot(q.1 - p.1).ceil() as usize).max(1);
            for i in 0..=n { let f = i as f64 / n as f64; let (x, y) = ((p.0 + (q.0 - p.0) * f).round() as isize, (p.1 + (q.1 - p.1) * f).round() as isize);
                if x >= 0 && y >= 0 && (x as usize) < img.w && (y as usize) < img.h { let o = (y as usize * img.w + x as usize) * 4; px[o..o + 4].copy_from_slice(&[255, 0, 0, 255]); } }
        }
    }
    if let Some(s) = a.get(2) {
        let im = skia_safe::images::raster_from_data(&skia_safe::ImageInfo::new((img.w as i32, img.h as i32), skia_safe::ColorType::RGBA8888, skia_safe::AlphaType::Unpremul, None), skia_safe::Data::new_copy(&px), img.w * 4).unwrap();
        std::fs::write(s, im.encode(None, skia_safe::EncodedImageFormat::PNG, None).unwrap().as_bytes()).unwrap();
    }
}
