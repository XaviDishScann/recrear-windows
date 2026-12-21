//! El panel de capas del Estudio en la ventana real, como lo usaría Xavi: se recrea el castillo, se abre el Estudio y
//! el panel con F7; el ojo de «Recreación» la oculta (el lienzo cambia, no es un cambio ni se puede deshacer) y la
//! vuelve a enseñar (idéntica al Original); se duplica una pieza (su fila sale elegida en el panel), se lleva al fondo con
//! el botón del panel y se deshace; con la recreación oculta, «Listo» guarda la imagen entera (lo oculto solo se ocultaba
//! para editar). RECREAR_PRUEBA_CAPAS_IMG: la imagen (por defecto prueba/imagenes/openmoji_castillo.png);
//! RECREAR_PRUEBA_SALIDA: capturas (opcional).
use egui_kittest::{Harness, kittest::{NodeT, Queryable}};
use recrear_app::app::App;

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

fn tecla(h: &mut Harness<'_, App>, key: egui::Key, modifiers: egui::Modifiers) {
    h.input_mut().events.push(egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers });
    h.step();
    h.input_mut().events.push(egui::Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers });
    h.step(); h.run_steps(2);
}

fn captura(h: &mut Harness<'_, App>, nombre: &str) {
    let Ok(d) = std::env::var("RECREAR_PRUEBA_SALIDA") else { return };
    let d = std::path::PathBuf::from(d); std::fs::create_dir_all(&d).unwrap();
    match h.render() { Ok(im) => im.save(d.join(format!("{nombre}.png"))).unwrap(), Err(e) => println!("sin captura {nombre}: {e}") }
}

#[test]
fn panel_de_capas() {
    let img = std::env::var("RECREAR_PRUEBA_CAPAS_IMG").map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../prueba/imagenes/openmoji_castillo.png"));
    let mut h = Harness::builder().with_size(egui::vec2(1400.0, 860.0)).with_max_steps(100_000).build_eframe(|_cc| App::default());
    h.ctx.set_theme(egui::ThemePreference::Light);
    h.run_steps(3);
    h.input_mut().dropped_files.push(std::sync::Arc::new(Archivo(img)));
    h.step(); esperar(&mut h, 600);
    h.get_by_label("Recrear").click(); h.step(); esperar(&mut h, 1800);
    assert_eq!(h.state().distintos(), 0, "la recreación no es idéntica al Original");
    h.get_by_label("Estudio").click(); h.step(); h.run_steps(3);
    assert!(h.state().en_estudio(), "no abrió el Estudio");
    // el texto se lee solo en segundo plano: se espera a que acabe (en una imagen sin texto no cambia la escena)
    let t0 = std::time::Instant::now();
    while h.state().leyendo_estudio() { h.step(); assert!(t0.elapsed().as_secs() < 900, "no terminó de leer el texto"); std::thread::sleep(std::time::Duration::from_millis(50)); }
    h.run_steps(3);

    // F7 abre el panel; abajo, «Recreación (N piezas)»
    assert!(h.query_by_label_contains("Ocultar Recreación").is_none(), "el panel de capas ya estaba abierto");
    tecla(&mut h, egui::Key::F7, egui::Modifiers::NONE);
    assert!(h.state().vista_estudio().capas, "F7 no abrió el panel de capas");
    h.get_by_label_contains("Capa Recreación (");
    captura(&mut h, "capas_1_panel");

    // el ojo: el lienzo cambia, la escena no
    h.get_by_label_contains("Ocultar Recreación").click(); h.step(); h.run_steps(3);
    {
        let est = h.state().estudio().unwrap();
        println!("CAPAS recreación oculta: {} px distintos del Original; cambios: {}; deshacer: {}", est.lienzo.n_malo, est.hay_cambios(), est.hist.len());
        assert!(est.lienzo.n_malo > 0, "ocultar la recreación no cambió el lienzo");
        assert!(!est.hay_cambios() && est.hist.is_empty(), "ocultar una capa contó como un cambio");
    }
    captura(&mut h, "capas_2_oculta");
    h.get_by_label_contains("Enseñar Recreación").click(); h.step(); h.run_steps(3);
    assert_eq!(h.state().estudio().unwrap().lienzo.n_malo, 0, "enseñar la recreación no la devolvió idéntica al Original");

    // duplicar una pieza (elegida en el lienzo): su fila sale elegida en el panel; al fondo con el botón y deshacer
    {
        let est = h.state_mut().estudio_mut().unwrap();
        let (w, hh) = (est.lienzo.w as f64, est.lienzo.h as f64);
        let mut elegida = None;
        'buscar: for fy in 2..9 { for fx in 2..9 { if let Some(r) = est.elegir_en((w * fx as f64 / 10.0, hh * fy as f64 / 10.0)) { elegida = Some(r); break 'buscar; } } }
        est.sel = vec![elegida.expect("no hay ninguna pieza que elegir")];
    }
    tecla(&mut h, egui::Key::D, egui::Modifiers::COMMAND);
    let (q, h0) = { let est = h.state().estudio().unwrap(); println!("CAPAS Ctrl+D: elegido {:?}, deshacer {}, filas {:?}", est.sel, est.hist.len(), est.capas().iter().map(|f| f.capa.clone()).collect::<Vec<_>>());
        assert!(est.sel.len() == 1 && est.hist.len() == 1, "Ctrl+D no duplicó la pieza elegida"); (est.sel[0], est.hist.len()) };
    let fila = h.get_by_label_contains("Capa Forma");
    assert_eq!(fila.accesskit_node().toggled(), Some(egui::accesskit::Toggled::True), "la fila de la copia no sale elegida en el panel");
    captura(&mut h, "capas_3_duplicada");
    h.get_by_label("Al fondo (Ctrl+Mayús+[)").click(); h.step(); h.run_steps(3);
    {
        let est = h.state().estudio().unwrap();
        let recrear_estudio::Ref::P(k) = q else { panic!("la copia no es una pieza") };
        let l = est.sc.piezas[k].layer; let zmin = est.sc.piezas.iter().filter(|p| !p.del && p.layer == l).map(|p| p.z).fold(f64::INFINITY, f64::min);
        println!("CAPAS al fondo: z {} (la más baja de su capa: {zmin}); deshacer {h0} → {}", est.sc.piezas[k].z, est.hist.len());
        assert!(est.sc.piezas[k].z == zmin && est.hist.len() == h0 + 1, "«Al fondo» no la llevó detrás de todo con un deshacer");
    }
    h.get_by_label("Deshacer").click(); h.step(); h.run_steps(3);
    h.get_by_label("Deshacer").click(); h.step(); h.run_steps(3);
    {
        let est = h.state().estudio().unwrap();
        assert!(!est.hay_cambios() && est.lienzo.n_malo == 0, "deshacer no dejó la recreación como al abrir ({} px distintos)", est.lienzo.n_malo);
    }

    // con la recreación oculta, «Listo»: se guarda la imagen entera, no lo que se veía
    h.get_by_label_contains("Ocultar Recreación").click(); h.step(); h.run_steps(3);
    assert!(h.state().estudio().unwrap().lienzo.n_malo > 0);
    h.get_by_label("Listo").click(); h.step(); h.run_steps(3);
    assert!(!h.state().en_estudio(), "«Listo» no salió del Estudio");
    println!("CAPAS tras «Listo» con la recreación oculta: {} px distintos del Original", h.state().distintos());
    assert_eq!(h.state().distintos(), 0, "lo oculto en el panel de capas no se guardó al salir del Estudio");
    assert!(!h.state().estudio().unwrap().hay_ocultas(), "al salir quedó algo oculto");
    captura(&mut h, "capas_4_listo");
}
