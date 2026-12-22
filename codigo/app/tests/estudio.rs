//! La interfaz del Estudio en la ventana, como tests/interfaz.js y el uso real de rendimiento.js, con eventos de ratón y teclado:
//! rueda (acerca alrededor del puntero), arrastre de la vista con el botón central y con la barra espaciadora (sin barras de
//! desplazamiento), teclas 0/1/+/−, clic y doble clic en el porcentaje (escribir 250 %), botones + y −, nombres de las acciones al
//! pasar el ratón; y los gestos: elegir una pieza, arrastrarla, Ctrl+Z, un texto nuevo, Listo, y que «Exportar» lleve el cambio.
//! RECREAR_PRUEBA_IMG: la imagen (por defecto prueba/imagenes/openmoji_castillo.png). RECREAR_PRUEBA_SALIDA: si se da, el informe.
use egui::{Event, Key, Modifiers, PointerButton, Pos2};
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
    loop { h.step(); if !h.state().ocupado() { h.run_steps(3); return; } assert!(t0.elapsed().as_secs() < max_s, "no terminó en {max_s} s"); std::thread::sleep(std::time::Duration::from_millis(30)); }
}
fn ev(h: &mut Harness<'_, App>, e: Event) { h.input_mut().events.push(e); h.step(); }
fn mover(h: &mut Harness<'_, App>, p: Pos2) { ev(h, Event::PointerMoved(p)); }
fn boton(h: &mut Harness<'_, App>, p: Pos2, b: PointerButton, pressed: bool, m: Modifiers) { ev(h, Event::PointerButton { pos: p, button: b, pressed, modifiers: m }); }
fn tecla(h: &mut Harness<'_, App>, k: Key, m: Modifiers) {
    ev(h, Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers: m });
    ev(h, Event::Key { key: k, physical_key: None, pressed: false, repeat: false, modifiers: m });
}
fn rueda(h: &mut Harness<'_, App>, p: Pos2, dy: f32) {
    mover(h, p);
    ev(h, Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, dy), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: Modifiers::NONE });
    h.run_steps(12);
}
fn arrastrar(h: &mut Harness<'_, App>, a: Pos2, b: Pos2, boton_: PointerButton, pasos: usize) {
    mover(h, a); boton(h, a, boton_, true, Modifiers::NONE);
    for k in 1..=pasos { let t = k as f32 / pasos as f32; mover(h, a + (b - a) * t); }
    boton(h, b, boton_, false, Modifiers::NONE); h.run_steps(2);
}
fn pct(h: &Harness<'_, App>) -> f64 { h.state().vista_estudio().k * 100.0 }

#[test]
fn estudio_interfaz_y_gestos() {
    let img = std::env::var("RECREAR_PRUEBA_IMG").map(std::path::PathBuf::from).unwrap_or_else(|_| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../prueba/imagenes/openmoji_castillo.png"));
    let mut h = Harness::builder().with_size(egui::vec2(1440.0, 900.0)).with_max_steps(100_000).build_eframe(|_cc| App::default());
    h.ctx.set_theme(egui::ThemePreference::Light);
    h.run_steps(3);
    h.input_mut().dropped_files.push(std::sync::Arc::new(Archivo(img.clone())));
    h.step(); esperar(&mut h, 600);
    h.get_by_label("Recrear").click(); h.step(); esperar(&mut h, 3600);
    assert_eq!(h.state().distintos(), 0);
    let mut r: Vec<String> = vec![]; let mut mal = 0;
    let mut ok = |n: &str, c: bool, d: String| { if !c { mal += 1; } r.push(format!("{}  {n}  {d}", if c { "OK " } else { "MAL" })); };
    let t0 = std::time::Instant::now();
    h.get_by_label("Estudio").click(); h.run_steps(4);
    let abrir_ms = t0.elapsed().as_millis();
    ok("abre el Estudio", h.state().en_estudio(), format!("{abrir_ms} ms"));
    let lz = h.state().vista_estudio().lienzo();
    let (cx, cy) = (lz.left() + lz.width() * 0.4, lz.top() + lz.height() * 0.3);
    // rueda: acerca alrededor del puntero (el punto de la escena bajo el ratón no se mueve)
    let e0 = pct(&h); let antes = { let v = h.state().vista_estudio(); (v.vb.0 + (cx - lz.left()) as f64 / v.k, v.vb.1 + (cy - lz.top()) as f64 / v.k) };
    for _ in 0..6 { rueda(&mut h, Pos2::new(cx, cy), 250.0); }
    let e1 = pct(&h); let despues = { let v = h.state().vista_estudio(); (v.vb.0 + (cx - lz.left()) as f64 / v.k, v.vb.1 + (cy - lz.top()) as f64 / v.k) };
    ok("rueda acerca", e1 > e0 * 2.0, format!("{e0:.1} % → {e1:.1} %"));
    ok("el punto bajo el ratón no se mueve", (antes.0 - despues.0).abs() < 0.5 && (antes.1 - despues.1).abs() < 0.5, format!("{antes:?} → {despues:?}"));
    // arrastre de la vista con el botón central y con la barra espaciadora
    let vb0 = h.state().vista_estudio().vb;
    arrastrar(&mut h, Pos2::new(cx, cy), Pos2::new(cx - 220.0, cy - 160.0), PointerButton::Middle, 8);
    let vb1 = h.state().vista_estudio().vb; let k = h.state().vista_estudio().k;
    ok("botón central mueve la vista", ((vb1.0 - vb0.0) * k - 220.0).abs() < 2.0 && ((vb1.1 - vb0.1) * k - 160.0).abs() < 2.0, format!("{vb0:?} → {vb1:?}"));
    ev(&mut h, Event::Key { key: Key::Space, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
    arrastrar(&mut h, Pos2::new(cx, cy), Pos2::new(cx + 100.0, cy + 50.0), PointerButton::Primary, 6);
    ev(&mut h, Event::Key { key: Key::Space, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE });
    let vb2 = h.state().vista_estudio().vb;
    ok("espacio + arrastrar mueve la vista", ((vb1.0 - vb2.0) * k - 100.0).abs() < 2.0 && h.state().estudio().unwrap().hist.is_empty(), format!("{vb1:?} → {vb2:?}"));
    // teclas
    tecla(&mut h, Key::Num0, Modifiers::NONE); let ajuste = pct(&h);
    tecla(&mut h, Key::Num1, Modifiers::NONE); ok("tecla 1 = 100 %", (pct(&h) - 100.0).abs() < 1e-6, format!("{:.2}", pct(&h)));
    tecla(&mut h, Key::Num0, Modifiers::NONE); ok("tecla 0 = ajustar", (pct(&h) - ajuste).abs() < 1e-6, format!("{:.2}", pct(&h)));
    tecla(&mut h, Key::Plus, Modifiers::NONE); ok("tecla + acerca", (pct(&h) / ajuste - 1.25).abs() < 1e-6, format!("{:.2}", pct(&h)));
    tecla(&mut h, Key::Minus, Modifiers::NONE); ok("tecla − aleja", (pct(&h) - ajuste).abs() < 1e-6, format!("{:.2}", pct(&h)));
    // el porcentaje: clic = ajustar; doble clic = escribirlo
    tecla(&mut h, Key::Num1, Modifiers::NONE);
    h.get_by_label("100 %").click(); h.run_steps(2); ok("clic en el % = ajustar", (pct(&h) - ajuste).abs() < 1e-6, format!("{:.2}", pct(&h)));
    let rp = h.get_by_label(&recrear_app::estudio::pct_zoom(h.state().vista_estudio().k)).rect().center();
    mover(&mut h, rp); for _ in 0..2 { boton(&mut h, rp, PointerButton::Primary, true, Modifiers::NONE); boton(&mut h, rp, PointerButton::Primary, false, Modifiers::NONE); }
    h.run_steps(2);
    println!("doble clic en el %: escribiendo = {}", h.state().vista_estudio().escribiendo_zoom());
    for _ in 0..4 { tecla(&mut h, Key::Backspace, Modifiers::NONE); }
    ev(&mut h, Event::Text("250".into())); tecla(&mut h, Key::Enter, Modifiers::NONE); h.run_steps(2);
    ok("escribir 250 %", (pct(&h) - 250.0).abs() < 1e-6, format!("{:.2}", pct(&h)));
    h.get_by_label("+").click(); h.run_steps(1); let z7 = pct(&h); ok("botón +", z7 > 250.0, format!("{z7:.1}"));
    h.get_by_label("−").click(); h.get_by_label("−").click(); h.run_steps(1); let z8 = pct(&h); ok("botón −", z8 < 250.0, format!("{z8:.1}"));
    // nombres al pasar el ratón
    h.get_by_label("Elegir").hover(); h.run_steps(30);
    ok("nombre de «Elegir» al pasar el ratón", h.query_by_label_contains("Elegir y mover piezas").is_some(), String::new());
    h.get_by_label("Texto").hover(); h.run_steps(30);
    ok("nombre de «Texto» al pasar el ratón", h.query_by_label_contains("Un texto nuevo").is_some(), String::new());
    mover(&mut h, Pos2::new(cx, cy)); h.run_steps(3);
    // gestos: elegir una pieza de la recreación (no la corrección exacta) y arrastrarla
    tecla(&mut h, Key::Num0, Modifiers::NONE);
    let (pieza, pp) = {
        let st = h.state(); let v = st.vista_estudio(); let e = st.estudio().unwrap(); let mut best = None;
        for i in 0..e.sc.piezas.len() { let p = &e.sc.piezas[i]; if p.exacta || p.runs.is_some() || p.del || p.bb[2] < 20.0 || p.bb[3] < 20.0 || p.bb[2] > 200.0 { continue; } best = Some((i, p.bb)); }
        let (i, bb) = best.expect("una pieza mediana");
        (i, Pos2::new(v.lienzo().left() + ((bb[0] + bb[2] / 2.0 - v.vb.0) * v.k) as f32, v.lienzo().top() + ((bb[1] + bb[3] / 2.0 - v.vb.1) * v.k) as f32))
    };
    // el punto del centro de su caja puede caer en un hueco: se busca uno que la elija
    let mut punto = None;
    'b: for dy in [-6, -3, 0, 3, 6, -9, 9, -12, 12] { for dx in [-6, -3, 0, 3, 6, -9, 9, -12, 12] {
        let q = pp + egui::vec2(dx as f32, dy as f32); let (sx, sy) = { let v = h.state().vista_estudio(); (v.vb.0 + (q.x - v.lienzo().left()) as f64 / v.k, v.vb.1 + (q.y - v.lienzo().top()) as f64 / v.k) };
        if h.state_mut().estudio_mut().unwrap().elegir_en((sx, sy)) == Some(recrear_estudio::Ref::P(pieza)) { punto = Some(q); break 'b; } } }
    let svg0 = recrear_estudio::svg::svg(h.state().estudio().unwrap());
    if let Some(q) = punto {
        let t = std::time::Instant::now();
        arrastrar(&mut h, q, q + egui::vec2(60.0, 20.0), PointerButton::Primary, 16);
        let arr_ms = t.elapsed().as_millis();
        let e = h.state().estudio().unwrap(); let t_ = e.t_de(pieza).copied().unwrap_or_default();
        ok("arrastrar mueve la pieza", e.sel == vec![recrear_estudio::Ref::P(pieza)] && t_.dx > 1.0 && e.hist.len() == 1, format!("dx {:.2} dy {:.2}, {arr_ms} ms con 16 movimientos", t_.dx, t_.dy));
        let (d, a, b) = h.state_mut().estudio_mut().unwrap().comprobar(); ok("tras arrastrar: zonas = todo", d == 0 && a == b, format!("{d} px, {a} vs {b}"));
        tecla(&mut h, Key::Z, Modifiers::COMMAND);
        let e = h.state().estudio().unwrap(); ok("Ctrl+Z deshace", e.t_de(pieza).map_or(true, |t| t.es_id()) && recrear_estudio::svg::svg(e) == svg0, String::new());
        tecla(&mut h, Key::Z, Modifiers { command: true, ctrl: true, shift: true, ..Default::default() });
        ok("Ctrl+Mayús+Z rehace", h.state().estudio().unwrap().t_de(pieza).map_or(false, |t| !t.es_id()), String::new());
        tecla(&mut h, Key::ArrowRight, Modifiers::NONE); tecla(&mut h, Key::ArrowRight, Modifiers::SHIFT);
        let dx2 = h.state().estudio().unwrap().t_de(pieza).unwrap().dx; ok("flechas", dx2 > t_.dx, format!("dx {dx2:.2}"));
    } else { ok("encontrar un punto de la pieza", false, String::new()); }
    // un texto nuevo con la herramienta de texto, si hay fuentes
    if h.state().estudio().unwrap().cat.is_some() {
        tecla(&mut h, Key::Escape, Modifiers::NONE);
        h.get_by_label("Texto").click(); h.run_steps(1);
        let q = Pos2::new(lz.left() + 40.0, lz.top() + 40.0); mover(&mut h, q); boton(&mut h, q, PointerButton::Primary, true, Modifiers::NONE); boton(&mut h, q, PointerButton::Primary, false, Modifiers::NONE);
        for c in "Hola".chars() { ev(&mut h, Event::Text(c.to_string())); }
        tecla(&mut h, Key::Escape, Modifiers::NONE);
        let n = h.state().estudio().unwrap().sc.cajas.iter().filter(|c| c.plain() == "Hola").count(); ok("texto nuevo «Hola»", n == 1, String::new());
    }
    let (d, a, b) = h.state_mut().estudio_mut().unwrap().comprobar(); ok("al final: zonas = todo", d == 0 && a == b, format!("{d} px, {a} vs {b}"));
    let tiempos = h.state().vista_estudio().tiempos.clone();
    // Listo: la recreación enseña los cambios y «Exportar» los lleva
    h.get_by_label("Listo").click(); h.run_steps(3);
    ok("Listo vuelve a la ventana", !h.state().en_estudio(), h.state().aviso().to_string());
    let dir = std::env::temp_dir().join("recrear_estudio_prueba"); std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("estudio.svg"); h.state_mut().exportar_en(Formato::Svg, &p).unwrap();
    let s = std::fs::read_to_string(&p).unwrap(); ok("el SVG exportado lleva la pieza movida", s.contains("transform=\"translate("), String::new());
    let mut med = std::collections::BTreeMap::<String, Vec<f64>>::new(); for (q, ms) in &tiempos { med.entry(q.clone()).or_default().push(*ms); }
    let resumen: Vec<String> = med.iter().map(|(q, v)| { let mut v = v.clone(); v.sort_by(|a, b| a.partial_cmp(b).unwrap()); format!("{q}: n={} mediana {:.2} ms, máx {:.2} ms", v.len(), v[v.len() / 2], v[v.len() - 1]) }).collect();
    println!("{}", r.join("\n")); println!("repintado del Estudio: {}", resumen.join(" · "));
    if let Ok(sal) = std::env::var("RECREAR_PRUEBA_SALIDA") { std::fs::create_dir_all(&sal).ok(); std::fs::write(std::path::Path::new(&sal).join("estudio_interfaz.txt"), format!("{}\nabrir el Estudio: {abrir_ms} ms\nrepintado: {}\n", r.join("\n"), resumen.join("\n"))).unwrap(); }
    assert_eq!(mal, 0, "{mal} fallos");
}
