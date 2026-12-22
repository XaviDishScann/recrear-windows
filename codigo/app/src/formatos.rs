//! Formatos que la app de escritorio abre además de los del núcleo (PNG, JPG, TIFF y PSD, que se abren exactamente como
//! Chrome 153): WebP, GIF, BMP e ICO (crate `image`, Rust puro), SVG (resvg) y PDF (hayro, Rust puro, una página).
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
mod muestreo;
pub use muestreo::muestreo_predeterminado;

/// Lado máximo (px) y superficie máxima de lo que se abre aquí (los mismos topes que el lector PNG del núcleo).
const LADO_MAX: usize = 1_000_000;
const PX_MAX: usize = 400_000_000;
/// SVG y PDF: superficie máxima al dibujarlos (una página A0 a 200 ppp ya es mucho más que esto).
const PX_DIBUJO: usize = 60_000_000;
/// Resolución a la que se dibuja una página PDF (y la que se guarda como ppp del documento).
pub const PPP_PDF: f64 = 200.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tipo { WebP, Gif, Bmp, Ico, Avif, Svg, Pdf }

/// Qué es el archivo, por sus primeros bytes (y por la extensión solo en SVG, que es texto).
/// None: lo abre el núcleo (PNG, JPG, TIFF, PSD…) o es un formato que el núcleo explica.
pub fn tipo(nombre: &str, b: &[u8]) -> Option<Tipo> {
    let n = nombre.to_ascii_lowercase();
    if b.len() >= 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" { return Some(Tipo::WebP); }
    if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") { return Some(Tipo::Gif); }
    if b.len() >= 14 && b.starts_with(b"BM") { return Some(Tipo::Bmp); }
    if b.len() >= 6 && (b[0..4] == [0, 0, 1, 0] || b[0..4] == [0, 0, 2, 0]) && u16::from_le_bytes([b[4], b[5]]) > 0 && (n.ends_with(".ico") || n.ends_with(".cur")) { return Some(Tipo::Ico); }
    if b.len() >= 12 && &b[4..8] == b"ftyp" && (&b[8..12] == b"avif" || &b[8..12] == b"avis") { return Some(Tipo::Avif); }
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
pub struct Abierto {
    /// Factor efectivo por eje del dibujo intermedio. Uno en imágenes raster.
    pub muestreo: u8,
    pub im: Imagen, pub paginas: usize, pub ppp: u32,
    pub texto_pdf: Option<recrear_texto::pdf::TextoPag>,
    pub fuentes_pdf: Vec<String>,
}

/// Abre el archivo si es uno de estos formatos. None si no lo es (entonces lo abre el núcleo).
/// `pagina`: la página de un PDF (desde 0). `fuentes`: la carpeta de fuentes libres (para dibujar el texto de un PDF que
/// no trae sus fuentes con las mismas medidas que tendrá al editarlo).
pub fn abrir(nombre: &str, b: &[u8], pagina: usize, fuentes: &Path) -> Option<Result<Abierto, String>> {
    abrir_con_muestreo(nombre, b, pagina, fuentes, muestreo_predeterminado())
}

/// Elegir la integración de cobertura por apertura, sin cambiar el entorno de otros hilos.
pub fn abrir_con_muestreo(nombre: &str, b: &[u8], pagina: usize, fuentes: &Path, nivel: u8) -> Option<Result<Abierto, String>> {
    let t = tipo(nombre, b)?;
    let r = match t {
        Tipo::WebP => raster(b, image::ImageFormat::WebP),
        Tipo::Gif => raster(b, image::ImageFormat::Gif),
        Tipo::Bmp => raster(b, image::ImageFormat::Bmp),
        Tipo::Ico => raster(b, image::ImageFormat::Ico),
        Tipo::Avif => Err("es una imagen AVIF, que la versión de escritorio todavía no abre. Expórtala como PNG o JPG.".to_string()),
        Tipo::Svg => svg(b, nivel).map(|(w, h, premul, muestreo)| Abierto { muestreo, im: de_premul(w, h, premul), paginas: 1, ppp: 0, texto_pdf: None, fuentes_pdf: Vec::new() }),
        Tipo::Pdf => return Some(pdf(b, pagina, fuentes, nivel).map_err(|e| format!("No pude abrir «{nombre}»: {e}"))),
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

pub(crate) fn png_rgb(b:&[u8])->Result<Imagen,String>{
    if !b.starts_with(b"\x89PNG\r\n\x1a\n") || b.get(24..26)!=Some(&[8,2]) {
        return Err("Se requiere un PNG RGB de 8 bits por canal.".into());
    }
    let a=raster(b,image::ImageFormat::Png)?;
    if a.im.premul.is_some(){return Err("Para transparencias usa la apertura normal.".into());}
    Ok(a.im)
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
    Ok(Abierto { muestreo: 1, im: de_rgba(w, h, rgba.into_raw()), paginas: 1, ppp: 0, texto_pdf: None, fuentes_pdf: Vec::new() })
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
fn svg(b: &[u8], nivel: u8) -> Result<(usize, usize, Vec<u8>, u8), String> {
    use resvg::{tiny_skia, usvg};
    // El mapa de selección utiliza las dimensiones exactas de la partición.
    // Ampliarla al mínimo de previsualización desalinearía los grupos pequeños.
    if let Some(b) = crate::bloques::leer(b) {
        let (w,h)=(b.w as usize,b.h as usize);
        comprobar_tam(w,h)?;
        let factor=muestreo::factor(w,h,nivel);
        let pm=b.pintar(b.w*factor as u32,b.h*factor as u32,false)?;
        return Ok((w,h,muestreo::reducir(pm,w,h,factor)?,factor))
    }
    let datos: Vec<u8> = fnuc::svgz(b).map(String::into_bytes).unwrap_or_else(|| b.to_vec());
    let fr = usvg::FontdbResolver::system();
    let res = usvg::Resolvers { font: &fr, ..usvg::Resolvers::default() };
    let t = usvg::Tree::from_data(&datos, &usvg::Options::default(), &res).map_err(|e| format!("el SVG no es válido ({e})"))?;
    let s = t.size(); let (w0, h0) = (s.width() as f64, s.height() as f64);
    if !(w0.is_finite() && h0.is_finite()) || w0 <= 0.0 || h0 <= 0.0 { return Err("el SVG no tiene tamaño".into()); }
    let k = escala_dibujo(w0, h0, 1024.0);
    let (w, h) = (((w0 * k).ceil() as usize).max(1), ((h0 * k).ceil() as usize).max(1));
    comprobar_tam(w, h)?;
    let factor = muestreo::factor(w, h, nivel);
    let (mw, mh) = (w * factor as usize, h * factor as usize);
    let mut pm = tiny_skia::Pixmap::new(mw as u32, mh as u32).ok_or("no hay memoria para dibujar el SVG")?;
    resvg::render(&t, tiny_skia::Transform::from_scale(mw as f32 / w0 as f32, mh as f32 / h0 as f32), &mut pm.as_mut());
    Ok((w, h, muestreo::reducir(pm.take(), w, h, factor)?, factor))
}

/// Una página de un PDF, dibujada a PPP_PDF (o menos si no cabe) con hayro.
fn pdf(b: &[u8], pagina: usize, fuentes: &Path, nivel: u8) -> Result<Abierto, String> {
    let doc = recrear_texto::pdf::abrir(b.to_vec()).ok_or("el PDF está dañado, cifrado o no es un PDF")?;
    let n = recrear_texto::pdf::n_paginas(&doc);
    if n == 0 { return Err("el PDF no tiene páginas".into()); }
    let i = pagina.min(n - 1);
    let (pw, ph) = { let p = doc.pages().get(i).ok_or("la página no existe")?; let (a, b) = p.render_dimensions(); (a as f64, b as f64) };
    if !(pw.is_finite() && ph.is_finite()) || pw <= 0.0 || ph <= 0.0 { return Err("la página no tiene tamaño".into()); }
    let mut esc = PPP_PDF / 72.0;
    if (pw * esc).ceil() * (ph * esc).ceil() > PX_DIBUJO as f64 { esc *= (PX_DIBUJO as f64 / ((pw * esc).ceil() * (ph * esc).ceil())).sqrt() * 0.999; }
    // Hayro y Vello CPU representan los lados con u16. Una página muy
    // alargada puede rebasarlo aun cuando su superficie sea pequeña.
    if pw.max(ph) * esc > u16::MAX as f64 {
        return Err(format!(
            "la página del PDF supera los {} px por lado a {:.1} ppp. Divídela en páginas más cortas para conservar el detalle.",
            u16::MAX, esc * 72.0
        ));
    }
    comprobar_tam((pw * esc).ceil() as usize, (ph * esc).ceil() as usize)?;
    let cat = recrear_texto::fuentes::Catalogo::cargar(fuentes);
    let factor = muestreo::factor((pw * esc).ceil() as usize, (ph * esc).ceil() as usize, nivel);
    let (mw, mh, datos) = recrear_texto::pdf::dibujar_muestreado(&doc, i, esc, &cat, factor)
        .ok_or("no pude dibujar la página")?;
    let (w, h) = (mw / factor as usize, mh / factor as usize);
    let rgba = muestreo::reducir(datos, w, h, factor)?;
    comprobar_tam(w, h)?;
    // Conservar los tramos de la misma página, a la escala exacta usada al pintarla.
    // Un fallo al leer la capa opcional no debe impedir abrir la imagen ni usar OCR.
    let texto_pdf = recrear_texto::pdf::texto_directo(&doc, i, esc, &cat);
    let fuentes_pdf = entrada::atrapar(|| recrear_texto::pdf::fuentes_declaradas(&doc, i)).unwrap_or_default();
    Ok(Abierto { muestreo: factor, im: de_rgba(w, h, rgba), paginas: n, ppp: (esc * 72.0).round() as u32, texto_pdf, fuentes_pdf })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn png_numerico_conserva_canales_y_rechaza_otras_profundidades() {
        let mut b=Vec::new();
        {
            let mut e=png::Encoder::new(&mut b,2,1);
            e.set_color(png::ColorType::Rgb);
            e.set_depth(png::BitDepth::Eight);
            e.set_source_gamma(png::ScaledFloat::new(1.0));
            e.write_header().unwrap().write_image_data(&[0,72,192,48,0,255]).unwrap();
        }
        let imagen=png_rgb(&b).unwrap();
        assert_eq!(imagen.rgba,[0,72,192,255,48,0,255,255]);
        assert!(png_rgb(&b[..17]).is_err());
        b[24]=16;
        assert!(png_rgb(&b).is_err());
    }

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
    fn pdf_alargado_no_se_recorta_en_silencio() {
        let mut b = include_bytes!("../comprobar/documento.pdf").to_vec();
        let i = b.windows(7).position(|v| v == b"595 842").unwrap();
        b[i..i + 7].copy_from_slice(b"25000 1");
        let mensaje = pdf(&b, 0, Path::new("."), 1).err().expect("PDF sin recortar");
        assert!(mensaje.contains("65535"), "{mensaje}");
    }

    #[test]
    fn integra_un_borde_transparente_sin_halo_oscuro() {
        let b = br##"<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="2"><rect width="0.5" height="2" fill="#ff0000"/></svg>"##;
        let a = abrir_con_muestreo("borde.svg", b, 0, Path::new("."), 4).unwrap().unwrap();
        assert_eq!((a.im.w, a.im.h), (1024, 2));
        assert_eq!(a.im.rgba[..4], [255, 127, 127, 255]);
        assert_eq!(a.im.rgba[4..8], [255, 255, 255, 255]);
        assert_eq!(a.im.premul.unwrap()[..4], [128, 0, 0, 128]);
    }

    #[test]
    fn el_nivel_vectorial_no_cambia_un_raster() {
        let b = include_bytes!("../comprobar/castillo.webp");
        let abrir = |nivel| abrir_con_muestreo("foto.webp", b, 0, Path::new("."), nivel).unwrap().unwrap();
        let (a, b) = (abrir(1), abrir(8));
        assert_eq!((a.muestreo, b.muestreo), (1, 1));
        assert_eq!(a.im.rgba, b.im.rgba);
    }

    #[test]
    fn reconoce_por_contenido() {
        assert_eq!(tipo("x.bin", b"GIF89a\x01\x00\x01\x00"), Some(Tipo::Gif));
        assert_eq!(tipo("x", b"RIFF\0\0\0\0WEBPVP8 "), Some(Tipo::WebP));
        assert_eq!(tipo("x.png", b"\x89PNG\r\n\x1a\n"), None);
        assert_eq!(tipo("a.svg", b"  <svg xmlns='http://www.w3.org/2000/svg'/>"), Some(Tipo::Svg));
        assert_eq!(tipo("a.pdf", b"%PDF-1.7\n"), Some(Tipo::Pdf));
    }

    #[test]
    fn archivos_rotos_dan_error_no_panico() {
        let f = Path::new(".");
        for (n, b) in [("a.gif", &b"GIF89a\xff\xff\xff\xff"[..]), ("a.webp", &b"RIFF\x10\0\0\0WEBPVP8 \0\0\0\0"[..]), ("a.bmp", &b"BM\0\0\0\0\0\0\0\0\0\0\0\0\0\0"[..]),
                       ("a.svg", &b"<svg"[..]), ("a.pdf", &b"%PDF-1.4\n%%EOF"[..]), ("a.ico", &b"\0\0\x01\0\x01\0\xff\xff"[..])] {
            match abrir(n, b, 0, f) { Some(Err(_)) => {}, Some(Ok(_)) => panic!("{n}: abrió un archivo roto"), None => panic!("{n}: no lo reconoció") }
        }
    }

    /// Variantes dañadas (cortadas, bytes cambiados, cabecera alterada) de cada formato de la app. Ok o un error
    /// para el usuario, nunca un pánico. Semilla fija. RECREAR_ROTOS_N cambia cuántas por archivo (por defecto 150).
    #[test]
    fn formatos_danados_no_cierran_la_app() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("comprobar");
        let n: usize = std::env::var("RECREAR_ROTOS_N").ok().and_then(|v| v.parse().ok()).unwrap_or(150);
        let mut x: u64 = 0x5EED_2026_1219_0002;
        let mut az = |m: usize| -> usize { x ^= x >> 12; x ^= x << 25; x ^= x >> 27; (x.wrapping_mul(0x2545_F491_4F6C_DD1D) % m.max(1) as u64) as usize };
        let (mut ok, mut err, mut malos) = (0, 0, Vec::new());
        for e in std::fs::read_dir(&dir).unwrap() {
            let p = e.unwrap().path();
            if !matches!(p.extension().and_then(|x| x.to_str()), Some("webp" | "tif" | "svg" | "pdf")) { continue; }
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

    #[test]
    fn svg_pequeno_se_amplia() {
        let b = br##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="12"><rect width="12" height="12" fill="#ff0000"/></svg>"##;
        let a = abrir("i.svg", b, 0, Path::new(".")).unwrap().unwrap();
        assert_eq!((a.im.w, a.im.h), (1032, 516));
        assert_eq!(a.im.rgba[..4], [255, 0, 0, 255]);
        assert_eq!(a.im.rgba[(a.im.w - 1) * 4..a.im.w * 4], [255, 255, 255, 255]);
    }
}
