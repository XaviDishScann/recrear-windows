//! QR en la plantilla de un lote: una caja de texto cuyo texto entero es `{{qr:columna}}` (o `{{qr:…{{columna}}…}}`,
//! un texto que combina columnas) se cambia en cada documento por un QR con ese dato.
//!
//! Reglas, iguales para todas las filas para que cada documento tenga la misma geometría:
//! - el QR es un cuadrado anclado en la esquina de arriba a la izquierda de la caja, de lado el lado mayor de la caja
//!   (sin salirse del documento); dentro va la zona de silencio de 4 módulos, del color del fondo;
//! - el módulo mide un número entero de píxeles (el mayor que cabe) y todas las filas usan la misma versión (la mayor
//!   que necesiten), así que todos los QR del lote miden lo mismo y caen en los mismos píxeles;
//! - se dibuja con tramos de píxeles enteros (x, y, largo; 1 px de alto), igual que el fondo reconstruido: el PNG, el SVG
//!   y el PDF caen exactamente en los mismos píxeles;
//! - el módulo tiene que medir al menos 2 px (y, si el documento tiene resolución, al menos 0,25 mm): si no, «QR no cabe».
use crate::qr::{self, Ecc, Qr};

/// Módulos de margen (zona de silencio) a cada lado, como pide la norma.
pub const ZONA: usize = 4;
/// Lo mínimo que puede medir un módulo en píxeles (con menos, un lector no distingue los módulos).
pub const MODULO_MIN_PX: usize = 2;
/// Lo mínimo que puede medir un módulo impreso (0,25 mm, lo habitual para que lo lea un móvil).
pub const MODULO_MIN_MM: f64 = 0.25;
/// Corrección de errores: M (15 %), la habitual.
pub const ECC: Ecc = Ecc::M;

/// Si el texto entero de una caja es `{{qr:…}}`: la plantilla del dato del QR (`{{columna}}`, o el texto con sus
/// `{{columnas}}` tal cual). None si la caja no es un QR.
pub fn marcador(texto: &str) -> Option<String> {
    let t = texto.trim();
    let r = t.strip_prefix("{{")?.strip_suffix("}}")?.trim_start();
    if r.len() < 3 || !r.is_char_boundary(3) || !r[..3].eq_ignore_ascii_case("qr:") { return None; }
    let r = r[3..].trim();
    if r.is_empty() { return None; }
    // las llaves de dentro tienen que estar emparejadas: «{{qr:a}} y {{b}}» no es un QR, son dos variables
    let (b, mut prof, mut i) = (r.as_bytes(), 0i32, 0usize);
    while i + 1 < b.len() {
        if &b[i..i + 2] == b"{{" { prof += 1; i += 2; } else if &b[i..i + 2] == b"}}" { prof -= 1; if prof < 0 { return None; } i += 2; } else { i += 1; }
    }
    if prof != 0 { return None; }
    if r.contains("{{") { Some(r.to_string()) } else { Some(format!("{{{{{r}}}}}")) }
}

/// Las variables del dato de un QR (en orden y sin repetir).
pub fn variables(plantilla: &str) -> Vec<String> { crate::datos::tb_vars(plantilla) }

/// Lo mínimo que puede medir un módulo en píxeles con esa resolución (0: sin resolución conocida).
pub fn modulo_min(dpi: u32) -> usize {
    if dpi == 0 { return MODULO_MIN_PX; }
    MODULO_MIN_PX.max((MODULO_MIN_MM / 25.4 * dpi as f64 - 1e-9).ceil() as usize)
}

/// El cuadrado del QR: esquina (en píxeles enteros del documento) y lado disponible.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cuadro { pub x: i64, pub y: i64, pub lado: usize }

/// El cuadrado de una caja (x0, y0, x1, y1) en un documento de `w` × `h`: anclado arriba a la izquierda, de lado el lado
/// mayor de la caja, sin salirse del documento.
pub fn cuadro(caja: [f64; 4], w: f64, h: f64) -> Cuadro {
    let x = caja[0].round().max(0.0); let y = caja[1].round().max(0.0);
    let lado = (caja[2] - caja[0]).max(caja[3] - caja[1]).round().min(w.floor() - x).min(h.floor() - y).max(0.0);
    Cuadro { x: x as i64, y: y as i64, lado: lado as usize }
}

/// Módulos por lado de una versión, con la zona de silencio.
pub fn modulos(version: usize) -> usize { 4 * version + 17 + 2 * ZONA }

/// El módulo (px enteros) de una versión en un lado.
pub fn modulo(lado: usize, version: usize) -> usize { lado / modulos(version) }

/// La versión más alta que cabe en ese lado con módulos de al menos `min_px` (0: ni la versión 1).
pub fn version_max(lado: usize, min_px: usize) -> usize { (1..=40).rev().find(|&v| modulo(lado, v) >= min_px.max(1)).unwrap_or(0) }

/// La versión mínima del dato (la que elige el codificador de la web).
pub fn version_de(dato: &str) -> Result<usize, String> { qr::encode(dato, ECC, None).map(|q| q.version) }

/// La geometría de los QR de un lote: dónde, de qué versión y de cuántos píxeles el módulo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Geometria { pub x: i64, pub y: i64, pub version: usize, pub modulo: usize }
impl Geometria {
    /// Píxeles por lado del QR dibujado (con la zona de silencio).
    pub fn px(&self) -> usize { modulos(self.version) * self.modulo }
}

/// La geometría común de un lote y, por fila, por qué no cabe su QR (None: cabe). Todas las filas que caben usan la
/// misma versión (la mayor que necesiten) y el mismo módulo, así que todos los QR miden lo mismo.
pub fn geometria(datos: &[String], c: Cuadro, min_px: usize) -> (Option<Geometria>, Vec<Option<String>>) {
    let vmax = version_max(c.lado, min_px);
    let mut errores = Vec::with_capacity(datos.len()); let mut v_comun = 0;
    for d in datos {
        let e = match version_de(d) {
            Err(_) => Some(format!("QR no cabe: «{}» es demasiado largo para un QR.", corto(d))),
            Ok(_) if vmax == 0 => Some(format!("QR no cabe: el cuadrado de la caja mide {} px y ni el QR más pequeño ({} módulos con el margen) tiene módulos de {min_px} px.", c.lado, modulos(1))),
            Ok(v) if v > vmax => Some(format!("QR no cabe: «{}» necesita un QR de {} módulos (versión {v}); en {} px salen módulos de {} px y el mínimo es {min_px} px.", corto(d), modulos(v), c.lado, modulo(c.lado, v))),
            Ok(v) => { v_comun = v_comun.max(v); None }
        };
        errores.push(e);
    }
    let g = (v_comun > 0).then(|| Geometria { x: c.x, y: c.y, version: v_comun, modulo: modulo(c.lado, v_comun) });
    (g, errores)
}

fn corto(s: &str) -> String { let t: String = s.chars().take(40).collect(); if t.len() < s.len() { format!("{t}…") } else { t } }

/// El QR de un dato en la versión del lote.
pub fn codificar(dato: &str, g: &Geometria) -> Result<Qr, String> {
    qr::encode(dato, ECC, Some(g.version)).map_err(|_| format!("QR no cabe: «{}» no cabe en la versión {} del lote.", corto(dato), g.version))
}

/// Los tramos de píxeles (x, y, largo: 1 px de alto) del QR: el cuadrado claro entero (con la zona de silencio) y los
/// módulos oscuros, que se dibujan encima.
pub fn tramos(q: &Qr, g: &Geometria) -> (Vec<i32>, Vec<i32>) {
    let (m, total) = (g.modulo as i32, g.px() as i32);
    let (x0, y0) = (g.x as i32, g.y as i32);
    let mut claro = Vec::with_capacity(3 * total as usize);
    for py in 0..total { claro.extend([x0, y0 + py, total]); }
    let mut oscuro = Vec::new();
    for (r, fila) in q.modules.iter().enumerate() {
        let mut c = 0;
        while c < fila.len() {
            if !fila[c] { c += 1; continue; }
            let mut e = c; while e < fila.len() && fila[e] { e += 1; }
            for k in 0..m { oscuro.extend([x0 + (ZONA + c) as i32 * m, y0 + (ZONA + r) as i32 * m + k, (e - c) as i32 * m]); }
            c = e;
        }
    }
    (claro, oscuro)
}

/// Los colores del QR: el de las letras de la caja sobre el del fondo si se distinguen bien (luminancia con al menos la
/// mitad de diferencia y lo oscuro sobre lo claro); si no, negro sobre blanco, que es lo que lee cualquier móvil.
pub fn colores(tinta: &str, fondo: &str) -> (String, String) {
    let lum = |h: &str| -> Option<f64> {
        if h.len() != 7 || !h.starts_with('#') { return None; }
        let v = u32::from_str_radix(&h[1..], 16).ok()?;
        let c = |s: u32| { let x = ((v >> s) & 255) as f64 / 255.0; if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) } };
        Some(0.2126 * c(16) + 0.7152 * c(8) + 0.0722 * c(0))
    };
    match (lum(tinta), lum(fondo)) {
        (Some(t), Some(f)) if f - t >= 0.5 => (tinta.to_uppercase(), fondo.to_uppercase()),
        _ => ("#000000".into(), "#FFFFFF".into()),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn marcador_de_qr() {
        assert_eq!(marcador("{{qr:enlace}}").as_deref(), Some("{{enlace}}"));
        assert_eq!(marcador("  {{ QR: enlace }} ").as_deref(), Some("{{enlace}}"));
        assert_eq!(marcador("{{qr:https://x.es/?id={{id}}&n={{ nombre }}}}").as_deref(), Some("https://x.es/?id={{id}}&n={{ nombre }}"));
        assert_eq!(marcador("{{qr:{{id}}}}").as_deref(), Some("{{id}}"));
        assert_eq!(marcador("{{enlace}}"), None);
        assert_eq!(marcador("{{qr:}}"), None);
        assert_eq!(marcador("ver {{qr:enlace}}"), None);
        assert_eq!(marcador("{{qr:a}} y {{b}}"), None);
        assert_eq!(marcador("{{qr:{{a}}"), None);
        assert_eq!(marcador("{{qñ:a}}"), None);
        assert_eq!(variables(&marcador("{{qr:https://x.es/{{id}}/{{nombre}}/{{id}}}}").unwrap()), ["id", "nombre"]);
        assert_eq!(variables(&marcador("{{qr:enlace}}").unwrap()), ["enlace"]);
    }

    #[test]
    fn modulo_y_cabida() {
        assert_eq!(modulos(1), 29);
        assert_eq!(modulo(100, 1), 3);
        assert_eq!(modulo(57, 1), 1);
        assert_eq!(version_max(58, 2), 1);
        assert_eq!(version_max(57, 2), 0);
        assert_eq!(version_max(100, 2), 6); // 4·6+25 = 49 módulos → 2 px; la 7 (53) ya no
        assert_eq!(modulo_min(0), 2);
        assert_eq!(modulo_min(96), 2);
        assert_eq!(modulo_min(300), 3);
        assert_eq!(modulo_min(600), 6);
        // el cuadrado: lado mayor de la caja, anclado arriba a la izquierda, sin salirse
        assert_eq!(cuadro([10.4, 20.6, 110.0, 40.0], 1000.0, 1000.0), Cuadro { x: 10, y: 21, lado: 100 });
        assert_eq!(cuadro([950.0, 20.0, 1100.0, 40.0], 1000.0, 1000.0), Cuadro { x: 950, y: 20, lado: 50 });
        // un dato que no cabe se avisa con el porqué; los demás siguen con la versión común
        let datos = vec!["https://recrear.es/a".to_string(), "x".repeat(300), "1".into()];
        let (g, e) = geometria(&datos, Cuadro { x: 0, y: 0, lado: 120 }, 2);
        let g = g.unwrap();
        assert!(e[0].is_none() && e[2].is_none());
        assert!(e[1].as_deref().unwrap().starts_with("QR no cabe:"), "{:?}", e[1]);
        assert_eq!(g.version, version_de(&datos[0]).unwrap());
        assert!(g.modulo >= 2 && g.px() <= 120);
        let (g0, e0) = geometria(&datos[..1], Cuadro { x: 0, y: 0, lado: 40 }, 2);
        assert!(g0.is_none() && e0[0].as_deref().unwrap().contains("ni el QR más pequeño"));
    }

    #[test]
    fn version_fija_para_todo_el_lote() {
        let datos: Vec<String> = ["1", "https://recrear.es/documento/2027/abc", "HOLA"].iter().map(|s| s.to_string()).collect();
        let (g, e) = geometria(&datos, Cuadro { x: 5, y: 7, lado: 300 }, 2);
        let g = g.unwrap();
        assert!(e.iter().all(|x| x.is_none()));
        let vs: Vec<usize> = datos.iter().map(|d| version_de(d).unwrap()).collect();
        assert_eq!(g.version, *vs.iter().max().unwrap());
        assert!(vs.iter().min() < vs.iter().max(), "los datos necesitan versiones distintas");
        for d in &datos { let q = codificar(d, &g).unwrap(); assert_eq!(q.version, g.version); assert_eq!(q.n, 4 * g.version + 17); }
    }

    /// Cada módulo oscuro son m × m píxeles y el cuadrado claro, (n + 8)² · m²; nada se sale del cuadrado.
    #[test]
    fn tramos_cuentan_los_pixeles() {
        let g = Geometria { x: 11, y: 13, version: 2, modulo: 3 };
        let q = codificar("Recrear 2027", &g).unwrap();
        let (claro, oscuro) = tramos(&q, &g);
        let px = |t: &[i32]| t.chunks_exact(3).map(|r| r[2] as usize).sum::<usize>();
        let osc = q.modules.iter().flatten().filter(|&&b| b).count();
        assert_eq!(px(&oscuro), osc * 9);
        assert_eq!(px(&claro), g.px() * g.px());
        for r in oscuro.chunks_exact(3).chain(claro.chunks_exact(3)) {
            assert!(r[0] >= 11 && r[1] >= 13 && r[0] + r[2] <= 11 + g.px() as i32 && r[1] < 13 + g.px() as i32);
        }
    }

    #[test]
    fn colores_legibles() {
        assert_eq!(colores("#1a1a1a", "#ffffff"), ("#1A1A1A".to_string(), "#FFFFFF".to_string()));
        assert_eq!(colores("#ffffff", "#000000"), ("#000000".to_string(), "#FFFFFF".to_string()));
        assert_eq!(colores("#777777", "#888888"), ("#000000".to_string(), "#FFFFFF".to_string()));
    }

    /// Un QR dibujado con sus tramos (como lo pinta la app) lo lee otro lector (rqrr) y da el mismo dato.
    #[test]
    fn el_qr_dibujado_se_lee() {
        for (dato, v_lote) in [("https://recrear.es/?id=0042&n=Ana%20P%C3%A9rez", None), ("12345", Some(5)), ("Peña Ñúñez · 2027", None)] {
            let v = v_lote.unwrap_or_else(|| version_de(dato).unwrap());
            let g = Geometria { x: 6, y: 9, version: v, modulo: 3 };
            let q = codificar(dato, &g).unwrap();
            let (claro, oscuro) = tramos(&q, &g);
            let (w, h) = (g.px() + 20, g.px() + 24);
            let mut im = vec![128u8; w * h];
            for (t, val) in [(&claro, 255u8), (&oscuro, 0u8)] {
                for r in t.chunks_exact(3) { for x in r[0]..r[0] + r[2] { im[r[1] as usize * w + x as usize] = val; } }
            }
            let mut p = rqrr::PreparedImage::prepare_from_greyscale(w, h, |x, y| im[y * w + x]);
            let grids = p.detect_grids();
            assert_eq!(grids.len(), 1, "«{dato}»: no encontré el QR");
            let (meta, texto) = grids[0].decode().expect("no se pudo leer");
            assert_eq!(texto, dato);
            assert_eq!(meta.version.0, v);
        }
    }
}
