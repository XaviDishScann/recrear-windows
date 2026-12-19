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
        // fuera de la caja de la fecha, cada documento es la página de antes (con todo el texto vivo)
        let mut fuera_l = 0;
        for (k, (a, b)) in lp.chunks_exact(4).zip(px2.chunks_exact(4)).enumerate() {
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
    captura(&mut h, &salida, "t4-comprobacion");
}
