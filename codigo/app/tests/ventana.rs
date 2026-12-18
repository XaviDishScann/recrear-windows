//! Prueba real de la ventana: se abre una imagen del corpus, se pulsan los botones como lo haría Xavi
//! (Recrear, Diferencias, Precisión máxima, Guardar SVG) y se comprueba lo que enseña la app y lo que guarda.
//! RECREAR_PRUEBA_IMG elige la imagen; RECREAR_PRUEBA_SALIDA, la carpeta donde quedan el SVG y las capturas.
use egui_kittest::{Harness, kittest::Queryable};
use recrear_app::app::{App, Vista};

fn esperar(h: &mut Harness<'_, App>, max_s: u64) {
    let t0 = std::time::Instant::now();
    loop {
        h.step();
        if !h.state().ocupado() { h.run_steps(3); return; }
        assert!(t0.elapsed().as_secs() < max_s, "el trabajo no terminó en {max_s} s");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// Captura de la ventana tal como se ve (la dibuja wgpu, sin pantalla).
fn captura(h: &mut Harness<'_, App>, dir: &std::path::Path, nombre: &str) {
    match h.render() { Ok(im) => im.save(dir.join(format!("{nombre}.png"))).unwrap(), Err(e) => println!("sin captura {nombre}: {e}") }
}

#[test]
fn abrir_recrear_precision_guardar() {
    let img = std::env::var("RECREAR_PRUEBA_IMG").expect("RECREAR_PRUEBA_IMG");
    let salida = std::path::PathBuf::from(std::env::var("RECREAR_PRUEBA_SALIDA").expect("RECREAR_PRUEBA_SALIDA"));
    std::fs::create_dir_all(&salida).unwrap();
    let mut app = App::default(); app.inicial = Some(img.clone().into());
    let mut h = Harness::builder().with_size(egui::vec2(1280.0, 820.0)).with_max_steps(100_000).build_eframe(|_cc| app);
    h.step(); esperar(&mut h, 600);
    assert!(h.state().aviso().contains(" px."), "no abrió: {}", h.state().aviso());
    captura(&mut h, &salida, "1-original");

    h.get_by_label("Recrear").click(); h.step(); esperar(&mut h, 3600);
    let r = h.state().recreacion().expect("no recreó"); assert!(!r.pm);
    println!("RECREAR {}", h.state().aviso());
    assert_eq!(h.state().vista(), Vista::Recreacion);
    std::fs::write(salida.join("recreacion.svg"), &r.svg).unwrap();
    captura(&mut h, &salida, "2-recreacion");
    h.get_by_label("Diferencias").click(); h.run_steps(3);
    assert_eq!(h.state().vista(), Vista::Diferencias);
    captura(&mut h, &salida, "3-diferencias");

    h.get_by_label("Precisión máxima").click(); h.step(); esperar(&mut h, 7200);
    let r = h.state().recreacion().expect("no hizo precisión máxima"); assert!(r.pm);
    println!("PM {}", h.state().aviso());
    assert_eq!(h.state().distintos(), 0, "quedan píxeles distintos");
    assert_eq!(r.quedan, 0);
    h.get_by_label("Diferencias").click(); h.run_steps(3);
    captura(&mut h, &salida, "4-pm-diferencias");
    let p = salida.join("precision-maxima.svg");
    h.state_mut().guardar_svg_en(&p).unwrap(); h.run_steps(2);
    assert!(std::fs::metadata(&p).unwrap().len() > 0);
    assert!(h.state().aviso().starts_with("Guardado en"));
}
