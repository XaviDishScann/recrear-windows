//! Formatos que la app de escritorio abre además de los del núcleo (PNG, JPG, TIFF y PSD, que se abren exactamente como
//! Chrome 153): WebP, GIF, BMP e ICO (crate `image`, Rust puro), JPEG XL (jxl-oxide, Rust puro), SVG (resvg) y PDF
//! (hayro, Rust puro, una página).
//!
//! Igual que en el núcleo, lo transparente se pinta sobre blanco (drawImage en un lienzo blanco, misma fórmula comprobada
//! contra Chrome) y los píxeles premultiplicados se guardan para el motor anterior. Estos lectores aún no se han comparado
//! píxel a píxel con Chrome (la fase 6 espera sus referencias): la recreación de lo que abren es 1:1 con lo abierto.
//!
//! Defensas: cada lector tiene topes de tamaño y de memoria antes de reservar nada, y cualquier fallo sale como un mensaje
//! para el usuario (nunca un cierre).
use recrear_nucleo::entrada::{self, Imagen};
use recrear_nucleo::formatos::{self as fnuc, Tipo as TipoNuc};
use std::path::Path;

/// Lado máximo (px) y superficie máxima de lo que se abre aquí (los mismos topes que el lector PNG del núcleo).
const LADO_MAX: usize = 1_000_000;
const PX_MAX: usize = 400_000_000;
/// SVG y PDF: superficie máxima al dibujarlos (una página A0 a 200 ppp ya es mucho más que esto).
const PX_DIBUJO: usize = 60_000_000;
/// Resolución a la que se dibuja una página PDF (y la que se guarda como ppp del documento).
pub const PPP_PDF: f64 = 200.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tipo { WebP, Gif, Bmp, Ico, Avif, Jxl, Svg, Pdf }

/// Qué es el archivo, por sus primeros bytes (y por la extensión solo en SVG, que es texto).
/// None: lo abre el núcleo (PNG, JPG, TIFF, PSD…) o es un formato que el núcleo explica.
pub fn tipo(nombre: &str, b: &[u8]) -> Option<Tipo> {
    let n = nombre.to_ascii_lowercase();
    if b.len() >= 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" { return Some(Tipo::WebP); }
    if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") { return Some(Tipo::Gif); }
    if b.len() >= 14 && b.starts_with(b"BM") { return Some(Tipo::Bmp); }
    if b.len() >= 6 && (b[0..4] == [0, 0, 1, 0] || b[0..4] == [0, 0, 2, 0]) && u16::from_le_bytes([b[4], b[5]]) > 0 && (n.ends_with(".ico") || n.ends_with(".cur")) { return Some(Tipo::Ico); }
    if b.len() >= 12 && &b[4..8] == b"ftyp" && (&b[8..12] == b"avif" || &b[8..12] == b"avis") { return Some(Tipo::Avif); }
    // JPEG XL: el código suelto (FF 0A) o en su caja ISOBMFF (00 00 00 0C «JXL » 0D 0A 87 0A)
    if b.starts_with(&[0xFF, 0x0A]) || (b.len() >= 12 && b[0..12] == *b"\0\0\0\x0CJXL \r\n\x87\n") { return Some(Tipo::Jxl); }
    match fnuc::sniff(b) {
        TipoNuc::Pdf => return Some(Tipo::Pdf),
        TipoNuc::Svg => return Some(Tipo::Svg),
        TipoNuc::Gzip if fnuc::svgz(b).is_some() => return Some(Tipo::Svg),
        _ => {}
    }
    if n.ends_with(".pdf") && b.windows(5).take(1024).any(|w| w == b"%PDF-") { return Some(Tipo::Pdf); }
    if (n.ends_with(".svg") || n.ends_with(".svgz")) && (b.trim_ascii_start().starts_with(b"<") || fnuc::svgz(b).is_some()) { return Some(Tipo::Svg); }
    None
}

/// Lo abierto y lo que hay que saber de ello: `paginas` > 1 en un PDF de varias páginas; `ppp` la resolución del dibujo.
pub struct Abierto { pub im: Imagen, pub paginas: usize, pub ppp: u32 }

/// Abre el archivo si es uno de estos formatos. None si no lo es (entonces lo abre el núcleo).
/// `pagina`: la página de un PDF (desde 0). `fuentes`: la carpeta de fuentes libres (para dibujar el texto de un PDF que
/// no trae sus fuentes con las mismas medidas que tendrá al editarlo).
pub fn abrir(nombre: &str, b: &[u8], pagina: usize, fuentes: &Path) -> Option<Result<Abierto, String>> {
    let t = tipo(nombre, b)?;
    let r = match t {
        Tipo::WebP => raster(b, image::ImageFormat::WebP),
        Tipo::Gif => raster(b, image::ImageFormat::Gif),
        Tipo::Bmp => raster(b, image::ImageFormat::Bmp),
        Tipo::Ico => raster(b, image::ImageFormat::Ico),
        Tipo::Avif => Err("es una imagen AVIF, que la versión de escritorio todavía no abre. Expórtala como PNG o JPG.".to_string()),
        Tipo::Jxl => jxl(b),
        Tipo::Svg => svg(b).map(|(w, h, premul)| Abierto { im: de_premul(w, h, premul), paginas: 1, ppp: 0 }),
        Tipo::Pdf => return Some(pdf(b, pagina, fuentes).map_err(|e| format!("No pude abrir «{nombre}»: {e}"))),
    };
    Some(r.map_err(|e| format!("No pude abrir «{nombre}»: {e}")))
}

#[inline] fn mul255(a: u32, b: u32) -> u32 { let p = a * b + 128; (p + (p >> 8)) >> 8 }

fn comprobar_tam(w: usize, h: usize) -> Result<(), String> {
    if w == 0 || h == 0 { return Err("la imagen no tiene tamaño".into()); }
    if w > LADO_MAX || h > LADO_MAX || w.saturating_mul(h) > PX_MAX { return Err(format!("la imagen mide {w} × {h} px, más de lo que se puede abrir")); }
    Ok(())
}

/// RGBA sin premultiplicar → la Imagen de la app: premultiplicada guardada si hay transparencia, y pintada sobre blanco.
fn de_rgba(w: usize, h: usize, mut rgba: Vec<u8>) -> Imagen {
    let premul = rgba.chunks_exact(4).any(|p| p[3] != 255).then(|| {
        let mut p = rgba.clone();
        for px in p.chunks_exact_mut(4) { let a = px[3] as u32; for k in 0..3 { px[k] = mul255(px[k] as u32, a) as u8; } }
        p
    });
    entrada::sobre_blanco(&mut rgba);
    Imagen { w, h, rgba, jpeg: false, premul, ori: 1 }
}

/// RGBA premultiplicado (lo que dan resvg y tiny-skia) → la Imagen: sobre blanco es c + 255 − a.
fn de_premul(w: usize, h: usize, premul: Vec<u8>) -> Imagen {
    let hay_alfa = premul.chunks_exact(4).any(|p| p[3] != 255);
    let mut rgba = premul.clone();
    for px in rgba.chunks_exact_mut(4) { let a = px[3]; if a == 255 { continue; } for k in 0..3 { px[k] = (px[k] as u32 + 255 - a as u32).min(255) as u8; } px[3] = 255; }
    Imagen { w, h, rgba, jpeg: false, premul: hay_alfa.then_some(premul), ori: 1 }
}

/// Memoria que puede pedir un lector: la mitad de la libre, entre 256 MB y 8 GB.
fn memoria_lector() -> u64 { (recrear_nucleo::equipo::memoria().1 / 2).clamp(256 << 20, 8 << 30) }

fn limites() -> image::Limits {
    let mut lim = image::Limits::default();
    lim.max_image_width = Some(LADO_MAX as u32); lim.max_image_height = Some(LADO_MAX as u32); lim.max_alloc = Some(memoria_lector());
    lim
}

fn raster(b: &[u8], f: image::ImageFormat) -> Result<Abierto, String> {
    // primero el tamaño (sin reservar nada), luego la imagen
    let mut r = image::ImageReader::with_format(std::io::Cursor::new(b), f);
    r.limits(limites());
    let (w, h) = r.into_dimensions().map_err(|e| format!("el archivo está dañado ({e})"))?;
    comprobar_tam(w as usize, h as usize)?;
    let mut r = image::ImageReader::with_format(std::io::Cursor::new(b), f);
    r.limits(limites());
    let img = r.decode().map_err(|e| format!("el archivo está dañado o usa una variante que no leo ({e})"))?;
    let rgba = img.to_rgba8();
    let (w, h) = (rgba.width() as usize, rgba.height() as usize);
    Ok(Abierto { im: de_rgba(w, h, rgba.into_raw()), paginas: 1, ppp: 0 })
}

/// JPEG XL con jxl-oxide: primero solo la cabecera (el tamaño, ya girado según su orientación) y los topes; luego la
/// imagen entera con un tope de memoria, girada, en sRGB de 8 bits (lo que no está en sRGB se convierte con la gestión del
/// color de jxl-oxide; un perfil ICC incrustado que no sepa convertir sin un CMS externo se queda en su espacio) y la
/// primera imagen si es una animación. Sin hilos de rayon: un archivo dañado puede hacer saltar un pánico dentro del
/// lector, y así se atrapa en este hilo y sale como un error (un pánico en un hilo suelto de rayon cerraría la app).
fn jxl(b: &[u8]) -> Result<Abierto, String> {
    match entrada::atrapar(|| jxl_leer(b)) {
        Ok(r) => r,
        Err(_) => Err("el archivo está dañado (el lector de JPEG XL no pudo con él)".into()),
    }
}
fn jxl_leer(b: &[u8]) -> Result<Abierto, String> {
    use jxl_oxide::{AllocTracker, EnumColourEncoding, InitializeResult, JxlImage, JxlThreadPool, RenderingIntent};
    let danado = |e: &dyn std::fmt::Display| format!("el archivo está dañado o usa una variante que no leo ({e})");
    // 1. la cabecera: el tamaño antes de reservar nada
    let mut un = JxlImage::builder().pool(JxlThreadPool::none()).build_uninit();
    un.feed_bytes(b).map_err(|e| danado(&e))?;
    let (w, h) = match un.try_init().map_err(|e| danado(&e))? {
        InitializeResult::Initialized(i) => (i.width() as usize, i.height() as usize),
        InitializeResult::NeedMoreData(_) => return Err("el archivo está cortado (falta la cabecera)".into()),
    };
    comprobar_tam(w, h)?;
    // 2. la imagen, con un tope de memoria (jxl-oxide trabaja con muestras de 32 bits por canal)
    let lim = memoria_lector() as usize;
    if (w * h).saturating_mul(4 * 4) > lim { return Err(format!("la imagen mide {w} × {h} px, más de lo que cabe en la memoria libre")); }
    let abrir = || JxlImage::builder().pool(JxlThreadPool::none()).alloc_tracker(AllocTracker::with_limit(lim)).read(std::io::Cursor::new(b)).map_err(|e| danado(&e));
    let mut im = abrir()?;
    if im.num_loaded_keyframes() == 0 { return Err("el archivo está cortado (no trae ninguna imagen entera)".into()); }
    let ya_srgb = im.image_header().metadata.colour_encoding.is_srgb();
    if !ya_srgb { im.request_color_encoding(EnumColourEncoding::srgb(RenderingIntent::Relative)); }
    let render = match im.render_frame(0) {
        Ok(r) => r,
        // sin CMS externo, un perfil ICC no se convierte: se dibuja en su espacio de color
        Err(_) if !ya_srgb => { im = abrir()?; im.render_frame(0).map_err(|e| danado(&e))? }
        Err(e) => return Err(danado(&e)),
    };
    let fmt = im.pixel_format();
    if fmt.has_black() { return Err("es un JPEG XL en CMYK, que no leo. Expórtalo en RGB (PNG o JPG).".into()); }
    let asociado = im.image_header().metadata.ec_info.iter().find(|e| e.is_alpha()).and_then(|e| e.alpha_associated()).unwrap_or(false);
    let mut st = render.stream();
    let (sw, sh, nc) = (st.width() as usize, st.height() as usize, st.channels() as usize);
    comprobar_tam(sw, sh)?;
    if !(1..=4).contains(&nc) { return Err(format!("es un JPEG XL con {nc} canales, que no leo")); }
    let mut buf = vec![0u8; sw * sh * nc];
    st.write_to_buffer(&mut buf);
    // gris, gris y alfa, RGB o RGBA
    let mut rgba = vec![0u8; sw * sh * 4];
    for (o, i) in rgba.chunks_exact_mut(4).zip(buf.chunks_exact(nc)) {
        let (c, a) = match nc { 1 => ([i[0]; 3], 255), 2 => ([i[0]; 3], i[1]), 3 => ([i[0], i[1], i[2]], 255), _ => ([i[0], i[1], i[2]], i[3]) };
        // alfa asociada (premultiplicada): se deshace para tener RGBA normal
        let c = if asociado && a > 0 && a < 255 { c.map(|v| ((v as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8) } else { c };
        o.copy_from_slice(&[c[0], c[1], c[2], a]);
    }
    Ok(Abierto { im: de_rgba(sw, sh, rgba), paginas: 1, ppp: 0 })
}

/// Escala a la que se dibuja un SVG o una página: tamaño propio; si es pequeño (lado mayor < 1024 px) se amplía por un
/// factor entero para que la recreación tenga detalle; nunca más de PX_DIBUJO.
fn escala_dibujo(w0: f64, h0: f64, minimo: f64) -> f64 {
    let lado = w0.max(h0).max(1e-9);
    let mut k = if lado < minimo { (minimo / lado).ceil() } else { 1.0 };
    let px = |k: f64| (w0 * k).ceil() * (h0 * k).ceil();
    if px(k) > PX_DIBUJO as f64 { k *= (PX_DIBUJO as f64 / px(k)).sqrt() * 0.999; }
    k
}

/// SVG (o SVGZ) dibujado con resvg y las fuentes del sistema; devuelve RGBA premultiplicado.
fn svg(b: &[u8]) -> Result<(usize, usize, Vec<u8>), String> {
    use resvg::{tiny_skia, usvg};
    let datos: Vec<u8> = fnuc::svgz(b).map(String::into_bytes).unwrap_or_else(|| b.to_vec());
    let fr = usvg::FontdbResolver::system();
    let res = usvg::Resolvers { font: &fr, ..usvg::Resolvers::default() };
    let t = usvg::Tree::from_data(&datos, &usvg::Options::default(), &res).map_err(|e| format!("el SVG no es válido ({e})"))?;
    let s = t.size(); let (w0, h0) = (s.width() as f64, s.height() as f64);
    if !(w0.is_finite() && h0.is_finite()) || w0 <= 0.0 || h0 <= 0.0 { return Err("el SVG no tiene tamaño".into()); }
    let k = escala_dibujo(w0, h0, 1024.0);
    let (w, h) = (((w0 * k).ceil() as usize).max(1), ((h0 * k).ceil() as usize).max(1));
    comprobar_tam(w, h)?;
    let mut pm = tiny_skia::Pixmap::new(w as u32, h as u32).ok_or("no hay memoria para dibujar el SVG")?;
    resvg::render(&t, tiny_skia::Transform::from_scale(w as f32 / w0 as f32, h as f32 / h0 as f32), &mut pm.as_mut());
    Ok((w, h, pm.take()))
}

/// Una página de un PDF, dibujada a PPP_PDF (o menos si no cabe) con hayro.
fn pdf(b: &[u8], pagina: usize, fuentes: &Path) -> Result<Abierto, String> {
    let doc = recrear_texto::pdf::abrir(b.to_vec()).ok_or("el PDF está dañado, cifrado o no es un PDF")?;
    let n = recrear_texto::pdf::n_paginas(&doc);
    if n == 0 { return Err("el PDF no tiene páginas".into()); }
    let i = pagina.min(n - 1);
    let (pw, ph) = { let p = doc.pages().get(i).ok_or("la página no existe")?; let (a, b) = p.render_dimensions(); (a as f64, b as f64) };
    if !(pw.is_finite() && ph.is_finite()) || pw <= 0.0 || ph <= 0.0 { return Err("la página no tiene tamaño".into()); }
    let mut esc = PPP_PDF / 72.0;
    if (pw * esc).ceil() * (ph * esc).ceil() > PX_DIBUJO as f64 { esc *= (PX_DIBUJO as f64 / ((pw * esc).ceil() * (ph * esc).ceil())).sqrt() * 0.999; }
    comprobar_tam((pw * esc).ceil() as usize, (ph * esc).ceil() as usize)?;
    let cat = recrear_texto::fuentes::Catalogo::cargar(fuentes);
    let (w, h, rgba) = recrear_texto::pdf::dibujar(&doc, i, esc, &cat).ok_or("no pude dibujar la página")?;
    comprobar_tam(w, h)?;
    Ok(Abierto { im: de_rgba(w, h, rgba), paginas: n, ppp: (esc * 72.0).round() as u32 })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn sobre_blanco_igual_que_el_nucleo() {
        // de_premul y de_rgba dan lo mismo que entrada::sobre_blanco para cada pareja (valor, alfa)
        for a in 0..=255u32 { for v in (0..=255u32).step_by(5) {
            let mut r = vec![v as u8, v as u8, v as u8, a as u8]; entrada::sobre_blanco(&mut r);
            let p = mul255(v, a) as u8;
            let im = de_premul(1, 1, vec![p, p, p, a as u8]);
            assert_eq!(im.rgba[..3], r[..3], "v={v} a={a}");
            let im2 = de_rgba(1, 1, vec![v as u8, v as u8, v as u8, a as u8]);
            assert_eq!(im2.rgba[..3], r[..3], "v={v} a={a}");
        } }
    }

    #[test]
    fn reconoce_por_contenido() {
        assert_eq!(tipo("x.bin", b"GIF89a\x01\x00\x01\x00"), Some(Tipo::Gif));
        assert_eq!(tipo("x", b"RIFF\0\0\0\0WEBPVP8 "), Some(Tipo::WebP));
        assert_eq!(tipo("x.png", b"\x89PNG\r\n\x1a\n"), None);
        assert_eq!(tipo("a.svg", b"  <svg xmlns='http://www.w3.org/2000/svg'/>"), Some(Tipo::Svg));
        assert_eq!(tipo("a.pdf", b"%PDF-1.7\n"), Some(Tipo::Pdf));
        assert_eq!(tipo("x", b"\xFF\x0A\x00"), Some(Tipo::Jxl));
        assert_eq!(tipo("x", b"\0\0\0\x0CJXL \r\n\x87\n\0\0\0\x14ftyp"), Some(Tipo::Jxl));
    }

    #[test]
    fn archivos_rotos_dan_error_no_panico() {
        let f = Path::new(".");
        for (n, b) in [("a.gif", &b"GIF89a\xff\xff\xff\xff"[..]), ("a.webp", &b"RIFF\x10\0\0\0WEBPVP8 \0\0\0\0"[..]), ("a.bmp", &b"BM\0\0\0\0\0\0\0\0\0\0\0\0\0\0"[..]),
                       ("a.svg", &b"<svg"[..]), ("a.pdf", &b"%PDF-1.4\n%%EOF"[..]), ("a.ico", &b"\0\0\x01\0\x01\0\xff\xff"[..]),
                       ("a.jxl", &b"\xff\x0a\xff\xff\xff"[..]), ("b.jxl", &b"\0\0\0\x0CJXL \r\n\x87\n"[..])] {
            match abrir(n, b, 0, f) { Some(Err(_)) => {}, Some(Ok(_)) => panic!("{n}: abrió un archivo roto"), None => panic!("{n}: no lo reconoció") }
        }
    }

    /// Variantes dañadas (cortadas, bytes cambiados, cabecera alterada) de cada archivo de prueba/formatos: Ok o un error
    /// para el usuario, nunca un pánico. Semilla fija. RECREAR_ROTOS_N cambia cuántas por archivo (por defecto 150).
    #[test]
    fn formatos_danados_no_cierran_la_app() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../prueba/formatos");
        let n: usize = std::env::var("RECREAR_ROTOS_N").ok().and_then(|v| v.parse().ok()).unwrap_or(150);
        let mut x: u64 = 0x5EED_2026_1219_0002;
        let mut az = |m: usize| -> usize { x ^= x >> 12; x ^= x << 25; x ^= x >> 27; (x.wrapping_mul(0x2545_F491_4F6C_DD1D) % m.max(1) as u64) as usize };
        let (mut ok, mut err, mut malos) = (0, 0, Vec::new());
        for e in std::fs::read_dir(&dir).unwrap() {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "py") { continue; }
            let nombre = p.file_name().unwrap().to_string_lossy().into_owned();
            let orig = std::fs::read(&p).unwrap();
            for k in 0..n {
                let mut b = orig.clone();
                match az(4) {
                    0 => { let l = az(b.len()); b.truncate(l); }
                    1 => { for _ in 0..1 + az(8) { let i = az(b.len()); b[i] = az(256) as u8; } }
                    2 => { let lim = b.len().min(400); for _ in 0..1 + az(12) { let i = az(lim); b[i] = az(256) as u8; } }
                    _ => { let i = az(b.len()); let l = az(48).min(b.len() - i); b.drain(i..i + l); }
                }
                match recrear_nucleo::entrada::atrapar(|| abrir(&nombre, &b, 0, Path::new("."))) {
                    Err(e) => malos.push(format!("{nombre} variante {k}: {}", recrear_nucleo::entrada::texto_panico(&*e))),
                    Ok(Some(Ok(a))) => { ok += 1; assert_eq!(a.im.rgba.len(), a.im.w * a.im.h * 4, "{nombre} variante {k}"); }
                    Ok(_) => err += 1,
                }
            }
        }
        println!("formatos dañados: {ok} se abren, {err} dan error o no se reconocen, {} pánicos", malos.len());
        for m in malos.iter().take(10) { println!("  {m}"); }
        assert!(malos.is_empty());
    }

    /// Los JPEG XL sin pérdidas de prueba/formatos (código suelto y en su caja) se abren igual píxel a píxel que el PNG
    /// del que salen (prueba/imagenes/openmoji_castillo.png, abierto por el núcleo).
    #[test]
    fn jxl_sin_perdidas_igual_que_el_png() {
        let d = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../prueba");
        let png = recrear_nucleo::entrada::abrir_archivo(&d.join("imagenes/openmoji_castillo.png")).unwrap();
        for n in ["castillo.jxl", "castillo_caja.jxl"] {
            let b = std::fs::read(d.join("formatos").join(n)).unwrap();
            assert_eq!(tipo(n, &b), Some(Tipo::Jxl), "{n}");
            let a = abrir(n, &b, 0, Path::new(".")).unwrap().unwrap_or_else(|e| panic!("{n}: {e}"));
            assert_eq!((a.im.w, a.im.h), (png.w, png.h), "{n}: tamaño");
            let dist = a.im.rgba.chunks_exact(4).zip(png.rgba.chunks_exact(4)).filter(|(p, q)| p != q).count();
            assert_eq!(dist, 0, "{n}: {dist} píxeles distintos del PNG");
            assert_eq!(a.im.premul, png.premul, "{n}: lo premultiplicado (la transparencia) no es lo del PNG");
            println!("{n}: {} × {} px, idéntico al PNG", a.im.w, a.im.h);
        }
    }

    #[test]
    fn svg_pequeno_se_amplia() {
        let b = br##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="12"><rect width="12" height="12" fill="#ff0000"/></svg>"##;
        let a = abrir("i.svg", b, 0, Path::new(".")).unwrap().unwrap();
        assert_eq!((a.im.w, a.im.h), (1032, 516));
        assert_eq!(a.im.rgba[..4], [255, 0, 0, 255]);
        assert_eq!(a.im.rgba[(a.im.w - 1) * 4..a.im.w * 4], [255, 255, 255, 255]);
    }
}
