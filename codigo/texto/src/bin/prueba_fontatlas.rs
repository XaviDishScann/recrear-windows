//! FontAtlas-100K (fase 4): prueba_fontatlas FUENTES TESSDATA DIR SALIDA.jsonl [DESDE HASTA]
//! DIR tiene muestra.json (las filas de metadata.csv elegidas, con su parte train/holdout) y las imágenes ID.png.
//! Para cada imagen: lee el texto, decide la tipografía (familia, grosor, cursiva, cuerpo) como la app y la afina
//! (afinar::elegir). Escribe una línea JSON por imagen; la medida la hace bench/fa_medir.py.
use recrear_texto::doc::{self, Fila};
use recrear_texto::fuentes::Catalogo;
use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (fdir, tess, dir, out) = (Path::new(&a[1]), &a[2], Path::new(&a[3]), Path::new(&a[4]));
    let cat = Catalogo::cargar(fdir); let fams = recrear_texto::ocr::fams_de(&cat.familias);
    let mut lector = recrear_texto::tess::Lector::nuevo(tess, "spa+eng").expect("lector");
    let m: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(dir.join("muestra.json")).unwrap()).unwrap();
    let (d0, d1) = (a.get(5).and_then(|s| s.parse().ok()).unwrap_or(0usize), a.get(6).and_then(|s| s.parse().ok()).unwrap_or(m.len()));
    // lo ya hecho no se repite (se puede parar y seguir)
    let hechos: std::collections::HashSet<String> = std::fs::read_to_string(out).unwrap_or_default().lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter_map(|v| v["id"].as_str().map(|s| s.to_string())).collect();
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(out).unwrap();
    unsafe { std::env::set_var("RECREAR_SIN_AFINAR", "1"); }
    for x in &m[d0.min(m.len())..d1.min(m.len())] {
        let id = x["image_id"].as_str().unwrap();
        if hechos.contains(id) { continue; }
        let t0 = std::time::Instant::now();
        let im = match recrear_nucleo::entrada::abrir_archivo(&dir.join(format!("{id}.png"))) { Ok(i) => i, Err(e) => { writeln!(f, "{}", json!({"id": id, "error": e.to_string()})).unwrap(); continue; } };
        let src = recrear_texto::lienzo::Img { w: im.w, h: im.h, rgba: im.rgba.clone() };
        let p = doc::detect_doc(&src, &mut lector, &fams);
        let mut rows: Vec<Fila> = p.into_iter().filter(|q| q.usar).enumerate().map(|(i, q)| Fila { text: q.text.clone(), p: q, i, f: None, fs: None, read_text: None, variant: None, kept_read: None }).collect();
        let mut d = doc::DocLog::default();
        doc::doc_fit(&src, &mut rows, &fams, &mut d);
        let base: Vec<Value> = rows.iter().filter_map(|r| r.f.as_ref().map(|f| json!({"text": f.text, "fam": f.nombre(), "wt": f.wt, "it": f.it, "size": f.size, "x": f.x, "y": f.y, "ang": f.ang, "sc": f.sc}))).collect();
        // afinada: la familia y el grosor que mejor dibujan la línea entre los vecinos (afinar::elegir)
        let mut af: Vec<Value> = vec![];
        for r in rows.iter_mut() { if let Some(fu) = r.f.as_mut() {
            if let Some((fam, wt, it, ad)) = recrear_texto::afinar::elegir(&src, fu, &fams) { fu.fam = fam; fu.wt = wt; fu.it = it; fu.x = ad.x; fu.y = ad.y; fu.size = ad.size; fu.sp = ad.sp; fu.ang = ad.ang; }
            af.push(json!({"text": fu.text, "fam": fu.nombre(), "wt": fu.wt, "it": fu.it, "size": fu.size, "x": fu.x, "y": fu.y, "ang": fu.ang}));
        } }
        writeln!(f, "{}", json!({"id": id, "base": base, "af": af, "ms": t0.elapsed().as_millis()})).unwrap();
    }
}
