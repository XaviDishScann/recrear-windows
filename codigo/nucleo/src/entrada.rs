//! Abrir un PNG o JPG como lo abre la app: decodificado y pintado sobre blanco (drawImage en un lienzo blanco).
//! Mezcla sobre blanco comprobada contra Chrome 153 en las 65.536 parejas (valor, alfa): sale = mul255(v, a) + 255 − a.
/// `premul`: los píxeles premultiplicados si la imagen tiene transparencia (los usa el motor anterior al reescalar).
/// `ori`: orientación EXIF ya aplicada (1 = ninguna).
pub struct Imagen { pub w: usize, pub h: usize, pub rgba: Vec<u8>, pub jpeg: bool, pub premul: Option<Vec<u8>>, pub ori: u16 }

#[inline] fn mul255(a: u32, b: u32) -> u32 { let p = a * b + 128; (p + (p >> 8)) >> 8 }

pub fn sobre_blanco(rgba: &mut [u8]) {
    for px in rgba.chunks_exact_mut(4) {
        let a = px[3] as u32; if a == 255 { continue; }
        for k in 0..3 { px[k] = (mul255(px[k] as u32, a) + 255 - a) as u8; }
        px[3] = 255;
    }
}

/// Abre un archivo como la app web en Chrome 153: decodifica con el lector de Chrome (chrome_dec) y marca `jpeg`
/// por el NOMBRE del archivo, como la app (`/\.jpe?g$/i`), no por el contenido.
/// El error ya viene redactado para el usuario.
pub fn abrir_archivo(ruta: &std::path::Path) -> Result<Imagen, String> {
    let nombre = ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let bytes = std::fs::read(ruta).map_err(|e| format!("No pude leer «{nombre}»: {e}"))?;
    abrir_con_nombre(&nombre, &bytes)
}

pub fn abrir_con_nombre(nombre: &str, bytes: &[u8]) -> Result<Imagen, String> {
    use crate::formatos::{self, Tipo};
    let n = nombre.to_ascii_lowercase();
    let pdf_svg = || format!("No pude abrir «{nombre}»: los PDF y SVG todavía no se abren en la versión de escritorio.");
    // loadFile de la app: primero lo que el archivo es por sus primeros bytes (fmtSniff), no por su extensión
    let tipo = formatos::sniff(bytes);
    match tipo {
        Tipo::Gzip => return Err(match formatos::svgz(bytes) { Some(_) => pdf_svg(), None => format!("No pude abrir «{nombre}»: es un archivo comprimido (.gz) que no es un SVG. Descomprímelo y sube lo de dentro.") }),
        Tipo::Psd => return match formatos::psd(bytes) {
            // la app la convierte en un PNG y lo abre como cualquier PNG: mismos píxeles, opacos
            Some((w, h, rgba)) => Ok(Imagen { w, h, rgba, jpeg: false, premul: None, ori: 1 }),
            None => Err(format!("No pude abrir «{nombre}»: {}", Tipo::Psd.guia().unwrap())),
        },
        Tipo::Heic | Tipo::Jxl => {}
        t => if let Some(g) = t.guia() { return Err(format!("No pude abrir «{nombre}»: {g}")); }
    }
    if tipo == Tipo::Pdf || tipo == Tipo::Svg || n.ends_with(".pdf") || n.ends_with(".svg") || n.ends_with(".svgz") || bytes.trim_ascii_start().starts_with(b"<") {
        return Err(pdf_svg());
    }
    // TIFF: Chrome no lo abre; la app lo decodifica con UTIF.js (tiffOpen). Un .tif que en realidad es PNG o JPG lo abre
    // el navegador como siempre, y si no puede, también pasa a UTIF.js
    let es_tif = n.ends_with(".tif") || n.ends_with(".tiff");
    if tipo == Tipo::Tiff || es_tif {
        if tipo != Tipo::Tiff { if let Ok(d) = crate::chrome_dec::abrir(bytes) { return Ok(Imagen { w: d.w, h: d.h, rgba: d.rgba, jpeg: false, premul: d.premul, ori: d.ori }); } }
        return match crate::tiff_utif::abrir(bytes) {
            Ok((w, h, rgba)) => Ok(Imagen { w, h, rgba, jpeg: false, premul: None, ori: 1 }),
            Err(e) if e == "raw" => Err(format!("No pude abrir «{nombre}»: es un TIFF de cámara (RAW o DNG), que la versión de escritorio todavía no abre. Guárdalo como TIFF sin compresión o LZW, o como PNG.")),
            Err(_) => Err(format!("No pude abrir «{nombre}». Prueba con PNG, JPG, TIFF, PDF, WebP o SVG.")),
        };
    }
    if tipo == Tipo::Heic || tipo == Tipo::Jxl {
        // la app prueba si el navegador la abre y, si no, explica qué hacer
        return crate::chrome_dec::abrir(bytes).map(|d| Imagen { w: d.w, h: d.h, rgba: d.rgba, jpeg: n.ends_with(".jpg") || n.ends_with(".jpeg"), premul: d.premul, ori: d.ori })
            .map_err(|_| format!("No pude abrir «{nombre}»: {}", tipo.guia().unwrap()));
    }
    match crate::chrome_dec::abrir(bytes) {
        Ok(d) => Ok(Imagen { w: d.w, h: d.h, rgba: d.rgba, jpeg: n.ends_with(".jpg") || n.ends_with(".jpeg"), premul: d.premul, ori: d.ori }),
        Err(motivo) => Err(format!("No pude abrir «{nombre}» ({motivo}). Prueba con PNG, JPG, TIFF, PDF, WebP o SVG.")),
    }
}

/// Lector antiguo (sin el comportamiento exacto de Chrome); se conserva sólo para comparar.
pub fn abrir(bytes: &[u8]) -> Result<Imagen, String> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) { png_rgba(bytes) }
    else if bytes.starts_with(&[0xFF, 0xD8]) { jpg_rgba(bytes) }
    else { Err("formato no reconocido (por ahora PNG y JPG)".into()) }
}

fn png_rgba(bytes: &[u8]) -> Result<Imagen, String> {
    let mut d = png::Decoder::new(std::io::Cursor::new(bytes));
    d.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16 | png::Transformations::ALPHA);
    let mut r = d.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; r.output_buffer_size().ok_or("PNG demasiado grande")?];
    let info = r.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let (w, h) = (info.width as usize, info.height as usize);
    let n = w * h;
    let mut rgba = vec![0u8; n * 4];
    match info.color_type {
        png::ColorType::Rgba => rgba.copy_from_slice(&buf[..n * 4]),
        png::ColorType::GrayscaleAlpha => for i in 0..n { let g = buf[2 * i]; rgba[4 * i] = g; rgba[4 * i + 1] = g; rgba[4 * i + 2] = g; rgba[4 * i + 3] = buf[2 * i + 1]; },
        png::ColorType::Rgb => for i in 0..n { rgba[4 * i..4 * i + 3].copy_from_slice(&buf[3 * i..3 * i + 3]); rgba[4 * i + 3] = 255; },
        png::ColorType::Grayscale => for i in 0..n { let g = buf[i]; rgba[4 * i] = g; rgba[4 * i + 1] = g; rgba[4 * i + 2] = g; rgba[4 * i + 3] = 255; },
        c => return Err(format!("PNG con color {c:?}")),
    }
    sobre_blanco(&mut rgba);
    Ok(Imagen { w, h, rgba, jpeg: false, premul: None, ori: 1 })
}

fn jpg_rgba(bytes: &[u8]) -> Result<Imagen, String> {
    let img: turbojpeg::Image<Vec<u8>> = turbojpeg::decompress(bytes, turbojpeg::PixelFormat::RGBA).map_err(|e| e.to_string())?;
    Ok(Imagen { w: img.width, h: img.height, rgba: img.pixels, jpeg: true, premul: None, ori: 1 })
}

thread_local! { static CALLADO: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }

/// Ejecuta `f` atrapando un pánico sin que su aviso salga por la consola, solo en este hilo.
/// El gancho se instala una vez para todo el programa y deja pasar los pánicos de los demás hilos. (Antes cada llamada
/// cambiaba el gancho global y lo restauraba: dos recreaciones a la vez, o un pánico de otro hilo, se pisaban.)
pub fn atrapar<R>(f: impl FnOnce() -> R) -> std::thread::Result<R> {
    static GANCHO: std::sync::Once = std::sync::Once::new();
    GANCHO.call_once(|| {
        let previo = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |i| if !CALLADO.with(|c| c.get()) { previo(i) }));
    });
    let antes = CALLADO.with(|c| c.replace(true));
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    CALLADO.with(|c| c.set(antes));
    r
}

/// El texto de un pánico, si lo trae.
pub fn texto_panico(e: &(dyn std::any::Any + Send)) -> String {
    e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default()
}

/// Recrea sin que un fallo interno cierre el programa: cualquier error sale como un mensaje para el usuario.
/// La app web también falla cuando la imagen no deja ninguna tinta (p. ej. 1×1 px); aquí se explica.
pub fn recrear(nombre: &str, im: &Imagen, opts: &crate::nucleo::Opts) -> Result<crate::nucleo::Result_, String> {
    if im.w == 0 || im.h == 0 || im.rgba.len() < im.w * im.h * 4 { return Err(format!("No pude recrear «{nombre}»: la imagen no tiene tamaño.")); }
    let r = atrapar(|| crate::nucleo::analyze(&im.rgba, im.w, im.h, opts));
    r.map_err(|e| {
        let det = texto_panico(&*e);
        if e.is::<crate::nucleo::SinTintas>() { format!("No pude recrear «{nombre}»: la imagen mide {}×{} px y es demasiado pequeña o uniforme para separar sus colores.", im.w, im.h) }
        else { format!("No pude recrear «{nombre}» por un fallo interno ({det}). Si se repite, dime este mensaje.") }
    })
}

/// El motor anterior de la app web (recreateOld → recreateExact), sin que un fallo interno cierre el programa.
/// `bytes` = el archivo tal cual (los JPG los vuelve a leer como Chrome).
pub fn recrear_anterior(nombre: &str, im: &Imagen, bytes: Option<Vec<u8>>) -> Result<crate::escena_ant::RecAnt, String> {
    if im.w == 0 || im.h == 0 || im.rgba.len() < im.w * im.h * 4 { return Err(format!("No pude recrear «{nombre}»: la imagen no tiene tamaño.")); }
    let r = atrapar(|| {
        let img = crate::teselas::Px { w: im.w, h: im.h, d: im.premul.clone().unwrap_or_else(|| im.rgba.clone()) };
        let mut c = crate::teselas::CacheCc::nueva(img, if im.jpeg { bytes } else { None }, im.ori);
        c.setup(false, false);
        let nj = { let l = nombre.to_lowercase(); l.ends_with(".jpg") || l.ends_with(".jpeg") };
        let mut an = crate::anterior::Anterior::nuevo(c, nj, crate::anterior::Ajustes::default());
        crate::escena_ant::recrear(&mut an)
    });
    r.map_err(|e| {
        let det = texto_panico(&*e);
        format!("No pude recrear «{nombre}» ni con el motor anterior ({det}). Si se repite, dime este mensaje.")
    })
}
