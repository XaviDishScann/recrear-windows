//! Tiempos de cada paso de «Recrear» (exacta) y «Editar texto» en una imagen: `sonda_tiempos IMAGEN [FUENTES TESSDATA]`.
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let t = std::time::Instant::now();
    let im = recrear_nucleo::entrada::abrir_archivo(std::path::Path::new(&a[1])).expect("imagen");
    let rec = recrear_nucleo::entrada::recrear("x", &im, &recrear_nucleo::nucleo::Opts { jpeg: im.jpeg, tol_poli: 0.02, nb: 8, planas: false }).unwrap();
    eprintln!("recrear: {} ms ({} piezas)", t.elapsed().as_millis(), rec.elements.len());
    let t = std::time::Instant::now();
    let mut pe = recrear_nucleo::precision::Escena::de(&rec);
    eprintln!("Escena::de: {} ms", t.elapsed().as_millis());
    let t = std::time::Instant::now();
    let base = recrear_nucleo::precision::pintar(&pe, false);
    eprintln!("pintar: {} ms", t.elapsed().as_millis());
    let t = std::time::Instant::now();
    pe.exacta = recrear_nucleo::precision::exacta_robusta(&base, &im.rgba, pe.w, pe.h);
    eprintln!("exacta_robusta: {} ms", t.elapsed().as_millis());
    if a.len() > 3 {
        let rs = recrear_texto::sesion::Recursos::cargar(std::path::Path::new(&a[2]), std::path::Path::new(&a[3])).unwrap();
        let t = std::time::Instant::now();
        let ses = recrear_texto::sesion::Sesion::abrir(&rec, Some(&pe), &im.rgba, im.w, im.h, &rs).unwrap();
        eprintln!("Sesion::abrir: {} ms ({} líneas)", t.elapsed().as_millis(), ses.lineas(&rs).len());
    }
}
