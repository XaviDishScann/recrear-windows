//! prueba_ocr FUENTES TESSDATA CORPUS SALIDA [NOMBRES...] : la prueba de tests/ocr.js («Detectar textos»), nativa.
//! Por tarjeta: lee las líneas (ocrDetect), mide la fuente de cada una (ocrFitBest, en paralelo), iguala las familias
//! (ocrHarmonize) y compara con la verdad de gen_tarjetas.py: cada línea verdadera con la leída más parecida (texto exacto,
//! distancia, fuente, grosor, tamaño, posición de la línea base, color y giro). Escribe SALIDA/NOMBRE/resultado.json y un resumen.
use recrear_texto::doc::{harmonize, Fila};
use recrear_texto::fuentes::Catalogo;
use recrear_texto::lienzo::Img;
use serde_json::{json, Value};
use std::path::Path;

fn lev(a: &[char], b: &[char]) -> usize {
    let mut d: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() { let mut prev = d[0]; d[0] = i; for j in 1..=b.len() { let t = d[j]; d[j] = (d[j] + 1).min(d[j - 1] + 1).min(prev + (a[i - 1] != b[j - 1]) as usize); prev = t; } }
    d[b.len()]
}
/// norm de ocr.js: minúsculas y sin marcas (NFD sin \p{M})
fn norm(s: &str) -> Vec<char> { recrear_texto::texto_norm::sin_marcas(&s.to_lowercase()).chars().collect() }
fn rgb(h: &str) -> [f64; 3] { if h.len() < 7 { return [0.0; 3]; } [1, 3, 5].map(|i| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(0) as f64) }

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (fdir, tess, cdir, out) = (Path::new(&a[1]), &a[2], Path::new(&a[3]), Path::new(&a[4]));
    let cat = Catalogo::cargar(fdir); let fams = recrear_texto::ocr::fams_de(&cat.familias);
    let mut lector = recrear_texto::tess::Lector::nuevo(tess, "spa+eng").expect("lector");
    let mut nombres: Vec<String> = a[5..].to_vec();
    if nombres.is_empty() { nombres = std::fs::read_dir(cdir).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.ends_with(".png") || n.ends_with(".jpg")).collect(); nombres.sort(); }
    let mut todo = vec![];
    for f in nombres {
        let nombre = f.rsplit_once('.').unwrap().0.to_string(); let dir = out.join(&nombre); std::fs::create_dir_all(&dir).unwrap();
        let verdad: Option<Value> = std::fs::read_to_string(cdir.join(format!("{nombre}.json"))).ok().and_then(|s| serde_json::from_str(&s).ok());
        let im = recrear_nucleo::entrada::abrir_archivo(&cdir.join(&f)).unwrap();
        let src = Img { w: im.w, h: im.h, rgba: im.rgba.clone() };
        let t = std::time::Instant::now();
        let (props, _) = recrear_texto::ocr::detect(&src, &mut lector);
        let ms_leer = t.elapsed().as_millis(); let t = std::time::Instant::now();
        use rayon::prelude::*;
        let mut rows: Vec<Fila> = props.into_par_iter().enumerate().map(|(i, mut p)| { let text = p.text.clone(); let fu = recrear_texto::ocr::fit_best(&src, &mut p, &text, &fams, None, None);
            let text = fu.as_ref().map(|x| x.text.clone()).unwrap_or(text); Fila { p, i, f: fu, fs: None, text, read_text: None, variant: None, kept_read: None } }).collect();
        harmonize(&src, &mut rows, &fams);
        let ms_fuentes = t.elapsed().as_millis();
        let lineas: Vec<Value> = rows.iter().map(|r| json!({"text": r.text, "conf": r.p.conf, "use": r.p.usar, "ang": r.p.ang, "F": r.f.as_ref().map(|f| json!({"fam": f.nombre(), "wt": f.wt, "size": f.size, "sp": f.sp, "x": f.x, "y": f.y, "fill": f.fill, "sc": f.sc, "ang": f.ang}))})).collect();
        let mut vv = vec![];
        if let Some(v) = &verdad { for l in v["lineas"].as_array().unwrap() {
            let tx = l["texto"].as_str().unwrap_or(""); let nt = norm(tx);
            let (mut best, mut bd) = (None, usize::MAX); for (i, r) in rows.iter().enumerate() { let d = lev(&nt, &norm(&r.text)); if d < bd { bd = d; best = Some(i); } }
            let q = best.map(|i| &rows[i]); let fu = q.and_then(|q| q.f.as_ref());
            let tam = l["tamano_px"].as_f64().unwrap_or(1.0); let base = l["base"].as_array().map(|b| [b[0].as_f64().unwrap(), b[1].as_f64().unwrap()]).unwrap_or([0.0; 2]); let col = rgb(l["color"].as_str().unwrap_or("#000000"));
            vv.push(json!({"campo": l["campo"], "texto": tx, "leido": q.map(|q| q.text.clone()), "exacto": q.map_or(false, |q| q.text == tx), "dist": if best.is_some() { bd } else { 1_000_000_000 }, "cer": bd as f64 / (tx.chars().count().max(1)) as f64,
                "fuente": l["fuente"], "peso": l["peso"], "fuente_det": fu.map(|f| f.nombre().to_string()), "peso_det": fu.map(|f| f.wt), "misma_fuente": fu.map_or(false, |f| Some(f.nombre()) == l["fuente"].as_str()),
                "tam": tam, "tam_det": fu.map(|f| f.size), "err_tam": fu.map(|f| (f.size - tam).abs() / tam), "err_pos": fu.map(|f| (f.x - base[0]).hypot(f.y - base[1])),
                "err_col": fu.map(|f| { let c = rgb(&f.fill); (0..3).map(|k| (c[k] - col[k]).abs()).fold(0.0, f64::max) }), "ang": l["angulo"], "ang_det": fu.map(|f| (f.ang * 180.0 / std::f64::consts::PI * 1000.0).round() / 1000.0), "i": best}));
        } }
        let r = json!({"imagen": f, "nivel": verdad.as_ref().map(|v| v["nivel"].clone()), "ms_leer": ms_leer, "ms_fuentes": ms_fuentes, "lineas": lineas, "verdad": vv});
        std::fs::write(dir.join("resultado.json"), serde_json::to_string_pretty(&r).unwrap()).unwrap();
        let n = vv.len().max(1) as f64; let s = |k: &str| vv.iter().map(|v| v[k].as_f64().unwrap_or(0.0)).sum::<f64>();
        eprintln!("✔ {f:24} líneas {:2}  exactas {}/{}  fuente {}/{}  tam {:.1} %  pos {:.2} px  leer {ms_leer} ms  fuentes {ms_fuentes} ms", rows.len(), vv.iter().filter(|v| v["exacto"] == true).count(), vv.len(),
            vv.iter().filter(|v| v["misma_fuente"] == true).count(), vv.len(), 100.0 * s("err_tam") / n, s("err_pos") / n);
        todo.push(r);
    }
    std::fs::write(out.join("resumen.json"), serde_json::to_string_pretty(&todo).unwrap()).unwrap();
}
