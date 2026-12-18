// sonda_fuente FUENTES FAMILIA PESO TAMAÑO ESPACIADO TEXTO SALIDA.png : el ancho (measureText) y el dibujo del texto
use recrear_texto::fuentes::Catalogo;
use skia_safe::{surfaces, AlphaType, Color, ColorType, ImageInfo, Paint};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let cat = Catalogo::cargar(std::path::Path::new(&a[1]));
    let cara = cat.cara(&a[2], a[3].parse().unwrap()).expect("no está esa cara");
    let (size, sp): (f64, f64) = (a[4].parse().unwrap(), a[5].parse().unwrap());
    let w = cara.ancho(&a[6], size, sp);
    println!("ancho {w:.4}");
    let (ww, hh) = ((w.ceil() as i32) + 40, (size * 2.0) as i32);
    let mut s = surfaces::raster(&ImageInfo::new((ww, hh), ColorType::RGBA8888, AlphaType::Premul, None), None, None).unwrap();
    let mut p = Paint::default(); p.set_anti_alias(true); p.set_color(Color::BLACK);
    let path = cara.trazo(&a[6], size, sp, 20.0, size * 1.4);
    s.canvas().draw_path(&path, &p);
    let img = s.image_snapshot();
    let d = img.encode(None, skia_safe::EncodedImageFormat::PNG, None).unwrap();
    std::fs::write(&a[7], d.as_bytes()).unwrap();
}
