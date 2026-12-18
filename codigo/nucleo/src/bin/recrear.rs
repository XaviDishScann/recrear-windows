//! recrear imagen.(png|jpg) salida.svg [--txt volcado.txt] [--raw entrada.raw] [--node] [--motor planas]
//! Abre la imagen como la app, recrea con el núcleo fiel y escribe el SVG de la app.
use recrear_nucleo::{entrada, nucleo, svg, jsm};
fn main() {
    recrear_nucleo::cpu::relanzar_si_conviene();
    let a: Vec<String> = std::env::args().collect();
    let arg = |k: &str| a.iter().position(|x| x == k).map(|i| a[i + 1].clone());
    let t0 = std::time::Instant::now();
    let im = match entrada::abrir_archivo(std::path::Path::new(&a[1])) { Ok(i) => i, Err(e) => { eprintln!("{e}"); std::process::exit(2) } };
    let td = t0.elapsed().as_millis();
    if let Some(p) = arg("--raw") { let mut o = (im.w as u32).to_le_bytes().to_vec(); o.extend((im.h as u32).to_le_bytes()); o.extend(&im.rgba); std::fs::write(p, o).unwrap(); }
    if a.iter().any(|s| s == "--solo-abrir") { println!("{{\"abrir_ms\":{},\"w\":{},\"h\":{}}}", td, im.w, im.h); return; }
    let nombre = std::path::Path::new(&a[1]).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    // el motor anterior: cuando se pide, o cuando el fiel no puede (como recreate() de la app web)
    let anterior = |aviso: Option<String>| {
        let bytes = std::fs::read(&a[1]).ok();
        match entrada::recrear_anterior(&nombre, &im, bytes) {
            Ok(ra) => {
                std::fs::write(&a[2], recrear_nucleo::escena_ant::scene_svg(&ra.sc, false)).unwrap();
                if let Some(p) = arg("--json") { std::fs::write(p, recrear_nucleo::escena_ant::scene_json(&ra.sc)).unwrap(); }
                let av = aviso.map(|t| format!(",\"aviso\":\"{}\"", t.replace('\\', "\\\\").replace('"', "\\\""))).unwrap_or_default();
                println!("{{\"motor\":\"anterior\",\"nota\":{},\"ms\":{},\"w\":{},\"h\":{},\"piezas\":{},\"puntos\":{},\"foto\":{}{av}}}", jsm::num_str(ra.p), t0.elapsed().as_millis(), im.w, im.h, ra.sc.elements.len(), ra.pts, ra.photo);
            }
            Err(e) => { eprintln!("{e}"); std::process::exit(2) }
        }
    };
    if a.windows(2).any(|v| v[0] == "--motor" && v[1] == "anterior") { anterior(None); return; }
    let r = match entrada::recrear(&nombre, &im, &nucleo::Opts { jpeg: im.jpeg, tol_poli: 0.02, nb: if a.iter().any(|s| s == "--node") { 0 } else { 8 }, planas: a.windows(2).any(|v| v[0] == "--motor" && v[1] == "planas") }) { Ok(r) => r, Err(e) => { anterior(Some(format!("El motor fiel no pudo con esta imagen ({e}); usé el motor anterior."))); return; } };
    let ms = t0.elapsed().as_millis();
    { let mut f = std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create(&a[2]).unwrap()); svg::scene_svg_en(&r, &mut f).unwrap(); std::io::Write::flush(&mut f).unwrap(); }
    let px = recrear_nucleo::pintor::pintar(&r); let nota = recrear_nucleo::pintor::nota(&px, &im.rgba, 0.0, true); let nota1 = recrear_nucleo::pintor::nota(&px, &im.rgba, 0.0, false); let nota_txt = recrear_nucleo::pintor::nota_txt(nota, nota < 100.0);
    if let Some(p) = arg("--pintado-svg") { let px = recrear_nucleo::pintor::pintar_modo(&r, true); let mut o = (im.w as u32).to_le_bytes().to_vec(); o.extend((im.h as u32).to_le_bytes()); o.extend(&px); std::fs::write(p, o).unwrap(); }
    if let Some(p) = arg("--pintado") { let mut o = (im.w as u32).to_le_bytes().to_vec(); o.extend((im.h as u32).to_le_bytes()); o.extend(&px); std::fs::write(p, o).unwrap(); }
    if let Some(p) = arg("--txt") { std::fs::write(p, nucleo::dump(&r)).unwrap(); }
    println!("{{\"cpu\":\"{}\",\"nota_txt\":\"{}\",\"nota\":{},\"nota_rec\":{},\"ms\":{},\"abrir_ms\":{},\"w\":{},\"h\":{},\"jpeg\":{},\"ruido\":{},\"tintas\":{},\"piezas\":{}}}", if recrear_nucleo::cpu::avanzada() { "avx2" } else { "x86-64" }, nota_txt, jsm::num_str(nota), jsm::num_str(nota1), ms, td, im.w, im.h, im.jpeg, jsm::num_str(r.sigma), r.tintas, r.elements.len());
}
