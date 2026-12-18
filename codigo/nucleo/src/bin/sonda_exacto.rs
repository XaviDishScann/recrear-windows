//! Prueba de la primera mitad de recreateExact (paleta, rondas, trazado, nivel de contorno, nota y desenfoque) frente
//! a Chrome: mismo resumen que pruebas/fase-3/anterior/lote_exacto.js.  Uso: sonda_exacto LISTA.txt SALIDA.tsv
use recrear_nucleo::anterior::{Ajustes, Anterior};
use recrear_nucleo::jsm::num_str;
use recrear_nucleo::teselas::{CacheCc, Px};
use recrear_nucleo::trazado::Ventana;
use sha2::{Digest, Sha256};
use std::io::Write;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let lista = std::fs::read_to_string(&a[1]).unwrap();
    let mut out = std::fs::File::create(&a[2]).unwrap();
    for ruta in lista.lines().filter(|l| !l.is_empty()) {
        let p = std::path::Path::new(ruta);
        let nombre = p.file_name().unwrap().to_string_lossy().to_string();
        let nj = { let l = nombre.to_lowercase(); l.ends_with(".jpg") || l.ends_with(".jpeg") };
        let t0 = std::time::Instant::now();
        let linea = match recrear_nucleo::entrada::abrir_archivo(p) {
            Err(_) => "sinA".to_string(),
            Ok(im) => {
                let img = Px { w: im.w, h: im.h, d: im.premul.clone().unwrap_or_else(|| im.rgba.clone()) };
                let bytes = if im.jpeg { std::fs::read(p).ok() } else { None };
                let mut c = CacheCc::nueva(img, bytes, im.ori);
                c.setup(false, false);
                let mut an = Anterior::nuevo(c, nj, Ajustes::default());
                let win = Ventana { x: 0.0, y: 0.0, w: an.w, h: an.h };
                let e = an.recrear_exacto(win);
                let mut hs = Sha256::new();
                for ls in &e.layers { hs.update((ls.len() as f64).to_le_bytes()); for l in ls { hs.update((l.len() as f64).to_le_bytes()); for q in l { hs.update(q[0].to_le_bytes()); hs.update(q[1].to_le_bytes()); } } }
                let pal = e.pal.iter().map(|c| format!("[{},{},{}]", c[0], c[1], c[2])).collect::<Vec<_>>().join(",");
                let rounds = e.rounds.iter().map(|v| num_str(*v)).collect::<Vec<_>>().join(",");
                let npts: usize = e.layers.iter().map(|ls| ls.iter().map(|l| l.len()).sum::<usize>()).sum();
                format!("[{pal}]\t{rounds}\t{}\t{}\t{}\t{npts}\t{}", num_str(e.iso), num_str(e.score.p), num_str(e.sf), hs.finalize().iter().take(8).map(|b| format!("{b:02x}")).collect::<String>())
            }
        };
        writeln!(out, "{nombre}\t{linea}").unwrap();
        eprintln!("{nombre} {:.1}s", t0.elapsed().as_secs_f64());
    }
}
