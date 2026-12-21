//! La edición del texto de una recreación, para la app: leer las líneas del Original, cambiarlas y exportar el SVG con
//! el texto editable. Son los mismos pasos que miden la prueba de documentos y la de VDE: la lectura (detect_doc y
//! doc_fit, con el afinado nativo de cada línea), el análisis del documento, la capa editable sobre la recreación (sin
//! cambios se ve exactamente la recreación), cada cambio con lo de detrás de las letras viejas reconstruido, y el SVG
//! con cada caja como <text> en su fuente.
use crate::analisis::{analizar, Entrada};
use crate::doc::{doc_fit, detect_doc, DocLog, Fila};
use crate::editable::{self as ed, EscenaDoc};
use crate::fuentes::Catalogo;
use crate::lienzo::Img;
use crate::tess::Lector;
use crate::tipografia::Fam;
use std::path::Path;
use std::sync::Arc;

/// Lo que la edición necesita y se carga una vez: el catálogo de fuentes (las libres que trae la app y las instaladas en
/// el sistema) y la carpeta con los idiomas del lector (inglés y español).
pub struct Recursos { pub cat: Catalogo, pub fams: Vec<Fam>, tessdata: String }

impl Recursos {
    pub fn cargar(fuentes: &Path, tessdata: &Path) -> Result<Recursos, String> {
        if !tessdata.join("eng.traineddata").is_file() || !tessdata.join("spa.traineddata").is_file() {
            return Err(format!("Faltan los idiomas del lector de textos (eng y spa) en «{}».", tessdata.display()));
        }
        let cat = Catalogo::cargar(fuentes).con_sistema();
        if cat.familias.is_empty() { return Err(format!("No encontré fuentes en «{}» ni en el sistema.", fuentes.display())); }
        let fams = crate::ocr::fams_de(&cat.familias);
        Ok(Recursos { cat, fams, tessdata: tessdata.to_string_lossy().into_owned() })
    }
}

/// Una caja de texto, como la enseña la app: su texto, la fuente con la que se recrea y dónde está.
#[derive(Clone, Debug)]
pub struct LineaTexto {
    pub uid: String,
    pub texto: String,
    pub fuente: String,
    pub grosor: u16,
    pub cursiva: bool,
    /// la fuente es una de las instaladas en el sistema (de pago o no), no una de las libres que trae la app
    pub instalada: bool,
    /// x0, y0, x1, y1 en píxeles del Original
    pub caja: [f64; 4],
}

#[derive(Clone)]
pub struct Sesion { pub sc: EscenaDoc, pub tipo: String, pub ms_leer: u128, pub todo_editable: bool }

impl Sesion {
    /// Lee el texto del Original (`orig`, RGBA de `w` × `h`) y monta la capa editable sobre la recreación `rec`.
    /// `exacta`: la escena con la capa «Corrección exacta», para que la capa editable sin cambios sea idéntica al Original.
    pub fn abrir(rec: &recrear_nucleo::nucleo::Result_, exacta: Option<&recrear_nucleo::precision::Escena>, orig: &[u8], w: usize, h: usize, rs: &Recursos) -> Result<Sesion, String> {
        let t0 = std::time::Instant::now();
        let mut lector = Lector::nuevo(&rs.tessdata, "spa+eng")?;
        let src = Img { w, h, rgba: orig.to_vec() };
        let p = detect_doc(&src, &mut lector, &rs.fams);
        let mut rows: Vec<Fila> = p.into_iter().filter(|q| q.usar).enumerate()
            .map(|(i, q)| Fila { text: q.text.clone(), p: q, i, f: None, fs: None, read_text: None, variant: None, kept_read: None }).collect();
        let mut d = DocLog::default();
        doc_fit(&src, &mut rows, &rs.fams, &mut d);
        let ent: Vec<Entrada> = rows.iter().filter_map(|r| r.f.as_ref().map(|f| {
            let wl = f.cara().map(|c| c.ancho(&f.text, f.size, 0.0)).unwrap_or(0.0) + f.sp * (f.text.chars().count().saturating_sub(1)) as f64;
            Entrada { text: f.text.clone(), fam: f.nombre().to_string(), wt: f.wt, size: f.size, sp: f.sp, x: f.x, y: f.y, ang: f.ang, fill: f.fill.clone(), conf: r.p.conf, sc: f.sc, w: wl,
                p: [r.p.cx, r.p.cy, r.p.w, r.p.h, r.p.ang], bg: f.bg.clone(), it: f.it, ws: f.ws, esc: f.esc }
        })).collect();
        let an = analizar(&ent, w as f64, h as f64);
        let mut sc = EscenaDoc::de(rec);
        if let Some(pe) = exacta { sc.poner_exacta(pe); }
        ed::materializar(&mut sc, &an, &rs.cat);
        sc.orig = Some(Arc::new(crate::fondo::Orig::de_rgba(w, h, orig)));
        sc.prob_texto = crate::detector_nn::global().and_then(|d| d.mapa_de(orig, w, h));
        Ok(Sesion { sc, tipo: an.tipo.r#type.clone(), ms_leer: t0.elapsed().as_millis(), todo_editable: false })
    }

    pub fn lineas(&self, rs: &Recursos) -> Vec<LineaTexto> {
        self.sc.cajas.iter().filter(|e| e.is_doc && !e.del).map(|e| {
            let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
            for g in &e.doc_geo { let [cx, cy, w, h, _] = g.p; b = [b[0].min(cx - w / 2.0), b[1].min(cy - h / 2.0), b[2].max(cx + w / 2.0), b[3].max(cy + h / 2.0)]; }
            if !b[0].is_finite() { b = [e.x, e.y - e.size, e.x, e.y]; }
            LineaTexto { uid: e.uid.clone(), texto: e.plain(), fuente: e.font.clone(), grosor: e.wt, cursiva: e.it,
                instalada: rs.cat.familia(&e.font).map_or(false, |f| f.src == 's'), caja: b }
        }).collect()
    }

    /// Cambia el texto de una caja y reconstruye lo de detrás de las letras viejas. Devuelve cómo cupo («tal cual»,
    /// con menos espaciado…) o por qué no se pudo.
    pub fn cambiar(&mut self, uid: &str, texto: &str, rs: &Recursos) -> Result<&'static str, String> { self.cambiar_ajuste(uid, texto, rs).map(|a| a.how) }

    /// Como `cambiar`, con el ajuste entero: cómo cupo, a qué cuerpo si se redujo (y desde cuál).
    pub fn cambiar_ajuste(&mut self, uid: &str, texto: &str, rs: &Recursos) -> Result<ed::Ajuste, String> {
        if self.sc.caja(uid).is_none() { return Err("Esa caja de texto ya no existe.".into()); }
        let a = ed::set_text(&mut self.sc, uid, texto, &rs.cat);
        crate::fondo::al_dia(&mut self.sc);
        if a.ok { Ok(a) } else { Err(match a.over { Some(o) => format!("El texto nuevo no cabe: sobran {o:.0} px."), None => "No pude poner ese texto.".into() }) }
    }

    /// Lotes (revisión): pone el texto y dice cómo cabe, sin reconstruir lo de detrás (rápido; la escena queda a medias:
    /// es para medir en una copia).
    pub fn medir_cambio(&mut self, uid: &str, texto: &str, cat: &crate::fuentes::Catalogo) -> Option<ed::Ajuste> {
        self.sc.caja(uid)?;
        Some(ed::set_text(&mut self.sc, uid, texto, cat))
    }

    /// El color de las letras de una caja y el del fondo de detrás (el medido en el Original; si no, el de la escena).
    pub fn colores_caja(&self, uid: &str) -> Option<(String, String)> {
        let e = &self.sc.cajas[self.sc.caja(uid)?];
        let hex = |h: &str| h.len() == 7 && h.starts_with('#') && h[1..].chars().all(|c| c.is_ascii_hexdigit());
        let bg = e.doc_geo.iter().map(|g| g.bg.clone()).find(|b| hex(b)).unwrap_or_else(|| self.sc.background.clone());
        Some((e.fill.clone(), bg))
    }

    /// Lotes: una pieza de tramos de píxeles enteros (x, y, largo; 1 px de alto) de un color, encima de todo lo demás
    /// (los QR). Se pinta igual en el PNG, el SVG y el PDF.
    pub fn poner_tramos(&mut self, fill: &str, runs: Vec<i32>) {
        if runs.len() < 3 { return; }
        let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for t in runs.chunks_exact(3) { x0 = x0.min(t[0]); x1 = x1.max(t[0] + t[2]); y0 = y0.min(t[1]); y1 = y1.max(t[1] + 1); }
        let z = self.sc.piezas.iter().map(|x| x.z).chain(self.sc.cajas.iter().map(|x| x.z)).fold(0.0, f64::max) + 1.0;
        let k = self.sc.piezas.iter().filter(|p| p.by == "qr").count() + 1;
        self.sc.piezas.push(ed::Pieza { id: format!("q{k}"), uid: format!("u{}", ed::fnv(&format!("qr|{k}|{x0}|{y0}|{fill}"))), z, fill: fill.to_uppercase(), paths: vec![],
            bb: [x0 as f64, y0 as f64, (x1 - x0) as f64, (y1 - y0) as f64], layer: ed::CAPA_TEXTOS, doc_of: None, del: false, runs: Some(runs), fondo: None, doc_cover: None,
            doc_layer: None, by: "qr", exacta: false });
    }

    /// El PDF de esta página (una sola), a `dpi` (0 = 96 ppp): ver pdf_salida. Devuelve también si todo el texto salió
    /// como texto de verdad (seleccionable).
    pub fn pdf(&self, rs: &Recursos, dpi: u32) -> (Vec<u8>, bool) { crate::pdf_salida::pdf(&[&self.sc], &rs.cat, dpi) }

    /// Lotes: si un texto nuevo de la caja `uid` no cabe ni con menos espaciado, su cuerpo puede bajar hasta `min` (en
    /// tanto por uno del actual) en vez de quedarse sin poner. Las demás reglas de la caja no cambian.
    pub fn permitir_reducir(&mut self, uid: &str, min: f64) {
        if let Some(i) = self.sc.caja(uid) { let e = &mut self.sc.cajas[i]; e.edit.overflow_policy = "shrink"; e.edit.min_size = Some(min * e.size); }
    }

    /// La recreación con los cambios, pintada a tamaño real (RGBA).
    pub fn pintar(&self, rs: &Recursos) -> (usize, usize, Vec<u8>) { ed::pintar(&self.sc, &rs.cat, 1.0) }

    /// Pasa todas las cajas a texto vivo (las letras de la recreación se van a la capa oculta y lo de detrás se
    /// reconstruye), para que el SVG lleve todo el texto editable y no solo lo cambiado. Devuelve cuántas cajas pasó.
    pub fn todo_a_texto(&mut self) -> usize {
        if self.todo_editable { return 0; }
        self.todo_editable = true;
        crate::svg_editable::todo_texto(&mut self.sc)
    }

    /// El SVG con el texto editable: cada caja viva es un <text> con su fuente (incrustada si su licencia lo permite).
    pub fn svg(&self, rs: &Recursos) -> String { crate::svg_editable::svg(&self.sc, &rs.cat) }

    /// El SVG dibujado por otro programa (resvg, Rust puro), con las mismas fuentes: para comprobar que se ve como en la app.
    pub fn dibujar_svg(&self, svg: &str, rs: &Recursos) -> Option<(usize, usize, Vec<u8>)> { crate::svg_editable::dibujar_resvg(svg, &self.sc, &rs.cat) }
}
