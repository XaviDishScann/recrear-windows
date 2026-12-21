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
pub const EXTENSIONES: &[&str] = &["png", "jpg", "jpeg", "pdf", "svg", "svgz", "webp", "gif", "bmp", "ico", "jxl", "tif", "tiff", "psd"];
/// Los formatos, para el texto de la zona de soltar.
pub const FORMATOS: &str = "PNG, JPG, PDF, SVG, WebP, GIF, BMP, JPEG XL, TIFF o PSD";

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
    let mut d = abrir_bytes(&nombre, &bytes, pagina)?;
    d.ruta = ruta.to_path_buf();
    Ok(d)
}

/// Abre un archivo ya leído (`nombre` decide como en la app: por el contenido, y la extensión donde hace falta).
pub fn abrir_bytes(nombre: &str, bytes: &[u8], pagina: usize) -> Result<Documento, String> {
    let ruta = std::path::PathBuf::from(nombre);
    if let Some(r) = crate::formatos::abrir(nombre, bytes, pagina, &carpetas_texto().0) {
        let a = r?;
        let pagina = pagina.min(a.paginas.saturating_sub(1));
        return Ok(Documento { nombre: nombre.into(), ruta, im: a.im, dpi: a.ppp, pagina, paginas: a.paginas.max(1) });
    }
    let im = entrada::abrir_con_nombre(nombre, bytes)?;
    let dpi = exportar::dpi_de(&bytes[..bytes.len().min(262144)]);
    Ok(Documento { nombre: nombre.into(), ruta, im, dpi, pagina: 0, paginas: 1 })
}

/// Un SVG dibujado por resvg (otro programa, que no comparte código con la app) al tamaño `w` × `h`, sobre blanco, en
/// RGBA: así se comprueba que el SVG exportado se ve igual fuera de Recrear.
pub fn pintar_con_resvg(svg: &[u8], w: u32, h: u32) -> Result<Vec<u8>, String> {
    let t = resvg::usvg::Tree::from_data(svg, &resvg::usvg::Options::default(), &resvg::usvg::Resolvers::default()).map_err(|e| e.to_string())?;
    let mut pm = resvg::tiny_skia::Pixmap::new(w, h).ok_or("sin memoria para dibujar el SVG")?;
    pm.fill(resvg::tiny_skia::Color::WHITE);
    let s = t.size(); let (kx, ky) = (w as f32 / s.width(), h as f32 / s.height());
    resvg::render(&t, resvg::tiny_skia::Transform::from_scale(kx, ky), &mut pm.as_mut());
    Ok(pm.data().to_vec()) // opaco: premultiplicado = sin premultiplicar
}

fn distintos(a: &[u8], b: &[u8]) -> usize { a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(p, q)| p[..3] != q[..3]).count() }

pub fn recrear(d: &Documento, motor: Motor, modo: Modo) -> Result<Recreacion, String> { recrear_con(d, motor, modo, &precision::Control::default()) }

/// recrear con el control del afinado («Afinar contornos»): por dónde va, parar cuando se pida y el tope que se ponga.
pub fn recrear_con(d: &Documento, motor: Motor, modo: Modo, ctl: &precision::Control) -> Result<Recreacion, String> {
    let t0 = std::time::Instant::now();
    if motor != Motor::Anterior {
        let o = nucleo::Opts { jpeg: d.im.jpeg, tol_poli: 0.02, nb: 8, planas: motor == Motor::Planas };
        match entrada::recrear(&d.nombre, &d.im, &o) {
            Ok(r) => return Ok(fiel(d, r, motor, modo, t0, ctl)),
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

fn fiel(d: &Documento, r: nucleo::Result_, motor: Motor, modo: Modo, t0: std::time::Instant, ctl: &precision::Control) -> Recreacion {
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
    // «Afinar contornos»: el afinado de «Precisión máxima» antes de corregir (la corrección exacta, una vez, aquí abajo).
    // Sin tope: para cuando acaba, cuando se pulsa «Detener» o al llegar al tope que se ponga; lo afinado se queda
    let mut aviso = None;
    let base = if modo == Modo::Afinada {
        let l = precision::afinar_contornos(&mut sc, orig, 0.0, ctl);
        ctl.fase.store(1, std::sync::atomic::Ordering::Relaxed);
        let p = ctl.progreso();
        if l.parado { aviso = Some(format!("Afinado detenido en la ronda {} ({} % de la ronda, {} nodos movidos): lo afinado se queda y la corrección exacta completa el resto.",
            p.ronda, (100.0 * p.parte()).floor(), crate::app::miles(l.movidos))); }
        sc.exacta.clear(); precision::pintar(&sc, false)
    } else { base0 };
    sc.exacta = precision::exacta_robusta(&base, orig, sc.w, sc.h);
    let corregidos = sc.exacta.iter().map(|e| e.1.chunks(3).map(|r| r[2] as usize).sum::<usize>()).sum();
    let (pintado, como_svg) = precision::pintar_ambos(&sc);
    let nota = pintor::nota(&pintado, orig, 0.0, true);
    let (quedan, quedan_svg) = (distintos(&pintado, orig), distintos(&como_svg, orig));
    Recreacion { svg: sc.svg().into_bytes(), pintado, nota, nota_formas, tintas, piezas: sc.piezas.len(), corregidos, ms: t0.elapsed().as_millis(), modo, motor,
        quedan, quedan_svg, aviso, escena: Some(Escena::Fiel(Arc::new(r))), exacta: Some(Arc::new(sc)) }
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

/// La recreación (motor fiel) como PDF: una página del tamaño del documento a su resolución (96 ppp si no se sabe), con
/// las piezas como trazados vectoriales y la «Corrección exacta» como rectángulos de píxeles enteros. None con el motor
/// anterior.
pub fn pdf(d: &Documento, r: &Recreacion) -> Option<Vec<u8>> {
    let Some(Escena::Fiel(e)) = &r.escena else { return None };
    let mut sc = recrear_texto::editable::EscenaDoc::de(e);
    if let Some(pe) = &r.exacta { sc.poner_exacta(pe); }
    Some(recrear_texto::pdf_salida::pdf(&[&sc], &recrear_texto::fuentes::Catalogo { familias: vec![] }, d.dpi).0)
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

// ---------------------------------------------------------------- lotes: un documento por registro

/// Los datos de un lote: columnas y filas (el texto de cada columna, en el orden de `cols`).
#[derive(Clone, Debug, Default)]
pub struct TablaLotes { pub archivo: String, pub cols: Vec<String>, pub filas: Vec<Vec<String>> }

/// Lee un archivo de datos: CSV (separador detectado), JSON (lista de objetos) o Excel .xlsx (la hoja con más filas), con
/// la primera fila como nombres de columna.
pub fn leer_datos(ruta: &std::path::Path) -> Result<TablaLotes, String> {
    use recrear_lotes::datos;
    let archivo = ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let b = std::fs::read(ruta).map_err(|e| format!("No pude leer «{archivo}»: {e}"))?;
    if b.len() > 512 << 20 { return Err(format!("«{archivo}» pasa de 512 MB: divídelo en partes.")); }
    let t = match datos::read(&b, &archivo).map_err(|e| format!("No pude leer «{archivo}»: {e}"))? {
        datos::Leido::Xlsx(h) => { if h.is_empty() { return Err(format!("«{archivo}» no tiene hojas.")); } datos::table(&h[datos::hoja_mayor(&h)].grid, true) }
        datos::Leido::Json(t) => t,
        datos::Leido::Csv(texto) => {
            let filas = datos::csv_rows(&texto, datos::sep(&texto));
            let grid: Vec<Vec<Option<String>>> = filas.into_iter().map(|r| r.into_iter().map(Some).collect()).collect();
            datos::table(&grid, true)
        }
    };
    let filas: Vec<Vec<String>> = t.rows.iter().map(|r| t.cols.iter().map(|c| datos::col(r, c).unwrap_or_default()).collect()).collect();
    if t.cols.is_empty() || filas.is_empty() { return Err(format!("«{archivo}» no tiene filas de datos.")); }
    Ok(TablaLotes { archivo, cols: t.cols, filas })
}

/// Las variables {{así}} que hay en las cajas de texto, en orden y sin repetir. Una caja `{{qr:columna}}` (un QR) aporta
/// las variables de su dato.
pub fn variables(lineas: &[LineaTexto]) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for l in lineas {
        let vs = match qr_lote::marcador(&l.texto) { Some(p) => qr_lote::variables(&p), None => recrear_lotes::datos::tb_vars(&l.texto) };
        for x in vs { if !v.contains(&x) { v.push(x); } }
    }
    v
}

/// Las cajas que son un QR (`{{qr:…}}`), con la plantilla de su dato.
pub fn cajas_qr(lineas: &[LineaTexto]) -> Vec<(&LineaTexto, String)> {
    lineas.iter().filter_map(|l| qr_lote::marcador(&l.texto).map(|p| (l, p))).collect()
}

use recrear_lotes::qr_lote;

/// La columna de una variable: el mismo nombre sin distinguir mayúsculas, tildes ni espacios (datos::norm).
pub fn columna_de(var: &str, cols: &[String]) -> Option<usize> {
    let n = recrear_lotes::datos::norm(var);
    cols.iter().position(|c| recrear_lotes::datos::norm(c) == n)
}

/// Cambia cada {{variable}} de `texto` por su valor en `fila` (vacío si la columna no existe).
pub fn rellenar(texto: &str, cols: &[String], fila: &[String]) -> String {
    let mut out = texto.to_string();
    for v in recrear_lotes::datos::tb_vars(texto) {
        let val = columna_de(&v, cols).and_then(|i| fila.get(i)).cloned().unwrap_or_default();
        // la variable puede llevar espacios dentro de las llaves: se busca con una expresión que los admita
        let re = regex_lite_var(&v);
        out = re.replace_all(&out, regex::NoExpand(&val)).into_owned();
    }
    out
}

fn regex_lite_var(v: &str) -> regex::Regex { regex::Regex::new(&format!(r"\{{\{{\s*{}\s*\}}\}}", regex::escape(v))).expect("variable") }

/// Un nombre de archivo seguro en Windows (sin \ / : * ? " < > |, sin puntos ni espacios al final, sin nombres
/// reservados) y de como mucho 120 caracteres.
pub fn nombre_seguro(s: &str) -> String {
    let mut t: String = s.chars().map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { '_' } else { c }).collect();
    t = t.trim().trim_end_matches(['.', ' ']).chars().take(120).collect();
    let base = t.split('.').next().unwrap_or("").to_ascii_uppercase();
    if ["CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1", "LPT2", "LPT3"].contains(&base.as_str()) { t.insert(0, '_'); }
    if t.is_empty() { "documento".into() } else { t }
}

/// Qué genera un lote: el patrón del nombre de cada archivo ({{columna}} y {{n}}, el número de fila), los formatos (PNG,
/// SVG con el texto editable, un PDF por documento o «Todo en un PDF», una página por documento), la resolución del
/// documento (para el tamaño de la página del PDF y el mínimo físico de un QR; 0 = desconocida) y qué filas (None: todas).
#[derive(Clone, Debug)]
pub struct OpcionesLote { pub patron: String, pub png: bool, pub svg: bool, pub pdf: bool, pub pdf_unico: bool, pub dpi: u32, pub filas: Option<Vec<usize>> }
impl Default for OpcionesLote {
    fn default() -> Self { OpcionesLote { patron: "documento-{{n}}".into(), png: true, svg: true, pdf: false, pdf_unico: false, dpi: 0, filas: None } }
}

/// Lo que dejó un lote: archivos escritos, las filas que no se pudieron hacer (con el porqué) y si el texto de los PDF es
/// texto de verdad (seleccionable).
#[derive(Clone, Debug, Default)]
pub struct ResultadoLote { pub escritos: usize, pub filas_mal: Vec<String>, pub pdf_texto_real: bool }

/// La revisión de un lote antes de generarlo: los problemas de cada fila (todos, sin parar en el primero).
#[derive(Clone, Debug, Default)]
pub struct Revision {
    /// por fila: lo que no cabe (no se puede generar) y los avisos (se genera, pero conviene mirarlo)
    pub filas: Vec<ProblemasFila>,
    /// problemas de todo el lote (una variable sin columna)
    pub generales: Vec<String>,
}
#[derive(Clone, Debug, Default)]
pub struct ProblemasFila { pub no_cabe: Vec<String>, pub avisos: Vec<String> }
impl ProblemasFila { pub fn vacia(&self) -> bool { self.no_cabe.is_empty() && self.avisos.is_empty() } }

impl Revision {
    /// Cuántas filas tienen algún problema (que no cabe o aviso).
    pub fn con_problemas(&self) -> usize { self.filas.iter().filter(|f| !f.vacia()).count() }
    /// Las filas que se pueden generar (todo cabe), desde 0.
    pub fn las_que_caben(&self) -> Vec<usize> { self.filas.iter().enumerate().filter(|(_, f)| f.no_cabe.is_empty()).map(|(i, _)| i).collect() }
    /// Cada problema en una línea: «fila 3: …».
    pub fn lineas(&self) -> Vec<String> {
        let mut v: Vec<String> = self.generales.clone();
        for (i, f) in self.filas.iter().enumerate() { for p in f.no_cabe.iter().chain(&f.avisos) { v.push(format!("fila {}: {p}", i + 1)); } }
        v
    }
    /// El texto de informe-lote.txt.
    pub fn informe(&self, archivo: &str, extra: &[String]) -> String {
        let mut t = format!("Recrear {}: lote de «{}» ({} filas)\n{} de {} filas con problemas; {} se pueden generar.\n", env!("CARGO_PKG_VERSION"), archivo, self.filas.len(),
            self.con_problemas(), self.filas.len(), self.las_que_caben().len());
        let l = self.lineas();
        if !l.is_empty() { t += &format!("\nRevisión ({} problemas):\n{}\n", l.len(), l.join("\n")); }
        if !extra.is_empty() { t += &format!("\nFilas sin hacer al generar ({}):\n{}\n", extra.len(), extra.join("\n")); }
        t
    }
}

/// Las cajas que cambian en cada documento: las de texto con variables (con su plantilla) y las de QR (con la plantilla
/// de su dato y su cuadrado).
struct Plantilla { textos: Vec<(String, String)>, qrs: Vec<(String, String, qr_lote::Cuadro)> }
fn plantilla(lineas: &[LineaTexto], w: f64, h: f64) -> Plantilla {
    let mut p = Plantilla { textos: vec![], qrs: vec![] };
    for l in lineas {
        if let Some(d) = qr_lote::marcador(&l.texto) { p.qrs.push((l.uid.clone(), d, qr_lote::cuadro(l.caja, w, h))); }
        else if !recrear_lotes::datos::tb_vars(&l.texto).is_empty() { p.textos.push((l.uid.clone(), l.texto.clone())); }
    }
    p
}

/// El dato del QR de cada fila y la geometría común de cada caja de QR (con, por fila, por qué no cabe).
fn qr_del_lote(p: &Plantilla, tabla: &TablaLotes, dpi: u32) -> Vec<(Option<qr_lote::Geometria>, Vec<String>, Vec<Option<String>>)> {
    let min = qr_lote::modulo_min(dpi);
    p.qrs.iter().map(|(_, d, c)| {
        let datos: Vec<String> = tabla.filas.iter().map(|f| rellenar(d, &tabla.cols, f)).collect();
        let (g, e) = qr_lote::geometria(&datos, *c, min);
        (g, datos, e)
    }).collect()
}

/// El porcentaje al que se redujo un texto, «92 %».
fn por_ciento(a: f64, de: f64) -> String { format!("{:.0} %", 100.0 * a / de.max(1e-9)) }

/// Revisa el lote antes de generarlo: en cada fila, cada texto que no cabe (cuántos px sobran) o que se reduce (a qué
/// tanto por ciento), cada QR que no cabe y cada variable sin valor. Mide sin reconstruir el fondo (rápido) y reparte
/// las filas entre los núcleos.
pub fn revisar_lote(ses: &Sesion, rs: &Recursos, tabla: &TablaLotes, dpi: u32) -> Result<Revision, String> {
    use rayon::prelude::*;
    let lineas = ses.lineas(rs);
    let p = plantilla(&lineas, ses.sc.w, ses.sc.h);
    if p.textos.is_empty() && p.qrs.is_empty() { return Err("Ninguna caja tiene variables: escribe {{columna}} en las cajas que cambian en cada documento.".into()); }
    let vars = variables(&lineas);
    let mut rev = Revision::default();
    let sin_col: Vec<&String> = vars.iter().filter(|v| columna_de(v, &tabla.cols).is_none()).collect();
    for v in &sin_col { rev.generales.push(format!("{{{{{v}}}}} no tiene columna en los datos: quedará vacía en todas las filas.")); }
    // la base para medir: los textos con variables pueden bajar hasta el 85 %, como al generar
    let mut base = ses.clone();
    for (uid, _) in &p.textos { base.permitir_reducir(uid, 0.85); }
    let qr = qr_del_lote(&p, tabla, dpi);
    // Sesion no se puede compartir entre hilos (tiene una caché RefCell): una copia de trabajo por hilo
    let hilos = rayon::current_num_threads().clamp(1, tabla.filas.len().max(1));
    let copias: Vec<std::sync::Mutex<(Sesion, Sesion, bool)>> = (0..hilos).map(|_| std::sync::Mutex::new((base.clone(), base.clone(), false))).collect();
    let filas: Vec<ProblemasFila> = (0..tabla.filas.len()).into_par_iter().map(|i| {
        let fila = &tabla.filas[i];
        let mut pf = ProblemasFila::default();
        for v in &vars { if let Some(c) = columna_de(v, &tabla.cols) { if fila.get(c).is_none_or(|x| x.trim().is_empty()) { pf.avisos.push(format!("{{{{{v}}}}} está vacía.")); } } }
        for (k, (g, _, errores)) in qr.iter().enumerate() {
            if let Some(e) = &errores[i] { pf.no_cabe.push(e.clone()); } else if g.is_none() { pf.no_cabe.push("QR no cabe.".into()); }
            let _ = k;
        }
        let mut guard = copias[rayon::current_thread_index().unwrap_or(0) % hilos].lock().unwrap();
        let (b, s, sucia) = &mut *guard;
        // vuelve a la base: solo cambian las cajas y el documento, salvo que un cambio escondiera letras (entonces entera)
        if *sucia { *s = b.clone(); } else { s.sc.cajas.clone_from(&b.sc.cajas); s.sc.doc.clone_from(&b.sc.doc); }
        for (uid, t) in &p.textos {
            let nuevo = rellenar(t, &tabla.cols, fila);
            let corto: String = nuevo.replace('\n', " ").chars().take(60).collect();
            match s.medir_cambio(uid, &nuevo, &rs.cat) {
                None => pf.no_cabe.push(format!("«{corto}»: la caja ya no existe.")),
                Some(a) if !a.ok => pf.no_cabe.push(format!("«{corto}» no cabe: sobran {:.0} px.", a.over.unwrap_or(0.0))),
                Some(a) => if let (Some(sz), Some(de)) = (a.size, a.from) { pf.avisos.push(format!("«{corto}» se reduce al {} para caber.", por_ciento(sz, de))); },
            }
        }
        *sucia = !s.sc.pend.is_empty();
        s.sc.pend.clear();
        pf
    }).collect();
    rev.filas = filas;
    Ok(rev)
}

/// Genera un documento por fila de `tabla` (o por cada fila de `o.filas`) en `carpeta`: en cada caja, cada {{variable}}
/// se cambia por su columna y se reconstruye lo de detrás de las letras viejas; cada caja `{{qr:…}}` se cambia por un QR
/// (la misma versión y el mismo tamaño en todas las filas). Se guarda la imagen (PNG), el SVG con el texto editable y/o
/// el PDF (uno por documento, o todos en uno con una página por documento). Un texto que no cabe puede bajar su cuerpo
/// hasta el 85 %; si ni así cabe, esa fila no se escribe y el lote sigue. Todo lo que no cupo, junto con la revisión
/// (`rev`), va a «informe-lote.txt». Los nombres repetidos llevan -2, -3… `hechos` cuenta las filas terminadas.
pub fn generar_lote(ses: &Sesion, rs: &Recursos, tabla: &TablaLotes, carpeta: &std::path::Path, o: &OpcionesLote, rev: Option<&Revision>,
                    hechos: &std::sync::atomic::AtomicUsize) -> Result<ResultadoLote, String> {
    use std::sync::atomic::Ordering;
    if !o.png && !o.svg && !o.pdf && !o.pdf_unico { return Err("Elige al menos un formato (PNG, SVG o PDF).".into()); }
    let lineas = ses.lineas(rs);
    let p = plantilla(&lineas, ses.sc.w, ses.sc.h);
    if p.textos.is_empty() && p.qrs.is_empty() { return Err("Ninguna caja tiene variables: escribe {{columna}} en las cajas que cambian en cada documento.".into()); }
    std::fs::create_dir_all(carpeta).map_err(|e| format!("No pude crear «{}»: {e}", carpeta.display()))?;
    let mut base_ses = ses.clone();
    for (uid, _) in &p.textos { base_ses.permitir_reducir(uid, 0.85); }
    // las cajas de QR se vacían una vez (lo de detrás se reconstruye) y en cada fila se pone el QR encima
    for (uid, _, _) in &p.qrs { let _ = base_ses.cambiar(uid, "", rs); }
    let qr = qr_del_lote(&p, tabla, o.dpi);
    let colores: Vec<(String, String)> = p.qrs.iter().map(|(uid, _, _)| { let (t, f) = ses.colores_caja(uid).unwrap_or(("#000000".into(), "#FFFFFF".into())); qr_lote::colores(&t, &f) }).collect();
    let todas: Vec<usize> = (0..tabla.filas.len()).collect();
    let filas: Vec<usize> = o.filas.clone().unwrap_or(todas).into_iter().filter(|&i| i < tabla.filas.len()).collect();
    let mut usados: std::collections::HashSet<String> = Default::default();
    let mut res = ResultadoLote { pdf_texto_real: true, ..Default::default() };
    let n_hechas = std::sync::atomic::AtomicUsize::new(0);
    let mut cuerpo = |mut paginas: Option<&mut recrear_texto::pdf_salida::Paginas>| -> Result<(), String> {
        for &i in &filas {
            let fila = &tabla.filas[i];
            let mut s = base_ses.clone();
            let mut mal = None;
            for (uid, t) in &p.textos {
                let nuevo = rellenar(t, &tabla.cols, fila);
                if let Err(e) = s.cambiar(uid, &nuevo, rs) { mal = Some(format!("fila {}: «{}»: {e}", i + 1, nuevo.replace('\n', " "))); break; }
            }
            if mal.is_none() {
                for (k, (g, datos, errores)) in qr.iter().enumerate() {
                    let r = match (g, &errores[i]) { (_, Some(e)) => Err(e.clone()), (None, _) => Err("QR no cabe.".into()), (Some(g), None) => qr_lote::codificar(&datos[i], g).map(|q| (q, *g)) };
                    match r {
                        Ok((q, g)) => { let (claro, oscuro) = qr_lote::tramos(&q, &g); s.poner_tramos(&colores[k].1, claro); s.poner_tramos(&colores[k].0, oscuro); }
                        Err(e) => { mal = Some(format!("fila {}: {e}", i + 1)); break; }
                    }
                }
            }
            n_hechas.fetch_add(1, Ordering::Relaxed); hechos.store(n_hechas.load(Ordering::Relaxed), Ordering::Relaxed);
            if let Some(m) = mal { res.filas_mal.push(m); continue; }
            // el nombre: el patrón con los datos de la fila; {{n}} es el número de fila (desde 1)
            let mut cols = tabla.cols.clone(); cols.push("n".into());
            let mut f2 = fila.clone(); f2.push(format!("{:0w$}", i + 1, w = tabla.filas.len().to_string().len()));
            let mut base = nombre_seguro(&rellenar(&o.patron, &cols, &f2));
            if usados.contains(&base.to_lowercase()) { let mut k = 2; while usados.contains(&format!("{base}-{k}").to_lowercase()) { k += 1; } base = format!("{base}-{k}"); }
            usados.insert(base.to_lowercase());
            if o.png { let (w, h, px) = s.pintar(rs); guardar(&carpeta.join(format!("{base}.png")), &png_rgba(w, h, &px)?)?; res.escritos += 1; }
            if o.svg { guardar(&carpeta.join(format!("{base}.svg")), s.svg(rs).as_bytes())?; res.escritos += 1; }
            if o.pdf { let (b, real) = s.pdf(rs, o.dpi); res.pdf_texto_real &= real; guardar(&carpeta.join(format!("{base}.pdf")), &b)?; res.escritos += 1; }
            if let Some(pg) = paginas.as_deref_mut() { pg.pagina(&s.sc); }
        }
        Ok(())
    };
    if o.pdf_unico {
        let (b, real, r) = recrear_texto::pdf_salida::escribir(o.dpi, &rs.cat, |pg| cuerpo(Some(&mut *pg)).map(|_| pg.n()));
        let n = r?;
        if n > 0 { res.pdf_texto_real &= real; guardar(&carpeta.join("lote-completo.pdf"), &b)?; res.escritos += 1; }
    } else { cuerpo(None)?; }
    hechos.store(filas.len(), Ordering::Relaxed);
    let hay_rev = rev.is_some_and(|r| !r.lineas().is_empty());
    if !res.filas_mal.is_empty() || hay_rev {
        let t = match rev { Some(r) => r.informe(&tabla.archivo, &res.filas_mal),
            None => format!("Recrear {}: lote de «{}» ({} filas)\nFilas sin hacer ({}):\n{}\n", env!("CARGO_PKG_VERSION"), tabla.archivo, tabla.filas.len(), res.filas_mal.len(), res.filas_mal.join("\n")) };
        guardar(&carpeta.join("informe-lote.txt"), t.as_bytes())?;
    }
    Ok(res)
}
