//! Tiempos de cada paso de «Recrear» (exacta) y, con --sesion, de «Editar texto», para una o varias imágenes seguidas
//! en el mismo proceso (como en una sesión de la app): `sonda_tiempos IMAGEN… [--sesion FUENTES TESSDATA]`.
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let ses_args = a.iter().position(|s| s == "--sesion").map(|i| (a[i + 1].clone(), a[i + 2].clone()));
    let rs = ses_args.as_ref().map(|(f, t)| recrear_texto::sesion::Recursos::cargar(std::path::Path::new(f), std::path::Path::new(t)).unwrap());
    let antes = a.iter().position(|s| s == "--antes").map(|i| a[i + 1].clone()).unwrap_or_default();
    let fin = a.iter().position(|s| s.starts_with("--")).unwrap_or(a.len());
    for ruta in &a[1..fin] {
        // lo que se hace antes de recrear, para ver qué deja el proceso más lento
        if antes == "tess" { if let Some((_, t)) = &ses_args { let im = recrear_nucleo::entrada::abrir_archivo(std::path::Path::new(ruta)).unwrap(); let mut l = recrear_texto::tess::Lector::nuevo(t, "spa+eng").unwrap(); let b = l.leer(&im.rgba, im.w, im.h, 3); eprintln!("  (tess: {} bloques)", b.len()); } }
        if antes == "nn" { let im = recrear_nucleo::entrada::abrir_archivo(std::path::Path::new(ruta)).unwrap(); let l = recrear_texto::lector_nn::global().unwrap(); eprintln!("  (nn: {:?})", l.leer_caja(&im.rgba, im.w, im.h, [im.w as f64 / 2.0, im.h as f64 / 2.0, 200.0, 30.0, 0.0])); }
        if antes == "det" { let im = recrear_nucleo::entrada::abrir_archivo(std::path::Path::new(ruta)).unwrap(); let d = recrear_texto::detector_nn::DetectorNn::cargar(&recrear_texto::lector_nn::carpeta()).unwrap(); eprintln!("  (det: {} cajas)", d.detectar(&im.rgba, im.w, im.h).len()); }
        let t = std::time::Instant::now();
        let im = recrear_nucleo::entrada::abrir_archivo(std::path::Path::new(ruta)).expect("imagen");
        let rec = recrear_nucleo::entrada::recrear("x", &im, &recrear_nucleo::nucleo::Opts { jpeg: im.jpeg, tol_poli: 0.02, nb: 8, planas: false }).unwrap();
        let t_rec = t.elapsed().as_millis();
        let t = std::time::Instant::now();
        let mut pe = recrear_nucleo::precision::Escena::de(&rec);
        let base = recrear_nucleo::precision::pintar(&pe, false);
        pe.exacta = recrear_nucleo::precision::exacta_robusta(&base, &im.rgba, pe.w, pe.h);
        let t_ex = t.elapsed().as_millis();
        let mut linea = format!("{ruta}: recrear {t_rec} ms ({} piezas, {} tintas), exacta {t_ex} ms", rec.elements.len(), rec.tintas);
        if let (Some(rs), true) = (&rs, antes.is_empty()) {
            let t = std::time::Instant::now();
            let ses = recrear_texto::sesion::Sesion::abrir(&rec, Some(&pe), &im.rgba, im.w, im.h, rs).unwrap();
            linea += &format!(", Sesion::abrir {} ms ({} líneas)", t.elapsed().as_millis(), ses.lineas(rs).len());
        }
        eprintln!("{linea}");
    }
}
