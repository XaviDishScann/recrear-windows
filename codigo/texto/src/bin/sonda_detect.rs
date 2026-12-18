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
        if std::env::var("FIT").is_ok() && fams.is_some() {
            // con FIT=1, la fuente de cada línea (docFit) y el texto que sale de la medida
            let t1 = std::time::Instant::now();
            let mut rows: Vec<recrear_texto::doc::Fila> = p.into_iter().filter(|q| q.usar).enumerate().map(|(i, q)| recrear_texto::doc::Fila { text: q.text.clone(), p: q, i, f: None, fs: None, read_text: None, variant: None, kept_read: None }).collect();
            let mut d = recrear_texto::doc::DocLog::default();
            recrear_texto::doc::doc_fit(&src, &mut rows, fams.as_ref().unwrap(), &mut d);
            eprintln!("  fuentes {} ms, sigma {:?}", t1.elapsed().as_millis(), d.sigma_px);
            for l in d.var_log.iter().chain(d.wt_log.iter()) { eprintln!("  {l}"); }
            let mut js = Vec::new();
            for r in &rows { if let Some(f) = &r.f { o += &format!("{:5.1} fam={} wt={} sz={:.2} sc={:.3} | {}\n", r.p.conf, f.nombre().replace(' ', "_"), f.wt, f.size, f.sc, f.text);
                let w = f.fam.cara(f.wt).map(|c| c.ancho(&f.text, f.size, 0.0)).unwrap_or(0.0) + f.sp * (f.text.chars().count().saturating_sub(1)) as f64;
                js.push(serde_json::json!({"i": r.i, "text": f.text, "conf": r.p.conf, "fam": f.nombre(), "wt": f.wt, "size": f.size, "sp": f.sp, "x": f.x, "y": f.y, "ang": f.ang, "fill": f.fill, "sc": f.sc, "w": w,
                    "found": r.p.found, "read": r.read_text, "variant": r.variant, "p": [r.p.cx, r.p.cy, r.p.w, r.p.h, r.p.ang], "bg": f.bg})); } }
            let n = std::path::Path::new(f).file_name().unwrap().to_string_lossy().to_string();
            std::fs::write(format!("{}/{n}.json", std::env::var("SALIDA").unwrap_or("/tmp/work/tdet".into())), serde_json::to_string(&serde_json::json!({"w": src.w, "h": src.h, "rows": js})).unwrap()).unwrap();
        } else {
        for q in &p { o += &format!("{:5.1} ({:.0},{:.0},{:.0},{:.0}) | {}\n", q.conf, q.cx, q.cy, q.w, q.h, q.text); }
        }
        let n = std::path::Path::new(f).file_name().unwrap().to_string_lossy().to_string();
        std::fs::write(format!("{}/{n}.txt", std::env::var("SALIDA").unwrap_or("/tmp/work/tdet".into())), o).unwrap();
    }
}
