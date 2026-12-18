//! Lee una imagen con Tesseract y escribe las líneas: `sonda_tess IMAGEN TESSDATA [psm]`.
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let img = recrear_nucleo::entrada::abrir_archivo(std::path::Path::new(&a[1])).expect("imagen");
    let psm = a.get(3).map(|s| s.parse().unwrap()).unwrap_or(3);
    let mut l = recrear_texto::tess::Lector::nuevo(&a[2], "spa+eng").expect("lector");
    eprintln!("Tesseract {}", recrear_texto::tess::version());
    let t = std::time::Instant::now();
    let b = l.leer(&img.rgba, img.w, img.h, psm);
    eprintln!("{} ms", t.elapsed().as_millis());
    for bl in &b { for p in &bl.paragraphs { for ln in &p.lines {
        let t: Vec<&str> = ln.words.iter().map(|w| w.text.as_str()).collect();
        println!("{:5.1} {:?} base {:?} | {}", ln.confidence, (ln.bbox.x0, ln.bbox.y0, ln.bbox.x1, ln.bbox.y1), (ln.baseline.x0, ln.baseline.y0, ln.baseline.x1, ln.baseline.y1), t.join(" "));
    } } }
}
