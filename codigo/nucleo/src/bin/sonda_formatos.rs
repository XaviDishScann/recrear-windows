//! sonda_formatos archivo...: lo que dice formatos::sniff de cada archivo y, si es un PSD, el resultado de formatos::psd
//! (sha256 del RGBA); si es gzip, si dentro hay un SVG. Una línea JSON por archivo, para compararla con la app web.
use sha2::{Digest, Sha256};
fn main() {
    for p in std::env::args().skip(1) {
        let b = std::fs::read(&p).unwrap_or_default();
        let k = recrear_nucleo::formatos::sniff(&b);
        let mut s = format!("{{\"p\":{},\"kind\":{}", serde_json::to_string(&p).unwrap(), if k == recrear_nucleo::formatos::Tipo::Corto { "null".to_string() } else { format!("\"{}\"", k.nombre()) });
        if k == recrear_nucleo::formatos::Tipo::Psd {
            match recrear_nucleo::formatos::psd(&b) { Some((w, h, d)) => s += &format!(",\"psd\":{{\"w\":{w},\"h\":{h},\"sha\":\"{:x}\"}}", Sha256::digest(&d)), None => s += ",\"psd\":null" }
        }
        if k == recrear_nucleo::formatos::Tipo::Tiff || std::env::var_os("SONDA_TIFF").is_some() {
            match recrear_nucleo::tiff_utif::abrir(&b) { Ok((w, h, d)) => s += &format!(",\"tiff\":{{\"w\":{w},\"h\":{h},\"sha\":\"{:x}\"}}", Sha256::digest(&d)), Err(e) => s += &format!(",\"tiff\":{}", serde_json::to_string(&format!("fallo:{e}")).unwrap()) }
        }
        if k == recrear_nucleo::formatos::Tipo::Gzip { s += &format!(",\"svgz\":{}", recrear_nucleo::formatos::svgz(&b).is_some()); }
        println!("{s}}}");
    }
}
