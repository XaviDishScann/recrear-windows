//! Sonda del lector de PDF: sonda_pdf ARCHIVO.pdf PPP SALIDA.png — dibuja la página 1 y lista sus tramos y fuentes.
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let bytes = std::fs::read(&a[1]).unwrap(); let ppp: f64 = a[2].parse().unwrap();
    let pdf = recrear_texto::pdf::abrir(bytes).expect("pdf");
    let cat = recrear_texto::fuentes::Catalogo::cargar(std::path::Path::new(&a[4]));
    let t0 = std::time::Instant::now();
    let (w, h, rgba) = recrear_texto::pdf::dibujar(&pdf, 0, ppp / 72.0, &cat).unwrap();
    println!("página {w}x{h} en {} ms", t0.elapsed().as_millis());
    let img = skia_safe::images::raster_from_data(&skia_safe::ImageInfo::new((w as i32, h as i32), skia_safe::ColorType::RGBA8888, skia_safe::AlphaType::Unpremul, None), skia_safe::Data::new_copy(&rgba), w * 4).unwrap();
    std::fs::write(&a[3], img.encode(None, skia_safe::EncodedImageFormat::PNG, None).unwrap().as_bytes()).unwrap();
    let t1 = std::time::Instant::now();
    let t = recrear_texto::pdf::texto(&pdf, 0, ppp / 72.0, &cat).unwrap();
    println!("texto en {} ms · vis {} inv {}", t1.elapsed().as_millis(), t.vis, t.inv);
    for (k, f) in &t.fuentes { println!("fuente {k}: {} ({}) incrustada {} bytes {:?} type3 {}", f.nombre, f.subtipo, f.incrustada, f.datos.as_ref().map(|d| d.len()), f.type3); }
    for r in &t.tramos { println!("[{:.1},{:.1}] {:.2}px ang {:.3} hs {:.3} w {:.1} {} «{}» items {}", r.x, r.y, r.size, r.ang, r.hs, r.w, t.fuentes[&r.font].nombre, r.text, r.items.len()); }
}
