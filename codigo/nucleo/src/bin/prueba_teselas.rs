//! Prueba de srcTile (motor anterior) frente a Chrome: para cada imagen de la lista, el dibujo de setup() al abrirla y
//! las teselas que pide recreateOld (kr y kq) más una desplazada; escribe su SHA-256 en el mismo formato que
//! pruebas/fase-3/teselas/lote.js en Chrome 153.  Uso: prueba_teselas LISTA.txt SALIDA.tsv
use recrear_nucleo::teselas::{CacheCc, Px};
use sha2::{Digest, Sha256};
use std::io::Write;
fn h(t: &Px) -> String { let d = Sha256::digest(&t.d); format!("{}x{}:{}", t.w, t.h, d.iter().map(|b| format!("{b:02x}")).collect::<String>()) }
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let lista = std::fs::read_to_string(&a[1]).unwrap();
    let mut out = std::fs::File::create(&a[2]).unwrap();
    for ruta in lista.lines().filter(|l| !l.is_empty()) {
        let p = std::path::Path::new(ruta);
        let nombre = p.file_name().unwrap().to_string_lossy().to_string();
        let linea = match recrear_nucleo::entrada::abrir_archivo(p) {
            Err(_) => "sinA".to_string(),
            Ok(im) => {
                let img = Px { w: im.w, h: im.h, d: im.premul.clone().unwrap_or_else(|| im.rgba.clone()) };
                let bytes = if im.jpeg { std::fs::read(p).ok() } else { None };
                let mut c = CacheCc::nueva(img, bytes, im.ori);
                c.setup(false, false);
                let (w, hh) = (im.w as f64, im.h as f64);
                let kr = 1f64.min(4096.0 / w.max(hh)); let kq = kr.min(1200.0 / w.max(hh));
                let r = h(&c.src_tile(0.0, 0.0, w, hh, kr)); let q = h(&c.src_tile(0.0, 0.0, w, hh, kq));
                let o = h(&c.src_tile(w * 0.13, hh * 0.29, w * 0.41, hh * 0.37, 0.61));
                format!("{}\t{}\t{r}\t{q}\t{o}", im.w, im.h)
            }
        };
        writeln!(out, "{nombre}\t{linea}").unwrap();
    }
}
