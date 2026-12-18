//! Prueba real de la ventana minimalista, como la usaría Xavi: se suelta una imagen del corpus sobre la ventana,
//! se pulsa «Recrear», se arrastra la barra de comparar, se abre el menú «•••», se ven las diferencias y se exporta.
//! Se comprueba lo que enseña la app y lo que guarda (el PNG exportado tiene que ser el Original, píxel a píxel).
//! RECREAR_PRUEBA_IMG: la imagen; RECREAR_PRUEBA_SALIDA: la carpeta para capturas y archivos; RECREAR_PRUEBA_TEMA: claro|oscuro.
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
fn soltar_recrear_comparar_exportar() {
    let img = std::path::PathBuf::from(std::env::var("RECREAR_PRUEBA_IMG").expect("RECREAR_PRUEBA_IMG"));
    let salida = std::path::PathBuf::from(std::env::var("RECREAR_PRUEBA_SALIDA").expect("RECREAR_PRUEBA_SALIDA"));
    let oscuro = std::env::var("RECREAR_PRUEBA_TEMA").map(|t| t == "oscuro").unwrap_or(false);
    std::fs::create_dir_all(&salida).unwrap();
    let mut h = Harness::builder().with_size(egui::vec2(1280.0, 820.0)).with_max_steps(100_000).build_eframe(|_cc| App::default());
    h.ctx.set_theme(if oscuro { egui::ThemePreference::Dark } else { egui::ThemePreference::Light });
    h.run_steps(3);
    // 1. ventana vacía: una sola zona para soltar, que también se puede pulsar
    h.get_by_label("Elegir imagen");
    assert!(h.query_by_label("Recrear").is_none(), "sin imagen no debe haber botón Recrear");
    captura(&mut h, &salida, "1-vacia");
    // arrastrar un archivo por encima: la zona se marca
    h.input_mut().hovered_files.push(egui::HoveredFile { path: Some(img.clone()), mime: String::new() });
    h.run_steps(2); captura(&mut h, &salida, "2-arrastrando");
    // 2. soltarlo
    h.input_mut().hovered_files.clear();
    h.input_mut().dropped_files.push(std::sync::Arc::new(Archivo(img.clone())));
    h.step(); esperar(&mut h, 600);
    let d = h.state().documento().expect(&format!("no abrió: {}", h.state().aviso()));
    let (w, hh, original) = (d.im.w, d.im.h, d.im.rgba.clone());
    println!("ABIERTA {} {}×{}", d.nombre, w, hh);
    captura(&mut h, &salida, "3-imagen");
    assert!(h.query_by_label("Exportar").is_none(), "sin recreación no debe haber Exportar");
    // 3. «Recrear»
    h.get_by_label("Recrear").click(); h.step(); esperar(&mut h, 7200);
    let r = h.state().recreacion().expect(&format!("no recreó: {}", h.state().aviso()));
    println!("RECREADA motor={:?} formas={} % corregidos={} ms={} quedan={} quedan_svg={} {}", r.motor, r.nota_formas, r.corregidos, r.ms, r.quedan, r.quedan_svg, h.state().aviso());
    assert_eq!(r.quedan, 0, "la recreación pintada no es idéntica al Original");
    assert_eq!(r.quedan_svg, 0, "el SVG no es idéntico al Original");
    assert_eq!(h.state().distintos(), 0);
    assert!(h.query_by_label_contains("Idéntica al original").is_some(), "no dice que es idéntica");
    h.get_by_label("Exportar");
    assert!((h.state().corte() - 0.5).abs() < 1e-6);
    captura(&mut h, &salida, "4-comparar");
    // 4. arrastrar la barra de comparar hasta un cuarto de la imagen
    let zona = h.state().rect_imagen();
    assert!(zona.is_positive(), "la imagen no se pintó");
    let _ = h.get_by_label("Comparar");
    let (x0, y) = (zona.center().x, zona.center().y);
    let destino = egui::pos2(zona.left() + zona.width() * 0.25, y);
    h.hover_at(egui::pos2(x0, y)); h.step(); h.drag_at(egui::pos2(x0, y)); h.step();
    for k in 1..=10 { h.hover_at(egui::pos2(x0 + (destino.x - x0) * k as f32 / 10.0, y)); h.step(); }
    h.drop_at(destino); h.run_steps(2);
    let c = h.state().corte(); println!("BARRA {c}");
    assert!((c - 0.25).abs() < 0.02, "la barra no quedó en el 25 % ({c})");
    captura(&mut h, &salida, "5-barra");
    // 5. el menú «•••» y «Ver diferencias»
    h.get_by_label("•••").click(); h.run_steps(3);
    captura(&mut h, &salida, "6-menu");
    h.get_by_label("Ver diferencias").click(); h.run_steps(3);
    assert!(h.state().ver_diferencias());
    h.key_press(egui::Key::Escape); h.remove_cursor(); h.run_steps(3);
    captura(&mut h, &salida, "7-diferencias");
    // 6. el menú de «Exportar»
    h.get_by_label("Exportar").click(); h.run_steps(3);
    h.get_by_label("SVG idéntico (.svg)"); h.get_by_label("Imagen (.png)"); h.get_by_label("Paquete editable (.zip)");
    captura(&mut h, &salida, "8-exportar");
    h.key_press(egui::Key::Escape); h.run_steps(2);
    // lo que hace cada opción tras el diálogo de guardar
    let base = img.file_stem().unwrap().to_string_lossy().to_string();
    let (ps, pp, pz) = (salida.join(format!("{base}-recreacion.svg")), salida.join(format!("{base}-recreacion.png")), salida.join(format!("{base}-recreacion.zip")));
    h.state_mut().exportar_en(Formato::Svg, &ps).unwrap();
    h.state_mut().exportar_en(Formato::Png, &pp).unwrap();
    let con_escena = h.state().recreacion().map(|r| r.escena.is_some()).unwrap_or(false);
    if con_escena { h.state_mut().exportar_en(Formato::Zip, &pz).unwrap(); } else { assert!(h.state_mut().exportar_en(Formato::Zip, &pz).is_err()); }
    let svg = std::fs::read(&ps).unwrap(); assert!(svg.starts_with(b"<svg") || svg.starts_with(b"<?xml"));
    let (pw, ph, px) = decodificar_png(&std::fs::read(&pp).unwrap());
    assert_eq!((pw, ph), (w, hh));
    let dif = px.chunks_exact(4).zip(original.chunks_exact(4)).filter(|(a, b)| a[..3] != b[..3]).count();
    println!("PNG exportado: {dif} píxeles distintos del Original");
    assert_eq!(dif, 0);
    if con_escena {
        let z = std::fs::read(&pz).unwrap(); assert!(z.starts_with(b"PK\x03\x04"));
        for n in ["recreacion.svg", "recreacion.html", "recrear_cairo.py", "plantilla.json", "escena.json", "recreacion-limpia.svg"] { assert!(z.windows(n.len()).any(|x| x == n.as_bytes()), "falta {n}"); }
    } else { println!("SIN ESCENA: el paquete editable queda desactivado ({:?})", h.state().recreacion().and_then(|r| r.aviso.clone())); }
    println!("EXPORTADO {} {} {}", ps.display(), pp.display(), pz.display());
}
