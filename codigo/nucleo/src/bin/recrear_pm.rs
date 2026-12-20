//! recrear_pm imagen.(png|jpg) salida.svg [--tol 0] [--comprobar-bandas] [--limite SEGUNDOS] [--progreso]
//! Recrea con el núcleo fiel y aplica «Precisión máxima» nativa: afinado de contornos y corrección exacta.
//! Imprime una línea JSON con lo que hizo y escribe el SVG final (recreación + capa «Corrección exacta»).
use recrear_nucleo::{entrada, nucleo, pintor, precision};
fn main() {
    recrear_nucleo::cpu::relanzar_si_conviene();
    let a: Vec<String> = std::env::args().collect();
    let arg = |k: &str| a.iter().position(|x| x == k).map(|i| a.get(i + 1).cloned().unwrap_or_default());
    let t0 = std::time::Instant::now();
    let im = match entrada::abrir_archivo(std::path::Path::new(&a[1])) { Ok(i) => i, Err(e) => { eprintln!("{e}"); std::process::exit(2) } };
    let nombre = std::path::Path::new(&a[1]).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let r = match entrada::recrear(&nombre, &im, &nucleo::Opts { jpeg: im.jpeg, tol_poli: 0.02, nb: 8, planas: a.windows(2).any(|v| v[0] == "--motor" && v[1] == "planas") }) { Ok(r) => r, Err(e) => { eprintln!("{e}"); std::process::exit(2) } };
    let ms_rec = t0.elapsed().as_millis();
    let mut sc = precision::Escena::de(&r);
    let mut bandas = String::new();
    if a.iter().any(|s| s == "--comprobar-bandas") {
        // el pintado por bandas en paralelo tiene que dar los mismos bytes que el lienzo entero (el de la vista)
        let ok_l = precision::pintar(&sc, false) == pintor::pintar_modo(&r, false);
        let ok_s = precision::pintar(&sc, true) == pintor::pintar_modo(&r, true);
        bandas = format!(",\"bandas_lienzo\":{},\"bandas_svg\":{}", ok_l, ok_s);
    }
    let tol: f64 = arg("--tol").map(|v| v.parse().unwrap()).unwrap_or(0.0);
    let p0 = pintor::nota(&precision::pintar(&sc, false), &im.rgba, tol, true);
    let ctl = std::sync::Arc::new(match arg("--limite") { Some(s) => precision::Control::con_limite(s.parse().unwrap_or(120.0)), None => precision::Control::default() });
    // --progreso: cuenta por dónde va cada 10 s, como lo enseña la app
    let hecho = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let vigia = arg("--progreso").map(|_| { let (c, h) = (ctl.clone(), hecho.clone()); std::thread::spawn(move || {
        while !h.load(std::sync::atomic::Ordering::Relaxed) { std::thread::sleep(std::time::Duration::from_millis(500));
            let p = c.progreso(); if p.ms % 10000 < 500 { eprintln!("  {:>5} s · ronda {} · {:.1} % ({} de {} tandas, {} nodos) · faltan {} s · malos {} → ~{} · movidos {}",
                p.ms / 1000, p.ronda, 100.0 * p.parte(), p.hechas, p.tandas, p.nodos, p.falta_ronda_ms().map_or("?".into(), |f| (f / 1000).to_string()), p.malos0, p.malos_ahora(), p.movidos); } } }) });
    let l = precision::precision_maxima_con(&mut sc, &im.rgba, tol, &ctl);
    hecho.store(true, std::sync::atomic::Ordering::Relaxed); if let Some(v) = vigia { let _ = v.join(); }
    let p1 = pintor::nota(&precision::pintar(&sc, false), &im.rgba, tol, true);
    let svg = sc.svg();
    std::fs::write(&a[2], &svg).unwrap();
    println!("{{\"w\":{},\"h\":{},\"hilos\":{},\"ms_recrear\":{},\"nota_antes\":{},\"nota_despues\":{},\"rondas\":{},\"olas\":{},\"probados\":{},\"movidos\":{},\"malos0\":{},\"malos\":{},\"pixeles\":{},\"tramos\":{},\"colores\":{},\"piezas_exactas\":{},\"quedan\":{},\"quedan_svg\":{},\"total\":{},\"ms_afinado\":{},\"ms_exacta\":{},\"ms_pm\":{},\"ms_total\":{},\"svg_mb\":{:.2},\"parado\":{}{}}}",
        im.w, im.h, rayon::current_num_threads(), ms_rec, p0, p1, l.rondas, l.olas, l.probados, l.movidos, l.malos0, l.malos, l.pixeles, l.tramos, l.colores, l.piezas_exactas, l.quedan, l.quedan_svg, l.total, l.ms_afinado, l.ms_exacta, l.ms, t0.elapsed().as_millis(), svg.len() as f64 / 1e6, l.parado, bandas);
}
