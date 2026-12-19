//! VDE Bench (fase 4), las ediciones de texto en inglés que se pueden hacer con la app: prueba_vde FUENTES TESSDATA DIR SALIDA [DESDE HASTA]
//! DIR tiene muestra.json (id, archivo de entrada, tipo «text replace» o «text deletion», texto viejo `a` y nuevo `b`) y
//! las imágenes. Para cada caso: recrea con «Precisión máxima» (la corrección exacta: la recreación es la página tal
//! cual), lee el texto, busca la caja que contiene `a` y escribe en ella el texto con `a` cambiado por `b` (o quitado),
//! reconstruye el fondo de detrás y guarda la página editada (ID_app.png). La medida la hace bench/vde_medir.py.
use recrear_texto::editable::{self as ed, EscenaDoc};
use recrear_texto::fuentes::Catalogo;
use serde_json::{json, Value};
use std::path::Path;

fn guardar_png(p: &Path, w: usize, h: usize, rgba: &[u8]) {
    let img = skia_safe::images::raster_from_data(&skia_safe::ImageInfo::new((w as i32, h as i32), skia_safe::ColorType::RGBA8888, skia_safe::AlphaType::Unpremul, None), skia_safe::Data::new_copy(rgba), w * 4).unwrap();
    std::fs::write(p, img.encode(None, skia_safe::EncodedImageFormat::PNG, None).unwrap().as_bytes()).unwrap();
}
fn norm(s: &str) -> String { recrear_texto::texto_norm::norm(s) }
/// Parecido entre dos textos (1 = iguales), por la distancia de edición.
fn strsim(a: &str, b: &str) -> f64 {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect()); let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 0..a.len() { let mut cur = vec![i + 1]; for j in 0..b.len() { cur.push((prev[j + 1] + 1).min(cur[j] + 1).min(prev[j] + (a[i] != b[j]) as usize)); } prev = cur; }
    1.0 - prev[b.len()] as f64 / a.len().max(b.len()).max(1) as f64
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (fdir, tess, dir, out) = (Path::new(&a[1]), &a[2], Path::new(&a[3]), Path::new(&a[4]));
    let cat = Catalogo::cargar(fdir); let fams = recrear_texto::ocr::fams_de(&cat.familias);
    let mut lector = recrear_texto::tess::Lector::nuevo(tess, "spa+eng").expect("lector");
    let m: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(dir.join("muestra.json")).unwrap()).unwrap();
    let (d0, d1) = (a.get(5).and_then(|s| s.parse().ok()).unwrap_or(0usize), a.get(6).and_then(|s| s.parse().ok()).unwrap_or(m.len()));
    std::fs::create_dir_all(out).unwrap();
    for x in &m[d0.min(m.len())..d1.min(m.len())] {
        let id = x["image_id"].as_str().map(|s| s.to_string()).unwrap_or_else(|| x["image_id"].to_string());
        let hecho = out.join(format!("{id}.json")); if hecho.exists() { continue; }
        let t0 = std::time::Instant::now();
        let archivo = x["archivo"].as_str().unwrap();
        let (viejo, nuevo) = (x["a"].as_str().unwrap_or(""), x["b"].as_str().unwrap_or(""));
        let im = match recrear_nucleo::entrada::abrir_archivo(&dir.join(archivo)) { Ok(i) => i, Err(e) => { std::fs::write(&hecho, json!({"id": id, "error": e.to_string()}).to_string()).unwrap(); continue; } };
        let r = match recrear_nucleo::entrada::recrear(archivo, &im, &recrear_nucleo::nucleo::Opts { jpeg: im.jpeg, tol_poli: 0.02, nb: 8, planas: false }) { Ok(r) => r, Err(e) => { std::fs::write(&hecho, json!({"id": id, "error": e}).to_string()).unwrap(); continue; } };
        let src = recrear_texto::lienzo::Img { w: im.w, h: im.h, rgba: im.rgba.clone() };
        let p = recrear_texto::doc::detect_doc(&src, &mut lector, &fams);
        // solo se miden (fuente, afinado, criba) las líneas que pueden ser la editada: las que contienen el texto viejo o
        // se le parecen; las demás se quedan como la recreación (no se tocan)
        let nv0 = norm(viejo);
        let mut p: Vec<_> = p.into_iter().filter(|q| q.usar).collect();
        let mejor = p.iter().enumerate().map(|(i, q)| (i, strsim(&norm(&q.text), &nv0))).max_by(|a, b| a.1.partial_cmp(&b.1).unwrap()).map(|m| m.0);
        let keep: Vec<bool> = p.iter().enumerate().map(|(i, q)| { let t = norm(&q.text); Some(i) == mejor || t.contains(&nv0) || (t.chars().count() >= 4 && nv0.contains(&t)) }).collect();
        let mut kk = keep.into_iter(); p.retain(|_| kk.next().unwrap());
        let mut rows: Vec<recrear_texto::doc::Fila> = p.into_iter().enumerate().map(|(i, q)| recrear_texto::doc::Fila { text: q.text.clone(), p: q, i, f: None, fs: None, read_text: None, variant: None, kept_read: None }).collect();
        let mut d = recrear_texto::doc::DocLog::default();
        recrear_texto::doc::doc_fit(&src, &mut rows, &fams, &mut d);
        let ent: Vec<recrear_texto::analisis::Entrada> = rows.iter().filter_map(|r| r.f.as_ref().map(|f| {
            let w = f.fam.cara_cerca(f.wt, f.it).map(|c| c.ancho(&f.text, f.size, 0.0)).unwrap_or(0.0) + f.sp * (f.text.chars().count().saturating_sub(1)) as f64;
            recrear_texto::analisis::Entrada { text: f.text.clone(), fam: f.nombre().to_string(), wt: f.wt, size: f.size, sp: f.sp, x: f.x, y: f.y, ang: f.ang, fill: f.fill.clone(), conf: r.p.conf, sc: f.sc, w,
                p: [r.p.cx, r.p.cy, r.p.w, r.p.h, r.p.ang], bg: f.bg.clone(), it: f.it }
        })).collect();
        let an = recrear_texto::analisis::analizar(&ent, r.w as f64, r.h as f64);
        let pe = { let mut pe = recrear_nucleo::precision::Escena::de(&r); recrear_nucleo::precision::solo_exacta(&mut pe, &im.rgba); pe };
        let mut sc = EscenaDoc::de(&r); sc.poner_exacta(&pe); ed::materializar(&mut sc, &an, &cat);
        sc.orig = Some(std::sync::Arc::new(recrear_texto::fondo::Orig::de_rgba(im.w, im.h, &im.rgba)));
        // la caja: la que contiene el texto viejo (con su forma normalizada); si ninguna, la más parecida
        let nv = norm(viejo);
        let cajas: Vec<(usize, String)> = sc.cajas.iter().enumerate().filter(|(_, e)| e.is_doc && !e.del).map(|(i, e)| (i, e.plain())).collect();
        let pick = cajas.iter().find(|(_, t)| norm(t).contains(&nv)).map(|c| (c.0, true))
            .or_else(|| cajas.iter().map(|(i, t)| (*i, strsim(&norm(t), &nv))).max_by(|a, b| a.1.partial_cmp(&b.1).unwrap()).filter(|c| c.1 >= 0.6).map(|c| (c.0, false)));
        // el texto viejo repartido entre varias cajas de la misma línea (palabras de dos colores): se cambia solo la caja
        // donde cae el cambio, con su trozo del texto nuevo (lo que haría quien edita esa caja)
        let parcial: Option<(usize, String)> = if pick.map_or(true, |p| !p.1) {
            let (a, b): (Vec<char>, Vec<char>) = (viejo.chars().collect(), nuevo.chars().collect());
            let mut pre = 0; while pre < a.len() && pre < b.len() && a[pre] == b[pre] { pre += 1; }
            let mut suf = 0; while suf < a.len() - pre && suf < b.len() - pre && a[a.len() - 1 - suf] == b[b.len() - 1 - suf] { suf += 1; }
            cajas.iter().filter_map(|(i, t)| { let tc: Vec<char> = t.trim().chars().collect(); if tc.len() < 3 { return None; }
                let st: String = tc.iter().collect(); let k = viejo.find(&st)?; if viejo[k + 1..].contains(&st) { return None; }
                let off = viejo[..k].chars().count(); let fin = off + tc.len();
                if pre >= off && a.len() - suf <= fin { let nb: String = b[off..(fin as isize + b.len() as isize - a.len() as isize) as usize].iter().collect(); Some((*i, nb)) } else { None } }).next()
        } else { None };
        let pick = if let Some((ci, _)) = &parcial { Some((*ci, true)) } else { pick };
        let mut info = json!({"id": id, "hallada": pick.map(|p| p.1), "cajas": cajas.len(), "parcial": parcial.is_some()});
        if let Some((ci, exacta)) = pick {
            let t0b = sc.cajas[ci].plain(); let uid = sc.cajas[ci].uid.clone();
            info["geo"] = json!(sc.cajas[ci].doc_geo.iter().map(|g| g.p.to_vec()).collect::<Vec<_>>()); info["bb0"] = json!(sc.cajas[ci].bb); info["font"] = json!(sc.cajas[ci].font); info["size"] = json!(sc.cajas[ci].size);
            let t1 = if let Some((_, nb)) = &parcial { nb.clone() } else if exacta {
                // el mismo trozo en la caja, respetando lo que tenga alrededor
                match t0b.find(viejo) { Some(k) => format!("{}{}{}", &t0b[..k], nuevo, &t0b[k + viejo.len()..]), None => { let tl = t0b.to_lowercase(); match tl.find(&viejo.to_lowercase()) { Some(k) if tl.len() == t0b.len() => format!("{}{}{}", &t0b[..k], nuevo, &t0b[k + viejo.len()..]), _ => nuevo.to_string() } } }
            } else { nuevo.to_string() };
            let t1 = t1.split_whitespace().collect::<Vec<_>>().join(" ");
            if t1.is_empty() { sc.cajas[ci].segs = vec![String::new()]; sc.cajas[ci].doc_free = true; ed::touch(&mut sc, ci); sc.cajas[ci].del = true; }
            else { ed::set_text(&mut sc, &uid, &t1, &cat); }
            let fo = recrear_texto::fondo::al_dia(&mut sc);
            info["antes"] = json!(t0b); info["despues"] = json!(t1); info["fondo_lineas"] = json!(fo.lineas);
        }
        let (w, h, png) = ed::pintar(&sc, &cat, 1.0); guardar_png(&out.join(format!("{id}_app.png")), w, h, &png);
        info["ms"] = json!(t0.elapsed().as_millis());
        std::fs::write(&hecho, info.to_string()).unwrap();
        eprintln!("{id}: {} ms", t0.elapsed().as_millis());
    }
}
