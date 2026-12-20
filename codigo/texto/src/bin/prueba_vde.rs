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
/// El trozo común más largo (en letras) de dos textos.
fn lcs(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect()); let mut prev = vec![0usize; b.len() + 1]; let mut best = 0;
    for i in 1..=a.len() { let mut cur = vec![0usize; b.len() + 1]; for j in 1..=b.len() { if a[i - 1] == b[j - 1] { cur[j] = prev[j - 1] + 1; best = best.max(cur[j]); } } prev = cur; }
    best
}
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
        let t_rec = t0.elapsed().as_millis();
        let p = recrear_texto::doc::detect_doc(&src, &mut lector, &fams); let t_det = t0.elapsed().as_millis();
        // solo se miden (fuente, afinado, criba) las líneas que pueden ser la editada: las que contienen el texto viejo o
        // se le parecen; las demás se quedan como la recreación (no se tocan)
        let nv0 = norm(viejo);
        let mut p: Vec<_> = p.into_iter().filter(|q| q.usar).collect();
        let mejor = p.iter().enumerate().map(|(i, q)| (i, strsim(&norm(&q.text), &nv0))).max_by(|a, b| a.1.partial_cmp(&b.1).unwrap()).map(|m| m.0);
        let keep: Vec<bool> = p.iter().enumerate().map(|(i, q)| { let t = norm(&q.text); Some(i) == mejor || t.contains(&nv0) || (t.chars().count() >= 4 && nv0.contains(&t)) }).collect();
        // también las líneas que comparten un trozo largo con el texto viejo (una frase repartida en varias líneas)
        let keep: Vec<bool> = keep.iter().zip(p.iter()).map(|(&k, q)| k || { let t = norm(&q.text); let l = lcs(&t, &nv0); l >= 12.min(t.chars().count() / 2).max(4) }).collect();
        // todas las líneas se miden como la web (rápido: dan el contexto, alineación y bloques, como en la app); las
        // candidatas, además, con todo lo nativo (criba, afinado, color, letras)
        // de contexto, solo las líneas cerca de las candidatas (hasta 8 altos de línea arriba o abajo): las que deciden su
        // alineación y su bloque; las lejanas no cambian nada de la caja editada y en una página densa cuestan mucho
        let cerca: Vec<bool> = p.iter().map(|q| p.iter().zip(keep.iter()).any(|(c, &k)| k && (c.cy - q.cy).abs() <= 8.0 * c.h.max(q.h))).collect();
        let (p, keep): (Vec<_>, Vec<bool>) = p.into_iter().zip(keep.into_iter()).zip(cerca.into_iter()).filter(|(_, c)| *c).map(|(x, _)| x).unzip();
        let mut rows: Vec<recrear_texto::doc::Fila> = p.into_iter().enumerate().map(|(i, q)| recrear_texto::doc::Fila { text: q.text.clone(), p: q, i, f: None, fs: None, read_text: None, variant: None, kept_read: None }).collect();
        let mut d = recrear_texto::doc::DocLog::default();
        unsafe { std::env::set_var("RECREAR_SIN_AFINAR", "1"); }
        recrear_texto::doc::doc_fit(&src, &mut rows, &fams, &mut d); let t_fit = t0.elapsed().as_millis();
        unsafe { std::env::remove_var("RECREAR_SIN_AFINAR"); }
        { use rayon::prelude::*; rows.par_iter_mut().zip(keep.par_iter()).filter(|(_, k)| **k).for_each(|(r, _)| recrear_texto::doc::afinar_fila(&src, r, &fams)); }
        let ent: Vec<recrear_texto::analisis::Entrada> = rows.iter().filter_map(|r| r.f.as_ref().map(|f| {
            let w = f.fam.cara_cerca(f.wt, f.it).map(|c| c.ancho(&f.text, f.size, 0.0)).unwrap_or(0.0) + f.sp * (f.text.chars().count().saturating_sub(1)) as f64;
            recrear_texto::analisis::Entrada { text: f.text.clone(), fam: f.nombre().to_string(), wt: f.wt, size: f.size, sp: f.sp, x: f.x, y: f.y, ang: f.ang, fill: f.fill.clone(), conf: r.p.conf, sc: f.sc, w,
                p: [r.p.cx, r.p.cy, r.p.w, r.p.h, r.p.ang], bg: f.bg.clone(), it: f.it, ws: f.ws, esc: f.esc }
        })).collect();
        let an = recrear_texto::analisis::analizar(&ent, r.w as f64, r.h as f64);
        let t_af = t0.elapsed().as_millis();
        let pe = { let mut pe = recrear_nucleo::precision::Escena::de(&r); recrear_nucleo::precision::solo_exacta(&mut pe, &im.rgba); pe };
        let t_ex = t0.elapsed().as_millis();
        let mut sc = EscenaDoc::de(&r); sc.poner_exacta(&pe); ed::materializar(&mut sc, &an, &cat); let t_mat = t0.elapsed().as_millis();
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
        } else {
            // el texto viejo repartido en varias líneas seguidas (una frase de un párrafo): se quita su trozo de cada una y
            // el texto nuevo va en la primera (lo que haría quien edita el párrafo)
            let mut hecho_multi = None;
            'busca: for n in 2..=5usize { for w0 in 0..cajas.len().saturating_sub(n - 1) {
                let tr = &cajas[w0..w0 + n]; let mut j = String::new(); let mut rangos = vec![];
                for (_, t) in tr { if !j.is_empty() { j.push(' '); } let s0 = j.len(); j.push_str(t.trim()); rangos.push((s0, j.len())); }
                let jl = j.to_lowercase(); let k = match j.find(viejo) { Some(k) => k, None => match jl.find(&viejo.to_lowercase()) { Some(k) if jl.len() == j.len() => k, _ => continue } };
                let fin = k + viejo.len(); let mut cambios = vec![]; let mut primero = true;
                for ((ci, t), (s0, e0)) in tr.iter().zip(rangos.iter()) { let t = t.trim(); if *e0 <= k || *s0 >= fin { continue; }
                    let a0 = k.saturating_sub(*s0).min(t.len()); let b0 = (fin - s0).min(t.len());
                    if !t.is_char_boundary(a0) || !t.is_char_boundary(b0) { continue 'busca; }
                    let nt = format!("{}{}{}", &t[..a0], if primero { nuevo } else { "" }, &t[b0..]); primero = false;
                    cambios.push((*ci, t.to_string(), nt.split_whitespace().collect::<Vec<_>>().join(" "))); }
                if cambios.len() >= 2 { hecho_multi = Some(cambios); break 'busca; }
            } }
            if let Some(cambios) = hecho_multi {
                let uids: Vec<String> = cambios.iter().map(|c| sc.cajas[c.0].uid.clone()).collect();
                for ((_, _, nt), uid) in cambios.iter().zip(uids.iter()) { let Some(ci) = sc.cajas.iter().position(|e| &e.uid == uid) else { continue }; let ci = &ci;
                    if nt.is_empty() { sc.cajas[*ci].segs = vec![String::new()]; sc.cajas[*ci].doc_free = true; ed::touch(&mut sc, *ci); sc.cajas[*ci].del = true; } else { ed::set_text(&mut sc, uid, nt, &cat); } }
                let fo = recrear_texto::fondo::al_dia(&mut sc);
                info["hallada"] = json!(true); info["multi"] = json!(cambios.len());
                info["antes"] = json!(cambios.iter().map(|c| c.1.clone()).collect::<Vec<_>>().join(" / ")); info["despues"] = json!(cambios.iter().map(|c| c.2.clone()).collect::<Vec<_>>().join(" / ")); info["fondo_lineas"] = json!(fo.lineas);
            }
        }
        let (w, h, png) = ed::pintar(&sc, &cat, 1.0); guardar_png(&out.join(format!("{id}_app.png")), w, h, &png);
        info["ms"] = json!(t0.elapsed().as_millis()); info["tiempos"] = json!({"recrear": t_rec, "leer": t_det - t_rec, "medir_web": t_fit - t_det, "nativo": t_af - t_fit, "exacta": t_ex - t_af, "materializar": t_mat - t_ex, "editar_y_fondo": t0.elapsed().as_millis() - t_mat});
        std::fs::write(&hecho, info.to_string()).unwrap();
        eprintln!("{id}: {} ms", t0.elapsed().as_millis());
    }
}
