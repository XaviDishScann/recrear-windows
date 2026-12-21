//! Prueba real del texto editable en la ventana, como la usaría Xavi: se suelta un documento, se pulsa «Recrear» y
//! luego «Editar texto»; se cambia «2025» por «2026» en una fecha y se exporta el SVG con el texto editable.
//! Se comprueba: sin cambios la capa de texto se ve idéntica al Original; tras el cambio solo cambian los píxeles de esa
//! caja; el SVG lleva el texto nuevo como <text> en la fuente de la caja; el PNG exportado es lo que enseña la app.
//! RECREAR_PRUEBA_TEXTO_IMG: el documento; RECREAR_PRUEBA_SALIDA: capturas y archivos; RECREAR_FUENTES y
//! RECREAR_TESSDATA: las fuentes libres y los idiomas del lector (en la app instalada van junto al .exe).
//! Al final, Lotes: la fecha pasa a ser {{fecha}} y otra caja un QR {{qr:enlace}}; de un CSV de 4 filas, la revisión avisa
//! de la que no cabe y salen 3 documentos (PNG, SVG con texto editable, PDF con texto seleccionable y todo en un PDF).
use egui_kittest::{Harness, kittest::Queryable};
use recrear_app::app::{App, Formato};

#[derive(Debug)]
struct Archivo(std::path::PathBuf);
impl egui::DroppedFile for Archivo {
    fn path(&self) -> &std::path::Path { &self.0 }
    fn bytes(&self) -> Result<Vec<u8>, String> { std::fs::read(&self.0).map_err(|e| e.to_string()) }
}

fn esperar(h: &mut Harness<'_, App>, max_s: u64) {
    let t0 = std::time::Instant::now();
    loop {
        h.step();
        if !h.state().ocupado() { h.run_steps(3); return; }
        assert!(t0.elapsed().as_secs() < max_s, "el trabajo no terminó en {max_s} s");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// Una captura de la ventana. Con RECREAR_PRUEBA_SIN_CAPTURAS (un equipo sin GPU ni GPU emulada, como el Linux de
/// desarrollo) no se pinta: la prueba sigue sin ella (en Windows, CI siempre las hace).
fn captura(h: &mut Harness<'_, App>, dir: &std::path::Path, nombre: &str) {
    if std::env::var_os("RECREAR_PRUEBA_SIN_CAPTURAS").is_some() { return; }
    match h.render() { Ok(im) => im.save(dir.join(format!("{nombre}.png"))).unwrap(), Err(e) => panic!("sin captura {nombre}: {e}") }
}

fn decodificar_png(b: &[u8]) -> (usize, usize, Vec<u8>) {
    let mut d = png::Decoder::new(std::io::Cursor::new(b)); d.set_transformations(png::Transformations::EXPAND);
    let mut r = d.read_info().unwrap(); let mut buf = vec![0; r.output_buffer_size().unwrap()]; let i = r.next_frame(&mut buf).unwrap();
    assert_eq!(i.color_type, png::ColorType::Rgba); (i.width as usize, i.height as usize, buf)
}

#[test]
fn editar_texto_y_exportar() {
    let img = std::path::PathBuf::from(std::env::var("RECREAR_PRUEBA_TEXTO_IMG").expect("RECREAR_PRUEBA_TEXTO_IMG"));
    let salida = std::path::PathBuf::from(std::env::var("RECREAR_PRUEBA_SALIDA").expect("RECREAR_PRUEBA_SALIDA"));
    std::fs::create_dir_all(&salida).unwrap();
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 860.0)).with_max_steps(100_000).build_eframe(|_cc| App::default());
    h.ctx.set_theme(egui::ThemePreference::Light);
    h.run_steps(3);
    h.input_mut().dropped_files.push(std::sync::Arc::new(Archivo(img.clone())));
    h.step(); esperar(&mut h, 600);
    let d = h.state().documento().expect(&format!("no abrió: {}", h.state().aviso()));
    let (w, hh, original) = (d.im.w, d.im.h, d.im.rgba.clone());
    h.get_by_label("Recrear").click(); h.step(); esperar(&mut h, 3600);
    assert_eq!(h.state().distintos(), 0, "la recreación no es idéntica al Original");
    // «Editar texto»
    let t0 = std::time::Instant::now();
    h.get_by_label("Editar texto").click(); h.step(); esperar(&mut h, 3600);
    let n = h.state().lineas_texto().len();
    println!("TEXTO {n} cajas en {:.1} s · {}", t0.elapsed().as_secs_f64(), h.state().aviso());
    assert!(n > 0, "no leyó texto: {}", h.state().aviso());
    for l in h.state().lineas_texto() { println!("  [{} {}{}{}] {}", l.fuente, l.grosor, if l.cursiva { " cursiva" } else { "" }, if l.instalada { " instalada" } else { "" }, l.texto.replace('\n', " / ")); }
    // sin cambios, la capa de texto se ve exactamente como el Original
    let px0 = h.state().pintado_actual().unwrap().to_vec();
    let dif0 = px0.chunks_exact(4).zip(original.chunks_exact(4)).filter(|(a, b)| a[..3] != b[..3]).count();
    println!("SIN CAMBIOS: {dif0} píxeles distintos del Original");
    assert_eq!(dif0, 0, "la capa de texto sin cambios no es idéntica al Original");
    captura(&mut h, &salida, "t1-texto");
    // cambiar «2025» por «2026» en la primera caja que lo lleve (una fecha)
    let fecha = |t: &str| t.contains("/2025") || t.contains("-2025") || t.contains(" 2025");
    let ls = h.state().lineas_texto();
    let (i, l) = ls.iter().enumerate().find(|(_, l)| fecha(&l.texto)).or_else(|| ls.iter().enumerate().find(|(_, l)| l.texto.contains("2025"))).map(|(i, l)| (i, l.clone())).expect("ninguna caja con «2025»");
    let nuevo = l.texto.replace("2025", "2026");
    // el campo de esa caja está en el panel, con su texto
    assert!(h.query_all_by_value(&l.texto).next().is_some(), "el panel no enseña «{}»", l.texto);
    let ctx = h.ctx.clone();
    h.state_mut().cambiar_texto(&ctx, i, nuevo.clone()); h.step(); esperar(&mut h, 1200);
    println!("CAMBIO «{}» → «{}»: {}", l.texto, nuevo, h.state().aviso());
    assert_eq!(h.state().cambios_texto(), 1, "el cambio no se hizo: {}", h.state().aviso());
    assert!(h.state().lineas_texto().iter().any(|x| x.texto == nuevo), "la caja no tiene el texto nuevo");
    assert!(h.query_all_by_value(&nuevo).next().is_some(), "el panel no enseña el texto nuevo");
    // solo cambian píxeles alrededor de esa caja
    let px1 = h.state().pintado_actual().unwrap().to_vec();
    let (mut n1, mut fuera) = (0usize, 0usize);
    let [x0, y0, x1, y1] = l.caja; let m = (y1 - y0).max(4.0);
    for (k, (a, b)) in px1.chunks_exact(4).zip(original.chunks_exact(4)).enumerate() {
        if a[..3] == b[..3] { continue; }
        n1 += 1; let (x, y) = ((k % w) as f64, (k / w) as f64);
        if x < x0 - m || x > x1 + m || y < y0 - m || y > y1 + m { fuera += 1; }
    }
    println!("TRAS EL CAMBIO: {n1} píxeles distintos del Original, {fuera} fuera de la caja ({x0:.0},{y0:.0})-({x1:.0},{y1:.0})");
    assert!(n1 > 0, "el cambio no se ve");
    assert_eq!(fuera, 0, "el cambio tocó píxeles fuera de su caja");
    captura(&mut h, &salida, "t2-cambiado");
    // Exportar: el menú ofrece el SVG con texto editable
    h.get_by_label("Exportar").click(); h.run_steps(3);
    h.get_by_label("SVG con texto editable (.svg)");
    captura(&mut h, &salida, "t3-exportar");
    h.key_press(egui::Key::Escape); h.run_steps(2);
    let base = img.file_stem().unwrap().to_string_lossy().to_string();
    let (ps, pp) = (salida.join(format!("{base}-texto-editable.svg")), salida.join(format!("{base}-cambiado.png")));
    h.state_mut().exportar_en(Formato::SvgTexto, &ps).unwrap();
    h.state_mut().exportar_en(Formato::Png, &pp).unwrap();
    let svg = std::fs::read_to_string(&ps).unwrap();
    let esc = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let con_nuevo = svg.split("<text").skip(1).find(|t| t.contains(&esc(&nuevo).split('\n').next().unwrap().to_string()));
    let t = con_nuevo.expect("el SVG no lleva el texto nuevo como <text>");
    assert!(t.contains(&l.fuente), "el <text> no usa la fuente de la caja ({})", l.fuente);
    assert!(!svg.split("<text").skip(1).any(|t| t.starts_with(&format!(">{}", esc(&l.texto)))), "el SVG aún lleva el texto viejo");
    let n_text = svg.matches("<text").count();
    println!("SVG {} bytes, {} <text> de {} cajas", svg.len(), n_text, h.state().lineas_texto().len());
    // cada caja entera está en el SVG como texto (una caja de varias líneas lleva un <text> por línea)
    let norm = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
    let todo: String = norm(&svg.split("<text").skip(1).filter_map(|t| t.split_once('>').map(|(_, r)| r.split('<').next().unwrap_or("").to_string())).collect::<Vec<_>>().join(" "));
    for x in h.state().lineas_texto() { assert!(todo.contains(&esc(&norm(&x.texto))), "la caja «{}» no está como texto en el SVG", x.texto); }
    assert!(n_text >= h.state().lineas_texto().len());
    // con todo el texto vivo: lo que enseña la app frente al Original, y el SVG dibujado por otro programa (resvg)
    let px2 = h.state().pintado_actual().unwrap().to_vec();
    let dif2 = px2.chunks_exact(4).zip(original.chunks_exact(4)).filter(|(a, b)| a[..3] != b[..3]).count();
    let fuera2 = px2.chunks_exact(4).zip(original.chunks_exact(4)).filter(|(a, b)| (0..3).any(|k| (a[k] as i32 - b[k] as i32).abs() > 32)).count();
    println!("TODO EDITABLE: {dif2} píxeles distintos del Original ({:.3} %), {fuera2} con más de 32 niveles", 100.0 * dif2 as f64 / (w * hh) as f64);
    let (s, rs) = h.state().sesion_texto().unwrap();
    let (rw, rh, rp) = s.dibujar_svg(&svg, rs).expect("resvg no dibujó el SVG");
    assert_eq!((rw, rh), (w, hh));
    let cerca = rp.chunks_exact(4).zip(px2.chunks_exact(4)).filter(|(a, b)| (0..3).all(|k| (a[k] as i32 - b[k] as i32).abs() <= 16)).count();
    let pct = 100.0 * cerca as f64 / (w * hh) as f64;
    println!("RESVG frente a la app: {pct:.3} % de píxeles a ±16 niveles");
    assert!(pct >= 99.0, "el SVG dibujado por resvg no se parece a lo que enseña la app ({pct:.3} %)");
    let (pw, ph, png) = decodificar_png(&std::fs::read(&pp).unwrap());
    assert_eq!((pw, ph), (w, hh));
    assert!(png == px2, "el PNG exportado no es lo que enseña la app");
    println!("EXPORTADO {} {}", ps.display(), pp.display());

    // LOTES: la caja de la fecha pasa a ser la variable {{fecha}} y otra caja ancha, lejos de ella, un QR {{qr:enlace}};
    // con 4 filas de datos (la última con una fecha larguísima) la revisión avisa de la fila que no cabe (también en
    // informe-lote.txt) y «Generar las que caben» hace 3 documentos (PNG, SVG, PDF y todo en un PDF), cada uno con su
    // fecha en la misma fuente, su QR legible y nada cambiado fuera de esas dos cajas, con el nombre del patrón
    let ls = h.state().lineas_texto().to_vec();
    let (iv, lv) = ls.iter().enumerate().find(|(_, x)| x.texto == nuevo).map(|(i, x)| (i, x.clone())).expect("la caja cambiada");
    let plantilla = lv.texto.replace("15/07/2026", "{{fecha}}");
    assert!(plantilla.contains("{{fecha}}"), "la caja no tiene la fecha esperada: «{}»", lv.texto);
    // la caja del QR: la más pequeña en la que cabe un QR de versión 3 (con el mínimo de módulo) sin tocar la caja de la fecha
    let dpi = h.state().documento().unwrap().dpi;
    let min_mod = recrear_lotes::qr_lote::modulo_min(dpi);
    let toca = |a: [f64; 4], b: [f64; 4], m: f64| a[0] < b[2] + m && b[0] < a[2] + m && a[1] < b[3] + m && b[1] < a[3] + m;
    let (iq, lq, cq) = ls.iter().enumerate().filter(|(k, _)| *k != iv).map(|(k, x)| (k, x.clone(), recrear_lotes::qr_lote::cuadro(x.caja, w as f64, hh as f64)))
        .filter(|(_, _, c)| recrear_lotes::qr_lote::version_max(c.lado, min_mod) >= 3)
        .filter(|(_, _, c)| !toca([c.x as f64, c.y as f64, (c.x + c.lado as i64) as f64, (c.y + c.lado as i64) as f64], lv.caja, m + 2.0))
        .min_by_key(|(_, _, c)| c.lado).expect("ninguna caja sirve para el QR");
    println!("QR en la caja «{}» ({},{}) de {} px", lq.texto, cq.x, cq.y, cq.lado);
    h.state_mut().cambiar_texto(&ctx, iv, plantilla.clone()); h.step(); esperar(&mut h, 1200);
    assert!(h.state().lineas_texto().iter().any(|x| x.texto == plantilla), "la caja no tiene la variable: {}", h.state().aviso());
    h.state_mut().cambiar_texto(&ctx, iq, "{{qr:enlace}}".into()); h.step(); esperar(&mut h, 1200);
    assert!(h.state().lineas_texto().iter().any(|x| x.texto == "{{qr:enlace}}"), "la caja no tiene el QR: {}", h.state().aviso());
    let mut vars = recrear_app::trabajo::variables(h.state().lineas_texto()); vars.sort();
    assert_eq!(vars, ["enlace", "fecha"], "variables de la plantilla");
    let csv = salida.join("datos-lote.csv");
    let enlaces = ["https://recrear.es/f/0001", "https://recrear.es/f/0002?c=Luis", "https://recrear.es/f/0003", "https://recrear.es/f/0004"];
    std::fs::write(&csv, format!("Fecha;Cliente;Enlace\n01/01/2027;Ana;{}\n02/02/2027;Luis;{}\n03/03/2027;Marta;{}\n04/04/2027 y una nota larguísima que de ninguna manera cabe en el sitio de la fecha de la factura;Pepe;{}\n",
        enlaces[0], enlaces[1], enlaces[2], enlaces[3])).unwrap();
    let t = recrear_app::trabajo::leer_datos(&csv).expect("leer el CSV");
    assert_eq!((t.cols.len(), t.filas.len()), (3, 4));
    h.state_mut().poner_lote(t);
    h.state_mut().formatos_lote(true, true, true, true);
    captura(&mut h, &salida, "t3b-lote");
    let dir_lote = salida.join("lote");
    let _ = std::fs::remove_dir_all(&dir_lote);
    let tr = std::time::Instant::now();
    h.state_mut().generar_lote(&ctx, dir_lote.clone()); h.step(); esperar(&mut h, 2400);
    println!("REVISIÓN en {:.1} s: {}", tr.elapsed().as_secs_f64(), h.state().aviso());
    let rev = h.state().revision_lote().expect("la revisión no encontró problemas").clone();
    for l in rev.lineas() { println!("  {l}"); }
    assert!(!rev.filas[3].no_cabe.is_empty(), "la fila 4 (fecha larguísima) no sale como que no cabe");
    assert!(rev.filas[3].no_cabe.iter().any(|p| p.contains("sobran")), "la fila 4 no dice cuántos px sobran");
    assert_eq!(rev.las_que_caben(), [0, 1, 2], "filas que caben");
    assert!(h.state().aviso().contains(&format!("{} de 4 filas con problemas", rev.con_problemas())), "aviso: {}", h.state().aviso());
    assert!(h.query_all_by_label("Generar las que caben (3)").next().is_some(), "el panel no ofrece «Generar las que caben (3)»");
    captura(&mut h, &salida, "t3c-revision");
    let inf = std::fs::read_to_string(dir_lote.join("informe-lote.txt")).expect("sin informe-lote.txt tras la revisión");
    assert!(inf.contains("fila 4:") && inf.contains("sobran"), "informe-lote.txt no lista la fila 4: {inf}");
    let tg = std::time::Instant::now();
    h.state_mut().generar_las_que_caben(&ctx); h.step(); esperar(&mut h, 2400);
    println!("LOTE en {:.1} s: {}", tg.elapsed().as_secs_f64(), h.state().aviso());
    let mut hechos: Vec<String> = std::fs::read_dir(&dir_lote).expect("la carpeta del lote").map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    hechos.sort();
    println!("LOTE: {hechos:?}");
    assert_eq!(hechos, ["01_01_2027.pdf", "01_01_2027.png", "01_01_2027.svg", "02_02_2027.pdf", "02_02_2027.png", "02_02_2027.svg", "03_03_2027.pdf", "03_03_2027.png", "03_03_2027.svg",
        "informe-lote.txt", "lote-completo.pdf"], "archivos del lote");
    let inf = std::fs::read_to_string(dir_lote.join("informe-lote.txt")).unwrap();
    assert!(inf.contains("fila 4:") && inf.contains("de 4 filas con problemas"), "informe-lote.txt: {inf}");
    let fuentes = std::path::PathBuf::from(std::env::var("RECREAR_FUENTES").expect("RECREAR_FUENTES"));
    let (_, rs) = h.state().sesion_texto().unwrap();
    let cat = &rs.cat;
    let leer_qr = |w: usize, h: usize, rgba: &[u8]| -> Vec<String> {
        let mut p = rqrr::PreparedImage::prepare_from_greyscale(w, h, |x, y| { let k = (y * w + x) * 4; ((rgba[k] as u32 * 3 + rgba[k + 1] as u32 * 6 + rgba[k + 2] as u32) / 10) as u8 });
        p.detect_grids().iter().filter_map(|g| g.decode().ok().map(|(_, t)| t)).collect()
    };
    let completo = recrear_texto::pdf::abrir(std::fs::read(dir_lote.join("lote-completo.pdf")).unwrap()).expect("lote-completo.pdf no se abre");
    assert_eq!(recrear_texto::pdf::n_paginas(&completo), 3, "lote-completo.pdf: una página por documento");
    let ppp = if dpi == 0 { 96.0 } else { dpi as f64 };
    let mut previo: Option<Vec<u8>> = None;
    for (k, f) in ["01_01_2027", "02_02_2027", "03_03_2027"].iter().enumerate() {
        let sv = std::fs::read_to_string(dir_lote.join(format!("{f}.svg"))).unwrap();
        let fecha_lote = f.replace('_', "/");
        assert!(sv.contains(&fecha_lote), "{f}.svg no lleva «{fecha_lote}» como texto");
        assert!(!sv.contains("{{fecha}}") && !sv.contains("{{qr:"), "{f}.svg aún lleva una variable");
        let (lw, lh, lp) = decodificar_png(&std::fs::read(dir_lote.join(format!("{f}.png"))).unwrap());
        assert_eq!((lw, lh), (w, hh));
        assert_eq!(leer_qr(lw, lh, &lp), [enlaces[k]], "{f}.png: el QR no se lee o no lleva su enlace");
        // fuera de la caja de la fecha y del cuadrado del QR, cada documento es la página de antes (con todo el texto vivo)
        let mut fuera_l = 0;
        let [qx0, qy0, qx1, qy1] = [cq.x as f64, cq.y as f64, (cq.x + cq.lado as i64) as f64, (cq.y + cq.lado as i64) as f64];
        for (kk, (a, b)) in lp.chunks_exact(4).zip(px2.chunks_exact(4)).enumerate() {
            if a[..3] == b[..3] { continue; }
            let (x, y) = ((kk % w) as f64, (kk / w) as f64);
            let en_fecha = !(x < x0 - m || x > x1 + m || y < y0 - m || y > y1 + m);
            let en_qr = !(x < qx0 - m || x > qx1 + m || y < qy0 - m || y > qy1 + m);
            if !en_fecha && !en_qr { fuera_l += 1; }
        }
        assert_eq!(fuera_l, 0, "{f}.png cambió píxeles fuera de la caja de la fecha y del QR");
        assert!(previo.as_ref() != Some(&lp), "{f}.png es igual que el anterior");
        // el PDF: una página del tamaño del documento a su resolución; vuelto a abrir con el lector de la app, como el PNG
        let pb = std::fs::read(dir_lote.join(format!("{f}.pdf"))).unwrap();
        let pd = recrear_texto::pdf::abrir(pb.clone()).expect("el PDF no se abre");
        assert_eq!(recrear_texto::pdf::n_paginas(&pd), 1);
        let (pw, ph) = pd.pages().get(0).unwrap().render_dimensions();
        assert!((pw as f64 - w as f64 * 72.0 / ppp).abs() < 0.05 && (ph as f64 - hh as f64 * 72.0 / ppp).abs() < 0.05, "{f}.pdf mide {pw} × {ph} pt");
        let tp = recrear_texto::pdf::texto(&pd, 0, 1.0, cat).expect("sin capa de texto");
        let todo: String = tp.tramos.iter().map(|t| t.text.clone()).collect::<Vec<_>>().join(" ");
        assert!(todo.contains(&fecha_lote), "{f}.pdf no lleva «{fecha_lote}» como texto seleccionable");
        let ab = recrear_app::formatos::abrir(&format!("{f}.pdf"), &pb, 0, &fuentes).unwrap().expect("la app no abre el PDF");
        let esc = ab.im.w as f64 / w as f64;
        let (mut lejos, mut n) = (0usize, 0usize);
        for y in 0..ab.im.h { for x in 0..ab.im.w {
            let (sx, sy) = (((x as f64 + 0.5) / esc) as usize, ((y as f64 + 0.5) / esc) as usize);
            if sx >= w || sy >= hh { continue; }
            let (a, b) = (&lp[(sy * w + sx) * 4..][..3], &ab.im.rgba[(y * ab.im.w + x) * 4..][..3]);
            n += 1; if (0..3).any(|c| (a[c] as i32 - b[c] as i32).abs() > 64) { lejos += 1; }
        } }
        let pct = 100.0 * lejos as f64 / n.max(1) as f64;
        println!("{f}.pdf: {:.0} × {:.0} pt, abierto a {} × {} px; {pct:.2} % de píxeles lejos del PNG", pw, ph, ab.im.w, ab.im.h);
        assert!(pct < 3.0, "{f}.pdf no se parece al PNG ({pct:.2} %)");
        assert_eq!(leer_qr(ab.im.w, ab.im.h, &ab.im.rgba), [enlaces[k]], "{f}.pdf: el QR no se lee");
        previo = Some(lp);
    }

    // «Comprobar este equipo» (menú «•••»): todas sus pruebas bien
    h.state_mut().comprobar_equipo(&ctx); h.step(); esperar(&mut h, 2400);
    let inf = h.state().informe_equipo().expect("sin informe de la comprobación").clone();
    println!("COMPROBACIÓN:\n{}", inf.texto());
    assert!(inf.ok(), "la comprobación del equipo tiene fallos");
    captura(&mut h, &salida, "t4-comprobacion");
}

/// Un clic (o doble clic) en un punto de la ventana: el puntero llega en un fotograma y los botones van en el siguiente.
fn clic(h: &mut Harness<'_, App>, p: egui::Pos2, veces: usize) {
    h.input_mut().events.push(egui::Event::PointerMoved(p)); h.step();
    for _ in 0..veces {
        for pressed in [true, false] { h.input_mut().events.push(egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }); }
    }
    h.step(); h.run_steps(2);
}
fn tecla(h: &mut Harness<'_, App>, key: egui::Key) {
    h.input_mut().events.push(egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
    h.step();
    h.input_mut().events.push(egui::Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers: egui::Modifiers::NONE });
    h.step(); h.run_steps(2);
}

/// El Estudio sin pasar por «Editar texto», como lo usó Xavi con un cartel «DOOMSDAY»: al abrirlo lee el texto solo, sin
/// bloquear la ventana; al acabar, un clic en la «M» elige el texto entero (no la letra), un clic en el número elige su
/// línea entera (número y nombre) y un doble clic deja escribir con el cursor donde se pinchó. Después, «Afinar
/// contornos» en la factura enseña por dónde va y «Detener» lo para quedándose con lo afinado (sigue idéntica al Original).
/// RECREAR_PRUEBA_ESTUDIO_IMG: prueba/fase4/estudio_texto.png (sin ella no se prueba).
#[test]
fn estudio_elige_el_texto_entero_y_afinar_se_puede_detener() {
    let Ok(img) = std::env::var("RECREAR_PRUEBA_ESTUDIO_IMG") else { println!("sin RECREAR_PRUEBA_ESTUDIO_IMG: no se prueba el Estudio con texto"); return };
    let salida = std::path::PathBuf::from(std::env::var("RECREAR_PRUEBA_SALIDA").expect("RECREAR_PRUEBA_SALIDA"));
    std::fs::create_dir_all(&salida).unwrap();
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 860.0)).with_max_steps(100_000).build_eframe(|_cc| App::default());
    h.ctx.set_theme(egui::ThemePreference::Light);
    h.run_steps(3);
    h.input_mut().dropped_files.push(std::sync::Arc::new(Archivo(img.into())));
    h.step(); esperar(&mut h, 600);
    h.get_by_label("Recrear").click(); h.step(); esperar(&mut h, 3600);
    assert_eq!(h.state().distintos(), 0, "la recreación no es idéntica al Original");
    h.get_by_label("Estudio").click(); h.step(); h.run_steps(3);
    assert!(h.state().en_estudio(), "no abrió el Estudio");
    // la «M» de DOOMSDAY, en la imagen: x de 345 a 460 e y de 93 a 241; el número de la línea de abajo, en x 160 e y 328
    let (m, numero) = ((402.0, 170.0), (200.0, 328.0));
    if h.state().leyendo_estudio() {
        let p = h.state().vista_estudio().a_pantalla(m.0, m.1); clic(&mut h, p, 1);
        println!("ESTUDIO mientras lee el texto, un clic en la M elige {:?}", h.state().estudio().unwrap().sel);
        tecla(&mut h, egui::Key::Escape);
    }
    let t0 = std::time::Instant::now();
    while h.state().leyendo_estudio() { h.step(); assert!(t0.elapsed().as_secs() < 900, "no terminó de leer el texto en 900 s"); std::thread::sleep(std::time::Duration::from_millis(50)); }
    h.run_steps(3);
    println!("ESTUDIO texto leído en {:.1} s · {}", t0.elapsed().as_secs_f64(), h.state().vista_estudio().nota);
    for c in &h.state().estudio().unwrap().sc.cajas { if !c.del { println!("  [{} {}] {:?}", c.font, c.wt, c.plain()); } }
    // un clic en la M: el texto entero
    let p = h.state().vista_estudio().a_pantalla(m.0, m.1); clic(&mut h, p, 1);
    let i = {
        let est = h.state().estudio().unwrap();
        assert_eq!(est.sel.len(), 1, "un clic eligió {:?}", est.sel);
        let recrear_estudio::Ref::C(i) = est.sel[0] else { panic!("un clic en la M eligió una pieza suelta ({:?}), no el texto", est.sel) };
        assert_eq!(est.sc.cajas[i].plain().trim(), "DOOMSDAY", "el texto elegido no es la palabra entera");
        let c = est.caja_sel().unwrap();
        assert!(c[2] >= 0.9 * 693.0, "la caja elegida no cubre la palabra: {c:?}");
        i
    };
    captura(&mut h, &salida, "estudio_texto_elegido");
    // un clic en el número: su línea entera, número y nombre
    let p = h.state().vista_estudio().a_pantalla(numero.0, numero.1); clic(&mut h, p, 1);
    {
        let est = h.state().estudio().unwrap();
        let recrear_estudio::Ref::C(j) = est.sel[0] else { panic!("un clic en el número eligió una pieza suelta ({:?})", est.sel) };
        let t = est.sc.cajas[j].plain();
        assert!(t.contains("123.456") && t.contains("pez"), "la línea elegida no es la del número y el nombre: {t:?}");
        // el punto medio no se queda en guion (se mide por su tinta, tan alta como ancha)
        assert!(t.contains("456 · Mar"), "el punto medio de la línea se leyó mal: {t:?}");
    }
    // doble clic en la M: escribir en el texto, con el cursor donde se pinchó (entre «DOO» y «MSDAY» o justo después de la M)
    let p = h.state().vista_estudio().a_pantalla(m.0, m.1); clic(&mut h, p, 2);
    {
        let est = h.state().estudio().unwrap();
        let tx = est.tx.as_ref().expect("el doble clic no dejó escribir");
        assert_eq!(tx.i, i);
        assert!((3..=4).contains(&tx.cursor), "el cursor no quedó en la M sino en la letra {}", tx.cursor);
    }
    h.input_mut().events.push(egui::Event::Text("X".into())); h.step(); h.run_steps(3);
    let t = h.state().estudio().unwrap().sc.cajas[i].plain();
    assert!(t == "DOOXMSDAY" || t == "DOOMXSDAY", "lo escrito no entró en el texto entero: {t:?}");
    tecla(&mut h, egui::Key::Escape);
    h.run_steps(5);
    assert!(h.state().estudio().unwrap().tx.is_none());
    assert!(h.state().estudio().unwrap().hay_cambios());
    captura(&mut h, &salida, "estudio_texto_escrito");
    h.get_by_label("Cancelar").click(); h.step(); h.run_steps(3);
    assert!(!h.state().en_estudio());

    // «Afinar contornos» en la factura: por dónde va y «Detener»
    let Ok(factura) = std::env::var("RECREAR_PRUEBA_TEXTO_IMG") else { return };
    h.input_mut().dropped_files.push(std::sync::Arc::new(Archivo(factura.into())));
    h.step(); esperar(&mut h, 600);
    h.state_mut().modo = recrear_app::trabajo::Modo::Afinada;
    h.get_by_label("Recrear").click(); h.step();
    let t0 = std::time::Instant::now();
    loop {
        h.step();
        match h.state().afinando() {
            Some(p) if p.ronda >= 1 && p.hechas >= 1 => break,
            None if !h.state().ocupado() => { println!("AFINAR terminó antes de poder pararlo ({} s)", t0.elapsed().as_secs()); return; }
            _ => {}
        }
        assert!(t0.elapsed().as_secs() < 1200, "el afinado no empezó en 1200 s");
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    std::thread::sleep(std::time::Duration::from_millis(1500)); h.run_steps(3);
    let p = h.state().afinando().unwrap();
    println!("AFINAR ronda {} · {}/{} tandas · malos {} → {} · {:?} ms que faltan", p.ronda, p.hechas, p.tandas, p.malos0, p.malos_ahora(), p.falta_ronda_ms());
    captura(&mut h, &salida, "afinar_progreso");
    h.get_by_label("Detener y quedarme con lo afinado").click(); h.step();
    esperar(&mut h, 600);
    println!("AFINAR detenido: {}", h.state().aviso());
    assert!(h.state().aviso().contains("Afinado detenido"), "no avisó de que se detuvo: {}", h.state().aviso());
    assert_eq!(h.state().distintos(), 0, "tras detener el afinado, la recreación no es idéntica al Original");
    captura(&mut h, &salida, "afinar_detenido");
}

/// Como lo hizo Xavi en un plano: en el Estudio, doble clic en una coordenada pequeña («00-9», 17 px), borrarla y
/// escribir «11-6». Lo de detrás de las letras viejas tiene que quedar del color del papel (no negro) y el texto nuevo,
/// con la tinta del original. RECREAR_PRUEBA_COORD_IMG: la imagen (sin ella no se prueba).
#[test]
fn estudio_cambia_una_coordenada_pequena() {
    let Ok(img) = std::env::var("RECREAR_PRUEBA_COORD_IMG") else { println!("sin RECREAR_PRUEBA_COORD_IMG: no se prueba"); return };
    let salida = std::path::PathBuf::from(std::env::var("RECREAR_PRUEBA_SALIDA").expect("RECREAR_PRUEBA_SALIDA"));
    std::fs::create_dir_all(&salida).unwrap();
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 860.0)).with_max_steps(100_000).build_eframe(|_cc| App::default());
    h.ctx.set_theme(egui::ThemePreference::Light);
    h.run_steps(3);
    h.input_mut().dropped_files.push(std::sync::Arc::new(Archivo(img.into())));
    h.step(); esperar(&mut h, 600);
    let original = h.state().documento().unwrap().im.rgba.clone(); let w = h.state().documento().unwrap().im.w;
    h.get_by_label("Recrear").click(); h.step(); esperar(&mut h, 3600);
    h.get_by_label("Estudio").click(); h.step(); h.run_steps(3);
    let t0 = std::time::Instant::now();
    while h.state().leyendo_estudio() { h.step(); assert!(t0.elapsed().as_secs() < 900); std::thread::sleep(std::time::Duration::from_millis(50)); }
    h.run_steps(3);
    let (i, bb) = { let est = h.state().estudio().unwrap();
        for c in &est.sc.cajas { if !c.del { println!("  [{} {} {} {:.1}px] {:?}", c.font, c.wt, c.fill, c.size, c.plain()); } }
        let i = est.sc.cajas.iter().position(|c| !c.del && c.plain().trim() == "00-9").expect("no leyó «00-9»"); (i, est.sc.cajas[i].bb) };
    // acercar a la coordenada y doble clic en ella
    let c = (bb[0] + bb[2] / 2.0, bb[1] + bb[3] / 2.0);
    let p = h.state().vista_estudio().a_pantalla(c.0, c.1); clic(&mut h, p, 2);
    assert!(h.state().estudio().unwrap().tx.is_some(), "el doble clic no dejó escribir");
    tecla(&mut h, egui::Key::End);
    for _ in 0..6 { tecla(&mut h, egui::Key::Backspace); }
    h.input_mut().events.push(egui::Event::Text("11-6".into())); h.step();
    // lo de detrás se reconstruye al parar de escribir
    std::thread::sleep(std::time::Duration::from_millis(800)); h.run_steps(5);
    tecla(&mut h, egui::Key::Escape); h.run_steps(5);
    let est = h.state().estudio().unwrap();
    let e = &est.sc.cajas[i];
    println!("COORDENADA «{}» → «{}» [{} {} {} {:.1}px]", "00-9", e.plain(), e.font, e.wt, e.fill, e.size);
    // en la zona de la línea (con margen): cuántos píxeles muy oscuros hay antes y después
    let (x0, y0, x1, y1) = ((bb[0] - 4.0).max(0.0) as usize, (bb[1] - 4.0).max(0.0) as usize, ((bb[0] + bb[2] + 4.0) as usize).min(w), ((bb[1] + bb[3] + 4.0) as usize).min(est.lienzo.h));
    let oscuros = |px: &[u8]| (y0..y1).flat_map(|y| (x0..x1).map(move |x| (y * w + x) * 4)).filter(|&k| px[k].max(px[k + 1]).max(px[k + 2]) < 60).count();
    let negros = |px: &[u8]| (y0..y1).flat_map(|y| (x0..x1).map(move |x| (y * w + x) * 4)).filter(|&k| px[k].max(px[k + 1]).max(px[k + 2]) < 3).count();
    let (o0, o1, n1) = (oscuros(&original), oscuros(&est.lienzo.px), negros(&est.lienzo.px));
    println!("COORDENADA zona {:?}: oscuros en el original {o0}, después {o1}; negro puro después {n1}", (x0, y0, x1, y1));
    if std::env::var_os("RECREAR_DEPURA_PRUEBA").is_some() {
        for (k, p) in est.sc.piezas.iter().enumerate() {
            let b = p.bb; if p.del || b[0] > x1 as f64 || b[0] + b[2] < x0 as f64 || b[1] > y1 as f64 || b[1] + b[3] < y0 as f64 { continue; }
            println!("  pieza {k} {} by {} fill {} capa {} z {:.0} runs {} fondo {:?} cover {:?} doc_of {:?} exacta {} bb {:?}", p.id, p.by, p.fill, p.layer, p.z, p.runs.as_ref().map_or(0, |r| r.len() / 3), p.fondo, p.doc_cover, p.doc_of, p.exacta, b.map(|v| v.round()));
        }
    }
    // un recorte ampliado de la zona, antes y después
    let (cw, ch) = (x1 - x0, y1 - y0); let k = 8;
    let mut img = vec![255u8; (2 * cw * k + 8) * ch * k * 4];
    for (n, px) in [&original, &est.lienzo.px].iter().enumerate() { for y in 0..ch * k { for x in 0..cw * k {
        let s = ((y0 + y / k) * w + x0 + x / k) * 4; let d = (y * (2 * cw * k + 8) + n * (cw * k + 8) + x) * 4; img[d..d + 4].copy_from_slice(&px[s..s + 4]); img[d + 3] = 255; } } }
    let f = std::io::BufWriter::new(std::fs::File::create(salida.join("coordenada.png")).unwrap());
    let mut enc = png::Encoder::new(f, (2 * cw * k + 8) as u32, (ch * k) as u32); enc.set_color(png::ColorType::Rgba); enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&img).unwrap();
    // el texto nuevo puede ser negro: lo que no puede es que la zona quede mucho más oscura que el original (una mancha)
    assert!((o1 as f64) < 1.6 * o0 as f64 + 10.0, "lo de detrás de la coordenada quedó oscuro: {o1} píxeles oscuros (el original tenía {o0}), {n1} negro puro");
}

/// Las redes del texto, dentro del programa (con su tract): el detector encuentra las líneas de la factura y el segundo
/// lector lee alguna bien (con la tract que admitían wgpu y egui, la red de relleno devolvía ceros sin que nada fallara).
/// RECREAR_PRUEBA_TEXTO_IMG y RECREAR_MODELOS.
#[test]
fn redes_del_texto_funcionan_en_el_programa() {
    let Ok(img) = std::env::var("RECREAR_PRUEBA_TEXTO_IMG") else { println!("sin RECREAR_PRUEBA_TEXTO_IMG: no se prueba"); return };
    let im = recrear_nucleo::entrada::abrir_archivo(std::path::Path::new(&img)).unwrap();
    let Some(det) = recrear_texto::detector_nn::global() else { println!("sin detector: no se prueba"); return };
    let cajas = det.detectar(&im.rgba, im.w, im.h);
    println!("REDES detector: {} cajas", cajas.len());
    let Some(lec) = recrear_texto::lector_nn::global() else { println!("sin lector"); return };
    let mut leidas = vec![];
    for c in cajas.iter().take(12) { if let Some((t, p)) = lec.leer_caja(&im.rgba, im.w, im.h, c.caja) { leidas.push((t, p)); } }
    println!("REDES lector: {:?}", leidas.iter().take(8).collect::<Vec<_>>());
    let con_letras = leidas.iter().filter(|(t, p)| *p > 0.8 && t.chars().filter(|c| c.is_alphanumeric()).count() >= 4).count();
    println!("REDES relleno: {}", if recrear_texto::relleno_nn::global().is_some() { "pasa su autoprueba" } else { "apagado (no pasa su autoprueba o no está)" });
    assert!(cajas.len() >= 10, "el detector apenas encuentra líneas en la factura ({})", cajas.len());
    assert!(con_letras >= 5, "el segundo lector no lee bien ({con_letras} lecturas seguras)");
    // con tract 0.22 (admite el half de wgpu) la red de relleno tiene que pasar su autoprueba dentro del programa: si
    // vuelve a devolver ceros, lo de detrás de un texto editado sale negro en fondos con textura
    if recrear_texto::lector_nn::carpeta().join("migan.onnx").exists() {
        assert!(recrear_texto::relleno_nn::global().is_some(), "la red de relleno (MI-GAN) no pasa su autoprueba dentro del programa");
    }
}
