//! Decodifica JPEG con la copia del decodificador de UTIF.js e imprime una línea JSON por archivo.
use sha2::{Digest, Sha256};
fn main() {
    for p in std::env::args().skip(1) {
        let b = std::fs::read(&p).unwrap_or_default();
        match recrear_nucleo::jpeg_utif::decodificar(&b) {
            Ok(j) => { let h = Sha256::digest(&j.datos); let hx: String = h.iter().map(|x| format!("{x:02x}")).collect();
                println!("{{\"p\":{:?},\"w\":{},\"h\":{},\"n\":{},\"sha\":\"{}\"}}", p, j.ancho, j.alto, j.datos.len(), hx); }
            Err(_) => println!("{{\"p\":{:?},\"err\":true}}", p),
        }
    }
}
