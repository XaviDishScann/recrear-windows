//! Prueba real del texto editable en la ventana, como la usaría Xavi: se suelta un documento, se pulsa «Recrear» y
//! luego «Editar texto»; se cambia «2025» por «2026» en una fecha y se exporta el SVG con el texto editable.
//! Se comprueba: sin cambios la capa de texto se ve idéntica al Original; tras el cambio solo cambian los píxeles de esa
//! caja; el SVG lleva el texto nuevo como <text> en la fuente de la caja; el PNG exportado es lo que enseña la app.
//! RECREAR_PRUEBA_TEXTO_IMG: el documento; RECREAR_PRUEBA_SALIDA: capturas y archivos; RECREAR_FUENTES y
//! RECREAR_TESSDATA: las fuentes libres y los idiomas del lector (en la app instalada van junto al .exe).
//! Al final, Lotes: la fecha pasa a ser {{fecha}} y un CSV de 3 filas da 3 documentos (PNG y SVG con texto editable).
use egui_kittest::{Harness, kittest::Queryable};
use recrear_app::app::{App, Formato};

#[derive(Debug)]
struct Archivo(std::path::PathBuf);
impl egui::DroppedFile for Archivo {
    fn path(&self) -> &std::path::Path { &self.0 }
    fn bytes(&self) -> Result<Vec<u8>, String> { std::fs::read(&self.0).map_err(|e| e.to_string()) }
}

fn muestra(variable: &str, nombre: &str) -> std::path::PathBuf {
    std::env::var_os(variable).map(std::path::PathBuf::from).unwrap_or_else(||
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../prueba/fase4").join(nombre))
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

fn captura(h: &mut Harness<'_, App>, dir: &std::path::Path, nombre: &str) {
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
    // Comprobar los grupos de cada caja en el XML ya decodificado. El texto anterior no
    // se puede buscar con starts_with(">...") porque <text> contiene atributos.
    let xml = resvg::usvg::roxmltree::Document::parse(&svg).expect("SVG bien formado");
    let n_text = xml.descendants().filter(|n| n.has_tag_name("text")).count();
    let norm = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
    for x in h.state().lineas_texto() {
        let mut grupos = xml.descendants().filter(|n| n.attribute("data-caja") == Some(x.uid.as_str()));
        let g = grupos.next().unwrap_or_else(|| panic!("falta la caja «{}»", x.texto));
        assert!(grupos.next().is_none(), "caja duplicada {}", x.uid);
        let trozos: Vec<_> = g.descendants().filter(|n| n.has_tag_name("text")).collect();
        assert!(!trozos.is_empty(), "falta <text> en la caja {}", x.uid);
        let texto = trozos.iter().map(|n| n.text().unwrap_or_default()).collect::<Vec<_>>().join(" ");
        assert_eq!(norm(&texto), norm(&x.texto), "el SVG difiere de la caja {}", x.uid);
        if x.uid == l.uid {
            assert_eq!(norm(&texto), norm(&nuevo));
            assert!(trozos.iter().all(|n| n.attribute("font-family").unwrap_or_default().trim_matches('\'') == l.fuente));
        }
    }
    assert!(h.state().lineas_texto().iter().any(|x| x.uid == l.uid && x.texto == nuevo));
    println!("SVG {} bytes, {} <text> de {} cajas", svg.len(), n_text, h.state().lineas_texto().len());
    assert!(n_text >= h.state().lineas_texto().len());
    // El SVG totalmente editable se genera en una copia. Exportarlo no puede
    // cambiar ni un byte de la edición local, del siguiente PNG o de la plantilla.
    assert!(h.state().pintado_actual().unwrap() == px1);
    let (ses, rs) = h.state().sesion_texto().unwrap();
    assert!(!ses.todo_editable);
    let mut completa = ses.clone();
    completa.todo_a_texto();
    let px2 = completa.pintar(rs).2;
    let dif2 = px2.chunks_exact(4).zip(original.chunks_exact(4)).filter(|(a, b)| a[..3] != b[..3]).count();
    let fuera2 = px2.chunks_exact(4).zip(original.chunks_exact(4)).filter(|(a, b)| (0..3).any(|k| (a[k] as i32 - b[k] as i32).abs() > 32)).count();
    println!("TODO EDITABLE: {dif2} píxeles distintos del Original ({:.3} %), {fuera2} con más de 32 niveles", 100.0 * dif2 as f64 / (w * hh) as f64);
    let (rw, rh, rp) = completa.dibujar_svg(&svg, rs).expect("resvg no dibujó el SVG");
    assert_eq!((rw, rh), (w, hh));
    let cerca = rp.chunks_exact(4).zip(px2.chunks_exact(4)).filter(|(a, b)| (0..3).all(|k| (a[k] as i32 - b[k] as i32).abs() <= 16)).count();
    let pct = 100.0 * cerca as f64 / (w * hh) as f64;
    println!("RESVG frente a la app: {pct:.3} % de píxeles a ±16 niveles");
    assert!(pct >= 99.0, "el SVG dibujado por resvg no se parece a lo que enseña la app ({pct:.3} %)");
    let (pw, ph, png) = decodificar_png(&std::fs::read(&pp).unwrap());
    assert_eq!((pw, ph), (w, hh));
    assert!(png == px1, "exportar SVG cambió píxeles del PNG posterior");
    println!("EXPORTADO {} {}", ps.display(), pp.display());

    // LOTES: la caja de la fecha pasa a ser la variable {{fecha}}; con 3 filas de datos salen 3 documentos, cada uno con su
    // fecha en la misma fuente y nada cambiado fuera de esa caja, con el nombre del patrón
    let ls = h.state().lineas_texto().to_vec();
    let (iv, lv) = ls.iter().enumerate().find(|(_, x)| x.texto == nuevo).map(|(i, x)| (i, x.clone())).expect("la caja cambiada");
    let plantilla = lv.texto.replace("15/07/2026", "{{fecha}}");
    assert!(plantilla.contains("{{fecha}}"), "la caja no tiene la fecha esperada: «{}»", lv.texto);
    h.state_mut().cambiar_texto(&ctx, iv, plantilla.clone()); h.step(); esperar(&mut h, 1200);
    assert!(h.state().lineas_texto().iter().any(|x| x.texto == plantilla), "la caja no tiene la variable: {}", h.state().aviso());
    let csv = salida.join("datos-lote.csv");
    std::fs::write(&csv, "Fecha;Cliente\n01/01/2027;Ana\n02/02/2027;Luis\n03/03/2027;Marta\n").unwrap();
    let t = recrear_app::trabajo::leer_datos(&csv).expect("leer el CSV");
    assert_eq!((t.cols.len(), t.filas.len()), (2, 3));
    h.state_mut().poner_lote(t);
    let dir_lote = salida.join("lote");
    let _ = std::fs::remove_dir_all(&dir_lote);
    h.state_mut().generar_lote(&ctx, dir_lote.clone()); h.step(); esperar(&mut h, 2400);
    println!("LOTE: {}", h.state().aviso());
    let mut hechos: Vec<String> = std::fs::read_dir(&dir_lote).expect("la carpeta del lote").map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    hechos.sort();
    println!("LOTE: {hechos:?}");
    assert_eq!(hechos, ["01_01_2027.png", "01_01_2027.svg", "02_02_2027.png", "02_02_2027.svg", "03_03_2027.png", "03_03_2027.svg"], "archivos del lote");
    let mut previo: Option<Vec<u8>> = None;
    for f in ["01_01_2027", "02_02_2027", "03_03_2027"] {
        let sv = std::fs::read_to_string(dir_lote.join(format!("{f}.svg"))).unwrap();
        let fecha_lote = f.replace('_', "/");
        assert!(sv.contains(&fecha_lote), "{f}.svg no lleva «{fecha_lote}» como texto");
        assert!(!sv.contains("{{fecha}}"), "{f}.svg aún lleva la variable");
        let (lw, lh, lp) = decodificar_png(&std::fs::read(dir_lote.join(format!("{f}.png"))).unwrap());
        assert_eq!((lw, lh), (w, hh));
        // Fuera de la caja debe seguir la imagen original, incluso tras exportar el SVG de todas las cajas.
        let mut fuera_l = 0;
        for (k, (a, b)) in lp.chunks_exact(4).zip(original.chunks_exact(4)).enumerate() {
            if a[..3] == b[..3] { continue; }
            let (x, y) = ((k % w) as f64, (k / w) as f64);
            if x < x0 - m || x > x1 + m || y < y0 - m || y > y1 + m { fuera_l += 1; }
        }
        assert_eq!(fuera_l, 0, "{f}.png cambió píxeles fuera de la caja de la fecha");
        assert!(previo.as_ref() != Some(&lp), "{f}.png es igual que el anterior");
        previo = Some(lp);
    }

    // «Comprobar este equipo» (menú «•••»): todas sus pruebas bien
    h.state_mut().comprobar_equipo(&ctx); h.step(); esperar(&mut h, 2400);
    let inf = h.state().informe_equipo().expect("sin informe de la comprobación").clone();
    println!("COMPROBACIÓN:\n{}", inf.texto());
    assert!(inf.ok(), "la comprobación del equipo tiene fallos");
    for nombre in ["Segundo lector", "Detector de texto", "Relleno de fondo", "Texto editable"] {
        assert!(inf.lineas.iter().any(|l| l.que == nombre && l.estado == recrear_app::comprobar::Estado::Bien),
            "no se comprobó {nombre}");
    }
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
/// RECREAR_PRUEBA_ESTUDIO_IMG: prueba/fase4/estudio_texto.png.
#[test]
fn estudio_elige_el_texto_entero_y_afinar_se_puede_detener() {
    let img = muestra("RECREAR_PRUEBA_ESTUDIO_IMG", "estudio_texto.png");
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
    let factura = muestra("RECREAR_PRUEBA_TEXTO_IMG", "factura_0_003.png");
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
    let r = h.state().recreacion().unwrap();
    let mut sc = r.exacta.as_deref().unwrap().clone();
    sc.exacta.clear();
    let formas = recrear_nucleo::precision::pintar(&sc, false);
    let nota = recrear_nucleo::pintor::nota(&formas, &h.state().documento().unwrap().im.rgba, 0.0, true);
    assert_eq!(r.nota_formas, nota, "la nota debe medir las formas finales");
    captura(&mut h, &salida, "afinar_detenido");
}

/// Como lo hizo Xavi en un plano: en el Estudio, doble clic en una coordenada pequeña («00-9», 17 px), borrarla y
/// escribir «11-6». Lo de detrás de las letras viejas tiene que quedar del color del papel (no negro) y el texto nuevo,
/// con la tinta del original. RECREAR_PRUEBA_COORD_IMG: la imagen.
#[test]
fn estudio_cambia_una_coordenada_pequena() {
    let img = muestra("RECREAR_PRUEBA_COORD_IMG", "plano_borde.jpg");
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
    assert!(!e.del && e.plain() == "11-6", "la coordenada editada no se conservó");
    assert_eq!(original.len(), est.lienzo.px.len());
    // en la zona de la línea (con margen): cuántos píxeles muy oscuros hay antes y después
    let (x0, y0, x1, y1) = ((bb[0] - 4.0).max(0.0) as usize, (bb[1] - 4.0).max(0.0) as usize, ((bb[0] + bb[2] + 4.0) as usize).min(w), ((bb[1] + bb[3] + 4.0) as usize).min(est.lienzo.h));
    let oscuros = |px: &[u8]| (y0..y1).flat_map(|y| (x0..x1).map(move |x| (y * w + x) * 4)).filter(|&k| px[k].max(px[k + 1]).max(px[k + 2]) < 60).count();
    let negros = |px: &[u8]| (y0..y1).flat_map(|y| (x0..x1).map(move |x| (y * w + x) * 4)).filter(|&k| px[k].max(px[k + 1]).max(px[k + 2]) < 3).count();
    let (o0, o1, n1) = (oscuros(&original), oscuros(&est.lienzo.px), negros(&est.lienzo.px));
    let tinta_nueva = (y0..y1).flat_map(|y| (x0..x1).map(move |x| (y * w + x) * 4))
        .filter(|&k| original[k] > 140 && est.lienzo.px[k] < 100).count();
    assert!(tinta_nueva > 0, "no se pintó tinta nueva al sustituir la coordenada");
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
    let img = muestra("RECREAR_PRUEBA_TEXTO_IMG", "factura_0_003.png");
    let im = recrear_nucleo::entrada::abrir_archivo(std::path::Path::new(&img)).unwrap();
    let det = recrear_texto::detector_nn::global().expect("no se pudo cargar el detector PP-OCRv5");
    let cajas = det.detectar(&im.rgba, im.w, im.h);
    println!("REDES detector: {} cajas", cajas.len());
    let lec = recrear_texto::lector_nn::global().expect("no se pudo cargar el lector PP-OCRv5");
    let mut leidas = vec![];
    for c in cajas.iter().take(12) { if let Some((t, p)) = lec.leer_caja(&im.rgba, im.w, im.h, c.caja) { leidas.push((t, p)); } }
    println!("REDES lector: {:?}", leidas.iter().take(8).collect::<Vec<_>>());
    let con_letras = leidas.iter().filter(|(t, p)| *p > 0.8 && t.chars().filter(|c| c.is_alphanumeric()).count() >= 4).count();
    for esperado in ["FACTURA", "2025-0981", "15/07/2025"] {
        assert!(leidas.iter().any(|(t, _)| t.trim() == esperado), "no se leyó «{esperado}» en la factura");
    }
    recrear_texto::relleno_nn::global().expect("MI-GAN ausente, desactivado o con autoprueba fallida");
    println!("REDES relleno: MI-GAN activo tras la prueba de color");
    assert!(cajas.len() >= 10, "el detector apenas encuentra líneas en la factura ({})", cajas.len());
    assert!(con_letras >= 5, "el segundo lector no lee bien ({con_letras} lecturas seguras)");
}

#[test]
fn pdf_digital_respeta_pagina_medidas_y_edicion() {
    use recrear_app::trabajo::{self, Modo, Motor};
    let rs = trabajo::recursos_texto().expect("recursos de la aplicación");
    let bytes = include_bytes!("../../../prueba/formatos/documento.pdf");
    for (pagina, titulo) in ["Factura 2025", "Pagina 2"].iter().enumerate() {
        let d = trabajo::abrir_bytes("documento.pdf", bytes, pagina).unwrap();
        assert_eq!((d.pagina, d.paginas), (pagina, 2));
        assert_eq!(d.fuentes_pdf, ["Helvetica"]);
        let tp = d.texto_pdf.as_ref().expect("faltan los tramos de la página");
        assert_eq!(tp.tramos.len(), 2);
        assert_eq!(tp.tramos[0].text, *titulo);
        for (tramo, pt) in tp.tramos.iter().zip([28.0, 14.0]) {
            assert!((tramo.size - pt * 200.0 / 72.0).abs() < 0.001);
        }
        let rec = trabajo::recrear(&d, Motor::Fiel, Modo::Exacta).unwrap();
        let mut ses = trabajo::leer_texto(&d, &rec, &rs).unwrap();
        assert!(ses.pdf_directo, "se usó OCR para la página {}", pagina + 1);
        let filas = ses.lineas(&rs);
        assert_eq!(filas.len(), 2);
        assert!(filas.iter().any(|l| l.texto == *titulo));
        let fecha = filas.iter().find(|l| l.texto.contains("15/07/2025")).unwrap();
        let texto = fecha.texto.split_whitespace().collect::<Vec<_>>().join(" ");
        assert_eq!(texto, "Fecha: 15/07/2025 Importe: 1.234,56 EUR");
        let inicial = ses.pintar(&rs).2;
        assert!(inicial == d.im.rgba, "la capa digital alteró el original");
        ses.cambiar(&fecha.uid, &fecha.texto.replace("2025", "2026"), &rs).unwrap();
        let px = ses.pintar(&rs).2;
        assert!(px != inicial);
        let svg = ses.svg(&rs);
        let xml = resvg::usvg::roxmltree::Document::parse(&svg).unwrap();
        assert!(xml.descendants().any(|n| n.has_tag_name("text") && n.text().is_some_and(|t| t.contains("15/07/2026"))));
        assert!(!svg.contains("15/07/2025"));
        println!("PDF página {} · título y fecha correctos · lectura directa en {} ms", pagina + 1, ses.ms_leer);
    }
}
