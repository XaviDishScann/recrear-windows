//! Lo que hacen los botones, sin interfaz: abrir, recrear, «Precisión máxima» y guardar.
//! La interfaz (main.rs) y la prueba real de la fase 3 llaman a estas mismas funciones.
use recrear_nucleo::{entrada, exportar, nucleo, pintor, precision, svg};
use std::sync::Arc;

/// `dpi`: la resolución que guarda el archivo (0 si no la trae), como dpiOf de la app
pub struct Documento { pub nombre: String, pub im: entrada::Imagen, pub dpi: u32 }

pub struct Recreacion {
    /// SVG de la recreación (el mismo, byte a byte, que la app web)
    pub svg: Vec<u8>,
    /// la recreación pintada a tamaño real, RGBA
    pub pintado: Vec<u8>,
    /// nota de la app (% de píxeles que coinciden, como la enseña la app)
    pub nota: f64,
    pub nota_txt: String,
    pub tintas: usize,
    pub piezas: usize,
    pub ms: u128,
    /// si es la de «Precisión máxima»
    pub pm: bool,
    pub quedan: usize,
    /// la escena de la recreación, para «Guardar todo (.zip)» (no la hay tras «Precisión máxima»)
    pub escena: Option<Arc<nucleo::Result_>>,
}

pub enum Motor { Fiel, Planas }

pub fn abrir(ruta: &std::path::Path) -> Result<Documento, String> {
    let im = entrada::abrir_archivo(ruta)?;
    let nombre = ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let dpi = std::fs::File::open(ruta).ok().map(|f| { use std::io::Read; let mut b = Vec::new(); let _ = f.take(262144).read_to_end(&mut b); exportar::dpi_de(&b) }).unwrap_or(0);
    Ok(Documento { nombre, im, dpi })
}

fn opts(d: &Documento, m: &Motor) -> nucleo::Opts { nucleo::Opts { jpeg: d.im.jpeg, tol_poli: 0.02, nb: 8, planas: matches!(m, Motor::Planas) } }

pub fn recrear(d: &Documento, m: &Motor) -> Result<Recreacion, String> {
    let t0 = std::time::Instant::now();
    let r = entrada::recrear(&d.nombre, &d.im, &opts(d, m))?;
    let mut s = Vec::new(); svg::scene_svg_en(&r, &mut s).map_err(|e| e.to_string())?;
    let pintado = pintor::pintar(&r);
    let nota = pintor::nota(&pintado, &d.im.rgba, 0.0, true);
    Ok(Recreacion { svg: s, nota_txt: pintor::nota_txt(nota, nota < 100.0), nota, tintas: r.tintas, piezas: r.elements.len(), pintado, ms: t0.elapsed().as_millis(), pm: false, quedan: 0, escena: Some(Arc::new(r)) })
}

/// «Precisión máxima»: recrea, afina los contornos y añade la capa «Corrección exacta» hasta 0 píxeles distintos.
pub fn precision_maxima(d: &Documento, m: &Motor) -> Result<Recreacion, String> {
    let t0 = std::time::Instant::now();
    let r = entrada::recrear(&d.nombre, &d.im, &opts(d, m))?;
    let mut sc = precision::Escena::de(&r);
    let reg = precision::precision_maxima(&mut sc, &d.im.rgba, 0.0);
    let pintado = precision::pintar(&sc, false);
    let nota = pintor::nota(&pintado, &d.im.rgba, 0.0, true);
    Ok(Recreacion { svg: sc.svg().into_bytes(), nota_txt: pintor::nota_txt(nota, nota < 100.0), nota, tintas: r.tintas, piezas: sc.piezas.len(), pintado, ms: t0.elapsed().as_millis(), pm: true, quedan: reg.quedan_svg, escena: None })
}

/// Vista «Diferencias», con los mismos colores y la misma regla que el editor de la app (edMeasure, tolerancia 0):
/// un píxel cuenta si algún canal difiere; rojo (229,36,59) si el Original es más oscuro (falta tinta en la recreación),
/// azul (0,170,205) si es más claro (sobra), con opacidad 215, sobre la recreación. Devuelve la imagen y cuántos difieren.
pub fn diferencias(original: &[u8], rec: &[u8]) -> (Vec<u8>, usize) {
    let mut o = rec.to_vec(); let mut n = 0;
    let y = |p: &[u8]| (p[0] as u32 * 77 + p[1] as u32 * 150 + p[2] as u32 * 29) >> 8;
    for ((a, b), q) in original.chunks_exact(4).zip(rec.chunks_exact(4)).zip(o.chunks_exact_mut(4)) {
        if a[..3] == b[..3] { continue; }
        n += 1;
        let c: [u32; 3] = if y(a) < y(b) { [229, 36, 59] } else { [0, 170, 205] };
        for k in 0..3 { q[k] = ((c[k] * 215 + q[k] as u32 * 40 + 127) / 255) as u8; }
    }
    (o, n)
}

/// Guarda escribiendo primero a un archivo temporal al lado y luego renombrando, para no dejar un archivo a medias.
/// «Descargar todo (.zip)» de la app: recreacion.svg, .html, recrear_cairo.py, plantilla.json, escena.json y la versión limpia.
pub fn zip(d: &Documento, r: &Recreacion) -> Option<(String, Vec<u8>)> {
    let e = r.escena.as_ref()?;
    Some((exportar::nombre_zip(&d.nombre), exportar::zip(e, &d.nombre, d.dpi, &exportar::ahora_iso())))
}

pub fn guardar(ruta: &std::path::Path, datos: &[u8]) -> Result<(), String> {
    let tmp = ruta.with_extension("recrear-tmp");
    std::fs::write(&tmp, datos).and_then(|_| std::fs::rename(&tmp, ruta)).map_err(|e| { let _ = std::fs::remove_file(&tmp); format!("No pude guardar «{}»: {e}", ruta.display()) })
}
