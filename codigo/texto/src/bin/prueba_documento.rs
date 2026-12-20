//! prueba_documento FUENTES TESSDATA DOCDIR SALIDA [NOMBRES...] : la prueba de tests/documento.js, nativa.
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
    if nombres.is_empty() { nombres = std::fs::read_dir(ddir).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.ends_with(".png") || n.ends_with(".jpg")).collect(); nombres.sort(); }
    std::fs::create_dir_all(out.join("lectura")).unwrap();
    for n in nombres {
        let t_all = std::time::Instant::now();
        let base = n.rsplit_once('.').unwrap().0.to_string(); let od = out.join(&base); std::fs::create_dir_all(&od).unwrap();
        let verdad: Value = serde_json::from_str(&std::fs::read_to_string(ddir.join(format!("{base}.json"))).unwrap()).unwrap();
        let im = recrear_nucleo::entrada::abrir_archivo(&ddir.join(&n)).unwrap();
        // la recreación fiel (la que no se toca)
        let t0 = std::time::Instant::now();
        let r = recrear_nucleo::entrada::recrear(&n, &im, &recrear_nucleo::nucleo::Opts { jpeg: im.jpeg, tol_poli: 0.02, nb: 8, planas: false }).unwrap();
        let ms_rec = t0.elapsed().as_millis();
        let svg0 = recrear_nucleo::svg::scene_svg(&r);
        // la lectura del documento
        let t1 = std::time::Instant::now();
        let cache = out.join("lectura").join(format!("{n}.json"));
        let lect: Value = match std::fs::read_to_string(&cache).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()).filter(|j| j["rows"].as_array().map_or(false, |r| r.is_empty() || r[0].get("p").is_some())) {
            Some(j) => j,
            None => { let src = recrear_texto::lienzo::Img { w: im.w, h: im.h, rgba: im.rgba.clone() }; let j = leer(&src, &mut lector, &fams); std::fs::write(&cache, serde_json::to_string(&j).unwrap()).unwrap(); j }
        };
        let ms_leer = t1.elapsed().as_millis();
        let rows: Vec<Entrada> = lect["rows"].as_array().unwrap().iter().map(entrada).collect();
        let t2 = std::time::Instant::now();
        let an = analizar(&rows, r.w as f64, r.h as f64);
        let ms_an = t2.elapsed().as_secs_f64() * 1000.0;
        let svg1 = recrear_nucleo::svg::scene_svg(&r);
        // la capa editable: sin cambios, se ve exactamente la recreación
        let mut sc = EscenaDoc::de(&r);
        let (w, h, png0) = ed::pintar(&sc, &cat, 1.0);
        let t3 = std::time::Instant::now();
        let doc = ed::materializar(&mut sc, &an, &cat);
        sc.orig = Some(std::sync::Arc::new(recrear_texto::fondo::Orig::de_rgba(im.w, im.h, &im.rgba)));
        let ms_abrir = t3.elapsed().as_millis();
        let (_, _, png1) = ed::pintar(&sc, &cat, 1.0);
        let igual = png0 == png1;
        guardar_png(&od.join("recreacion.png"), w, h, &png0);
        // los cambios de la verdad
        let (mut hechos, mut falta) = (vec![], vec![]);
        let datos = verdad["datos"].as_object().cloned().unwrap_or_default(); let vl = verdad["lineas"].as_array().cloned().unwrap_or_default();
        for c in verdad["cambios"].as_array().cloned().unwrap_or_default() {
            let vars = sc.doc.as_ref().map(|d| d.variables.clone()).unwrap_or_default();
            if let Some(cv) = c["var"].as_str() {
                let val0 = datos.get(cv).and_then(|v| v.as_str()).map(norm);
                let mut wv = val0.as_ref().and_then(|v0| vars.iter().find(|q| &norm(&q.value) == v0).or_else(|| vars.iter().find(|q| &norm(&q.original) == v0)));
                if wv.is_none() {
                    if let Some(l) = vl.iter().find(|l| l["var"].as_str() == Some(cv) || l["tramos"].as_array().map_or(false, |t| t.iter().any(|t| t[3].as_str() == Some(cv)))) {
                        let tx = l["texto"].as_str().unwrap_or("");
                        let val = match l["tramos"].as_array().and_then(|t| t.iter().find(|t| t[3].as_str() == Some(cv))) { Some(t) => tx.chars().skip(t[0].as_u64().unwrap() as usize).take((t[1].as_u64().unwrap() - t[0].as_u64().unwrap()) as usize).collect(), None => tx.to_string() };
                        wv = vars.iter().find(|q| norm(&q.value) == norm(&val));
                    }
                }
                let Some(wv) = wv else { falta.push(json!(cv)); continue; };
                let valor = c["valor"].as_str().unwrap_or("");
                let res = ed::set_var(&mut sc, &wv.name, valor, &cat, 0);
                hechos.push(json!({"var": cv, "campo": wv.name, "valor": valor, "ok": res.ok, "cajas": res.boxes.len(), "cascada": res.cascade, "ajustes": res.fits.iter().map(|f| json!({"uid": f.uid, "ok": f.ok, "how": f.how, "over": f.over})).collect::<Vec<_>>()}));
            } else if let Some(pi) = c["parrafo"].as_u64() {
                let pb: Vec<&Value> = verdad["bloques"].as_array().map(|b| b.iter().filter(|b| b["tipo"].as_str() == Some("parrafo")).collect()).unwrap_or_default();
                let txt = pb.get(pi as usize).map(|p| norm(&vl.iter().filter(|l| l["bloque"] == p["id"]).map(|l| l["texto"].as_str().unwrap_or("")).collect::<Vec<_>>().join(" ")));
                let (mut best, mut bs) = (None, 0.0);
                if let Some(txt) = &txt { let nw = txt.split(' ').collect::<std::collections::HashSet<_>>().len().max(1) as f64;
                    for e in sc.cajas.iter().filter(|e| e.is_doc && !e.del) { let t = norm(&e.doc_text.join(" ")); let u: std::collections::HashSet<&str> = t.split(' ').collect();
                        let s = u.iter().filter(|x| txt.contains(*x)).count() as f64 / nw; if s > bs { bs = s; best = Some((e.uid.clone(), e.doc_text.len())); } } }
                let Some((uid, nl)) = best.filter(|_| bs >= 0.5) else { falta.push(json!(format!("parrafo {pi}"))); continue; };
                let f = ed::set_text(&mut sc, &uid, c["valor"].as_str().unwrap_or(""), &cat);
                hechos.push(json!({"parrafo": pi, "caja": uid, "parecido": (bs * 100.0).round() / 100.0, "lineas_caja": nl, "ok": f.ok, "how": f.how}));
            }
        }
        // «Listo»: lo de detrás de las letras viejas, reconstruido
        let fondo = recrear_texto::fondo::al_dia(&mut sc);
        let (valida, checks) = ed::validar(&sc, &cat);
        let (_, _, png2) = ed::pintar(&sc, &cat, 1.0);
        guardar_png(&od.join("cambiado.png"), w, h, &png2);
        let (w3, h3, png3) = ed::pintar(&sc, &cat, 3.0); guardar_png(&od.join("cambiado_x3.png"), w3, h3, &png3);
        let mut esc: Value = serde_json::from_str(&recrear_nucleo::escena::escena_json(&r)).unwrap(); if let (Some(o), Value::Object(d)) = (esc.as_object_mut(), ed::doc_json(&sc, &cat)) { for (k, v) in d { o.insert(k, v); } }
        std::fs::write(od.join("escena.json"), serde_json::to_string(&esc).unwrap()).unwrap();
        let d = sc.doc.as_ref();
        let res = json!({"imagen": n, "tipo": verdad["tipo"], "nivel": verdad["nivel"], "ms_recrear": ms_rec, "ms_leer": ms_leer, "ms_analisis": ms_an, "ms_abrir": ms_abrir, "ms_total": t_all.elapsed().as_millis(),
            "recreacion_intacta": svg0 == svg1, "fondo": {"lineas": fondo.lineas, "hueco_px": fondo.hueco, "piezas": fondo.piezas, "ms": fondo.ms}, "sin_cambios_igual": igual, "doc": doc,
            "type": {"type": an.tipo.r#type, "confidence": an.tipo.confidence, "evidence": an.tipo.evidence},
            "lines": an.l.iter().map(|l| json!({"i": l.i, "text": l.text, "role": l.role, "spans": l.spans.iter().map(|s| json!({"role": s.role, "value": s.value})).collect::<Vec<_>>(),
                "fam": l.e.fam, "wt": l.e.wt, "size": l.e.size, "fill": l.e.fill, "x": l.e.x, "y": l.e.y})).collect::<Vec<_>>(),
            "vars": an.v.iter().map(|v| json!({"name": v.name, "role": v.role, "value": v.value, "n": v.inst.len(), "shared": v.shared})).collect::<Vec<_>>(),
            "rel": an.r.iter().map(|r| json!({"kind": r.kind, "of": r.of, "result": r.result})).collect::<Vec<_>>(),
            "cajas": {"cajas": d.map_or(0, |d| d.boxes), "letras": d.map_or(0, |d| d.letters), "capas": ["Letras originales (oculta)", "Recreación", "Textos"]},
            "cambios": {"hechos": hechos, "falta": falta, "validacion": {"ok": valida, "checks": checks.iter().map(|c| json!({"k": c.k, "ok": c.ok, "detail": c.detail})).collect::<Vec<_>>()},
                "informe": d.map(|d| d.report.iter().map(|r| r.msg.clone()).collect::<Vec<_>>()).unwrap_or_default()}});
        std::fs::write(od.join("resultado.json"), serde_json::to_string_pretty(&res).unwrap()).unwrap();
        eprintln!("{n}: recrear {ms_rec} ms, leer {ms_leer} ms, abrir {ms_abrir} ms, igual {igual}, cambios {}/{} válido {valida}", res["cambios"]["hechos"].as_array().unwrap().len(), verdad["cambios"].as_array().map_or(0, |c| c.len()));
    }
}
