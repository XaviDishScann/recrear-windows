//! recrear_pm_gpu imagen salida.svg [--tol 0]: como recrear_pm, pero con las comparaciones a tamaño real en la GPU
//! (si hay una que pase la comprobación contra la CPU). El SVG y las cifras tienen que salir idénticos a recrear_pm.
use recrear_nucleo::{entrada, nucleo, pintor, precision};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let gpu = recrear_gpu::enchufe::instalar();
    let arg = |k: &str| a.iter().position(|x| x == k).map(|i| a[i + 1].clone());
    let t0 = std::time::Instant::now();
    let im = match entrada::abrir_archivo(std::path::Path::new(&a[1])) { Ok(i) => i, Err(e) => { eprintln!("{e}"); std::process::exit(2) } };
    let nombre = std::path::Path::new(&a[1]).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let r = match entrada::recrear(&nombre, &im, &nucleo::Opts { jpeg: im.jpeg, tol_poli: 0.02, nb: 8, planas: false }) { Ok(r) => r, Err(e) => { eprintln!("{e}"); std::process::exit(2) } };
    let ms_rec = t0.elapsed().as_millis();
    let mut sc = precision::Escena::de(&r);
    let tol: f64 = arg("--tol").map(|v| v.parse().unwrap()).unwrap_or(0.0);
    let p0 = pintor::nota(&precision::pintar(&sc, false), &im.rgba, tol, true);
    let l = precision::precision_maxima(&mut sc, &im.rgba, tol);
    let p1 = pintor::nota(&precision::pintar(&sc, false), &im.rgba, tol, true);
    let svg = sc.svg();
    std::fs::write(&a[2], &svg).unwrap();
    println!("{{\"gpu\":{},\"w\":{},\"h\":{},\"hilos\":{},\"ms_recrear\":{},\"nota_antes\":{},\"nota_despues\":{},\"rondas\":{},\"olas\":{},\"probados\":{},\"movidos\":{},\"malos0\":{},\"malos\":{},\"pixeles\":{},\"tramos\":{},\"colores\":{},\"piezas_exactas\":{},\"quedan\":{},\"quedan_svg\":{},\"total\":{},\"ms_afinado\":{},\"ms_exacta\":{},\"ms_pm\":{},\"ms_total\":{},\"svg_mb\":{:.2}}}",
        gpu.map(|n| format!("\"{}\"", n)).unwrap_or("null".into()), im.w, im.h, rayon::current_num_threads(), ms_rec, p0, p1, l.rondas, l.olas, l.probados, l.movidos, l.malos0, l.malos, l.pixeles, l.tramos, l.colores, l.piezas_exactas, l.quedan, l.quedan_svg, l.total, l.ms_afinado, l.ms_exacta, l.ms, t0.elapsed().as_millis(), svg.len() as f64 / 1e6);
}
