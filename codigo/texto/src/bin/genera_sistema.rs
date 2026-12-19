//! genera_sistema DIR [N]: la prueba de las fuentes instaladas en el sistema (fase 4). Escribe en DIR imágenes de una
//! línea de texto dibujada con caras de las familias del sistema (en Windows, las de pago que trae, como Calibri), y su
//! muestra.json en el formato de FontAtlas, para que prueba_fontatlas (con RECREAR_SISTEMA=1) diga qué fuente es.
use recrear_texto::fuentes::Catalogo;
use serde_json::json;
use skia_safe::{surfaces, Color, Paint};
use std::path::Path;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let dir = Path::new(&a[1]); let n: usize = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(40);
    std::fs::create_dir_all(dir).unwrap();
    let frases = ["The invoice for 2025 is ready to sign.", "Quarterly report: revenue grew 14%", "Please send the signed contract by Friday."];
    let fams = Catalogo::sistema();
    eprintln!("{} familias del sistema", fams.len());
    let mut m = vec![]; let mut k = 0usize;
    for f in fams.iter() {
        if m.len() >= n { break; }
        let mut caras: Vec<(u16, bool)> = f.pesos.iter().map(|&w| (w, false)).chain(f.pesos_it.iter().map(|&w| (w, true))).collect();
        caras.sort_by_key(|&(w, it)| ((w as i32 - 400).abs(), it)); caras.truncate(2);
        for (wt, it) in caras {
            let Some(c) = f.cara_estilo(wt, it) else { continue };
            let texto = frases[k % frases.len()]; k += 1;
            if !texto.chars().all(|ch| ch == ' ' || c.tiene(ch as u32)) { continue; }
            let size = 44.0; let p = c.trazo(texto, size, 0.0, 0.0, 0.0); let b = p.bounds();
            if b.width() < 20.0 || b.height() < 10.0 { continue; }
            let (w, h) = ((b.width() + 32.0).ceil() as i32, (b.height() + 32.0).ceil() as i32);
            let mut s = surfaces::raster_n32_premul((w, h)).unwrap(); let cv = s.canvas(); cv.clear(Color::WHITE);
            let mut pa = Paint::default(); pa.set_anti_alias(true); pa.set_color(Color::from_rgb(30, 30, 30));
            cv.translate((16.0 - b.left, 16.0 - b.top)); cv.draw_path(&p, &pa);
            let id = format!("sys_{:03}", m.len());
            let img = s.image_snapshot(); std::fs::write(dir.join(format!("{id}.png")), img.encode(None, skia_safe::EncodedImageFormat::PNG, None).unwrap().as_bytes()).unwrap();
            m.push(json!({"image_id": id, "text": texto, "font_family": f.nombre, "font_weight": wt.to_string(), "italic": if it { "true" } else { "false" }, "font_size_px": "44", "parte": "holdout", "incrustable": f.incrustable}));
        }
    }
    std::fs::write(dir.join("muestra.json"), serde_json::to_string_pretty(&m).unwrap()).unwrap();
    eprintln!("{} imágenes", m.len());
}
