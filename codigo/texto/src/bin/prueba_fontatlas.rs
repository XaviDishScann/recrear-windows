//! FontAtlas-100K (fase 4): prueba_fontatlas FUENTES TESSDATA DIR SALIDA.jsonl [DESDE HASTA]
//! DIR tiene muestra.json (las filas de metadata.csv elegidas, con su parte train/holdout) y las imágenes ID.png.
//! También sirve para GDB typography-1: cada fila trae «archivo» (la plantilla) y «objetivo» (el texto cuya fuente se
//! pregunta); entonces solo se miden las líneas leídas que son ese texto (la más parecida y las que son trozos suyos).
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
    let cat = Catalogo::cargar(fdir); let cat = if std::env::var_os("RECREAR_SISTEMA").is_some() { cat.con_sistema() } else { cat }; let fams = recrear_texto::ocr::fams_de(&cat.familias);
    let mut lector = recrear_texto::tess::Lector::nuevo(tess, "spa+eng").expect("lector");
    let m: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(dir.join("muestra.json")).unwrap()).unwrap();
    let (d0, d1) = (a.get(5).and_then(|s| s.parse().ok()).unwrap_or(0usize), a.get(6).and_then(|s| s.parse().ok()).unwrap_or(m.len()));
    // lo ya hecho no se repite (se puede parar y seguir)
    let hechos: std::collections::HashSet<String> = std::fs::read_to_string(out).unwrap_or_default().lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter_map(|v| v["id"].as_str().map(|s| s.to_string())).collect();
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(out).unwrap();
    // RECREAR_COMO_APP: lo mismo que la app (doc_fit afina cada línea y armoniza el documento); si no, doc_fit sin afinar
    // y cada línea afinada aparte (sin armonizar), como se midió FontAtlas
    let como_app = std::env::var_os("RECREAR_COMO_APP").is_some();
    if !como_app { unsafe { std::env::set_var("RECREAR_SIN_AFINAR", "1"); } }
    let mut cache: Option<(String, Vec<recrear_texto::ocr::Prop>)> = None;
    for x in &m[d0.min(m.len())..d1.min(m.len())] {
        let id = x["image_id"].as_str().unwrap();
        if hechos.contains(id) { continue; }
        let t0 = std::time::Instant::now();
        let archivo = x["archivo"].as_str().map(|s| s.to_string()).unwrap_or(format!("{id}.png"));
        let im = match recrear_nucleo::entrada::abrir_archivo(&dir.join(&archivo)) { Ok(i) => i, Err(e) => { writeln!(f, "{}", json!({"id": id, "error": e.to_string()})).unwrap(); continue; } };
        let src = recrear_texto::lienzo::Img { w: im.w, h: im.h, rgba: im.rgba.clone() };
        // la misma plantilla seguida (varias preguntas por imagen): se lee una vez
        let p = match &cache { Some((a, p)) if *a == archivo => p.clone(), _ => { let modo = std::env::var("RECREAR_LECTOR").unwrap_or_default();
            let p = match modo.as_str() { "general" => recrear_texto::ocr::detect(&src, &mut lector).0,
                "ambos" => { let a = doc::detect_doc(&src, &mut lector, &fams); let b: Vec<_> = recrear_texto::ocr::detect(&src, &mut lector).0.into_iter().map(|mut q| { q.usar = true; q }).collect(); recrear_texto::ocr::merge(a, b) }
                _ => doc::detect_doc(&src, &mut lector, &fams) };
            cache = Some((archivo.clone(), p.clone())); p } };
        let t_leer = t0.elapsed().as_millis();
        let mut p: Vec<_> = p.into_iter().filter(|q| q.usar).collect();
        if let Some(obj) = x["objetivo"].as_str() {
            let n = |s: &str| recrear_texto::texto_norm::norm(s);
            let (on, d) = (n(obj), |a: &str, b: &str| strsim(a, b));
            let mejor = p.iter().enumerate().map(|(i, q)| (i, d(&n(&q.text), &on))).max_by(|a, b| a.1.partial_cmp(&b.1).unwrap()).map(|m| m.0);
            let keep: Vec<bool> = p.iter().enumerate().map(|(i, q)| Some(i) == mejor || (n(&q.text).chars().count() >= 3 && on.contains(&n(&q.text)))).collect();
            let mut k = keep.into_iter(); p.retain(|_| k.next().unwrap()); p.truncate(6);
        }
        let mut rows: Vec<Fila> = p.into_iter().enumerate().map(|(i, q)| Fila { text: q.text.clone(), p: q, i, f: None, fs: None, read_text: None, variant: None, kept_read: None }).collect();
        let mut d = doc::DocLog::default();
        doc::doc_fit(&src, &mut rows, &fams, &mut d);
        let base: Vec<Value> = rows.iter().filter_map(|r| r.f.as_ref().map(|f| json!({"text": f.text, "fam": f.nombre(), "wt": f.wt, "it": f.it, "size": f.size, "sp": f.sp, "ws": f.ws, "fill": f.fill, "x": f.x, "y": f.y, "ang": f.ang, "sc": f.sc, "w": ancho(f)}))).collect();
        // afinada: la familia y el grosor que mejor dibujan la línea entre los vecinos (afinar::elegir)
        let mut af: Vec<Value> = vec![];
        // lo mismo que hace la app con cada línea (doc::afinar_fila_err): elegir y afinar la fuente, segunda lectura,
        // color, primera letra y letras confundidas
        let t_fit = t0.elapsed().as_millis();
        for r in rows.iter_mut() { if !como_app { let _ = recrear_texto::doc::afinar_fila_err(&src, r, &fams); } if let Some(fu) = r.f.as_ref() {
            af.push(json!({"text": fu.text, "fam": fu.nombre(), "wt": fu.wt, "it": fu.it, "size": fu.size, "sp": fu.sp, "ws": fu.ws, "fill": fu.fill, "x": fu.x, "y": fu.y, "ang": fu.ang, "w": ancho(fu), "esc": fu.esc}));
        } }
        writeln!(f, "{}", json!({"id": id, "base": base, "af": af, "ms": t0.elapsed().as_millis(), "ms_leer": t_leer, "ms_fit": t_fit - t_leer})).unwrap();
    }
}

/// Parecido entre dos textos (1 = iguales), por la distancia de edición.
fn strsim(a: &str, b: &str) -> f64 {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect()); let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 0..a.len() { let mut cur = vec![i + 1]; for j in 0..b.len() { cur.push((prev[j + 1] + 1).min(cur[j] + 1).min(prev[j] + (a[i] != b[j]) as usize)); } prev = cur; }
    1.0 - prev[b.len()] as f64 / a.len().max(b.len()).max(1) as f64
}

/// El ancho de la línea dibujada (px): avances con su espaciado.
fn ancho(f: &recrear_texto::ocr::Fuente) -> f64 { f.cara().map(|c| c.ancho(&f.text, f.size, f.sp)).unwrap_or(0.0) }
