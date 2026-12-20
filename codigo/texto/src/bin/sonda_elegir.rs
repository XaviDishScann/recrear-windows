//! La elección de fuente de una línea (afinar::elegir_en), con lo que dibuja cada candidata, para ver por qué gana una:
//! `sonda_elegir FUENTES IMAGEN FAMILIA PESO CURSIVA(0|1) TAMAÑO ESPACIADO ESPACIO_PALABRAS X Y GIRO TINTA FONDO TEXTO
//! [FAMILIA:PESO:CURSIVA…]`. La línea de partida es la que dio la lectura (de un .jsonl de prueba_fontatlas); las
//! familias del final se afinan también desde ese mismo sitio, con el mismo ancho de línea, para comparar su diferencia.
use recrear_texto::fuentes::Catalogo;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let cat = Catalogo::cargar(std::path::Path::new(&a[1]));
    let fams = recrear_texto::ocr::fams_de(&cat.familias);
    let im = recrear_nucleo::entrada::abrir_archivo(std::path::Path::new(&a[2])).expect("imagen");
    let src = recrear_texto::lienzo::Img { w: im.w, h: im.h, rgba: im.rgba.clone() };
    let n = |i: usize| -> f64 { a[i].parse().unwrap() };
    let fam = cat.familia(&a[3]).expect("familia").clone();
    let f = recrear_texto::ocr::Fuente { fam, wt: a[4].parse().unwrap(), src: 'g', it: a[5] == "1", size: n(6), sp: n(7), ws: n(8), x: n(9), y: n(10), ang: n(11),
        fill: a[12].clone(), bg: a[13].clone(), text: a[14].clone(), sg: 0.0, sg_px: 0.0, cand: vec![], sc: 0.5, wsc: None, part: None, list: vec![], esc: std::env::var("SONDA_ESC").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0) };
    let ancho0 = f.fam.cara_cerca(f.wt, f.it).unwrap().ancho(&f.text, f.size, f.sp);
    eprintln!("partida: {} {} {} ancho {ancho0:.1}", f.fam.nombre, f.wt, f.it);
    for extra in &a[15..] {
        let p: Vec<&str> = extra.split(':').collect();
        let Some(fm) = cat.familia(p[0]) else { eprintln!("no está {}", p[0]); continue };
        let Some(cara) = fm.cara_estilo(p[1].parse().unwrap(), p.get(2) == Some(&"1")) else { eprintln!("sin cara {extra}"); continue };
        let nc = f.text.chars().count();
        let sp = if nc > 1 { (ancho0 - cara.ancho(&f.text, f.size, 0.0)) / (nc - 1) as f64 } else { 0.0 };
        let r = recrear_texto::afinar::linea(&src, &cara, &f.text, f.size, sp, f.ws, f.x, f.y, f.ang, &f.fill, &f.bg);
        let r2 = recrear_texto::afinar::linea_lim(&src, &cara, &f.text, f.size, sp, f.ws, f.x, f.y, f.ang, &f.fill, &f.bg, 0.5, 0.2, 500);
        eprintln!("  {extra}: linea {:?} | con límites amplios {:?}", r.map(|a| (a.err.round(), a.size, a.x, a.y)), r2.map(|a| (a.err.round(), a.size, a.x, a.y)));
    }
    // SONDA_ESCALA_CON=FAMILIA: la escala horizontal con esa familia (afinar::probar_escala)
    if let Ok(nm) = std::env::var("SONDA_ESCALA_CON") {
        let sub: Vec<_> = fams.iter().filter(|q| q.f.nombre == nm).cloned().collect();
        let t = std::time::Instant::now();
        match recrear_texto::afinar::probar_escala(&src, &f, &sub) { Some((fm, wt, it, k, a)) => eprintln!("escala: {} {} {} ×{k:.3} err {:.1} size {:.2} x {:.1} y {:.1} ({} ms)", fm.nombre, wt, it, a.err, a.size, a.x, a.y, t.elapsed().as_millis()), None => eprintln!("escala: nada") }
    }
    // SONDA_GUIONES: el largo de los guiones (afinar::guiones)
    if std::env::var_os("SONDA_GUIONES").is_some() { eprintln!("guiones: {:?}", recrear_texto::afinar::guiones(&src, &f)); }
    // SONDA_ESPACIOS: los espacios de más que ve la tinta (afinar::espacios_dobles)
    if std::env::var_os("SONDA_ESPACIOS").is_some() { unsafe { std::env::set_var("RECREAR_DEPURA_CONFUSIONES", "1"); } eprintln!("espacios: {:?}", recrear_texto::afinar::espacios_dobles(&src, &f)); }
    unsafe { std::env::set_var("RECREAR_DEPURA_ELEGIR", "1"); }
    // SONDA_CAJA="cx,cy,w,h,giro": la caja leída de la línea (la que pasa afinar_fila_err)
    let caja: Option<[f64; 5]> = std::env::var("SONDA_CAJA").ok().map(|v| { let q: Vec<f64> = v.split(',').map(|x| x.parse().unwrap()).collect(); [q[0], q[1], q[2], q[3], q[4]] });
    let r = recrear_texto::afinar::elegir_en(&src, &f, &fams, caja);
    // SONDA_TRAMOS: los tramos de estilo de la línea ganadora (afinar::tramos_estilo)
    if let (Some(_), Some((fm, wt, it, a))) = (std::env::var_os("SONDA_TRAMOS"), &r) {
        unsafe { std::env::set_var("RECREAR_DEPURA_TRAMOS", "1"); }
        let g = recrear_texto::ocr::Fuente { fam: fm.clone(), wt: *wt, it: *it, x: a.x, y: a.y, size: a.size, sp: a.sp, ws: a.ws, ang: a.ang, ..f.clone() };
        eprintln!("tramos: {:?}", recrear_texto::afinar::tramos_estilo(&src, &g));
    }
    match &r { Some((fm, wt, it, a)) => eprintln!("gana {} {} {} err {:.1} size {:.2} sp {:.3} ws {:.3} x {:.1} y {:.1}", fm.nombre, wt, it, a.err, a.size, a.sp, a.ws, a.x, a.y), None => eprintln!("ninguna") }
    // SONDA_DIBUJO=archivo.png: la línea ganadora en rojo sobre el Original (recorte de la línea, a doble tamaño)
    if let (Ok(sal), Some((fm, wt, it, a))) = (std::env::var("SONDA_DIBUJO"), &r) {
        let cara = fm.cara_estilo(*wt, *it).unwrap().escalada(f.esc);
        let w = cara.ancho(&f.text, a.size, a.sp) + a.ws * f.text.trim().chars().filter(|c| *c == ' ').count() as f64;
        let (x0, y0) = ((a.x - 0.5 * a.size).max(0.0) as i32, (a.y - 1.3 * a.size).max(0.0) as i32); let (ww, hh) = ((w + a.size) as i32, (1.9 * a.size) as i32);
        let mut s = skia_safe::surfaces::raster_n32_premul((ww * 2, hh * 2)).unwrap(); let cv = s.canvas(); cv.clear(skia_safe::Color::WHITE); cv.scale((2.0, 2.0));
        let info = skia_safe::ImageInfo::new((im.w as i32, im.h as i32), skia_safe::ColorType::RGBA8888, skia_safe::AlphaType::Unpremul, None);
        let img = skia_safe::images::raster_from_data(&info, skia_safe::Data::new_copy(&im.rgba), im.w * 4).unwrap();
        cv.draw_image(&img, (-x0 as f32, -y0 as f32), None);
        let mut pa = skia_safe::Paint::default(); pa.set_anti_alias(true); pa.set_color(skia_safe::Color::from_argb(110, 255, 0, 0));
        let mut m = skia_safe::Matrix::new_identity(); m.pre_translate(((a.x - x0 as f64) as f32, (a.y - y0 as f64) as f32)); if a.ang != 0.0 { m.pre_rotate((a.ang * 180.0 / std::f64::consts::PI) as f32, None); }
        cv.draw_path(&cara.trazo_ws(&f.text, a.size, a.sp, a.ws, 0.0, 0.0).with_transform(&m), &pa);
        std::fs::write(&sal, s.image_snapshot().encode(None, skia_safe::EncodedImageFormat::PNG, None).unwrap().as_bytes()).unwrap();
    }
}
