//! «Comprobar este equipo» (menú «•••»): las pruebas reales de Recrear en el PC del usuario, con un clic y sin consola.
//! Muestras que viajan dentro del programa (PNG, JPG, WebP, TIFF, SVG, PDF y un texto con tildes):
//!   - cada una se abre y se recrea, y la recreación tiene 0 píxeles distintos del Original pintada por la app, como SVG
//!     y dibujada por otro programa (resvg);
//!   - la gráfica de este equipo (AMD, Nvidia, Intel) frente al procesador: tiene que dar lo mismo;
//!   - el texto: fuentes, idiomas y segundo lector cargados; la muestra se lee bien, la capa editable sin cambios es
//!     idéntica al Original y un cambio de texto funciona.
//! El informe queda también en %LOCALAPPDATA%\Recrear\comprobacion.txt.
mod error_rgb;
use crate::trabajo::{self, Modo, Motor};
use recrear_nucleo::precision;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Estado { Bien, Aviso, Mal }

#[derive(Clone, Debug)]
pub struct Linea { pub que: String, pub estado: Estado, pub detalle: String }

#[derive(Clone, Debug, Default)]
pub struct Informe { pub lineas: Vec<Linea>, pub segundos: f64 }

impl Informe {
    /// Sin ningún fallo (los avisos no cuentan: la app funciona igual).
    pub fn ok(&self) -> bool { !self.lineas.is_empty() && self.fallos() == 0 }
    pub fn fallos(&self) -> usize { self.lineas.iter().filter(|l| l.estado == Estado::Mal).count() }
    pub fn avisos(&self) -> usize { self.lineas.iter().filter(|l| l.estado == Estado::Aviso).count() }
    pub fn resumen(&self) -> String {
        if self.lineas.is_empty() { return "Sin pruebas ejecutadas".into(); }
        let (mal, avisos) = (self.fallos(), self.avisos());
        format!("Correctas {} de {} · Avisos {} · Fallos {}", self.lineas.len() - mal - avisos, self.lineas.len(), avisos, mal)
    }
    /// El informe como texto (para copiarlo o guardarlo).
    pub fn texto(&self) -> String {
        let mut s = format!("Comprobación de Recrear {} ({:.0} s)\n", env!("CARGO_PKG_VERSION"), self.segundos);
        for l in &self.lineas { s.push_str(&format!("{} {}: {}\n", match l.estado { Estado::Bien => "[bien] ", Estado::Aviso => "[aviso]", Estado::Mal => "[FALLO]" }, l.que, l.detalle)); }
        s.push_str(&format!("{}\n", self.resumen()));
        s
    }
}

/// Las muestras de la recreación 1:1 (dentro del .exe).
const MUESTRAS: &[(&str, &[u8])] = &[
    ("castillo.png", include_bytes!("../comprobar/openmoji_castillo.png")),
    ("foto.jpg", include_bytes!("../comprobar/castillo_foto.jpg")),
    ("castillo.webp", include_bytes!("../comprobar/castillo.webp")),
    ("castillo.tif", include_bytes!("../comprobar/castillo.tif")),
    ("dibujo.svg", include_bytes!("../comprobar/dibujo.svg")),
    ("documento.pdf", include_bytes!("../comprobar/documento.pdf")),
];
/// La muestra del texto: dos líneas con tildes, «nº» y una fecha.
const TEXTO: &[u8] = include_bytes!("../comprobar/texto.png");
const TEXTO_ESPERADO: [&str; 2] = ["Comprobación de Recrear", "Factura nº 2026 · Válida hasta el 31/12/2026"];

/// Cuántos pasos tiene la comprobación (para la barra de progreso).
pub fn pasos() -> usize { MUESTRAS.len() + 5 }

fn norm(t: &str) -> String { t.split_whitespace().collect::<Vec<_>>().join(" ") }

/// La base se mide en la misma escena del motor fiel. Solo las salidas con
/// corrección tienen que ser exactas para que pase la comprobación 1:1.
fn medir_recreacion(d: &trabajo::Documento, r: trabajo::Recreacion) -> Result<String, String> {
    if r.motor != Motor::Fiel {
        return Err(format!("Se solicitó el motor fiel y se usó {:?}.", r.motor));
    }
    let mut escena = r.exacta.ok_or("Falta la escena del motor fiel para medir las formas.")?;
    let (w, h) = (escena.w, escena.h);
    let original = (d.im.w, d.im.h, d.im.rgba.as_slice());
    let medir = |rgba: &[u8]| error_rgb::medir(original, (w, h, rgba));
    let app = medir(&r.pintado)?;
    // Skia pinta la geometría redondeada del SVG. resvg abre los bytes exportados.
    let geometria = medir(&precision::pintar(&escena, true))?;
    let quedan_svg = r.quedan_svg.ok_or("No se pudo medir el SVG exportado al recrear.")?;
    let svg = medir(&trabajo::pintar_con_resvg(
        &r.svg,
        w.try_into().map_err(|_| "Ancho excesivo para resvg.")?,
        h.try_into().map_err(|_| "Alto excesivo para resvg.")?,
    )?)?;

    // La escena es local al diagnóstico. Pintar otra vez sin los tramos de
    // corrección permite medir la base sin deducirla de la nota del motor.
    std::sync::Arc::make_mut(&mut escena).exacta.clear();
    let base = medir(&precision::pintar(&escena, false))?;
    let cabecera = format!(
        "{w} × {h} px · formas sin corrección {} · {} píxeles de corrección",
        base.resumen(), r.corregidos
    );
    if r.quedan != app.distintos || quedan_svg != svg.distintos {
        return Err(format!(
            "{cabecera} · El recuento de píxeles distintos cambió al verificar. App {} → {}, SVG {} → {}.",
            r.quedan, app.distintos, quedan_svg, svg.distintos
        ));
    }
    if app.distintos != 0 || geometria.distintos != 0 || svg.distintos != 0 {
        return Err(format!(
            "{cabecera} · app {} · geometría SVG {} · SVG reabierto con resvg {}",
            app.resumen(), geometria.resumen(), svg.resumen()
        ));
    }
    // Las tres mediciones son exactas y comparten todos los valores.
    Ok(format!("{cabecera} · 0 píxeles distintos (app, SVG y resvg) · resultado final {}", app.resumen()))
}

/// Hace toda la comprobación. `hechos` avanza paso a paso (lo lee la barra de progreso).
pub fn comprobar(hechos: &AtomicUsize) -> Informe {
    let t0 = std::time::Instant::now();
    let mut inf = Informe::default();
    let mut poner = |que: &str, estado: Estado, detalle: String| inf.lineas.push(Linea { que: que.into(), estado, detalle });
    let paso = || { hechos.fetch_add(1, Ordering::Relaxed); };

    // 1. el programa y el equipo
    let (total, libre) = recrear_nucleo::equipo::memoria();
    poner("Programa", Estado::Bien, format!("Recrear {} · versión {} · {} hilos · {:.1} GB de memoria ({:.1} GB libres)", env!("CARGO_PKG_VERSION"),
        if recrear_nucleo::cpu::avanzada() { "AVX2 (CPU moderna)" } else { "para cualquier PC" }, recrear_nucleo::equipo::hilos(), total as f64 / 1e9, libre as f64 / 1e9));
    paso();

    let topo = recrear_nucleo::equipo::detectar();
    let equipo = if topo.fisicos>0 {
        format!("{} núcleos físicos · {} clases de rendimiento · {} grupos · ",topo.fisicos,topo.clases,topo.grupos)
    } else { String::new() };
    poner("Recursos", Estado::Bien,format!("{equipo}{} procesadores lógicos · {} hilos de cálculo · {} MiB para la tanda actual",topo.logicos,rayon::current_num_threads(),recrear_nucleo::equipo::presupuesto_bytes() >> 20));

    // 2. recreación 1:1 de cada muestra
    for (nombre, bytes) in MUESTRAS {
        let t = std::time::Instant::now();
        let r = recrear_nucleo::entrada::atrapar(|| -> Result<String, String> {
            let d = trabajo::abrir_bytes(nombre, bytes, 0)?;
            let r = trabajo::recrear(&d, Motor::Fiel, Modo::Exacta)?;
            let detalle = medir_recreacion(&d, r)?;
            Ok(format!("{detalle} · {:.1} s", t.elapsed().as_secs_f64()))
        });
        match r {
            Ok(Ok(d)) => poner(&format!("Recrear {nombre}"), Estado::Bien, d),
            Ok(Err(e)) => poner(&format!("Recrear {nombre}"), Estado::Mal, e),
            Err(e) => poner(&format!("Recrear {nombre}"), Estado::Mal, format!("fallo interno: {}", recrear_nucleo::entrada::texto_panico(&*e))),
        }
        paso();
    }

    // 3. la gráfica frente al procesador
    let g = recrear_nucleo::entrada::atrapar(|| -> (Estado, String) {
        if let Some(n) = recrear_nucleo::comparar::instalado() { return (Estado::Bien, format!("{n}: comparación verificada con el procesador")); }
        match recrear_gpu::Gpu::sin_comprobar() {
            None => (Estado::Aviso, "No se pudo probar una GPU compatible. Se usa el procesador.".into()),
            Some(g) if g.tipo == "Cpu" => (Estado::Aviso, format!("Solo hay emulación por software ({}). GPU física sin probar.", g.describe())),
            Some(g) => if g.autoprueba() { (Estado::Bien, format!("{}: da lo mismo que el procesador", g.describe())) }
                       else { (Estado::Aviso, format!("{}: NO da lo mismo que el procesador, así que no se usa (todo va en el procesador, sin errores). Manda este informe.", g.describe())) },
        }
    });
    match g { Ok((e, d)) => poner("Gráfica", e, d), Err(e) => poner("Gráfica", Estado::Aviso, format!("no se pudo probar ({}); todo va en el procesador", recrear_nucleo::entrada::texto_panico(&*e))) }
    paso();

    // 4. el texto: datos, lectores y la muestra
    let rs = match trabajo::recursos_texto() {
        Ok(rs) => {
            let inst = rs.cat.familias.iter().filter(|f| f.src == 's').count();
            poner("Fuentes e idiomas", Estado::Bien, format!("{} familias libres y {} instaladas en este equipo; idiomas español e inglés; Tesseract {}",
                rs.cat.familias.len() - inst, inst, recrear_texto::tess::version()));
            Some(rs)
        }
        Err(e) => { poner("Fuentes e idiomas", Estado::Mal, e); None }
    };
    paso();
    match recrear_texto::lector_nn::global() {
        Some(_) => poner("Segundo lector", Estado::Bien, "PP-OCRv5 cargado: cada línea dudosa se decide por el dibujo".into()),
        None => poner("Segundo lector", Estado::Aviso, format!("no está (falta «{}»): se lee solo con Tesseract", recrear_texto::lector_nn::carpeta().display())),
    }
    match recrear_texto::detector_nn::global() {
        Some(_) => poner("Detector de texto", Estado::Bien, "PP-OCRv5 det cargado: también encuentra texto con contorno o sombra sobre fotos".into()),
        None => poner("Detector de texto", Estado::Aviso, format!("no está (falta det.onnx en «{}»): solo el texto que ve Tesseract", recrear_texto::lector_nn::carpeta().display())),
    }
    match recrear_texto::relleno_nn::global() {
        Some(_) => poner("Relleno de fondo", Estado::Bien, "MI-GAN cargado y comprobado: lo de detrás del texto con dibujo o textura lo reconstruye la red".into()),
        None => {
            let hay = recrear_texto::lector_nn::carpeta().join("migan.onnx").is_file();
            if hay { poner("Relleno de fondo", Estado::Aviso, "MI-GAN está desactivado o falló al cargarse o comprobarse. Se usan parches para reconstruir el fondo.".into()) }
            else { poner("Relleno de fondo", Estado::Aviso, format!("no está (falta migan.onnx en «{}»): se copian parches", recrear_texto::lector_nn::carpeta().display())) }
        }
    }
    paso();
    if let Some(rs) = rs {
        let r = recrear_nucleo::entrada::atrapar(|| -> Result<String, String> {
            let d = trabajo::abrir_bytes("texto.png", TEXTO, 0)?;
            let rec = trabajo::recrear(&d, Motor::Fiel, Modo::Exacta)?;
            let mut ses = trabajo::leer_texto(&d, &rec, &rs)?;
            let lineas = ses.lineas(&rs);
            let leido: Vec<String> = lineas.iter().map(|l| norm(&l.texto)).collect();
            for e in TEXTO_ESPERADO { if !leido.iter().any(|l| l == e) { return Err(format!("se leyó {leido:?}; se esperaba «{e}»")); } }
            let (w, h, px) = ses.pintar(&rs);
            let inicial = error_rgb::medir((d.im.w, d.im.h, &d.im.rgba), (w, h, &px))?;
            if inicial.distintos > 0 {
                return Err(format!("La capa de texto sin cambios difiere del Original. {}", inicial.resumen()));
            }
            let l = lineas.iter().find(|l| l.texto.contains("31/12/2026")).ok_or("no encontré la línea de la fecha")?;
            ses.cambiar(&l.uid, &l.texto.replace("2026", "2027"), &rs)?;
            if !ses.lineas(&rs).iter().any(|x| x.texto.contains("31/12/2027")) { return Err("el cambio de texto no se aplicó".into()); }
            let (ancho, alto, editada) = ses.pintar(&rs);
            let cambios = error_rgb::medir((w, h, &px), (ancho, alto, &editada))?.distintos;
            if cambios == 0 { return Err("El texto cambió pero la imagen sigue igual.".into()); }
            Ok(format!("Lectura exacta de {} líneas, capa inicial idéntica y cambio de 2026 a 2027 visible en {cambios} píxeles.", lineas.len()))
        });
        match r {
            Ok(Ok(d)) => poner("Texto editable", Estado::Bien, d),
            Ok(Err(e)) => poner("Texto editable", Estado::Mal, e),
            Err(e) => poner("Texto editable", Estado::Mal, format!("fallo interno: {}", recrear_nucleo::entrada::texto_panico(&*e))),
        }
    } else { poner("Texto editable", Estado::Aviso, "Sin probar por falta de recursos de texto.".into()); }
    paso();
    inf.segundos = t0.elapsed().as_secs_f64();
    // el informe, junto al registro de fallos
    if let Some(dir) = trabajo::registro_fallos().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("comprobacion.txt"), inf.texto());
    }
    inf
}
