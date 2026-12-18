//! recrear_raw imagen.raw salida.txt [jpeg] [--svg salida.svg] [--node]  — núcleo fiel en Rust sobre RGBA crudo (4 bytes ancho, 4 alto, RGBA)
use recrear_nucleo::nucleo;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let raw = std::fs::read(&a[1]).unwrap();
    let w = u32::from_le_bytes(raw[0..4].try_into().unwrap()) as usize; let h = u32::from_le_bytes(raw[4..8].try_into().unwrap()) as usize;
    let t0 = std::time::Instant::now();
    let r = nucleo::analyze(&raw[8..], w, h, &nucleo::Opts { jpeg: a.iter().any(|s| s == "jpeg"), tol_poli: 0.02, nb: if a.iter().any(|s| s == "--node") { 0 } else { 8 }, planas: a.iter().any(|s| s == "planas") });
    let ms = t0.elapsed().as_millis();
    std::fs::write(&a[2], nucleo::dump(&r)).unwrap();
    if let Some(i) = a.iter().position(|x| x == "--svg") { std::fs::write(&a[i + 1], recrear_nucleo::svg::scene_svg(&r)).unwrap(); }
    println!("{{\"ms\":{},\"ruido\":{},\"tau\":{},\"tintas\":{},\"añadidas\":{},\"piezas\":{},\"descartadas\":{}}}", ms, recrear_nucleo::jsm::num_str(r.sigma), recrear_nucleo::jsm::num_str(r.tau), r.tintas, r.added, r.elements.len(), r.descartadas.len()); println!("inks {}", r.inks.join(" "));
}
