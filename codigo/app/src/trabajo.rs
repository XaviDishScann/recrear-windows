//! Lo que hacen los botones, sin interfaz: abrir, recrear y exportar.
//! La ventana (app.rs) y su prueba real llaman a estas mismas funciones.
//!
//! «Recrear» da siempre una recreación 1:1 con el Original: las formas editables (las mismas que la app web, byte a byte)
//! y encima la capa «Corrección exacta» (precision::exacta_robusta) con el color exacto de cada píxel que las formas no
//! clavan y de cada píxel por el que pasa un borde. Así la recreación tiene 0 píxeles distintos del Original pintada por
//! la app y también abierta en otro programa, que suavice los bordes a su manera.
use recrear_nucleo::{entrada, escena_ant, exportar, nucleo, pintor, precision, svg};
use std::sync::Arc;

/// Las extensiones que ofrece el diálogo «Abrir». Soltar un archivo abre cualquiera: se reconoce por su contenido.
pub const EXTENSIONES: &[&str] = &["png", "jpg", "jpeg", "pdf", "svg", "svgz", "webp", "gif", "bmp", "ico", "tif", "tiff", "psd"];
/// Los formatos, para el texto de la zona de soltar.
pub const FORMATOS: &str = "PNG, JPG, PDF, SVG, WebP, GIF, BMP, TIFF o PSD";

/// `dpi`: la resolución que guarda el archivo (0 si no la trae), como dpiOf de la app; en un PDF, la del dibujo.
/// `pagina` y `paginas`: la página abierta (desde 0) y cuántas tiene el archivo (1 salvo en un PDF).
pub struct Documento { pub nombre: String, pub ruta: std::path::PathBuf, pub im: entrada::Imagen, pub dpi: u32, pub pagina: usize, pub paginas: usize }

/// La escena editable de la recreación, para el paquete .zip y para editar.
pub enum Escena { Fiel(Arc<nucleo::Result_>), Anterior(Arc<escena_ant::Escena>) }

#[derive(Clone, Copy, PartialEq, Debug)]
/// `Ninguno`: ningún motor pudo (p. ej. una imagen de 1 × 1 px): la recreación es el fondo y la capa de corrección.
pub enum Motor { Fiel, Planas, Anterior, Ninguno }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Modo {
    /// solo las formas, como la app web (sin corrección)
    Formas,
    /// formas + corrección exacta: 1:1 al momento
    Exacta,
    /// «Precisión máxima»: afina los contornos y luego corrige (más lento, menos píxeles corregidos)
    Afinada,
}

pub struct Recreacion {
    /// SVG de la recreación (con la capa «Corrección exacta» si el modo la lleva)
    pub svg: Vec<u8>,
    /// la recreación pintada a tamaño real, RGBA
    pub pintado: Vec<u8>,
    /// % de píxeles iguales al Original con todo, y solo con las formas editables
    pub nota: f64,
    pub nota_formas: f64,
    pub tintas: usize,
    pub piezas: usize,
    /// píxeles que lleva la capa «Corrección exacta»
    pub corregidos: usize,
    pub ms: u128,
    pub modo: Modo,
    pub motor: Motor,
    /// píxeles distintos del Original al volver a pintar la recreación entera (lienzo y SVG): 0 en una recreación 1:1.
    /// Motor fiel: el SVG se vuelve a pintar de verdad (2 decimales, tramos rectos). Motor anterior y «solo corrección»:
    /// es la cuenta del lienzo; la capa de corrección cubre cada píxel por el que pasa un borde con un rectángulo entero,
    /// así que cualquier programa pinta esos píxeles igual. Lo comprueba con resvg `prueba_1a1` (fase3.py, los dos motores).
    pub quedan: usize,
    pub quedan_svg: usize,
    /// si el motor fiel no pudo y se usó el anterior, por qué
    pub aviso: Option<String>,
    pub escena: Option<Escena>,
    /// la escena con la capa «Corrección exacta» (para que la capa de texto editable sin cambios sea idéntica al Original)
    pub exacta: Option<Arc<precision::Escena>>,
}

pub fn abrir(ruta: &std::path::Path) -> Result<Documento, String> { abrir_pagina(ruta, 0) }

/// Abre el archivo (la página `pagina` si es un PDF). PNG, JPG, TIFF y PSD los abre el núcleo como Chrome 153; PDF, SVG,
/// WebP, GIF, BMP e ICO, `formatos`. El archivo se lee una sola vez.
pub fn abrir_pagina(ruta: &std::path::Path, pagina: usize) -> Result<Documento, String> {
    let nombre = ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let bytes = std::fs::read(ruta).map_err(|e| format!("No pude leer «{nombre}»: {e}"))?;
    if let Some(r) = crate::formatos::abrir(&nombre, &bytes, pagina, &carpetas_texto().0) {
        let a = r?;
        let pagina = pagina.min(a.paginas.saturating_sub(1));
        return Ok(Documento { nombre, ruta: ruta.to_path_buf(), im: a.im, dpi: a.ppp, pagina, paginas: a.paginas.max(1) });
    }
    let im = entrada::abrir_con_nombre(&nombre, &bytes)?;
    let dpi = exportar::dpi_de(&bytes[..bytes.len().min(262144)]);
    Ok(Documento { nombre, ruta: ruta.to_path_buf(), im, dpi, pagina: 0, paginas: 1 })
}

fn distintos(a: &[u8], b: &[u8]) -> usize { a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(p, q)| p[..3] != q[..3]).count() }

pub fn recrear(d: &Documento, motor: Motor, modo: Modo) -> Result<Recreacion, String> {
    let t0 = std::time::Instant::now();
    if motor != Motor::Anterior {
        let o = nucleo::Opts { jpeg: d.im.jpeg, tol_poli: 0.02, nb: 8, planas: motor == Motor::Planas };
        match entrada::recrear(&d.nombre, &d.im, &o) {
            Ok(r) => return Ok(fiel(d, r, motor, modo, t0)),
            Err(e) => match anterior(d, modo, t0) {
                Ok(mut r) => { r.aviso = Some(format!("{e} Usé el motor anterior.")); return Ok(r); }
                Err(_) if modo != Modo::Formas => return Ok(solo_correccion(d, t0, e)),
                Err(e2) => return Err(e2),
            },
        }
    }
    match anterior(d, modo, t0) { Err(e) if modo != Modo::Formas => Ok(solo_correccion(d, t0, e)), r => r }
}

/// Cuando ningún motor puede (una imagen de 1 × 1 px, por ejemplo): el fondo con el color más repetido y todo lo demás
/// en la capa «Corrección exacta». Sigue siendo 1:1 con el Original.
fn solo_correccion(d: &Documento, t0: std::time::Instant, por_que: String) -> Recreacion {
    let (w, h, orig) = (d.im.w, d.im.h, &d.im.rgba);
    let mut cuenta: std::collections::HashMap<[u8; 3], usize> = std::collections::HashMap::new();
    for p in orig.chunks_exact(4) { *cuenta.entry([p[0], p[1], p[2]]).or_insert(0) += 1; }
    let bg = cuenta.iter().max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0))).map(|(c, _)| *c).unwrap_or([255, 255, 255]);
    let mut pintado: Vec<u8> = std::iter::repeat([bg[0], bg[1], bg[2], 255]).take(w * h).flatten().collect();
    let hex = format!("#{:02X}{:02X}{:02X}", bg[0], bg[1], bg[2]);
    let n = |v: usize| recrear_nucleo::jsm::num_str(v as f64);
    let base = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\">\n<rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"{}\"/>\n</svg>\n", n(w), n(h), n(w), n(h), n(w), n(h), hex);
    let nota_formas = pintor::nota(&pintado, orig, 0.0, true);
    let ex = precision::exacta_robusta(&pintado, orig, w, h);
    let corregidos = ex.iter().map(|e| e.1.chunks(3).map(|r| r[2] as usize).sum::<usize>()).sum();
    precision::aplicar_exacta(&mut pintado, w, &ex);
    let q = distintos(&pintado, orig);
    Recreacion { svg: precision::svg_con_exacta(&base, &ex).into_bytes(), nota: pintor::nota(&pintado, orig, 0.0, true), pintado, nota_formas, tintas: 1, piezas: 0, corregidos,
        ms: t0.elapsed().as_millis(), modo: Modo::Exacta, motor: Motor::Ninguno, quedan: q, quedan_svg: q,
        exacta: None, aviso: Some(if cuenta.len() <= 1 || w * h <= 4 {
            "La imagen es tan pequeña o de un solo color que no tiene formas que separar: la recreé como un fondo de color más la capa de corrección exacta.".to_string()
        } else {
            format!("Ningún motor encontró formas en esta imagen, así que va entera en la capa de corrección exacta. ({})", por_que.trim())
        }), escena: None }
}

fn fiel(d: &Documento, r: nucleo::Result_, motor: Motor, modo: Modo, t0: std::time::Instant) -> Recreacion {
    let orig = &d.im.rgba;
    let (tintas, n) = (r.tintas, r.elements.len());
    if modo == Modo::Formas {
        let mut s = Vec::new(); let _ = svg::scene_svg_en(&r, &mut s);
        let pintado = pintor::pintar(&r); let nota = pintor::nota(&pintado, orig, 0.0, true);
        let q = distintos(&pintado, orig);
        return Recreacion { svg: s, pintado, nota, nota_formas: nota, tintas, piezas: n, corregidos: 0, ms: t0.elapsed().as_millis(), modo, motor, exacta: None, quedan: q, quedan_svg: q, aviso: None, escena: Some(Escena::Fiel(Arc::new(r))) };
    }
    let mut sc = precision::Escena::de(&r);
    let base0 = precision::pintar(&sc, false);
    let nota_formas = pintor::nota(&base0, orig, 0.0, true);
    // «Afinar contornos»: el afinado de «Precisión máxima» antes de corregir
    let base = if modo == Modo::Afinada { precision::precision_maxima(&mut sc, orig, 0.0); sc.exacta.clear(); precision::pintar(&sc, false) } else { base0 };
    sc.exacta = precision::exacta_robusta(&base, orig, sc.w, sc.h);
    let corregidos = sc.exacta.iter().map(|e| e.1.chunks(3).map(|r| r[2] as usize).sum::<usize>()).sum();
    let (pintado, como_svg) = precision::pintar_ambos(&sc);
    let nota = pintor::nota(&pintado, orig, 0.0, true);
    let (quedan, quedan_svg) = (distintos(&pintado, orig), distintos(&como_svg, orig));
    Recreacion { svg: sc.svg().into_bytes(), pintado, nota, nota_formas, tintas, piezas: sc.piezas.len(), corregidos, ms: t0.elapsed().as_millis(), modo, motor,
        quedan, quedan_svg, aviso: None, escena: Some(Escena::Fiel(Arc::new(r))), exacta: Some(Arc::new(sc)) }
}

fn anterior(d: &Documento, modo: Modo, t0: std::time::Instant) -> Result<Recreacion, String> {
    let bytes = if d.im.jpeg { std::fs::read(&d.ruta).ok() } else { None };
    let ra = entrada::recrear_anterior(&d.nombre, &d.im, bytes)?;
    let (w, h, orig) = (d.im.w, d.im.h, &d.im.rgba);
    let mut pintado = escena_ant::paint_rec_scene(&ra.sc, w, h);
    let nota_formas = pintor::nota(&pintado, orig, 0.0, true);
    let mut s = escena_ant::scene_svg(&ra.sc, false);
    let mut corregidos = 0;
    if modo != Modo::Formas {
        let ex = precision::exacta_robusta(&pintado, orig, w, h);
        corregidos = ex.iter().map(|e| e.1.chunks(3).map(|r| r[2] as usize).sum::<usize>()).sum();
        precision::aplicar_exacta(&mut pintado, w, &ex);
        s = precision::svg_con_exacta(&s, &ex);
    }
    let nota = pintor::nota(&pintado, orig, 0.0, true);
    let q = distintos(&pintado, orig);
    let piezas = escena_ant::live_els(&ra.sc).len(); let tintas = ra.sc.palette.len();
    Ok(Recreacion { svg: s.into_bytes(), pintado, nota, nota_formas, tintas, piezas, corregidos, ms: t0.elapsed().as_millis(), modo, motor: Motor::Anterior,
        quedan: q, quedan_svg: q, aviso: None, escena: Some(Escena::Anterior(Arc::new(ra.sc))), exacta: None })
}

/// Vista «Diferencias» (regla de edMeasure de la app, tolerancia 0): un píxel cuenta si algún canal difiere. Se pinta
/// opaco en rojo (229,36,59) si el Original es más oscuro (falta tinta en la recreación) o en azul (0,150,205) si es más
/// claro (sobra); lo que coincide se aclara al 30 % para que lo distinto salte a la vista. Devuelve la imagen y cuántos
/// difieren. En paralelo por filas: el resultado no depende del número de hilos.
pub fn diferencias(original: &[u8], rec: &[u8]) -> (Vec<u8>, usize) {
    use rayon::prelude::*;
    let mut o = rec.to_vec();
    let y = |p: &[u8]| (p[0] as u32 * 77 + p[1] as u32 * 150 + p[2] as u32 * 29) >> 8;
    const TROZO: usize = 4 * 16384;
    let n = o.par_chunks_mut(TROZO).zip(original.par_chunks(TROZO)).map(|(qo, ao)| {
        let mut n = 0usize;
        for (q, a) in qo.chunks_exact_mut(4).zip(ao.chunks_exact(4)) {
            if a[..3] == q[..3] {
                for k in 0..3 { q[k] = 255 - ((255 - q[k] as u32) * 3 / 10) as u8; }
                continue;
            }
            n += 1;
            let c: [u8; 3] = if y(a) < y(q) { [229, 36, 59] } else { [0, 150, 205] };
            q[..3].copy_from_slice(&c);
        }
        n
    }).sum();
    (o, n)
}

/// El paquete editable (.zip) de la app: recreacion.svg, .html, recrear_cairo.py, plantilla.json, escena.json y la
/// versión limpia, con los mismos bytes que «Descargar todo (.zip)» de la app web (sin la capa de corrección).
pub fn zip(d: &Documento, r: &Recreacion) -> Option<(String, Vec<u8>)> {
    let creado = exportar::ahora_iso();
    let z = match r.escena.as_ref()? {
        Escena::Fiel(e) => exportar::zip(e, &d.nombre, d.dpi, &creado),
        Escena::Anterior(sc) => exportar::zip_anterior(sc, &d.nombre, d.dpi, &creado),
    };
    Some((exportar::nombre_zip(&d.nombre), z))
}

/// Un RGBA cualquiera como PNG.
pub fn png_rgba(w: usize, h: usize, rgba: &[u8]) -> Result<Vec<u8>, String> {
    let mut o = Vec::new();
    { let mut e = png::Encoder::new(&mut o, w as u32, h as u32); e.set_color(png::ColorType::Rgba); e.set_depth(png::BitDepth::Eight);
      let mut wr = e.write_header().map_err(|e| e.to_string())?; wr.write_image_data(rgba).map_err(|e| e.to_string())?; }
    Ok(o)
}

/// La recreación pintada como PNG del tamaño del Original.
pub fn png(d: &Documento, r: &Recreacion) -> Result<Vec<u8>, String> {
    let mut o = Vec::new();
    { let mut e = png::Encoder::new(&mut o, d.im.w as u32, d.im.h as u32); e.set_color(png::ColorType::Rgba); e.set_depth(png::BitDepth::Eight);
      let mut wr = e.write_header().map_err(|e| e.to_string())?; wr.write_image_data(&r.pintado).map_err(|e| e.to_string())?; }
    Ok(o)
}

/// Guarda escribiendo primero a un archivo temporal al lado y luego renombrando, para no dejar un archivo a medias.
pub fn guardar(ruta: &std::path::Path, datos: &[u8]) -> Result<(), String> {
    let tmp = ruta.with_extension("recrear-tmp");
    std::fs::write(&tmp, datos).and_then(|_| std::fs::rename(&tmp, ruta)).map_err(|e| { let _ = std::fs::remove_file(&tmp); format!("No pude guardar «{}»: {e}", ruta.display()) })
}

// ---------------------------------------------------------------- registro de fallos

/// Dónde quedan anotados los fallos internos, para poder diagnosticarlos: %LOCALAPPDATA%\Recrear\fallos.txt en
/// Windows y ~/.local/state/recrear/fallos.txt en los demás (RECREAR_REGISTRO lo cambia). Nunca sale del equipo.
pub fn registro_fallos() -> Option<std::path::PathBuf> {
    use std::path::PathBuf;
    if let Some(p) = std::env::var_os("RECREAR_REGISTRO") { return Some(p.into()); }
    #[cfg(windows)]
    { std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Recrear").join("fallos.txt")) }
    #[cfg(not(windows))]
    {
        let base = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("state")))?;
        Some(base.join("recrear").join("fallos.txt"))
    }
}

/// Anota un fallo (fecha, versión y mensaje en una línea). El registro no pasa de ~1 MB: al llenarse, empieza de nuevo.
pub fn anotar_fallo(texto: &str) {
    use std::io::Write;
    let Some(p) = registro_fallos() else { return };
    if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
    if std::fs::metadata(&p).map(|m| m.len() > 1 << 20).unwrap_or(false) { let _ = std::fs::remove_file(&p); }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
        let _ = writeln!(f, "{}  Recrear {}  {}", exportar::ahora_iso(), env!("CARGO_PKG_VERSION"), texto.replace(['\r', '\n'], " | "));
    }
}

// ---------------------------------------------------------------- el texto editable

pub use recrear_texto::sesion::{LineaTexto, Recursos, Sesion};

/// Dónde están las fuentes libres y los idiomas del lector: junto al .exe (carpetas «fuentes» y «tessdata»), o donde
/// digan RECREAR_FUENTES y RECREAR_TESSDATA (para desarrollar y para las pruebas).
pub fn carpetas_texto() -> (std::path::PathBuf, std::path::PathBuf) {
    let junto = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf())).unwrap_or_default();
    let f = std::env::var_os("RECREAR_FUENTES").map(std::path::PathBuf::from).unwrap_or_else(|| junto.join("fuentes"));
    let t = std::env::var_os("RECREAR_TESSDATA").map(std::path::PathBuf::from).unwrap_or_else(|| junto.join("tessdata"));
    (f, t)
}

pub fn recursos_texto() -> Result<Recursos, String> { let (f, t) = carpetas_texto(); Recursos::cargar(&f, &t) }

/// «Editar texto»: lee el texto del Original y monta la capa editable sobre la recreación. Solo con el motor fiel.
pub fn leer_texto(d: &Documento, r: &Recreacion, rs: &Recursos) -> Result<Sesion, String> {
    let Some(Escena::Fiel(e)) = &r.escena else { return Err("La edición de texto necesita la recreación del motor fiel (no la del motor anterior).".into()) };
    Sesion::abrir(e, r.exacta.as_deref(), &d.im.rgba, d.im.w, d.im.h, rs)
}
