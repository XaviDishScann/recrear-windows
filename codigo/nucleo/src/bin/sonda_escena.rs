//! Prueba de sceneUp del motor anterior (escena, ajustes, medición de color y pintado) frente a Chrome: el mismo
//! resumen que lote_escena.js.  Uso: sonda_escena LISTA.txt SALIDA.tsv CARPETA_RESUMENES
use recrear_nucleo::anterior::{Ajustes, Anterior};
use recrear_nucleo::escena_ant::{build_scene, paint_rec_scene, resumen, scene_json, scene_svg, scene_up};
use recrear_nucleo::teselas::{CacheCc, Px};
use recrear_nucleo::trazado::Ventana;
use sha2::{Digest, Sha256};
use std::io::Write;
fn h8(b: &[u8]) -> String { Sha256::digest(b).iter().take(8).map(|b| format!("{b:02x}")).collect() }
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let lista = std::fs::read_to_string(&a[1]).unwrap();
    let mut out = std::fs::File::create(&a[2]).unwrap();
    std::fs::create_dir_all(&a[3]).unwrap();
    for ruta in lista.lines().filter(|l| !l.is_empty()) {
        let p = std::path::Path::new(ruta);
        let nombre = p.file_name().unwrap().to_string_lossy().to_string();
        let nj = { let l = nombre.to_lowercase(); l.ends_with(".jpg") || l.ends_with(".jpeg") };
        let t0 = std::time::Instant::now();
        std::panic::set_hook(Box::new(|_| {}));
        let linea = std::panic::catch_unwind(|| match recrear_nucleo::entrada::abrir_archivo(p) {
            Err(_) => "sinA".to_string(),
            Ok(im) => {
                let img = Px { w: im.w, h: im.h, d: im.premul.clone().unwrap_or_else(|| im.rgba.clone()) };
                let bytes = if im.jpeg { std::fs::read(p).ok() } else { None };
                let mut c = CacheCc::nueva(img, bytes, im.ori);
                c.setup(false, false);
                let mut an = Anterior::nuevo(c, nj, Ajustes::default());
                let win = Ventana { x: 0.0, y: 0.0, w: an.w, h: an.h };
                let e = an.recrear_exacto(win);
                let mut sc = build_scene(&e.layers, &e.pal, win, (an.w, an.h), 1.0);
                let nota = scene_up(&mut sc, &e.r, e.sf, 1.0, e.kr, e.sf / e.kr);
                let txt = resumen(&sc, nota.p);
                std::fs::write(format!("{}/{}.txt", a[3], nombre), &txt).unwrap();
                std::fs::write(format!("{}/{}.json", a[3], nombre), scene_json(&sc)).unwrap();
                std::fs::write(format!("{}/{}.svg", a[3], nombre), scene_svg(&sc, false)).unwrap();
                std::fs::write(format!("{}/{}.full.svg", a[3], nombre), scene_svg(&sc, true)).unwrap();
                let dpi = std::fs::read(p).map(|b| recrear_nucleo::exportar::dpi_de(&b)).unwrap_or(0);
                std::fs::write(format!("{}/{}.limpia.svg", a[3], nombre), recrear_nucleo::exportar::svg_limpio_anterior(&sc, if dpi == 0 { 300 } else { dpi })).unwrap();
                std::fs::write(format!("{}/{}.py", a[3], nombre), recrear_nucleo::exportar::rec_py(&scene_json(&sc))).unwrap();
                let px = paint_rec_scene(&sc, e.r.w, e.r.h);
                format!("{}\t{}\t{}\t{}", sc.elements.len(), h8(txt.as_bytes()), h8(&px), txt.lines().last().unwrap_or(""))
            }
        }).unwrap_or_else(|e| format!("error {}", e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default()));
        writeln!(out, "{nombre}\t{linea}").unwrap();
        eprintln!("{nombre} {:.1}s", t0.elapsed().as_secs_f64());
    }
}
