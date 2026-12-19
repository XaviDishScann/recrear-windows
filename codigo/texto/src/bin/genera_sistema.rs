//! genera_sistema DIR [N]: la prueba de las fuentes instaladas en el sistema (fase 4). Escribe en DIR imágenes de una
//! línea de texto dibujada con caras de las familias del sistema (en Windows, las de pago que trae, como Calibri), y su
//! muestra.json en el formato de FontAtlas, para que prueba_fontatlas (con RECREAR_SISTEMA=1) diga qué fuente es.
//! Para cada línea anota también sus «gemelas»: las caras de otras familias del sistema que dibujan esa misma línea
//! idéntica, píxel a píxel (Cambria Math y Cambria, Segoe UI y las letras latinas de Leelawadee UI…). Elegir una gemela
//! da una recreación idéntica, aunque la imagen no permite saber cuál de ellas se usó. Y sus «parecidas»: las que
//! dibujan la línea del mismo tamaño con casi todos los píxeles iguales (hasta un 2 % distintos en más de 16 niveles),
//! con la fracción distinta, para saber si un fallo se ve o no.
use recrear_texto::fuentes::Catalogo;
use serde_json::json;
use skia_safe::{surfaces, Color, Paint};
use std::path::Path;

/// La línea dibujada como en la prueba: tamaño de la imagen y sus píxeles.
fn dibujar(c: &recrear_texto::fuentes::Cara, texto: &str) -> Option<(i32, i32, Vec<u8>)> {
    let size = 44.0; let p = c.trazo(texto, size, 0.0, 0.0, 0.0); let b = p.bounds();
    if b.width() < 20.0 || b.height() < 10.0 { return None; }
    let (w, h) = ((b.width() + 32.0).ceil() as i32, (b.height() + 32.0).ceil() as i32);
    let mut s = surfaces::raster_n32_premul((w, h)).unwrap(); let cv = s.canvas(); cv.clear(Color::WHITE);
    let mut pa = Paint::default(); pa.set_anti_alias(true); pa.set_color(Color::from_rgb(30, 30, 30));
    cv.translate((16.0 - b.left, 16.0 - b.top)); cv.draw_path(&p, &pa);
    let img = s.image_snapshot();
    let info = skia_safe::ImageInfo::new((w, h), skia_safe::ColorType::RGBA8888, skia_safe::AlphaType::Premul, None);
    let mut px = vec![0u8; (w * h * 4) as usize];
    if !img.read_pixels(&info, &mut px, (w * 4) as usize, (0, 0), skia_safe::image::CachingHint::Allow) { return None; }
    Some((w, h, px))
}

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
            let Some((w, h, px)) = dibujar(&c, texto) else { continue };
            let id = format!("sys_{:03}", m.len());
            let mut s = surfaces::raster_n32_premul((w, h)).unwrap();
            let info = skia_safe::ImageInfo::new((w, h), skia_safe::ColorType::RGBA8888, skia_safe::AlphaType::Premul, None);
            s.canvas().write_pixels(&info, &px, (w * 4) as usize, (0, 0));
            let img = s.image_snapshot(); std::fs::write(dir.join(format!("{id}.png")), img.encode(None, skia_safe::EncodedImageFormat::PNG, None).unwrap().as_bytes()).unwrap();
            // Las gemelas: otra cara del sistema que da exactamente los mismos píxeles.
            let mut gemelas = vec![]; let mut parecidas = vec![];
            for g in fams.iter() {
                let caras_g: Vec<(u16, bool)> = g.pesos.iter().map(|&w| (w, false)).chain(g.pesos_it.iter().map(|&w| (w, true))).collect();
                for (wg, ig) in caras_g {
                    if g.nombre == f.nombre && wg == wt && ig == it { continue; }
                    let Some(cg) = g.cara_estilo(wg, ig) else { continue };
                    if !texto.chars().all(|ch| ch == ' ' || cg.tiene(ch as u32)) { continue; }
                    let pt = cg.trazo(texto, 44.0, 0.0, 0.0, 0.0); let b = *pt.bounds();
                    if (b.width() + 32.0).ceil() as i32 != w || (b.height() + 32.0).ceil() as i32 != h { continue; }
                    if let Some((_, _, pg)) = dibujar(&cg, texto) {
                        if pg == px { gemelas.push(json!([g.nombre, wg, ig])); continue; }
                        let dist = pg.chunks(4).zip(px.chunks(4)).filter(|(a, b)| (0..3).any(|k| (a[k] as i32 - b[k] as i32).abs() > 16)).count();
                        let fr = dist as f64 / (w * h) as f64;
                        if fr <= 0.02 { parecidas.push(json!([g.nombre, wg, ig, (fr * 1e5).round() / 1e5])); }
                    }
                }
            }
            m.push(json!({"image_id": id, "text": texto, "font_family": f.nombre, "font_weight": wt.to_string(), "italic": if it { "true" } else { "false" }, "font_size_px": "44", "parte": "holdout", "incrustable": f.incrustable, "gemelas": gemelas, "parecidas": parecidas}));
        }
    }
    std::fs::write(dir.join("muestra.json"), serde_json::to_string_pretty(&m).unwrap()).unwrap();
    eprintln!("{} imágenes", m.len());
}
