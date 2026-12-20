//! Las líneas que lee «Editar texto» en una imagen (detect_doc, sin recrear): `sonda_lectura FUENTES TESSDATA IMAGEN…`.
//! Con RECREAR_DEPURA_DETECTOR=1, también las del detector que entran o se descartan y por qué.
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let cat = recrear_texto::fuentes::Catalogo::cargar(std::path::Path::new(&a[1]));
    let fams = recrear_texto::ocr::fams_de(&cat.familias);
    let mut lector = recrear_texto::tess::Lector::nuevo(&a[2], "spa+eng").expect("lector");
    for ruta in &a[3..] {
        let im = recrear_nucleo::entrada::abrir_archivo(std::path::Path::new(ruta)).expect("imagen");
        let src = recrear_texto::lienzo::Img { w: im.w, h: im.h, rgba: im.rgba.clone() };
        let t = std::time::Instant::now();
        let p = recrear_texto::doc::detect_doc(&src, &mut lector, &fams);
        println!("== {ruta} ({} ms)", t.elapsed().as_millis());
        for q in p.iter().filter(|q| q.usar) {
            println!("  {:>10} conf {:5.1} [{:.0}, {:.0}, {:.0}, {:.0}, {:.1}°] «{}»", q.found.unwrap_or("tesseract"), q.conf, q.cx, q.cy, q.w, q.h, q.ang.to_degrees(), q.text);
        }
    }
}
