//! Prueba de la limpieza del motor anterior (noiseOf, scanLike, jpegLike, clean, dejpeg) frente a Chrome: mismas
//! llamadas y en el mismo orden que pruebas/fase-3/anterior/lote_ant.js.  Uso: sonda_anterior LISTA.txt SALIDA.tsv
use recrear_nucleo::anterior::{Ajustes, Anterior};
use recrear_nucleo::teselas::{CacheCc, Px};
use sha2::{Digest, Sha256};
use std::io::Write;
fn h(t: &Px) -> String { let d = Sha256::digest(&t.d); format!("{}x{}:{}", t.w, t.h, d.iter().take(8).map(|b| format!("{b:02x}")).collect::<String>()) }
/// Number.prototype.toString de JavaScript para los valores de noiseOf (el más corto que vuelve al mismo double)
fn js(v: f64) -> String { recrear_nucleo::jsm::num_str(v) }
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let lista = std::fs::read_to_string(&a[1]).unwrap();
    let mut out = std::fs::File::create(&a[2]).unwrap();
    for ruta in lista.lines().filter(|l| !l.is_empty()) {
        let p = std::path::Path::new(ruta);
        let nombre = p.file_name().unwrap().to_string_lossy().to_string();
        let nj = { let l = nombre.to_lowercase(); l.ends_with(".jpg") || l.ends_with(".jpeg") };
        let linea = match recrear_nucleo::entrada::abrir_archivo(p) {
            Err(_) => "sinA".to_string(),
            Ok(im) => {
                let img = Px { w: im.w, h: im.h, d: im.premul.clone().unwrap_or_else(|| im.rgba.clone()) };
                let bytes = if im.jpeg { std::fs::read(p).ok() } else { None };
                let mut c = CacheCc::nueva(img, bytes, im.ori);
                c.setup(false, false);
                let mut an = Anterior::nuevo(c, false, Ajustes::default());
                let (w, hh) = (an.w, an.h);
                let kr = 1f64.min(4096.0 / w.max(hh)); let kq = kr.min(1200.0 / w.max(hh));
                an.src_tile(0.0, 0.0, w, hh, kr, false); an.src_tile(0.0, 0.0, w, hh, kq, false);
                let (nz, sl, jl) = (an.noise_of(), an.scan_like(), an.jpeg_like());
                an.nombre_jpg = nj; an.reiniciar_jpg();
                let mut o = vec![js(nz), sl.to_string(), jl.to_string()];
                for cg in [0u8, 1, 2] { an.cg = cg; o.push(h(&an.src_tile(w * 0.21, hh * 0.17, w * 0.5, hh * 0.5, 0.7, true))); }
                an.s.dn = true; an.cg = 2; o.push(h(&an.src_tile(w * 0.11, hh * 0.07, w * 0.4, hh * 0.45, 0.8, false)));
                o.join("\t")
            }
        };
        writeln!(out, "{nombre}\t{linea}").unwrap();
    }
}
