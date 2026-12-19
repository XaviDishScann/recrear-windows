//! Batería controlada de Xavi (fase 4), la parte nativa: prueba_bateria FUENTES TESSDATA DIR SALIDA [NOMBRES…]
//! Para cada caso de DIR (bateria/gen.py): recrea, lee el texto y su tipografía, hace las cajas editables y escribe lo
//! que la app recuperó (fuente, cuerpo, espaciado, giro y el sitio de cada letra), y tres imágenes:
//!   recreacion.png  la recreación sin cambios
//!   cambiado.png    «2025» → «2026» en su caja, con el fondo de detrás reconstruido («Listo»)
//!   sin_texto.png   todo el texto borrado, con el fondo reconstruido
//! La medida (las diez propiedades frente a la verdad) la hace bateria/medir.py.
use recrear_texto::editable::{self as ed, EscenaDoc};
use recrear_texto::fuentes::Catalogo;
use serde_json::{json, Value};
use std::path::Path;

fn guardar_png(p: &Path, w: usize, h: usize, rgba: &[u8]) {
    let img = skia_safe::images::raster_from_data(&skia_safe::ImageInfo::new((w as i32, h as i32), skia_safe::ColorType::RGBA8888, skia_safe::AlphaType::Unpremul, None), skia_safe::Data::new_copy(rgba), w * 4).unwrap();
    std::fs::write(p, img.encode(None, skia_safe::EncodedImageFormat::PNG, None).unwrap().as_bytes()).unwrap();
}
fn leer(src: &recrear_texto::lienzo::Img, lector: &mut recrear_texto::tess::Lector, fams: &[recrear_texto::tipografia::Fam]) -> Vec<recrear_texto::doc::Fila> {
    let p = recrear_texto::doc::detect_doc(src, lector, fams);
    let mut rows: Vec<recrear_texto::doc::Fila> = p.into_iter().filter(|q| q.usar).enumerate().map(|(i, q)| recrear_texto::doc::Fila { text: q.text.clone(), p: q, i, f: None, fs: None, read_text: None, variant: None, kept_read: None }).collect();
    let mut d = recrear_texto::doc::DocLog::default();
    recrear_texto::doc::doc_fit(src, &mut rows, fams, &mut d);
    rows
}
fn entradas(rows: &[recrear_texto::doc::Fila]) -> Vec<recrear_texto::analisis::Entrada> {
    rows.iter().filter_map(|r| r.f.as_ref().map(|f| {
        let w = f.fam.cara_cerca(f.wt, f.it).map(|c| c.ancho(&f.text, f.size, 0.0)).unwrap_or(0.0) + f.sp * (f.text.chars().count().saturating_sub(1)) as f64;
        recrear_texto::analisis::Entrada { text: f.text.clone(), fam: f.nombre().to_string(), wt: f.wt, size: f.size, sp: f.sp, x: f.x, y: f.y, ang: f.ang, fill: f.fill.clone(), conf: r.p.conf, sc: f.sc, w,
            p: [r.p.cx, r.p.cy, r.p.w, r.p.h, r.p.ang], bg: f.bg.clone(), it: f.it, ws: f.ws }
    })).collect()
}
/// El sitio de cada letra de una caja, en píxeles de la imagen: (carácter, x, y de la línea base), con el giro de la caja.
fn glifos(e: &recrear_texto::editable::Caja, cat: &Catalogo) -> Vec<Value> {
    let Some(cara) = ed::cara_de_it(cat, &e.font, e.wt, e.it) else { return vec![] };
    let l = ed::maquetar(e, cat); let mut out = vec![];
    let (rot, piv, d) = match e.t.as_ref() { Some(t) => (t.rot, (e.bb[0] + e.bb[2] / 2.0, e.bb[1] + e.bb[3] / 2.0), (t.dx, t.dy)), None => (0.0, (0.0, 0.0), (0.0, 0.0)) };
    let (c, s) = ((rot * std::f64::consts::PI / 180.0).cos(), (rot * std::f64::consts::PI / 180.0).sin());
    for ln in &l.lines { for r in &ln.runs {
        let co = cara.componer(&r.t, r.tr.abs() > 1e-9); let chars: Vec<char> = r.t.chars().collect();
        let mut vistos = std::collections::HashSet::new();
        for g in &co.glifos { if !vistos.insert(g.ch) { continue; }
            let (x, y) = (r.x + g.x as f64 * r.size + r.tr * g.ch as f64, ln.y - r.shift);
            let (x, y) = if rot != 0.0 { let (u, v) = (x - piv.0, y - piv.1); (piv.0 + d.0 + c * u - s * v, piv.1 + d.1 + s * u + c * v) } else { (x, y) };
            out.push(json!([chars.get(g.ch as usize).map(|c| c.to_string()).unwrap_or_default(), x, y])); }
    } }
    out
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (fdir, tess, dir, out) = (Path::new(&a[1]), &a[2], Path::new(&a[3]), Path::new(&a[4]));
    let cat = Catalogo::cargar(fdir); let fams = recrear_texto::ocr::fams_de(&cat.familias);
    let mut lector = recrear_texto::tess::Lector::nuevo(tess, "spa+eng").expect("lector");
    let mut nombres: Vec<String> = a[5..].to_vec();
    if nombres.is_empty() { nombres = std::fs::read_dir(dir).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.ends_with(".json")).map(|n| n.trim_end_matches(".json").to_string()).collect(); nombres.sort(); }
    for n in nombres {
        let od = out.join(&n); if od.join("hecho").exists() { continue; }
        std::fs::create_dir_all(&od).unwrap();
        let t_all = std::time::Instant::now();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(dir.join(format!("{n}.json"))).unwrap()).unwrap();
        let archivo = v["archivo"].as_str().unwrap();
        let im = recrear_nucleo::entrada::abrir_archivo(&dir.join(archivo)).unwrap();
        let t0 = std::time::Instant::now();
        let r = match recrear_nucleo::entrada::recrear(archivo, &im, &recrear_nucleo::nucleo::Opts { jpeg: im.jpeg, tol_poli: 0.02, nb: 8, planas: false }) { Ok(r) => r, Err(e) => { std::fs::write(od.join("resultado.json"), json!({"error": e}).to_string()).unwrap(); continue; } };
        let ms_rec = t0.elapsed().as_millis();
        let src = recrear_texto::lienzo::Img { w: im.w, h: im.h, rgba: im.rgba.clone() };
        let t1 = std::time::Instant::now();
        unsafe { std::env::set_var("RECREAR_SIN_AFINAR", "1"); }
        let filas = leer(&src, &mut lector, &fams); let rows = entradas(&filas);
        let ms_leer = t1.elapsed().as_millis();
        // dos variantes con la misma recreación y la misma lectura: «base» (como la web) y «af» (afinada al subpíxel)
        // «af»: la fuente decidida con su dibujo afinado (sus grosores vecinos y las familias que casi empataron) y la
        // línea afinada al subpíxel (lo que hace doc_fit sin RECREAR_SIN_AFINAR)
        let mut filas_af = filas.clone();
        { use rayon::prelude::*; filas_af.par_iter_mut().for_each(|r| { let caja = [r.p.cx, r.p.cy, r.p.w, r.p.h, r.p.ang]; if let Some(f) = r.f.as_mut() {
            if let Some((fam, wt, it, a)) = recrear_texto::afinar::elegir_en(&src, f, &fams, Some(caja)) { if a.ganancia > 0.0 || !std::sync::Arc::ptr_eq(&fam, &f.fam) || wt != f.wt || it != f.it { f.fam = fam; f.wt = wt; f.it = it; f.x = a.x; f.y = a.y; f.size = a.size; f.sp = a.sp; f.ws = a.ws; f.ang = a.ang; }
                if let Some(c) = f.fam.cara_cerca(f.wt, f.it) { if let Some(col) = recrear_texto::afinar::color_texto(&src, &c, f) { f.fill = col; } } }
        } }); }
        let rows_af = entradas(&filas_af);
        // «afx»: lo mismo que «af» con «Precisión máxima» (la capa «Corrección exacta» encima de la recreación: 0 px distintos)
        let pe = { let mut pe = recrear_nucleo::precision::Escena::de(&r); recrear_nucleo::precision::solo_exacta(&mut pe, &im.rgba); pe };
        for (var, rows) in [("base", &rows), ("af", &rows_af), ("afx", &rows_af)] {
        let od = od.join(var); std::fs::create_dir_all(&od).unwrap();
        let an = recrear_texto::analisis::analizar(&rows, r.w as f64, r.h as f64);
            let nuevo = || { let mut sc = EscenaDoc::de(&r); if var == "afx" { sc.poner_exacta(&pe); } ed::materializar(&mut sc, &an, &cat); sc.orig = Some(std::sync::Arc::new(recrear_texto::fondo::Orig::de_rgba(im.w, im.h, &im.rgba))); sc };
            let mut sc = nuevo();
            let (w, h, png0) = ed::pintar(&sc, &cat, 1.0); guardar_png(&od.join("recreacion.png"), w, h, &png0);
            let cajas: Vec<Value> = sc.cajas.iter().filter(|e| e.is_doc && !e.del).map(|e| json!({"uid": e.uid, "text": e.plain(), "font": e.font, "wt": e.wt, "it": e.it, "size": e.size,
                "tracking_px": e.tracking / 1000.0 * e.size, "rot": e.t.as_ref().map_or(0.0, |t| t.rot), "x": e.x, "y": e.y, "fill": e.fill, "bb": e.bb, "glifos": glifos(e, &cat)})).collect();
            // «2025» → «2026»
            let mut cambio = json!(null);
            if let Some(uid) = sc.cajas.iter().find(|e| e.is_doc && !e.del && e.plain().contains("2025")).map(|e| e.uid.clone()) {
                let t0 = sc.cajas.iter().find(|e| e.uid == uid).unwrap().plain();
                let f = ed::set_text(&mut sc, &uid, &t0.replace("2025", "2026"), &cat);
                let fo = recrear_texto::fondo::al_dia(&mut sc); let (valida, _) = ed::validar(&sc, &cat);
                let (_, _, png1) = ed::pintar(&sc, &cat, 1.0); guardar_png(&od.join("cambiado.png"), w, h, &png1);
                let e = sc.cajas.iter().find(|e| e.uid == uid).unwrap();
                cambio = json!({"uid": uid, "antes": t0, "despues": e.plain(), "ok": f.ok, "how": f.how, "valido": valida, "bb": e.bb, "fondo_lineas": fo.lineas, "glifos": glifos(e, &cat), "font": e.font, "wt": e.wt, "size": e.size});
            }
            // la exportación con todo el texto editable (propiedades 9 y 10), antes y después de cambiar «2025» por «2026»
            if var == "af" {
                let mut sa = nuevo(); let nt = recrear_texto::svg_editable::todo_texto(&mut sa);
                let mut exp = vec![];
                for paso in ["antes", "2026"] {
                    if paso == "2026" { if let Some(uid) = sa.cajas.iter().find(|e| e.is_doc && !e.del && e.plain().contains("2025")).map(|e| e.uid.clone()) {
                        let t0 = sa.cajas.iter().find(|e| e.uid == uid).unwrap().plain(); ed::set_text(&mut sa, &uid, &t0.replace("2025", "2026"), &cat); recrear_texto::fondo::al_dia(&mut sa); } else { break; } }
                    let svg = recrear_texto::svg_editable::svg(&sa, &cat);
                    std::fs::write(od.join(format!("editable_{paso}.svg")), &svg).unwrap();
                    let (_, _, pa) = ed::pintar(&sa, &cat, 1.0); guardar_png(&od.join(format!("editable_{paso}_app.png")), w, h, &pa);
                    if let Some((rw, rh, pr)) = recrear_texto::svg_editable::dibujar_resvg(&svg, &sa, &cat) { guardar_png(&od.join(format!("editable_{paso}_resvg.png")), rw, rh, &pr); }
                    exp.push(json!({"paso": paso, "cajas_texto": sa.cajas.iter().filter(|e| e.is_doc && !e.del && !e.doc_clean).count(), "bytes": svg.len()}));
                }
                std::fs::write(od.join("exportar.json"), json!({"todo_texto": nt, "pasos": exp}).to_string()).unwrap();
            }
            // todo el texto borrado
            let mut s2 = nuevo();
            for k in 0..s2.cajas.len() { if s2.cajas[k].is_doc && !s2.cajas[k].del { s2.cajas[k].segs = vec![String::new()]; s2.cajas[k].doc_free = true; ed::touch(&mut s2, k); s2.cajas[k].del = true; } }
            let fo2 = recrear_texto::fondo::al_dia(&mut s2);
            let (_, _, png2) = ed::pintar(&s2, &cat, 1.0); guardar_png(&od.join("sin_texto.png"), w, h, &png2);
            // los restos: lo que el lector de textos aún encuentra en la imagen sin texto
            let src2 = recrear_texto::lienzo::Img { w, h, rgba: png2.clone() };
            let restos: Vec<Value> = recrear_texto::doc::detect_doc(&src2, &mut lector, &fams).into_iter().filter(|q| q.usar).map(|q| json!({"text": q.text, "conf": q.conf, "p": [q.cx, q.cy, q.w, q.h]})).collect();
            let res = json!({"caso": n, "ms": {"recrear": ms_rec, "leer": ms_leer, "total": t_all.elapsed().as_millis()}, "filas": rows.iter().map(|e| json!({"text": e.text, "fam": e.fam, "wt": e.wt, "size": e.size, "sp": e.sp, "x": e.x, "y": e.y, "ang": e.ang, "sc": e.sc})).collect::<Vec<_>>(),
                "cajas": cajas, "cambio": cambio, "borrado": {"lineas": fo2.lineas, "hueco_px": fo2.hueco, "restos": restos}});
            std::fs::write(od.join("resultado.json"), serde_json::to_string(&res).unwrap()).unwrap();
        }
        std::fs::write(od.join("hecho"), "").unwrap();
        eprintln!("{n}: recrear {ms_rec} ms, leer {ms_leer} ms, líneas {}, total {} ms", rows.len(), t_all.elapsed().as_millis());
    }
}
