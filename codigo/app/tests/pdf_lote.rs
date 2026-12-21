//! El PDF de un documento (fase 8), sin el lector de textos: se recrea una imagen hecha aquí (formas de colores), se le
//! pone una caja de texto y un QR como los de un lote, y se exporta en un PDF de dos páginas (dos registros). Se
//! comprueba: número de páginas y su tamaño (a la resolución del documento); el PDF vuelto a abrir con el lector de
//! PDF de la propia app (hayro) se ve como el PNG (el QR, idéntico); el QR de cada página lo lee otro lector (rqrr) con
//! su dato; y el texto de la caja es texto de verdad (sale al leer la capa de texto del PDF).
//! Con RECREAR_FUENTES (las fuentes libres de la app) se prueba también la caja de texto; sin ellas, solo formas y QR.
use recrear_app::trabajo::{self, Modo, Motor};
use recrear_lotes::qr_lote;
use recrear_texto::editable::{self as ed, Caja, EscenaDoc};
use recrear_texto::fuentes::Catalogo;
use recrear_texto::sesion::Sesion;

/// Una imagen de 240 × 160 con un fondo crema, un rectángulo azul, un círculo rojo y una franja oscura.
fn imagen() -> Vec<u8> {
    let (w, h) = (240usize, 160usize);
    let mut px = vec![0u8; w * h * 4];
    for y in 0..h { for x in 0..w {
        let (fx, fy) = (x as f64 + 0.5, y as f64 + 0.5);
        let c: [u8; 3] = if (fx - 60.0).powi(2) + (fy - 110.0).powi(2) < 26.0f64.powi(2) { [210, 40, 40] }
            else if (14..90).contains(&x) && (12..50).contains(&y) { [30, 80, 200] }
            else if (100..230).contains(&x) && (130..146).contains(&y) { [40, 40, 48] }
            else { [250, 246, 236] };
        px[(y * w + x) * 4..][..4].copy_from_slice(&[c[0], c[1], c[2], 255]);
    } }
    let mut out = vec![];
    { let mut e = png::Encoder::new(&mut out, w as u32, h as u32); e.set_color(png::ColorType::Rgba); e.set_depth(png::BitDepth::Eight);
      let mut wr = e.write_header().unwrap(); wr.write_image_data(&px).unwrap(); }
    out
}

fn leer_qr(w: usize, h: usize, rgba: &[u8]) -> Vec<String> {
    let mut p = rqrr::PreparedImage::prepare_from_greyscale(w, h, |x, y| { let k = (y * w + x) * 4; ((rgba[k] as u32 * 3 + rgba[k + 1] as u32 * 6 + rgba[k + 2] as u32) / 10) as u8 });
    p.detect_grids().iter().filter_map(|g| g.decode().ok().map(|(_, t)| t)).collect()
}

#[test]
fn pdf_de_un_lote_como_el_png() {
    let t0 = std::time::Instant::now();
    let d = trabajo::abrir_bytes("sintetica.png", &imagen(), 0).expect("abrir");
    let r = trabajo::recrear(&d, Motor::Fiel, Modo::Exacta).expect("recrear");
    let Some(trabajo::Escena::Fiel(e)) = &r.escena else { panic!("sin escena fiel") };
    let mut sc = EscenaDoc::de(e);
    if let Some(pe) = &r.exacta { sc.poner_exacta(pe); }
    let (w, h) = (d.im.w, d.im.h);
    // sin cambios, la escena pinta exactamente la recreación (que es idéntica al Original)
    let vacio = Catalogo { familias: vec![] };
    assert_eq!(ed::pintar(&sc, &vacio, 1.0).2, d.im.rgba, "la escena no pinta la recreación");
    // la caja de texto, con una fuente libre de la app si están
    let cat = std::env::var_os("RECREAR_FUENTES").map(|f| Catalogo::cargar(std::path::Path::new(&f))).unwrap_or(Catalogo { familias: vec![] });
    let fam = ["Roboto", "Open Sans", "Inter", "Arimo", "Lato"].iter().find_map(|n| cat.familia(n).filter(|f| f.cara_cerca(400, false).is_some()))
        .or_else(|| cat.familias.iter().find(|f| f.src != 's' && f.cara_cerca(400, false).is_some()));
    let texto = "Recrear 2027 · Peña";
    if let Some(f) = fam { let mut c = Caja::nueva(104.0, 118.0, &f.nombre, 400, 15.0, "#202020", 0.0, texto); c.uid = "caja1".into(); c.z = 1e6; sc.cajas.push(c); }
    println!("fuente de la caja: {}", fam.map_or("ninguna (sin RECREAR_FUENTES)".to_string(), |f| f.nombre.clone()));
    // el QR de dos registros, con la misma geometría (versión común)
    let datos = vec!["https://recrear.es/lote/0001".to_string(), "https://recrear.es/lote/0002?n=Ana".to_string()];
    let (g, errores) = qr_lote::geometria(&datos, qr_lote::cuadro([150.0, 8.0, 232.0, 20.0], w as f64, h as f64), 2);
    let g = g.expect("el QR no cabe"); assert!(errores.iter().all(|e| e.is_none()));
    let base = Sesion { sc, tipo: String::new(), ms_leer: 0, todo_editable: false };
    let (oscuro, claro) = qr_lote::colores("#202020", "#FAF6EC");
    let paginas: Vec<Sesion> = datos.iter().map(|dato| {
        let mut s = base.clone();
        let (cl, os) = qr_lote::tramos(&qr_lote::codificar(dato, &g).unwrap(), &g);
        s.poner_tramos(&claro, cl); s.poner_tramos(&oscuro, os); s
    }).collect();
    let dpi = 200;
    let (pdf, real) = recrear_texto::pdf_salida::pdf(&paginas.iter().map(|s| &s.sc).collect::<Vec<_>>(), &cat, dpi);
    let ms_pdf = t0.elapsed().as_millis();
    println!("PDF {} bytes, texto de verdad: {real}", pdf.len());
    assert!(pdf.starts_with(b"%PDF-"));
    // páginas y tamaño (en puntos: px · 72 / ppp)
    let doc = recrear_texto::pdf::abrir(pdf.clone()).expect("hayro no abre el PDF");
    assert_eq!(recrear_texto::pdf::n_paginas(&doc), 2);
    for i in 0..2 {
        let (pw, ph) = doc.pages().get(i).unwrap().render_dimensions();
        assert!((pw as f64 - w as f64 * 72.0 / dpi as f64).abs() < 0.01 && (ph as f64 - h as f64 * 72.0 / dpi as f64).abs() < 0.01, "página {i}: {pw} × {ph} pt");
    }
    // el texto de la caja es texto de verdad (se lee de la capa de texto del PDF)
    if fam.is_some() {
        assert!(real, "la caja salió como dibujo, no como texto");
        let tp = recrear_texto::pdf::texto(&doc, 0, 1.0, &cat).expect("sin capa de texto");
        let todo: String = tp.tramos.iter().map(|t| t.text.clone()).collect::<Vec<_>>().join("");
        println!("texto del PDF: «{todo}»");
        assert!(todo.replace(' ', "").contains(&texto.replace(' ', "")), "el PDF no lleva «{texto}» como texto: «{todo}»");
    }
    // vuelto a abrir con el lector de PDF de la app (a 200 ppp, la resolución del PDF): como el PNG
    let fuentes = std::env::var_os("RECREAR_FUENTES").map(std::path::PathBuf::from).unwrap_or_default();
    for (i, s) in paginas.iter().enumerate() {
        let (_, _, png) = ed::pintar(&s.sc, &cat, 1.0);
        let ab = recrear_app::formatos::abrir("lote.pdf", &pdf, i, &fuentes).expect("es un PDF").expect("la app no abre el PDF");
        let (aw, ah) = (ab.im.w, ab.im.h);
        assert!(aw.abs_diff(w) <= 1 && ah.abs_diff(h) <= 1, "la página {i} mide {aw} × {ah} px (el PNG {w} × {h})");
        let (mut lejos, mut n, mut qr_mal) = (0usize, 0usize, 0usize);
        let gx = g.x as usize..g.x as usize + g.px(); let gy = g.y as usize..g.y as usize + g.px();
        for y in 0..h.min(ah) { for x in 0..w.min(aw) {
            let (a, b) = (&png[(y * w + x) * 4..][..3], &ab.im.rgba[(y * aw + x) * 4..][..3]);
            let dmax = (0..3).map(|k| (a[k] as i32 - b[k] as i32).abs()).max().unwrap();
            n += 1; if dmax > 48 { lejos += 1; }
            if gx.contains(&x) && gy.contains(&y) && dmax > 2 { qr_mal += 1; }
        } }
        let pct = 100.0 * lejos as f64 / n as f64;
        println!("página {i}: {pct:.3} % de píxeles a más de 48 niveles del PNG; QR: {qr_mal} píxeles distintos");
        assert!(pct < 1.0, "la página {i} no se parece al PNG ({pct:.3} %)");
        assert_eq!(qr_mal, 0, "el QR de la página {i} no cae en los mismos píxeles que en el PNG");
        assert_eq!(leer_qr(aw, ah, &ab.im.rgba), [datos[i].clone()], "el QR de la página {i} no se lee");
        assert_eq!(leer_qr(w, h, &png), [datos[i].clone()], "el QR del PNG {i} no se lee");
    }
    // el SVG lleva el QR con los mismos tramos (pixel a pixel con resvg)
    let svg = recrear_texto::svg_editable::svg(&paginas[0].sc, &cat);
    let (sw, sh, sp) = recrear_texto::svg_editable::dibujar_resvg(&svg, &paginas[0].sc, &cat).expect("resvg");
    let (_, _, png) = ed::pintar(&paginas[0].sc, &cat, 1.0);
    assert_eq!((sw, sh), (w, h));
    let mut qr_svg = 0;
    for y in g.y as usize..g.y as usize + g.px() { for x in g.x as usize..g.x as usize + g.px() { let k = (y * w + x) * 4; if sp[k..k + 3] != png[k..k + 3] { qr_svg += 1; } } }
    assert_eq!(qr_svg, 0, "el QR del SVG no cae en los mismos píxeles que en el PNG");
    println!("PDF de 2 páginas en {ms_pdf} ms (con la recreación); todo en {} ms", t0.elapsed().as_millis());
}
