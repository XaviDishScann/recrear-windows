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
pub struct Documento { pub capas_psd: Option<crate::capas::Plano>, pub nativa: Option<crate::nativa::Fuente>, pub muestreo: u8, pub nombre: String, pub ruta: std::path::PathBuf, pub im: entrada::Imagen, pub dpi: u32, pub pagina: usize, pub paginas: usize, pub texto_pdf: Option<recrear_texto::pdf::TextoPag>, pub fuentes_pdf: Vec<String> }

/// La escena editable de la recreación, para el paquete .zip y para editar.
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Escena { Fiel(Arc<nucleo::Result_>), Anterior(Arc<escena_ant::Escena>),
    Contornos { grupos:usize, aislados:usize, mapa:Arc<[u32]> } }

#[derive(Clone, Copy, PartialEq, Debug)]
/// `Ninguno`: ningún motor pudo (p. ej. una imagen de 1 × 1 px): la recreación es el fondo y la capa de corrección.
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Motor { Fiel, Planas, Regiones, Contornos, Compacto, Paleta, Anterior, Ninguno }
impl Motor {
    pub fn es_particion(self)->bool { matches!(self, Self::Contornos|Self::Compacto|Self::Paleta) }
}

#[derive(Clone, Copy, PartialEq, Debug)]
#[derive(serde::Serialize, serde::Deserialize)]
pub enum Modo {
    /// solo las formas, como la app web (sin corrección)
    Formas,
    /// formas + corrección exacta: 1:1 al momento
    Exacta,
    /// «Precisión máxima»: afina los contornos y luego corrige (más lento, menos píxeles corregidos)
    Afinada,
}

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Recreacion {
    /// SVG de la recreación (con la capa «Corrección exacta» si el modo la lleva)
    #[serde(skip)]
    pub svg: Vec<u8>,
    /// la recreación pintada a tamaño real, RGBA
    #[serde(skip)]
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
    /// Píxeles RGB distintos en el lienzo a resolución nativa.
    pub quedan: usize,
    /// Comparación independiente del SVG serializado. None si no se pudo leer.
    pub quedan_svg: Option<usize>,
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
    abrir_nivel(ruta, pagina, crate::formatos::muestreo_predeterminado())
}

/// Conserva la codificación numérica. Sólo para cotejar canales RGB de
/// entradas opacas. La apertura habitual sigue haciendo gestión del color.
pub fn abrir_rgb(ruta:&std::path::Path)->Result<Documento,String>{
    let b=std::fs::read(ruta).map_err(|e|e.to_string())?;
    let im=crate::formatos::png_rgb(&b)?;
    let nombre=format!("[RGB sin conversión] {}",ruta.file_name().unwrap_or_default().to_string_lossy());
    Ok(Documento{capas_psd:None,nativa:None,muestreo:1,nombre,ruta:ruta.to_path_buf(),im,
        dpi:exportar::dpi_de(&b[..b.len().min(262144)]),pagina:0,paginas:1,texto_pdf:None,fuentes_pdf:vec![]})
}

/// Sobremuestreo solicitado para la próxima apertura de PDF o SVG. El resultado
/// informa del nivel que cupo en el presupuesto del equipo.
pub fn abrir_nivel(ruta: &std::path::Path, pagina: usize, nivel: u8) -> Result<Documento, String> {
    let nombre = ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let bytes = std::fs::read(ruta).map_err(|e| format!("No pude leer «{nombre}»: {e}"))?;
    let mut d = abrir_bytes_nivel(&nombre, &bytes, pagina, nivel)?;
    d.ruta = ruta.to_path_buf();
    Ok(d)
}

/// Abre un archivo ya leído (`nombre` decide como en la app: por el contenido, y la extensión donde hace falta).
pub fn abrir_bytes(nombre: &str, bytes: &[u8], pagina: usize) -> Result<Documento, String> {
    abrir_bytes_nivel(nombre, bytes, pagina, crate::formatos::muestreo_predeterminado())
}

pub fn abrir_bytes_nivel(nombre: &str, bytes: &[u8], pagina: usize, nivel: u8) -> Result<Documento, String> {
    let ruta = std::path::PathBuf::from(nombre);
    if let Some(r) = crate::formatos::abrir_con_muestreo(nombre, bytes, pagina, &carpetas_texto().0, nivel) {
        let a = r?;
        let pagina = pagina.min(a.paginas.saturating_sub(1));
        return Ok(Documento { capas_psd:None, nativa:crate::nativa::Fuente::de(nombre,bytes,pagina), nombre: nombre.into(), ruta, im: a.im, dpi: a.ppp, pagina, muestreo:a.muestreo, paginas: a.paginas.max(1), texto_pdf: a.texto_pdf, fuentes_pdf: a.fuentes_pdf });
    }
    let mut im = entrada::abrir_con_nombre(nombre, bytes)?;
    let capas_psd = if bytes.starts_with(b"8BPS") { crate::capas::Plano::de_psd(bytes, &mut im)? } else { None };
    let dpi = exportar::dpi_de(&bytes[..bytes.len().min(262144)]);
    Ok(Documento { capas_psd, nativa:None, nombre: nombre.into(), ruta, im, dpi, muestreo:1, pagina: 0, paginas: 1, texto_pdf: None, fuentes_pdf: Vec::new() })
}

/// Lectura de Recrear con resvg al tamaño solicitado, con las fuentes y el
/// tratamiento de trazos del visor. La exportación incluye otro control con SVG estándar.
pub fn pintar_con_resvg(svg: &[u8], w: u32, h: u32) -> Result<Vec<u8>, String> {
    if let Some(b) = crate::bloques::detectar(svg) {
        return b.pintar(w,h,true);
    }
    let t = crate::tipografia_svg::analizar(svg)?;
    let mut pm = resvg::tiny_skia::Pixmap::new(w, h).ok_or("sin memoria para dibujar el SVG")?;
    pm.fill(resvg::tiny_skia::Color::WHITE);
    let s = t.size(); let (kx, ky) = (w as f32 / s.width(), h as f32 / s.height());
    resvg::render(&t, resvg::tiny_skia::Transform::from_scale(kx, ky), &mut pm.as_mut());
    Ok(pm.data().to_vec()) // opaco: premultiplicado = sin premultiplicar
}

fn distintos(a: &[u8], b: &[u8]) -> usize {
    if a.len() != b.len() || a.len() % 4 != 0 { return a.len().max(b.len()).div_ceil(4); }
    a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(p, q)| p[..3] != q[..3]).count()
}

fn medir_svg(svg: &[u8], d: &Documento) -> Option<usize> {
    let (w, h) = (d.im.w, d.im.h);
    let rgba = pintar_con_resvg(svg, w.try_into().ok()?, h.try_into().ok()?).ok()?;
    (rgba.len() == d.im.rgba.len()).then(|| distintos(&rgba, &d.im.rgba))
}

pub fn recrear(d: &Documento, motor: Motor, modo: Modo) -> Result<Recreacion, String> { recrear_con(d, motor, modo, &precision::Control::default()) }

/// recrear con el control del afinado («Afinar contornos»): por dónde va, parar cuando se pida y el tope que se ponga.
pub fn recrear_con(d: &Documento, motor: Motor, modo: Modo, ctl: &precision::Control) -> Result<Recreacion, String> {
    let t0 = std::time::Instant::now();
    if d.im.w == 0 || d.im.h == 0 || d.im.w.checked_mul(d.im.h).and_then(|n| n.checked_mul(4)) != Some(d.im.rgba.len()) {
        return Err("Las dimensiones del original no coinciden con sus canales RGBA.".into());
    }
    if motor.es_particion() {
        let (w,h)=(d.im.w,d.im.h);
        let c=if motor==Motor::Paleta {crate::contornos::por_tinta(&d.im.rgba,w,h)?}
              else {crate::contornos::trazar(&d.im.rgba,w,h,motor==Motor::Compacto)?};
        // La vista, el PNG y la puntuación proceden exclusivamente del SVG reabierto.
        let pintado=pintar_con_resvg(&c.svg,w as u32,h as u32)?;
        let quedan=distintos(&pintado,&d.im.rgba);
        let nota=100.*((w*h-quedan) as f64)/((w*h) as f64);
        let unidad=if motor==Motor::Paleta {"grupos de tintas"} else {"zonas editables"};
        let extra=if c.trazados+c.grupos>980_000 {" SVG grande. Algunos lectores externos limitan el número de objetos."} else {""};
        let aviso=format!("{} {unidad} · {:.2} % del área en piezas de 1 px. Sin capa de corrección.{extra}",c.grupos,100.*c.aislados as f64/(w*h) as f64);
        return Ok(Recreacion{svg:c.svg,pintado,nota,nota_formas:nota,tintas:c.tintas,piezas:c.trazados,
            corregidos:0,ms:t0.elapsed().as_millis(),modo:Modo::Formas,motor,exacta:None,
            quedan,quedan_svg:Some(quedan),aviso:Some(aviso),
            escena:Some(Escena::Contornos{grupos:c.grupos,aislados:c.aislados,mapa:c.mapa.into()})});
    }
    if motor == Motor::Regiones {
        let r=crate::regiones::analizar(&d.im.rgba,d.im.w,d.im.h)?;
        return Ok(fiel(d,r,motor,modo,t0,ctl));
    }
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
    let svg = precision::svg_con_exacta(&base, &ex).into_bytes();
    let quedan_svg = medir_svg(&svg, d);
    Recreacion { svg, nota: pintor::nota(&pintado, orig, 0.0, true), pintado, nota_formas, tintas: 1, piezas: 0, corregidos,
        ms: t0.elapsed().as_millis(), modo: Modo::Exacta, motor: Motor::Ninguno, quedan: q, quedan_svg,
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
        let quedan_svg = medir_svg(&s, d);
        return Recreacion { svg: s, pintado, nota, nota_formas: nota, tintas, piezas: n, corregidos: 0, ms: t0.elapsed().as_millis(), modo, motor, exacta: None, quedan: q, quedan_svg, aviso: None, escena: Some(Escena::Fiel(Arc::new(r))) };
    }
    let mut sc = precision::Escena::de(&r);
    // «Afinar contornos»: el afinado de «Precisión máxima» antes de corregir (la corrección exacta, una vez, aquí abajo).
    // Sin tope: para cuando acaba, cuando se pulsa «Detener» o al llegar al tope que se ponga; lo afinado se queda
    let mut aviso = None;
    if modo == Modo::Afinada {
        let l = precision::afinar_contornos(&mut sc, orig, 0.0, ctl);
        ctl.fase.store(1, std::sync::atomic::Ordering::Relaxed);
        let p = ctl.progreso();
        if l.parado { aviso = Some(format!("Afinado detenido en la ronda {} ({} % de la ronda, {} nodos movidos): lo afinado se queda y la corrección exacta completa el resto.",
            p.ronda, (100.0 * p.parte()).floor(), crate::app::miles(l.movidos))); }
        sc.exacta.clear();
    }
    // Medir las formas que se entregan, también si se interrumpió el afinado.
    let base = precision::pintar(&sc, false);
    let nota_formas = pintor::nota(&base, orig, 0.0, true);
    sc.exacta = precision::exacta_robusta(&base, orig, sc.w, sc.h);
    let corregidos = sc.exacta.iter().map(|e| e.1.chunks(3).map(|r| r[2] as usize).sum::<usize>()).sum();
    drop(base);
    let svg = sc.svg().into_bytes();
    let (pintado, quedan_svg) = rayon::join(|| precision::pintar(&sc, false), || medir_svg(&svg, d));
    let nota = pintor::nota(&pintado, orig, 0.0, true);
    let quedan = distintos(&pintado, orig);
    Recreacion { svg, pintado, nota, nota_formas, tintas, piezas: sc.piezas.len(), corregidos, ms: t0.elapsed().as_millis(), modo, motor,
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
    let quedan_svg = medir_svg(s.as_bytes(), d);
    Ok(Recreacion { svg: s.into_bytes(), pintado, nota, nota_formas, tintas, piezas, corregidos, ms: t0.elapsed().as_millis(), modo, motor: Motor::Anterior,
        quedan: q, quedan_svg, aviso: None, escena: Some(Escena::Anterior(Arc::new(ra.sc))), exacta: None })
}

/// Vista «Diferencias» (regla de edMeasure de la app, tolerancia 0): un píxel cuenta si algún canal difiere. Se pinta
/// opaco en rojo (229,36,59) si el Original es más oscuro (falta tinta en la recreación) o en azul (0,150,205) si es más
/// claro (sobra); lo que coincide se aclara al 30 % para que lo distinto salte a la vista. Devuelve la imagen y cuántos
/// difieren. En paralelo por filas: el resultado no depende del número de hilos.
pub(crate) const AYUDA_DIFERENCIAS: &str = "Se marca cualquier cambio RGB, incluso de 1 nivel. Rojo si la recreación es más clara. Azul si es más oscura o cambia de color a igual brillo. La intensidad de la marca no mide el tamaño del cambio.\nUsa Inspección y Mayús + clic para consultar los valores del píxel.";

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
        Escena::Contornos{grupos,aislados,..} => {
            let info=serde_json::json!({"ancho":d.im.w,"alto":d.im.h,"grupos":grupos,
                "trazados":r.piezas,"aislados":aislados,"tintas":r.tintas,
                "motor":format!("{:?}",r.motor),"coincidencia_rgb":r.nota_formas});
            exportar::zip_store(&[("recreacion.svg",&r.svg),("zonas.json",info.to_string().as_bytes())])
        }
    };
    Some((exportar::nombre_zip(&d.nombre), z))
}

/// El lienzo está en sRGB. No copiar un ICC de entrada tras la conversión.
pub fn png_rgba(w: usize, h: usize, rgba: &[u8]) -> Result<Vec<u8>, String> {
    let mut o = Vec::new();
    { let mut e = png::Encoder::new(&mut o, w as u32, h as u32); e.set_color(png::ColorType::Rgba); e.set_depth(png::BitDepth::Eight);
      e.set_source_srgb(png::SrgbRenderingIntent::RelativeColorimetric);
      let mut wr = e.write_header().map_err(|e| e.to_string())?; wr.write_image_data(rgba).map_err(|e| e.to_string())?; }
    Ok(o)
}

/// Exporta la capa de entrada antes de mezclar con blanco. Los RGB no
/// asociados al alfa pueden haber perdido precisión en la decodificación.
pub fn png_transparente(im:&entrada::Imagen)->Result<Vec<u8>,String>{
    let mut capa=im.premul.clone().ok_or("La imagen abierta no aporta transparencia.")?;
    for p in capa.chunks_exact_mut(4) {
        let a=u32::from(p[3]);
        for c in &mut p[..3] {
            if u32::from(*c)>a{return Err("Canal premultiplicado fuera del intervalo.".into())}
            *c=if a==0 {0}else{((u32::from(*c)*255+a/2)/a) as u8};
        }
    }
    png_rgba(im.w,im.h,&capa)
}

/// La recreación pintada como PNG del tamaño del Original.
pub fn png(d: &Documento, r: &Recreacion) -> Result<Vec<u8>, String> {
    png_rgba(d.im.w, d.im.h, &r.pintado)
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
    abrir_sesion(d, e, r.exacta.as_deref(), rs)
}

/// La lectura automática del Estudio y la de «Editar texto» usan la misma página y el mismo lector.
pub fn abrir_sesion(d: &Documento, e: &nucleo::Result_, exacta: Option<&precision::Escena>, rs: &Recursos) -> Result<Sesion, String> {
    Sesion::abrir_con_pdf(e, exacta, &d.im.rgba, d.im.w, d.im.h, rs, d.texto_pdf.as_ref())
}

// ---------------------------------------------------------------- lotes: un documento por registro

/// Los datos de un lote: columnas y filas (el texto de cada columna, en el orden de `cols`).
#[derive(Clone, Debug, Default)]
#[derive(serde::Serialize, serde::Deserialize)]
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

/// Las variables {{así}} que hay en las cajas de texto, en orden y sin repetir.
pub fn variables(lineas: &[LineaTexto]) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for l in lineas { for x in recrear_lotes::datos::tb_vars(&l.texto) { if !v.contains(&x) { v.push(x); } } }
    v
}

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

/// Qué genera un lote: el patrón del nombre de cada archivo ({{columna}} y {{n}}, el número de fila) y los formatos.
#[derive(Clone, Debug)]
pub struct OpcionesLote { pub patron: String, pub png: bool, pub svg: bool }

/// Lo que dejó un lote: archivos escritos y las filas que no se pudieron hacer (con el porqué).
#[derive(Clone, Debug, Default)]
pub struct ResultadoLote { pub escritos: usize, pub filas_mal: Vec<String> }

/// Genera un documento por fila de `tabla` en `carpeta`: en cada caja, cada {{variable}} se cambia por su columna, se
/// reconstruye lo de detrás de las letras viejas y se guarda la imagen (PNG) y/o el SVG con el texto editable. Un texto
/// que no cabe puede bajar su cuerpo hasta el 85 %; si ni así cabe, esa fila no se escribe, se anota en
/// «informe-lote.txt» y el lote sigue. Los nombres repetidos llevan -2, -3… `hechos` cuenta las filas terminadas.
pub fn generar_lote(ses: &Sesion, rs: &Recursos, tabla: &TablaLotes, carpeta: &std::path::Path, o: &OpcionesLote,
                    hechos: &std::sync::atomic::AtomicUsize) -> Result<ResultadoLote, String> {
    use std::sync::atomic::Ordering;
    if !o.png && !o.svg { return Err("Elige al menos un formato (PNG o SVG).".into()); }
    let lineas = ses.lineas(rs);
    let con_var: Vec<&LineaTexto> = lineas.iter().filter(|l| !recrear_lotes::datos::tb_vars(&l.texto).is_empty()).collect();
    if con_var.is_empty() { return Err("Ninguna caja tiene variables: escribe {{columna}} en las cajas que cambian en cada documento.".into()); }
    std::fs::create_dir_all(carpeta).map_err(|e| format!("No pude crear «{}»: {e}", carpeta.display()))?;
    let mut usados: std::collections::HashSet<String> = Default::default();
    let mut base_ses = ses.clone();
    for l in &con_var { base_ses.permitir_reducir(&l.uid, 0.85); }
    let mut res = ResultadoLote::default();
    for (i, fila) in tabla.filas.iter().enumerate() {
        let mut s = base_ses.clone();
        let mut mal = None;
        for l in &con_var {
            let nuevo = rellenar(&l.texto, &tabla.cols, fila);
            if let Err(e) = s.cambiar(&l.uid, &nuevo, rs) { mal = Some(format!("fila {}: «{}»: {e}", i + 1, nuevo.replace('\n', " "))); break; }
        }
        if let Some(m) = mal { res.filas_mal.push(m); hechos.store(i + 1, std::sync::atomic::Ordering::Relaxed); continue; }
        // el nombre: el patrón con los datos de la fila; {{n}} es el número de fila (desde 1)
        let mut cols = tabla.cols.clone(); cols.push("n".into());
        let mut f2 = fila.clone(); f2.push(format!("{:0w$}", i + 1, w = tabla.filas.len().to_string().len()));
        let mut base = nombre_seguro(&rellenar(&o.patron, &cols, &f2));
        if usados.contains(&base.to_lowercase()) { let mut k = 2; while usados.contains(&format!("{base}-{k}").to_lowercase()) { k += 1; } base = format!("{base}-{k}"); }
        usados.insert(base.to_lowercase());
        if o.png { let (w, h, px) = s.pintar(rs); guardar(&carpeta.join(format!("{base}.png")), &png_rgba(w, h, &px)?)?; res.escritos += 1; }
        if o.svg { guardar(&carpeta.join(format!("{base}.svg")), s.svg(rs).as_bytes())?; res.escritos += 1; }
        hechos.store(i + 1, Ordering::Relaxed);
    }
    if !res.filas_mal.is_empty() {
        let t = format!("Recrear {}: lote de «{}» ({} filas)\nFilas sin hacer ({}):\n{}\n", env!("CARGO_PKG_VERSION"), tabla.archivo, tabla.filas.len(), res.filas_mal.len(), res.filas_mal.join("\n"));
        guardar(&carpeta.join("informe-lote.txt"), t.as_bytes())?;
    }
    Ok(res)
}
