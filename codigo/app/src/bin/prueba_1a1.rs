//! Prueba real de «Recrear» (1:1): para cada imagen de la lista, lo mismo que hace el botón (abrir, recrear con las formas
//! y la capa «Corrección exacta») y tres comprobaciones independientes contra el Original, píxel a píxel y canal a canal:
//!   lienzo: la recreación pintada por la app;  svg_app: el SVG pintado como lo pinta la app (2 decimales);
//!   resvg: el SVG exportado, leído y pintado por resvg, otro programa que no comparte código con la app.
//! Uso: prueba_1a1 LISTA.txt SALIDA.tsv [modo: exacta|afinada] [motor: fiel|anterior]
use recrear_app::trabajo::{self, Modo, Motor};
use std::io::Write;

fn distintos(a: &[u8], b: &[u8]) -> usize { a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(p, q)| p[..3] != q[..3]).count() }

/// El SVG pintado por resvg al tamaño del Original, sobre blanco (como se ve en un visor), RGBA sin premultiplicar.
fn por_resvg(svg: &[u8], w: u32, h: u32) -> Result<Vec<u8>, String> {
    let t = resvg::usvg::Tree::from_data(svg, &resvg::usvg::Options::default(), &resvg::usvg::Resolvers::default()).map_err(|e| e.to_string())?;
    let mut pm = resvg::tiny_skia::Pixmap::new(w, h).ok_or("lienzo")?;
    pm.fill(resvg::tiny_skia::Color::WHITE);
    let s = t.size(); let (kx, ky) = (w as f32 / s.width(), h as f32 / s.height());
    resvg::render(&t, resvg::tiny_skia::Transform::from_scale(kx, ky), &mut pm.as_mut());
    Ok(pm.data().to_vec()) // opaco: premultiplicado = sin premultiplicar
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let modo = if a.get(3).map(|s| s.as_str()) == Some("afinada") { Modo::Afinada } else { Modo::Exacta };
    let motor = if a.get(4).map(|s| s.as_str()) == Some("anterior") { Motor::Anterior } else { Motor::Fiel };
    let mut out = std::fs::File::create(&a[2]).unwrap();
    writeln!(out, "archivo\tw\th\tmotor\tnota_formas\tcorregidos\tlienzo\tsvg_app\tresvg\tms\tsvg_bytes\taviso").unwrap();
    for ruta in std::fs::read_to_string(&a[1]).unwrap().lines().filter(|l| !l.is_empty()) {
        let p = std::path::Path::new(ruta); let nombre = p.file_name().unwrap().to_string_lossy().to_string();
        let linea = match trabajo::abrir(p) {
            Err(e) => format!("-\t-\tno_abre\t-\t-\t-\t-\t-\t-\t-\t{e}"),
            Ok(d) => match trabajo::recrear(&d, motor, modo) {
                Err(e) => format!("{}\t{}\terror\t-\t-\t-\t-\t-\t-\t-\t{e}", d.im.w, d.im.h),
                Ok(r) => {
                    let lienzo = distintos(&r.pintado, &d.im.rgba);
                    let rv = match por_resvg(&r.svg, d.im.w as u32, d.im.h as u32) { Ok(px) => distintos(&px, &d.im.rgba).to_string(), Err(e) => format!("error {e}") };
                    format!("{}\t{}\t{:?}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}", d.im.w, d.im.h, r.motor, r.nota_formas, r.corregidos, lienzo, r.quedan_svg, rv, r.ms, r.svg.len(), r.aviso.unwrap_or_default())
                }
            },
        };
        writeln!(out, "{nombre}\t{linea}").unwrap(); out.flush().unwrap();
        eprintln!("{nombre}");
    }
}
