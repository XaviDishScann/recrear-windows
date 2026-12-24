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
#[derive(serde::Serialize,serde::Deserialize)]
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
#[derive(serde::Serialize,serde::Deserialize)]
pub struct Sesion { pub sc: EscenaDoc, pub tipo: String, pub ms_leer: u128, pub todo_editable: bool, pub pdf_directo: bool }

/// La comparación de pdf_doc::filas ya exige contraste RGB ≥ 40. Pedimos además que
/// la intersección de tinta con la dibujada cubra al menos el 90 % de su unión en
/// CADA tramo. Un rótulo fiable no justifica descartar el resto de la página.
fn filas_pdf(src: &Img, tp: &crate::pdf::TextoPag, cat: &Catalogo) -> Option<Vec<Entrada>> {
    if !tp.simple() || tp.tramos.iter().any(|r| r.x < 0.0 || r.y < 0.0
        || r.x + r.w > src.w as f64 || r.y > src.h as f64) { return None; }
    let (filas, log, _) = crate::pdf_doc::filas(src, tp, cat)?;
    if log.invisibles != 0 || log.incrustada != 0 || filas.len() != tp.tramos.len() { return None; }
    for (e, t) in filas.iter().zip(&tp.tramos) {
        let cara = cat.familia(&e.fam)?.cara_estilo(e.wt, e.it)?;
        if !(0.90..=1.0).contains(&e.sc) || e.text != t.text || e.size != t.size
            || !e.text.chars().all(|c| cara.tiene(c as u32)) { return None; }
    }
    Some(filas)
}

impl Sesion {
    /// Lee el texto del Original (`orig`, RGBA de `w` × `h`) y monta la capa editable sobre la recreación `rec`.
    /// `exacta`: la escena con la capa «Corrección exacta», para que la capa editable sin cambios sea idéntica al Original.
    pub fn abrir(rec: &recrear_nucleo::nucleo::Result_, exacta: Option<&recrear_nucleo::precision::Escena>, orig: &[u8], w: usize, h: usize, rs: &Recursos) -> Result<Sesion, String> {
        Self::abrir_con_pdf(rec, exacta, orig, w, h, rs, None)
    }

    /// Usa los tramos digitales cuando todos concuerdan con el dibujo. Si falta alguno,
    /// vuelve a leer la página completa por OCR, sin mezclar ni duplicar líneas.
    pub fn abrir_con_pdf(rec: &recrear_nucleo::nucleo::Result_, exacta: Option<&recrear_nucleo::precision::Escena>,
        orig: &[u8], w: usize, h: usize, rs: &Recursos, pdf: Option<&crate::pdf::TextoPag>) -> Result<Sesion, String> {
        let t0 = std::time::Instant::now();
        let src = Img { w, h, rgba: orig.to_vec() };
        let montar = |ent: &[Entrada], pdf_directo: bool| {
            let an = analizar(ent, w as f64, h as f64);
            let mut sc = EscenaDoc::de(rec);
            if let Some(pe) = exacta { sc.poner_exacta(pe); }
            ed::materializar(&mut sc, &an, &rs.cat);
            sc.orig = Some(Arc::new(crate::fondo::Orig::de_rgba(w, h, orig)));
            if pdf_directo {
                for e in sc.cajas.iter_mut().filter(|e| e.is_doc) { e.sem.source = "pdf"; }
            } else {
                ed::calibrar(&mut sc.cajas, &src, &rs.cat);
                sc.prob_texto = crate::detector_nn::global().and_then(|d| d.mapa_de(orig, w, h));
            }
            Sesion { sc, tipo: an.tipo.r#type, ms_leer: t0.elapsed().as_millis(), todo_editable: false, pdf_directo }
        };
        if let Some(tp) = pdf {
            let directa = recrear_nucleo::entrada::atrapar(|| {
                let ent = filas_pdf(&src, tp, &rs.cat)?;
                let ses = montar(&ent, true);
                let n = ses.sc.cajas.iter().filter(|e| e.is_doc && !e.del).map(|e| e.doc_geo.len()).sum::<usize>();
                (n == ent.len()).then_some(ses)
            });
            if let Ok(Some(ses)) = directa { return Ok(ses); }
        }
        let mut lector = Lector::nuevo(&rs.tessdata, "spa+eng")?;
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
        Ok(montar(&ent, false))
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
    pub fn cambiar(&mut self, uid: &str, texto: &str, rs: &Recursos) -> Result<&'static str, String> {
        if self.sc.caja(uid).is_none() { return Err("Esa caja de texto ya no existe.".into()); }
        let a = ed::set_text(&mut self.sc, uid, texto, &rs.cat);
        crate::fondo::al_dia(&mut self.sc);
        if a.ok { Ok(a.how) } else { Err(match a.over { Some(o) => format!("El texto nuevo no cabe: sobran {o:.0} px."), None => "No pude poner ese texto.".into() }) }
    }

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
