//! prueba_fondo FUENTES TESSDATA FONDOS SALIDA [NOMBRES...] : la prueba de tests/fondo.js, nativa (p19).
//! Por imagen: recrea, lee el documento, monta la capa editable, cambia cada texto a «Hola», reconstruye lo de detrás de
//! las letras viejas («Listo») y guarda NOMBRE.svg.png (la escena sobre blanco), NOMBRE.textos.png (solo los textos nuevos) y NOMBRE.json.
//! Después, medir_fondo.py lo compara con la verdad (el fondo sin texto).
//! (de prueba_documento:)
//! Por documento: recrea, lee el documento (docDetect + docFit, guardado en SALIDA/lectura/ para no repetirlo), lo analiza
//! (papeles, bloques, tablas, campos, cuentas, tipo), monta la capa editable, comprueba que sin cambios sale igual que la
//! recreación, aplica los cambios de la verdad (campos y párrafos), valida y guarda cambiado.png, escena.json (v2) y resultado.json.
use recrear_texto::analisis::{analizar, Entrada};
use recrear_texto::editable::{self as ed, EscenaDoc};
use recrear_texto::fuentes::Catalogo;
use recrear_texto::texto_norm::norm;
use serde_json::{json, Value};
use std::path::Path;

fn guardar_png(ruta: &Path, w: usize, h: usize, rgba: &[u8]) {
    use skia_safe::{images, AlphaType, ColorType, Data, EncodedImageFormat, ImageInfo};
    let info = ImageInfo::new((w as i32, h as i32), ColorType::RGBA8888, AlphaType::Unpremul, None);
    let im = images::raster_from_data(&info, Data::new_copy(rgba), w * 4).expect("imagen");
    let d = im.encode(None, EncodedImageFormat::PNG, None).expect("png");
    std::fs::write(ruta, d.as_bytes()).unwrap();
}
fn entrada(r: &Value) -> Entrada {
    Entrada { text: r["text"].as_str().unwrap().into(), fam: r["fam"].as_str().unwrap().into(), wt: r["wt"].as_u64().unwrap() as u16,
        size: r["size"].as_f64().unwrap(), sp: r["sp"].as_f64().unwrap(), x: r["x"].as_f64().unwrap(), y: r["y"].as_f64().unwrap(), ang: r["ang"].as_f64().unwrap(), fill: r["fill"].as_str().unwrap().into(),
        conf: r["conf"].as_f64().unwrap(), sc: r["sc"].as_f64().unwrap(), w: r["w"].as_f64().unwrap(),
        p: r["p"].as_array().map(|a| [0, 1, 2, 3, 4].map(|k| a[k].as_f64().unwrap_or(0.0))).unwrap_or([0.0; 5]), bg: r["bg"].as_str().unwrap_or("#FFFFFF").into(), it: r["it"].as_bool().unwrap_or(false) , ws: 0.0, esc: 1.0 }
}
/// la lectura del documento (docDetect + docFit), como la deja sonda_detect con FIT=1
fn leer(src: &recrear_texto::lienzo::Img, lector: &mut recrear_texto::tess::Lector, fams: &[recrear_texto::tipografia::Fam]) -> Value {
    let p = recrear_texto::doc::detect_doc(src, lector, fams);
    let mut rows: Vec<recrear_texto::doc::Fila> = p.into_iter().filter(|q| q.usar).enumerate().map(|(i, q)| recrear_texto::doc::Fila { text: q.text.clone(), p: q, i, f: None, fs: None, read_text: None, variant: None, kept_read: None }).collect();
    let mut d = recrear_texto::doc::DocLog::default();
    recrear_texto::doc::doc_fit(src, &mut rows, fams, &mut d);
    let mut js = vec![];
    for r in &rows { if let Some(f) = &r.f {
        let w = f.fam.cara(f.wt).map(|c| c.ancho(&f.text, f.size, 0.0)).unwrap_or(0.0) + f.sp * (f.text.chars().count().saturating_sub(1)) as f64;
        js.push(json!({"i": r.i, "text": f.text, "conf": r.p.conf, "fam": f.nombre(), "wt": f.wt, "size": f.size, "sp": f.sp, "x": f.x, "y": f.y, "ang": f.ang, "fill": f.fill, "sc": f.sc, "w": w,
            "found": r.p.found, "read": r.read_text, "variant": r.variant, "p": [r.p.cx, r.p.cy, r.p.w, r.p.h, r.p.ang], "bg": f.bg})); } }
    json!({"w": src.w, "h": src.h, "rows": js, "variantes": d.var_log, "grosores": d.wt_log})
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (fdir, tess, ddir, out) = (Path::new(&a[1]), &a[2], Path::new(&a[3]), Path::new(&a[4]));
    let cat = Catalogo::cargar(fdir); let fams = recrear_texto::ocr::fams_de(&cat.familias);
    let mut lector = recrear_texto::tess::Lector::nuevo(tess, "spa+eng").expect("lector");
    let mut nombres: Vec<String> = a[5..].to_vec();
    if nombres.is_empty() { nombres = std::fs::read_dir(ddir).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.ends_with(".png") && !n.ends_with(".fondo.png")).collect(); nombres.sort(); }
    std::fs::create_dir_all(out.join("lectura")).unwrap();
    let mut mal = 0;
    for n in nombres {
        let base = n.rsplit_once('.').unwrap().0.to_string();
        let im = recrear_nucleo::entrada::abrir_archivo(&ddir.join(&n)).unwrap();
        let t0 = std::time::Instant::now();
        let r = recrear_nucleo::entrada::recrear(&n, &im, &recrear_nucleo::nucleo::Opts { jpeg: im.jpeg, tol_poli: 0.02, nb: 8, planas: false }).unwrap();
        let ms_rec = t0.elapsed().as_millis();
        let cache = out.join("lectura").join(format!("{n}.json"));
        let lect: Value = match std::fs::read_to_string(&cache).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()).filter(|j| j["rows"].as_array().map_or(false, |r| r.is_empty() || r[0].get("p").is_some())) {
            Some(j) => j,
            None => { let src = recrear_texto::lienzo::Img { w: im.w, h: im.h, rgba: im.rgba.clone() }; let j = leer(&src, &mut lector, &fams); std::fs::write(&cache, serde_json::to_string(&j).unwrap()).unwrap(); j }
        };
        let rows: Vec<Entrada> = lect["rows"].as_array().unwrap().iter().map(entrada).collect();
        let an = analizar(&rows, r.w as f64, r.h as f64);
        let mut sc = EscenaDoc::de(&r);
        ed::materializar(&mut sc, &an, &cat);
        sc.orig = Some(std::sync::Arc::new(recrear_texto::fondo::Orig::de_rgba(im.w, im.h, &im.rgba)));
        let uids: Vec<(String, String)> = sc.cajas.iter().filter(|e| !e.del && !e.doc_text.is_empty()).map(|e| (e.uid.clone(), e.doc_text.join(" / "))).collect();
        let mut hechos = vec![];
        for (u, antes) in &uids { let t = std::time::Instant::now(); let f = ed::set_text(&mut sc, u, "Hola", &cat); hechos.push(json!({"antes": antes, "ok": f.ok, "how": f.how, "ms": t.elapsed().as_millis()})); }
        let hecho = recrear_texto::fondo::al_dia(&mut sc);
        let (w, h, png) = ed::pintar(&sc, &cat, 1.0);
        guardar_png(&out.join(format!("{base}.svg.png")), w, h, &png);
        guardar_png(&out.join(format!("{base}.textos.png")), w, h, &ed::pintar_textos(&sc, &cat));
        let ok = !uids.is_empty() && hechos.iter().all(|x| x["ok"].as_bool() == Some(true)); if !ok { mal += 1; }
        let piezas_fondo = sc.piezas.iter().filter(|e| e.fondo.is_some() && !e.del).count();
        std::fs::write(out.join(format!("{base}.json")), serde_json::to_string_pretty(&json!({"cajas": uids.len(), "hechos": hechos, "ms_recrear": ms_rec, "listo_ms": hecho.ms, "lineas": hecho.lineas, "hueco_px": hecho.hueco, "piezasFondo": piezas_fondo,
            "lectura": lect["rows"].as_array().unwrap().iter().map(|r| r["text"].clone()).collect::<Vec<_>>()})).unwrap()).unwrap();
        eprintln!("{} {base:14} cajas {}  «Listo» {:.0} ms  líneas {}  hueco {} px  piezas del fondo {piezas_fondo}", if ok { "✔" } else { "✘" }, uids.len(), hecho.ms, hecho.lineas, hecho.hueco);
    }
    std::process::exit(if mal > 0 { 1 } else { 0 });
}
