//! Prueba del PDF de texto y del informe de tipografías (tests/fuentes.js de la app web), nativa:
//!   prueba_fuentes FUENTES DOCUMENTO.pdf PPP SALIDA
//! Abre el PDF, dibuja la página 1 (el Original), la recrea, saca el documento editable del texto exacto del PDF y
//! escribe el informe de tipografías. Con el PDF de tests/corpus/subida comprueba lo mismo que la web (DejaVu Serif
//! incrustada y libre; Helvetica sin incrustar → Arimo; Times cursiva sin incrustar → Tinos) y algo más: cada tramo del
//! PDF es una línea con su texto exacto, su sitio y su fuente; sin cambios se ve la recreación tal cual; y un cambio
//! de texto sale con la fuente de su línea y el documento sigue válido.
use recrear_texto::editable::{self as ed, EscenaDoc};
use recrear_texto::fuentes::Catalogo;
use serde_json::json;
use std::path::Path;

fn guardar_png(p: &Path, w: usize, h: usize, rgba: &[u8]) {
    let img = skia_safe::images::raster_from_data(&skia_safe::ImageInfo::new((w as i32, h as i32), skia_safe::ColorType::RGBA8888, skia_safe::AlphaType::Unpremul, None), skia_safe::Data::new_copy(rgba), w * 4).unwrap();
    std::fs::write(p, img.encode(None, skia_safe::EncodedImageFormat::PNG, None).unwrap().as_bytes()).unwrap();
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (fdir, file, ppp, out) = (Path::new(&a[1]), Path::new(&a[2]), a[3].parse::<f64>().unwrap(), Path::new(&a[4]));
    let por_defecto = file.file_name().map_or(false, |n| n == "documento.pdf") && file.parent().map_or(false, |p| p.ends_with("subida"));
    std::fs::create_dir_all(out).unwrap();
    let t_all = std::time::Instant::now();
    let cat = Catalogo::cargar(fdir);
    let pdf = recrear_texto::pdf::abrir(std::fs::read(file).unwrap()).expect("no se pudo abrir el PDF");
    let t0 = std::time::Instant::now();
    let (w, h, rgba) = recrear_texto::pdf::dibujar(&pdf, 0, ppp / 72.0, &cat).unwrap();
    let ms_dibujar = t0.elapsed().as_millis();
    guardar_png(&out.join("original.png"), w, h, &rgba);
    let im = recrear_nucleo::entrada::Imagen { w, h, rgba: rgba.clone(), jpeg: false, premul: None, ori: 1 };
    let t1 = std::time::Instant::now();
    let r = recrear_nucleo::entrada::recrear("documento.pdf", &im, &recrear_nucleo::nucleo::Opts { jpeg: false, tol_poli: 0.02, nb: 8, planas: false }).unwrap();
    let ms_recrear = t1.elapsed().as_millis();
    let svg0 = recrear_nucleo::svg::scene_svg(&r);
    std::fs::write(out.join("recreacion.svg"), &svg0).unwrap();
    let t2 = std::time::Instant::now();
    let tp = recrear_texto::pdf::texto(&pdf, 0, ppp / 72.0, &cat).unwrap();
    let src = recrear_texto::lienzo::Img { w, h, rgba: rgba.clone() };
    let (rows, log, cat2) = recrear_texto::pdf_doc::filas(&src, &tp, &cat).expect("el PDF no tiene capa de texto");
    let ms_texto = t2.elapsed().as_millis();
    let an = recrear_texto::analisis::analizar(&rows, w as f64, h as f64);
    let mut sc = EscenaDoc::de(&r);
    let (pw, ph, png0) = ed::pintar(&sc, &cat2, 1.0);
    let doc = ed::materializar(&mut sc, &an, &cat2);
    sc.orig = Some(std::sync::Arc::new(recrear_texto::fondo::Orig::de_rgba(w, h, &rgba)));
    let (_, _, png1) = ed::pintar(&sc, &cat2, 1.0);
    let igual = png0 == png1;
    guardar_png(&out.join("recreacion.png"), pw, ph, &png0);
    let t3 = std::time::Instant::now();
    let inf = recrear_texto::informe::de_pdf(&log.por_fuente, &cat2);
    let ms_informe = t3.elapsed().as_millis();
    let caja = recrear_texto::informe::texto(&inf, true);
    print!("{caja}");
    let mut fallos: Vec<String> = vec![];
    // cada tramo del PDF es una línea, con su texto exacto y su sitio
    for t in &tp.tramos {
        match rows.iter().find(|e| e.text == t.text) {
            None => fallos.push(format!("el tramo «{}» no salió como línea", t.text)),
            Some(e) => if (e.x - t.x).abs() > 1e-6 || (e.y - t.y).abs() > 1e-6 || (e.size - t.size).abs() > 1e-6 { fallos.push(format!("«{}» cambió de sitio o de cuerpo", t.text)); }
        }
    }
    if !igual { fallos.push("sin cambios, el documento editable no se ve como la recreación".into()); }
    if svg0 != recrear_nucleo::svg::scene_svg(&r) { fallos.push("la recreación cambió".into()); }
    // un cambio de texto: la fecha de la línea «Fecha:»
    let mut cambio = json!(null);
    if let Some(uid) = sc.cajas.iter().find(|e| e.is_doc && e.plain().contains("2026")).map(|e| e.uid.clone()) {
        let t0 = sc.cajas.iter().find(|e| e.uid == uid).unwrap().plain();
        let f = ed::set_text(&mut sc, &uid, &t0.replace("2026", "2027"), &cat2);
        let fondo = recrear_texto::fondo::al_dia(&mut sc);
        let (valida, checks) = ed::validar(&sc, &cat2);
        let (_, _, png2) = ed::pintar(&sc, &cat2, 1.0); guardar_png(&out.join("cambiado.png"), pw, ph, &png2);
        let e = sc.cajas.iter().find(|e| e.uid == uid).unwrap();
        cambio = json!({"antes": t0, "despues": e.plain(), "ok": f.ok, "how": f.how, "fuente": e.font, "peso": e.wt, "cursiva": e.it, "valido": valida, "fondo": {"lineas": fondo.lineas, "hueco_px": fondo.hueco},
            "checks": checks.iter().filter(|c| !c.ok).map(|c| json!({"k": c.k, "detail": c.detail})).collect::<Vec<_>>()});
        if !f.ok || !valida { fallos.push(format!("el cambio de fecha no quedó bien: {cambio}")); }
    } else if por_defecto { fallos.push("no encontré la línea con la fecha".into()); }
    let de = |n: &str| inf.iter().find(|f| f.nombre.to_lowercase().starts_with(n));
    if por_defecto {
        match de("dejavu serif") { Some(f) if f.estado == "libre" && f.incrustada => {}, Some(f) => fallos.push(format!("DejaVu Serif debería salir como libre e incrustada ({} {})", f.estado, f.donde)), None => fallos.push("falta DejaVu Serif".into()) }
        if !regex::Regex::new(r"Helvetica[^\n]*\n[^\n]*\n[^\n]*Arimo").unwrap().is_match(&caja) { fallos.push("Helvetica sin incrustar debería escribirse con Arimo".into()); }
        if !regex::Regex::new(r"Times[^\n]*\n[^\n]*\n[^\n]*Tinos").unwrap().is_match(&caja) { fallos.push("Times sin incrustar debería escribirse con Tinos".into()); }
        // y las líneas, con esas fuentes
        let fam_de = |t: &str| rows.iter().find(|e| e.text.contains(t)).map(|e| (e.fam.clone(), e.wt, e.it));
        for (t, fam, wt, it) in [("Certificado de prueba", "Arimo", 700, false), ("Se certifica", "Arimo", 400, false), ("Atentamente", "Tinos", 400, true)] {
            if fam_de(t) != Some((fam.to_string(), wt, it)) { fallos.push(format!("«{t}» debería ir en {fam} {wt}{} y va en {:?}", if it { " cursiva" } else { "" }, fam_de(t))); }
        }
        match fam_de("ñandú") { Some((f, _, _)) if f.starts_with("DejaVu Serif") => {}, x => fallos.push(format!("la línea con fuente incrustada debería ir en DejaVu Serif y va en {x:?}")) }
    } else if inf.is_empty() { fallos.push("sin informe de tipografías".into()); }
    let res = json!({"archivo": file.file_name().unwrap().to_string_lossy(), "ppp": ppp, "pagina": [w, h], "ms": {"dibujar": ms_dibujar, "recrear": ms_recrear, "texto": ms_texto, "informe": ms_informe, "total": t_all.elapsed().as_millis()},
        "pdf": {"tramos": log.tramos, "invisibles": log.invisibles, "incrustada": log.incrustada, "sustituta": log.sustituta, "fuentes": log.fuentes.iter().map(|(k, n)| json!([k, n])).collect::<Vec<_>>(), "visibles": tp.vis, "ocultas": tp.inv},
        "lineas": rows.iter().map(|e| json!({"text": e.text, "fam": e.fam, "wt": e.wt, "it": e.it, "size": e.size, "sp": e.sp, "x": e.x, "y": e.y, "fill": e.fill, "bg": e.bg, "sc": e.sc})).collect::<Vec<_>>(),
        "documento": {"tipo": an.tipo.r#type, "confianza": an.tipo.confidence, "campos": an.v.iter().map(|v| json!({"name": v.name, "value": v.value})).collect::<Vec<_>>(), "cajas": doc}, "sin_cambios_igual": igual,
        "fuentes": inf.iter().map(|f| json!({"nombre": f.nombre, "estilos": f.estilos, "estado": f.estado, "instalada": f.instalada, "incrustada": f.incrustada, "sustituta": f.sustituta,
            "mejor": f.mejor.as_ref().map(|m| json!({"fam": m.fam, "p": (m.p * 10000.0).round() / 10000.0, "src": m.src})), "top": f.top.iter().map(|t| json!({"fam": t.fam, "p": (t.p * 10000.0).round() / 10000.0})).collect::<Vec<_>>()})).collect::<Vec<_>>(),
        "caja": caja, "cambio": cambio, "fallos": fallos});
    std::fs::write(out.join("fuentes.json"), serde_json::to_string_pretty(&res).unwrap()).unwrap();
    println!("{}", if fallos.is_empty() { "Todo bien: informe de tipografías completo.".to_string() } else { format!("FALLOS:\n{}", fallos.join("\n")) });
    std::process::exit(if fallos.is_empty() { 0 } else { 1 });
}
