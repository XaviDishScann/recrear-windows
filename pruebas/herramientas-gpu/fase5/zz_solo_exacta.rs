// Solo para la comparación de la fase 5 (no se sube): «Recrear» (recreación + corrección exacta) con el código de main.
use recrear_nucleo::{entrada, nucleo, precision};
use sha2::{Digest, Sha256};
fn main() {
    let p = std::env::args().nth(1).unwrap();
    let im = match entrada::abrir_archivo(std::path::Path::new(&p)) { Ok(i) => i, Err(e) => { println!("{{\"error\":{}}}", serde_json::to_string(&e).unwrap()); return } };
    let r = match entrada::recrear("x", &im, &nucleo::Opts { jpeg: im.jpeg, tol_poli: 0.02, nb: 8, planas: false }) { Ok(r) => r, Err(e) => { println!("{{\"error\":{}}}", serde_json::to_string(&e).unwrap()); return } };
    let mut sc = precision::Escena::de(&r);
    let t = std::time::Instant::now(); let l = precision::solo_exacta(&mut sc, &im.rgba); let ms = t.elapsed().as_millis();
    println!("{{\"w\":{},\"h\":{},\"sha\":\"{:x}\",\"malos0\":{},\"pixeles\":{},\"tramos\":{},\"quedan\":{},\"quedan_svg\":{},\"ms\":{}}}", im.w, im.h, Sha256::digest(sc.svg().as_bytes()), l.malos0, l.pixeles, l.tramos, l.quedan, l.quedan_svg, ms);
}
