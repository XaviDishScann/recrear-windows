//! sonda_detect TESSDATA IMAGEN... : la lectura completa de la página (ocrDetect) y una línea por texto, `conf (caja) | texto`.
use recrear_texto::lienzo::Img;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut l = recrear_texto::tess::Lector::nuevo(&a[1], "spa+eng").expect("lector");
    // con DOC=carpeta de fuentes, la detección completa del documento (docDetect)
    let fams: Option<Vec<recrear_texto::tipografia::Fam>> = std::env::var("DOC").ok().map(|d| { let c = recrear_texto::fuentes::Catalogo::cargar(std::path::Path::new(&d)); recrear_texto::ocr::fams_de(&c.familias) });
    for f in &a[2..] {
        let im = recrear_nucleo::entrada::abrir_archivo(std::path::Path::new(f)).unwrap();
        let src = Img { w: im.w, h: im.h, rgba: im.rgba };
        let t = std::time::Instant::now();
        let (p, k) = match &fams { Some(f) => (recrear_texto::doc::detect_doc(&src, &mut l, f), 0.0), None => recrear_texto::ocr::detect(&src, &mut l) };
        eprintln!("{f}: {} líneas, k {k:.3}, {} ms", p.len(), t.elapsed().as_millis());
        let mut o = String::new();
        for q in &p { o += &format!("{:5.1} ({:.0},{:.0},{:.0},{:.0}) | {}\n", q.conf, q.cx, q.cy, q.w, q.h, q.text); }
        let n = std::path::Path::new(f).file_name().unwrap().to_string_lossy().to_string();
        std::fs::write(format!("{}/{n}.txt", std::env::var("SALIDA").unwrap_or("/tmp/work/tdet".into())), o).unwrap();
    }
}
