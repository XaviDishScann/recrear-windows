//! La escena del Estudio y lo que hacen los gestos (el editor de index.html: ED, edSnap/edRestore, punteros y teclas,
//! con el orden, la rejilla y la elección por geometría de p20_lienzo.js).
use crate::lienzo::{self, Lienzo};
use recrear_texto::editable::{self as ed, Caja, EscenaDoc, Giro, Pieza, CAPA_OCULTA, CAPA_TEXTOS};
use recrear_texto::fuentes::Catalogo;
use skia_safe::Path;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// De dónde salen las fuentes de las cajas de texto: el catálogo solo o los recursos de la edición de texto de la app.
pub trait Fuentes: Send + Sync { fn cat(&self) -> &Catalogo; }
impl Fuentes for Catalogo { fn cat(&self) -> &Catalogo { self } }
impl Fuentes for recrear_texto::sesion::Recursos { fn cat(&self) -> &Catalogo { &self.cat } }

/// La transformación de una pieza (e.t de la web).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct T { pub dx: f64, pub dy: f64, pub sx: f64, pub sy: f64, pub rot: f64 }
impl Default for T { fn default() -> T { T { dx: 0.0, dy: 0.0, sx: 1.0, sy: 1.0, rot: 0.0 } } }
impl T { pub fn es_id(&self) -> bool { self.dx == 0.0 && self.dy == 0.0 && self.sx == 1.0 && self.sy == 1.0 && self.rot == 0.0 } }

/// Un elemento de la escena: una pieza (índice en `sc.piezas`) o una caja de texto (índice en `sc.cajas`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Ref { P(usize), C(usize) }

/// Una copia de la escena para deshacer (edSnap): cada pieza y caja en un Arc que se reutiliza mientras no cambie.
#[derive(Clone)]
pub struct Copia { piezas: Vec<Arc<Pieza>>, cajas: Vec<Arc<Caja>>, tr: HashMap<String, T>, pend: Vec<(String, Vec<usize>)>, n_fondo: u64, doc: Option<ed::Documento> }

/// Escribiendo en una caja (ED.tx): su texto letra a letra, el cursor, si es nueva y cómo era al empezar.
#[derive(Clone, Debug)]
pub struct Escribiendo { pub i: usize, pub texto: Vec<char>, pub cursor: usize, pub nueva: bool, antes: String, pub fondo_pendiente: bool }

struct Rejilla { x0: f64, y0: f64, cs: f64, nx: usize, ny: usize, c: Vec<Vec<Ref>> }
impl Rejilla {
    fn celdas(&self, b: [f64; 4]) -> [usize; 4] {
        let cl = |v: f64, n: usize| (v.floor().max(0.0) as usize).min(n - 1);
        [cl((b[0] - self.x0) / self.cs, self.nx), cl((b[1] - self.y0) / self.cs, self.ny), cl((b[2] - self.x0) / self.cs, self.nx), cl((b[3] - self.y0) / self.cs, self.ny)]
    }
}

const fn toca(a: [f64; 4], b: [f64; 4]) -> bool { a[0] < b[2] && a[2] > b[0] && a[1] < b[3] && a[3] > b[1] }
fn une(a: Option<[f64; 4]>, b: [f64; 4]) -> [f64; 4] { match a { None => b, Some(a) => [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])] } }
fn tf(v: f64, d: usize) -> f64 { recrear_nucleo::jsm::to_fixed(v, d).parse().unwrap_or(v) }

/// Cómo alinear lo elegido (con 2 o más cosas) o repartirlo con el mismo hueco (con 3 o más).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Alinear { Izquierda, CentroH, Derecha, Arriba, CentroV, Abajo, RepartirH, RepartirV }

/// Un cambio de estilo de los textos elegidos (inspector): lo que es None no cambia.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Estilo { pub font: Option<String>, pub wt: Option<u16>, pub it: Option<bool>, pub size: Option<f64>, pub tracking: Option<f64>, pub esc: Option<f64> }

pub struct Estudio {
    pub sc: EscenaDoc,
    /// transformaciones de las piezas movidas, por id
    pub tr: HashMap<String, T>,
    pub sel: Vec<Ref>,
    pub hist: Vec<Copia>,
    pub fut: Vec<Copia>,
    pub tx: Option<Escribiendo>,
    pub lienzo: Lienzo,
    pub cat: Option<Arc<dyn Fuentes>>,
    // copias para deshacer y si la pieza o caja ha cambiado desde su copia
    copia_p: Vec<Option<Arc<Pieza>>>, tocada_p: Vec<bool>,
    copia_c: Vec<Option<Arc<Caja>>>, tocada_c: Vec<bool>,
    // orden de pintado (el de editable::pintar: capa, z y posición), con las cajas limpias del documento (no se pintan, se eligen)
    orden: Vec<Ref>, rango_p: Vec<usize>, rango_c: Vec<usize>, sucio_orden: bool,
    rej: Option<Rejilla>, bb_p: Vec<Option<[f64; 4]>>, bb_c: Vec<Option<[f64; 4]>>,
    // trazados ya construidos (lzPath), con la versión de la pieza
    caminos: Vec<Option<Path>>,
    sucio: Vec<[f64; 4]>, nuevos: Vec<Ref>,
    /// la copia al abrir (Cancelar vuelve a ella)
    inicio: Option<Copia>,
    /// el último cambio del inspector (qué y cuándo): los cambios seguidos de lo mismo (arrastrar un número) se deshacen de una vez
    gesto: Option<(String, std::time::Instant)>,
    /// lo copiado con Ctrl+C (piezas con su movimiento y textos), para pegarlo con Ctrl+V
    pub copiado: Vec<(Option<(Pieza, T)>, Option<Caja>)>,
    /// el panel de capas: lo oculto y lo bloqueado (piezas y textos por su id, y la recreación entera). Es solo para ver y
    /// editar mejor: no es un cambio de la escena (no se deshace, no cuenta en hay_cambios, no cambia el SVG ni lo exportado)
    ocultas_p: HashSet<String>, ocultas_c: HashSet<String>, bloq_p: HashSet<String>, bloq_c: HashSet<String>,
    rec_oculta: bool, rec_bloqueada: bool,
}

/// Una fila del panel de capas: un texto (índice en `sc.cajas`; con un texto del documento, también sus letras), el relleno
/// de una zona borrada (su etiqueta «zona:N»), una pieza puesta a mano (pegada o duplicada) o la recreación entera.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Capa { Texto(usize), Zona(String), Pieza(usize), Recreacion }

/// Una fila del panel, con cuántas piezas tiene y lo más alto de su orden de pintado (capa, z): las filas van de delante a atrás.
#[derive(Clone, Debug, PartialEq)]
pub struct Fila { pub capa: Capa, pub n: usize, pub orden: (u8, f64) }

/// Cambiar el orden de lo elegido dentro de su capa de pintado (los textos siempre van encima de la recreación).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Orden { AlFrente, Subir, Bajar, AlFondo }

const NADA: usize = usize::MAX;

impl Estudio {
    /// Abre el Estudio sobre una escena (la de la recreación, con o sin el texto del documento) y su Original (RGBA del mismo tamaño).
    pub fn nuevo(sc: EscenaDoc, orig: Arc<Vec<u8>>, cat: Option<Arc<dyn Fuentes>>) -> Estudio {
        let (w, h) = (sc.w.round() as usize, sc.h.round() as usize);
        let lienzo = Lienzo::nuevo(w, h, orig);
        let mut e = Estudio { sc, tr: HashMap::new(), sel: vec![], hist: vec![], fut: vec![], tx: None, lienzo, cat,
            copia_p: vec![], tocada_p: vec![], copia_c: vec![], tocada_c: vec![], orden: vec![], rango_p: vec![], rango_c: vec![], sucio_orden: true,
            rej: None, bb_p: vec![], bb_c: vec![], caminos: vec![], sucio: vec![], nuevos: vec![], inicio: None, gesto: None, copiado: vec![],
            ocultas_p: HashSet::new(), ocultas_c: HashSet::new(), bloq_p: HashSet::new(), bloq_c: HashSet::new(), rec_oculta: false, rec_bloqueada: false };
        e.ajustar_largos();
        e.inicio = Some(e.foto());
        e.repintar_todo();
        e
    }

    fn ajustar_largos(&mut self) {
        let (np, nc) = (self.sc.piezas.len(), self.sc.cajas.len());
        self.copia_p.resize(np, None); self.tocada_p.resize(np, true); self.caminos.resize(np, None); self.bb_p.resize(np, None); self.rango_p.resize(np, NADA);
        self.copia_c.resize(nc, None); self.tocada_c.resize(nc, true); self.bb_c.resize(nc, None); self.rango_c.resize(nc, NADA);
    }

    pub fn t_de(&self, i: usize) -> Option<&T> { self.tr.get(&self.sc.piezas[i].id) }

    // ------------------------------------------------------------------------------------------------ cajas y orden
    /// La caja de un elemento en la escena, girado y movido, con margen para el suavizado (lzBB); la del texto, con holgura.
    pub fn caja_de(&self, r: Ref) -> Option<[f64; 4]> {
        let (bb, t, m) = match r {
            Ref::P(i) => { let e = &self.sc.piezas[i]; (e.bb, self.t_de(i).copied().unwrap_or_default(), 2.0) }
            Ref::C(i) => {
                let e = &self.sc.cajas[i];
                let b = match &self.cat { Some(c) => ed::maquetar(e, c.cat()).caja, None => e.bb };
                let t = e.t.as_ref().map(|g| T { dx: g.dx, dy: g.dy, sx: 1.0, sy: 1.0, rot: g.rot }).unwrap_or_default();
                // el pivote del giro es el centro de e.bb (como al pintarla)
                let (px, py) = (e.bb[0] + e.bb[2] / 2.0, e.bb[1] + e.bb[3] / 2.0);
                let s = 2.0 + 0.35 * e.size;
                return Some(esquinas(b, (px, py), &t, s));
            }
        };
        if !(bb[2].is_finite() && bb[3].is_finite()) { return None; }
        let (px, py) = (bb[0] + bb[2] / 2.0, bb[1] + bb[3] / 2.0);
        let s = t.sx.abs().max(t.sy.abs()).max(1.0);
        Some(esquinas(bb, (px, py), &t, m * s))
    }

    /// ¿Se pinta y se puede elegir? (no está borrado, ni escondido por la edición del texto, ni oculto en el panel de capas)
    fn visible(&self, r: Ref) -> bool {
        match r {
            Ref::P(i) => { let e = &self.sc.piezas[i]; !e.del && e.layer != CAPA_OCULTA && !(self.rec_oculta && self.es_rec(i)) && (self.ocultas_p.is_empty() || !self.ocultas_p.contains(&e.id)) }
            Ref::C(i) => { let e = &self.sc.cajas[i]; !e.del && (self.ocultas_c.is_empty() || !self.ocultas_c.contains(&e.id)) }
        }
    }
    #[allow(dead_code)]
    fn pinta(&self, r: Ref) -> bool { match r { Ref::P(_) => true, Ref::C(i) => !self.sc.cajas[i].doc_clean } }
    /// ¿No se puede elegir? La «Corrección exacta» y lo bloqueado en el panel de capas.
    fn bloqueada(&self, r: Ref) -> bool {
        match r {
            Ref::P(i) => { let e = &self.sc.piezas[i]; e.exacta || (self.rec_bloqueada && self.es_rec(i)) || (!self.bloq_p.is_empty() && self.bloq_p.contains(&e.id)) }
            Ref::C(i) => !self.bloq_c.is_empty() && self.bloq_c.contains(&self.sc.cajas[i].id),
        }
    }
    /// ¿Es una pieza de la recreación (la fila «Recreación» del panel)? Ni puesta a mano (pegada, duplicada, relleno de una
    /// zona borrada) ni letra de un texto del documento.
    fn es_rec(&self, i: usize) -> bool { let e = &self.sc.piezas[i]; e.by != "mano" && e.doc_of.is_none() }

    fn rehacer_orden(&mut self) {
        self.ajustar_largos();
        let mut els: Vec<(u8, f64, Ref)> = self.sc.piezas.iter().enumerate().map(|(i, e)| (e.layer, e.z, Ref::P(i)))
            .chain(self.sc.cajas.iter().enumerate().map(|(i, e)| (e.layer, e.z, Ref::C(i)))).filter(|x| self.visible(x.2)).collect();
        els.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.partial_cmp(&b.1).unwrap()));
        self.orden = els.into_iter().map(|x| x.2).collect();
        self.rango_p.iter_mut().for_each(|v| *v = NADA); self.rango_c.iter_mut().for_each(|v| *v = NADA);
        for (k, r) in self.orden.iter().enumerate() { match *r { Ref::P(i) => self.rango_p[i] = k, Ref::C(i) => self.rango_c[i] = k } }
        // la rejilla de búsqueda por zonas (lzRejilla)
        let (w, h) = (self.sc.w, self.sc.h); let cs = (w.max(h) / 64.0).max(16.0);
        let (nx, ny) = (((w / cs).ceil() as usize + 2).max(1), ((h / cs).ceil() as usize + 2).max(1));
        let mut rej = Rejilla { x0: -cs, y0: -cs, cs, nx, ny, c: vec![vec![]; nx * ny] };
        self.bb_p.iter_mut().for_each(|v| *v = None); self.bb_c.iter_mut().for_each(|v| *v = None);
        for k in 0..self.orden.len() {
            let r = self.orden[k]; let b = self.caja_de(r);
            match r { Ref::P(i) => self.bb_p[i] = b, Ref::C(i) => self.bb_c[i] = b }
            if let Some(b) = b { let q = rej.celdas(b); for y in q[1]..=q[3] { for x in q[0]..=q[2] { rej.c[y * nx + x].push(r); } } }
        }
        self.rej = Some(rej); self.sucio_orden = false;
        for r in std::mem::take(&mut self.nuevos) { if let Some(b) = self.bb(r) { self.sucio.push(b); } }
    }
    fn bb(&self, r: Ref) -> Option<[f64; 4]> { match r { Ref::P(i) => self.bb_p.get(i).copied().flatten(), Ref::C(i) => self.bb_c.get(i).copied().flatten() } }
    fn rango(&self, r: Ref) -> usize { match r { Ref::P(i) => self.rango_p[i], Ref::C(i) => self.rango_c[i] } }

    /// Un elemento cambió de sitio o de forma (sin cambiar su capa, su z ni si se ve): su zona de antes y la de ahora se repintan
    /// y su sitio en la rejilla se pone al día (lzSaca/lzMete).
    fn cambia(&mut self, r: Ref) {
        if let Ref::P(i) = r { self.tocada_p[i] = true; self.caminos[i] = None; } else if let Ref::C(i) = r { self.tocada_c[i] = true; }
        if let Some(b) = self.bb(r) { self.sucio.push(b); }
        // lo que no se ve (oculto en el panel de capas) no entra en la rejilla: se rehace el orden
        if self.sucio_orden || !self.visible(r) { self.nuevos.push(r); self.sucio_orden = true; return; }
        let nb = self.caja_de(r); let ob = self.bb(r);
        if let Some(rej) = &mut self.rej {
            if let Some(b) = ob { let q = rej.celdas(b); for y in q[1]..=q[3] { for x in q[0]..=q[2] { let c = &mut rej.c[y * rej.nx + x]; if let Some(k) = c.iter().position(|q| *q == r) { c.swap_remove(k); } } } }
            if let Some(b) = nb { let q = rej.celdas(b); for y in q[1]..=q[3] { for x in q[0]..=q[2] { rej.c[y * rej.nx + x].push(r); } } }
        }
        match r { Ref::P(i) => self.bb_p[i] = nb, Ref::C(i) => self.bb_c[i] = nb }
        if let Some(b) = nb { self.sucio.push(b); }
    }
    /// Cambió la capa, la z, si se ve o la lista de elementos: se rehace el orden (y lo de antes y después se repinta).
    fn cambia_orden(&mut self, r: Ref) {
        if let Ref::P(i) = r { if i < self.tocada_p.len() { self.tocada_p[i] = true; self.caminos[i] = None; } } else if let Ref::C(i) = r { if i < self.tocada_c.len() { self.tocada_c[i] = true; } }
        if let Some(b) = self.bb(r) { self.sucio.push(b); }
        self.nuevos.push(r); self.sucio_orden = true;
    }

    /// Los elementos que se pintan y tocan una zona, en su orden (lzEn).
    fn en(&mut self, z: [f64; 4]) -> Vec<Ref> {
        if self.sucio_orden { self.rehacer_orden(); }
        let rej = self.rej.as_ref().unwrap(); let q = rej.celdas(z);
        let mut out: Vec<Ref> = vec![]; let mut visto = std::collections::HashSet::new();
        for y in q[1]..=q[3] { for x in q[0]..=q[2] { for &r in &rej.c[y * rej.nx + x] { if visto.insert(r) { if let Some(b) = self.bb(r) { if toca(b, z) { out.push(r); } } } } } }
        out.sort_by_key(|r| self.rango(*r)); out
    }

    // ------------------------------------------------------------------------------------------------ pintar
    /// Construye los trazados que faltan de estas piezas (lzPath), antes de pintar.
    fn preparar(&mut self, refs: &[Ref]) {
        for &r in refs { if let Ref::P(i) = r { if self.sc.piezas[i].runs.is_none() && self.caminos[i].is_none() { self.caminos[i] = Some(lienzo::camino(&self.sc.piezas[i])); } } }
    }

    /// Repinta y vuelve a medir solo lo que cambió (en zonas de píxeles enteros). Si lo tocado pasa del 35 % de la imagen, todo.
    pub fn repintar(&mut self) {
        if self.sucio_orden { self.rehacer_orden(); }
        if self.sucio.is_empty() { return; }
        let (w, h) = (self.lienzo.w as f64, self.lienzo.h as f64);
        let mut zs: Vec<[f64; 4]> = vec![];
        for r in std::mem::take(&mut self.sucio) {
            let mut a = [(r[0].floor() - 1.0).max(0.0), (r[1].floor() - 1.0).max(0.0), (r[2].ceil() + 1.0).min(w), (r[3].ceil() + 1.0).min(h)];
            if a[2] <= a[0] || a[3] <= a[1] { continue; }
            let mut i = 0; while i < zs.len() { if toca(zs[i], a) { a = une(Some(zs[i]), a); zs.swap_remove(i); i = 0; } else { i += 1; } }
            zs.push(a);
        }
        let area: f64 = zs.iter().map(|a| (a[2] - a[0]) * (a[3] - a[1])).sum();
        if area > 0.35 * w * h { return self.repintar_todo(); }
        for a in zs {
            let refs = self.en([a[0] - 2.0, a[1] - 2.0, a[2] + 2.0, a[3] + 2.0]);
            self.preparar(&refs);
            let (sc, tr, cm, cat) = (&self.sc, &self.tr, &self.caminos, &self.cat);
            self.lienzo.pintar(Some([a[0] as usize, a[1] as usize, a[2] as usize, a[3] as usize]), |cv| pintar_refs(cv, sc, tr, cm, cat, &refs, Some(a)));
        }
    }
    /// La caja en píxeles enteros con la que Skia decide cómo pintar una pieza (conservative_round_to_int de los límites de su
    /// trazado, con su movimiento); None para los tramos de píxeles (sin suavizar: el recorte no los cambia).
    fn ir_skia(&mut self, i: usize) -> Option<[f64; 4]> {
        let e = &self.sc.piezas[i]; if e.runs.is_some() { return None; }
        if self.caminos[i].is_none() { self.caminos[i] = Some(lienzo::camino(e)); }
        let b = *self.caminos[i].as_ref().unwrap().bounds();
        let t = self.tr.get(&e.id).copied().unwrap_or_default();
        let piv = (e.bb[0] + e.bb[2] / 2.0, e.bb[1] + e.bb[3] / 2.0);
        let c = esquinas([b.left as f64, b.top as f64, (b.right - b.left) as f64, (b.bottom - b.top) as f64], piv, &t, 0.0);
        Some([c[0].floor() - 1.0, c[1].floor() - 1.0, c[2].ceil() + 1.0, c[3].ceil() + 1.0])
    }
    /// Depuración: los elementos que tocan un píxel, con su caja de Skia y su caja en la rejilla.
    pub fn depura_px(&mut self, x: f64, y: f64) -> Vec<String> {
        let refs = self.en([x - 2.0, y - 2.0, x + 3.0, y + 3.0]);
        refs.into_iter().map(|r| { let ir = if let Ref::P(i) = r { self.ir_skia(i) } else { None }; format!("{r:?} rango {} ir {:?} bb {:?} t {:?}", self.rango(r), ir, self.bb(r), if let Ref::P(i) = r { self.t_de(i).copied() } else { None }) }).collect()
    }
    /// Hace crecer una zona hasta que ninguna pieza pequeña ni caja de texto que toque quede cortada por ella.
    fn cerrar(&mut self, mut a: [f64; 4], w: f64, h: f64) -> [f64; 4] {
        let dentro = |r: [f64; 4], a: [f64; 4]| { let r = [r[0].max(0.0), r[1].max(0.0), r[2].min(w), r[3].min(h)]; r[0] >= a[0] && r[1] >= a[1] && r[2] <= a[2] && r[3] <= a[3] };
        loop {
            let mut crece = false;
            for r in self.en([a[0] - 2.0, a[1] - 2.0, a[2] + 2.0, a[3] + 2.0]) {
                let b = match r {
                    Ref::P(i) => match self.ir_skia(i) { Some(b) if (b[2] - b[0]) <= 36.0 || (b[2] - b[0]) * (b[3] - b[1]) <= 1300.0 => b, _ => continue },
                    Ref::C(_) => match self.bb(r) { Some(b) => b, None => continue },
                };
                if !toca(b, a) || dentro(b, a) { continue; }
                a = [a[0].min(b[0].max(0.0)).floor(), a[1].min(b[1].max(0.0)).floor(), a[2].max(b[2].min(w)).ceil(), a[3].max(b[3].min(h)).ceil()]; crece = true;
            }
            if !crece { return a; }
        }
    }

    /// Pinta y mide todo de nuevo.
    pub fn repintar_todo(&mut self) {
        if self.sucio_orden { self.rehacer_orden(); }
        self.sucio.clear();
        let refs = self.orden.clone(); self.preparar(&refs);
        let (sc, tr, cm, cat) = (&self.sc, &self.tr, &self.caminos, &self.cat);
        self.lienzo.pintar(None, |cv| pintar_refs(cv, sc, tr, cm, cat, &refs, None));
    }
    /// La prueba de coherencia: pinta y mide todo en otro lienzo y lo compara con lo pintado por partes. Devuelve
    /// (píxeles distintos entre los dos, píxeles distintos del Original por partes, lo mismo medido todo de nuevo).
    pub fn comprobar(&mut self) -> (usize, usize, usize) {
        self.repintar();
        if self.sucio_orden { self.rehacer_orden(); }
        let refs = self.orden.clone(); self.preparar(&refs);
        let mut l = Lienzo::nuevo(self.lienzo.w, self.lienzo.h, Arc::new(self.lienzo.original().to_vec()));
        l.pintar(None, |cv| pintar_refs(cv, &self.sc, &self.tr, &self.caminos, &self.cat, &refs, None));
        let d = l.px.chunks_exact(4).zip(self.lienzo.px.chunks_exact(4)).filter(|(a, b)| a != b).count();
        if d > 0 && std::env::var("RECREAR_DEPURA_COH").is_ok() {
            for (k, (a, b)) in l.px.chunks_exact(4).zip(self.lienzo.px.chunks_exact(4)).enumerate() { if a != b { eprintln!("    px ({}, {}): todo {:?} zonas {:?}", k % l.w, k / l.w, a, b); } }
            eprintln!("    zonas repintadas: {:?}", &self.lienzo.cambios[self.lienzo.cambios.len().saturating_sub(40)..]);
        }
        (d, self.lienzo.n_malo, l.n_malo)
    }
    /// Lo pintado todo de nuevo (para comparar con editable::pintar o guardar capturas).
    pub fn pintar_todo(&mut self) -> Vec<u8> {
        if self.sucio_orden { self.rehacer_orden(); }
        let refs = self.orden.clone(); self.preparar(&refs);
        let mut l = Lienzo::nuevo(self.lienzo.w, self.lienzo.h, Arc::new(self.lienzo.original().to_vec()));
        l.pintar(None, |cv| pintar_refs(cv, &self.sc, &self.tr, &self.caminos, &self.cat, &refs, None));
        l.px
    }

    // ------------------------------------------------------------------------------------------------ elegir
    /// La pieza o caja bajo un punto de la escena, de arriba abajo, sin las bloqueadas (lzPick). `k`: píxeles de pantalla por
    /// píxel de la escena (la tolerancia).
    pub fn elegir_en(&mut self, p: (f64, f64)) -> Option<Ref> {
        let mut cand = self.en([p.0, p.1, p.0, p.1]);
        cand.retain(|r| self.bb(*r).map_or(false, |b| p.0 >= b[0] && p.0 <= b[2] && p.1 >= b[1] && p.1 <= b[3]));
        cand.reverse();
        cand.into_iter().find(|&r| self.visible(r) && !self.bloqueada(r) && self.toque(r, p))
    }
    fn toque(&mut self, r: Ref, p: (f64, f64)) -> bool {
        match r {
            Ref::C(i) => {
                let Some(cat) = &self.cat else { return false };
                let e = &self.sc.cajas[i]; let b = ed::maquetar(e, cat.cat()).caja;
                let t = e.t.as_ref().map(|g| T { dx: g.dx, dy: g.dy, sx: 1.0, sy: 1.0, rot: g.rot }).unwrap_or_default();
                let q = local(p, e.bb, &t);
                q.0 >= b[0] && q.0 <= b[0] + b[2] && q.1 >= b[1] && q.1 <= b[1] + b[3]
            }
            Ref::P(i) => {
                let t = self.t_de(i).copied().unwrap_or_default();
                let e = &self.sc.piezas[i]; let q = local(p, e.bb, &t);
                if let Some(rr) = &e.runs {
                    let y = q.1.floor() as i32;
                    return rr.chunks_exact(3).any(|s| s[1] == y && q.0 >= s[0] as f64 && q.0 < (s[0] + s[2]) as f64);
                }
                if self.caminos[i].is_none() { self.caminos[i] = Some(lienzo::camino(&self.sc.piezas[i])); }
                self.caminos[i].as_ref().unwrap().contains((q.0 as f32, q.1 as f32))
            }
        }
    }

    /// Dónde poner el cursor en una caja al hacer doble clic en un punto: el hueco entre letras más cercano (en letras del
    /// texto entero). La línea más cercana en vertical y, en ella, el hueco más cercano, con las anchuras de su cara.
    pub fn letra_en(&self, i: usize, p: (f64, f64)) -> Option<usize> {
        let fu = self.cat.clone()?; let cat = fu.cat(); let e = self.sc.cajas.get(i)?;
        let m = ed::maquetar(e, cat);
        let t = e.t.as_ref().map(|g| T { dx: g.dx, dy: g.dy, sx: 1.0, sy: 1.0, rot: g.rot }).unwrap_or_default();
        let q = local(p, e.bb, &t);
        let l = m.lines.iter().min_by(|a, b| (a.y - q.1).abs().partial_cmp(&(b.y - q.1).abs()).unwrap_or(std::cmp::Ordering::Equal))?;
        let cara = ed::cara_caja(cat, e);
        let mut k = l.primera()?; let (mut mejor, mut dmin) = (k, f64::INFINITY);
        for r in &l.runs {
            let letras: Vec<char> = r.t.chars().collect();
            let total = cara.as_ref().map_or(letras.len() as f64, |c| c.ancho(&r.t, r.size, 0.0)).max(1e-6);
            for j in 0..=letras.len() {
                let pre: String = letras[..j].iter().collect();
                let a = cara.as_ref().map_or(j as f64, |c| c.ancho(&pre, r.size, 0.0));
                let x = r.x + r.w * a / total;
                if (x - q.0).abs() < dmin { dmin = (x - q.0).abs(); mejor = k + j; }
            }
            k += letras.len();
        }
        Some(mejor)
    }

    /// Lo que cae entero dentro de un recuadro de la escena (elegir arrastrando en un sitio vacío): piezas y textos que se
    /// ven y no están bloqueados, sin las letras de un texto del documento que también se elige (irían dos veces).
    pub fn elegir_zona(&mut self, z: [f64; 4]) -> Vec<Ref> {
        let z = [z[0].min(z[2]), z[1].min(z[3]), z[0].max(z[2]), z[1].max(z[3])];
        let dentro: Vec<Ref> = self.en(z).into_iter().filter(|&r| self.visible(r) && !self.bloqueada(r) && { let b = self.caja_justa(r); b[0] >= z[0] && b[1] >= z[1] && b[2] <= z[2] && b[3] <= z[3] }).collect();
        let textos: std::collections::HashSet<String> = dentro.iter().filter_map(|r| if let Ref::C(i) = r { Some(self.sc.cajas[*i].uid.clone()) } else { None }).collect();
        let mut out: Vec<Ref> = vec![];
        for r in dentro {
            if let Ref::P(i) = r { if self.sc.piezas[i].doc_of.as_ref().map_or(false, |u| textos.contains(u)) { continue; } }
            for q in self.grupo(r) { if !out.contains(&q) { out.push(q); } }
        }
        out
    }
    /// Lo que se elige junto con un elemento: las piezas de una misma zona borrada (su relleno) van juntas.
    pub fn grupo(&self, r: Ref) -> Vec<Ref> {
        if let Ref::P(i) = r { if let Some(t) = self.sc.piezas[i].fondo.as_deref().filter(|t| t.starts_with("zona:")) {
            return (0..self.sc.piezas.len()).filter(|&k| !self.sc.piezas[k].del && self.sc.piezas[k].fondo.as_deref() == Some(t)).map(Ref::P).collect();
        } }
        vec![r]
    }
    /// Un clic con la herramienta de elegir (Mayús: añade o quita). Devuelve lo que hay bajo el puntero.
    pub fn clic(&mut self, p: (f64, f64), mayus: bool) -> Option<Ref> {
        if self.tx.is_some() { self.terminar_texto(); }
        let e = self.elegir_en(p);
        match e {
            Some(r) => {
                let g = self.grupo(r);
                if mayus { if self.sel.contains(&r) { self.sel.retain(|q| !g.contains(q)); } else { for q in g { if !self.sel.contains(&q) { self.sel.push(q); } } } }
                else if !self.sel.contains(&r) { self.sel = g; }
            }
            None => { if !mayus { self.sel.clear(); } }
        }
        e
    }

    /// Borra una zona de la imagen con relleno según el contenido (como en Photoshop): lo de dentro de la zona (x0, y0,
    /// x1, y1 en la escena) se rellena con lo de alrededor tal como se ve ahora: continuación armónica si lo de alrededor
    /// es liso (exacta en papel, fondos planos y degradados), la red MI-GAN si tiene dibujo (o la copia de parches sin
    /// ella). Queda como piezas nuevas encima de todo, que se eligen juntas y se pueden mover, borrar o deshacer.
    /// Devuelve cuántas piezas puso (0 si la zona es demasiado pequeña o no se pudo rellenar).
    pub fn borrar_zona(&mut self, z: [f64; 4]) -> usize {
        let (iw, ih) = (self.lienzo.w as i64, self.lienzo.h as i64);
        let x0 = (z[0].min(z[2]).floor() as i64).clamp(0, iw); let x1 = (z[0].max(z[2]).ceil() as i64).clamp(0, iw);
        let y0 = (z[1].min(z[3]).floor() as i64).clamp(0, ih); let y1 = (z[1].max(z[3]).ceil() as i64).clamp(0, ih);
        if x1 - x0 < 2 || y1 - y0 < 2 { return 0; }
        if self.tx.is_some() { self.terminar_texto(); }
        self.repintar();
        let v = recrear_texto::relleno_nn::ventana([x0, y0, x1, y1], iw as usize, ih as usize);
        let (vw, vh) = ((v[2] - v[0]) as usize, (v[3] - v[1]) as usize);
        let mut win = vec![0u8; vw * vh * 4];
        for y in 0..vh { let o = ((v[1] as usize + y) * iw as usize + v[0] as usize) * 4; win[y * vw * 4..(y + 1) * vw * 4].copy_from_slice(&self.lienzo.px[o..o + vw * 4]); }
        let mut hueco = vec![0u8; vw * vh];
        for y in (y0 - v[1]) as usize..(y1 - v[1]) as usize { for x in (x0 - v[0]) as usize..(x1 - v[0]) as usize { hueco[y * vw + x] = 1; } }
        // ¿lo de alrededor es liso? (el anillo de 4 px fuera de la zona, en la ventana)
        let (mut s, mut s2, mut n) = ([0f64; 3], [0f64; 3], 0f64);
        for y in (y0 - 4).max(v[1])..(y1 + 4).min(v[3]) { for x in (x0 - 4).max(v[0])..(x1 + 4).min(v[2]) {
            if x >= x0 && x < x1 && y >= y0 && y < y1 { continue; }
            let i = ((y - v[1]) as usize * vw + (x - v[0]) as usize) * 4; for c in 0..3 { let q = win[i + c] as f64; s[c] += q; s2[c] += q * q; } n += 1.0;
        } }
        let liso = n > 0.0 && (0..3).all(|c| (s2[c] / n - (s[c] / n).powi(2)).max(0.0).sqrt() < 6.0);
        let t: Vec<f32> = if liso {
            let mut val: Vec<f32> = (0..vw * vh).flat_map(|i| [win[4 * i] as f32, win[4 * i + 1] as f32, win[4 * i + 2] as f32]).collect();
            recrear_texto::fondo::armonico(&mut val, &hueco, vw, vh); val
        } else if let Some(t) = recrear_texto::relleno_nn::global().and_then(|red| red.rellenar(&win, vw, vh, &hueco)) { t }
        else { match recrear_texto::fondo::rellena(&win, &hueco, None, vw, vh, None, 2000.0) { Some(t) => t, None => return 0 } };
        let Some((pal, idx)) = recrear_texto::fondo::paleta(&t, &hueco, vw, vh, 256) else { return 0 };
        // un tramo de píxeles por color (x, y, largo), como el fondo de los textos
        let mut runs: Vec<Vec<i32>> = vec![vec![]; pal.len()];
        for y in 0..vh { for x in 0..vw {
            let i = y * vw + x; if hueco[i] == 0 || idx[i] < 0 { continue; }
            let (xx, yy) = (v[0] as i32 + x as i32, v[1] as i32 + y as i32); let a = &mut runs[idx[i] as usize]; let l = a.len();
            if l > 0 && a[l - 2] == yy && a[l - 3] + a[l - 1] == xx { a[l - 1] += 1; } else { a.extend([xx, yy, 1]); }
        } }
        self.guardar();
        let num = |s: &str| s.chars().filter(|c| c.is_ascii_digit()).collect::<String>().parse::<f64>().unwrap_or(0.0);
        let mut mid = self.sc.piezas.iter().map(|x| num(&x.id)).chain(self.sc.cajas.iter().map(|x| num(&x.id))).fold(0.0, f64::max) as u64;
        let mut mz = self.sc.piezas.iter().map(|x| x.z).chain(self.sc.cajas.iter().map(|x| x.z)).fold(0.0, f64::max);
        let nz = 1 + self.sc.piezas.iter().filter_map(|p| p.fondo.as_deref().and_then(|t| t.strip_prefix("zona:")).and_then(|t| t.parse::<u64>().ok())).max().unwrap_or(0);
        let tag = format!("zona:{nz}");
        let mut nuevas = vec![];
        for (j, rr) in runs.into_iter().enumerate() {
            if rr.is_empty() { continue; }
            let (mut bx0, mut by0, mut bx1, mut by1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
            for q in rr.chunks_exact(3) { bx0 = bx0.min(q[0]); bx1 = bx1.max(q[0] + q[2]); by0 = by0.min(q[1]); by1 = by1.max(q[1] + 1); }
            mid += 1; mz += 1.0; let c = pal[j];
            self.sc.piezas.push(Pieza { id: format!("e{mid}"), uid: format!("u{mid}"), z: mz, fill: format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]), paths: vec![],
                bb: [bx0 as f64, by0 as f64, (bx1 - bx0) as f64, (by1 - by0) as f64], layer: CAPA_TEXTOS, doc_of: None, del: false, runs: Some(rr), fondo: Some(tag.clone()),
                doc_cover: None, doc_layer: None, by: "mano", exacta: false });
            nuevas.push(Ref::P(self.sc.piezas.len() - 1));
        }
        self.ajustar_largos();
        for &r in &nuevas { self.cambia_orden(r); }
        self.sel = nuevas; self.sel.len()
    }

    // ------------------------------------------------------------------------------------------------ deshacer
    fn foto(&mut self) -> Copia {
        self.sincronizar();
        for i in 0..self.sc.piezas.len() { if self.tocada_p[i] || self.copia_p[i].is_none() { self.copia_p[i] = Some(Arc::new(self.sc.piezas[i].clone())); self.tocada_p[i] = false; } }
        for i in 0..self.sc.cajas.len() { if self.tocada_c[i] || self.copia_c[i].is_none() { self.copia_c[i] = Some(Arc::new(self.sc.cajas[i].clone())); self.tocada_c[i] = false; } }
        Copia { piezas: self.copia_p.iter().map(|c| c.clone().unwrap()).collect(), cajas: self.copia_c.iter().map(|c| c.clone().unwrap()).collect(),
            tr: self.tr.clone(), pend: self.sc.pend.clone(), n_fondo: self.sc.n_fondo, doc: self.sc.doc.clone() }
    }
    /// Tras algo que cambió la escena por dentro (set_text, al_dia: esconden letras y añaden piezas del fondo), se compara cada
    /// elemento con su copia para saber qué cambió y qué zona repintar (lzVerifica).
    pub fn sincronizar(&mut self) {
        let (np0, nc0) = (self.copia_p.len(), self.copia_c.len());
        if self.sc.piezas.len() != np0 || self.sc.cajas.len() != nc0 { self.sucio_orden = true; }
        self.ajustar_largos();
        for i in 0..self.sc.piezas.len() {
            let cambio = match &self.copia_p[i] { None => true, Some(c) => !self.tocada_p[i] && !igual_pieza(c, &self.sc.piezas[i]) };
            if cambio || (i >= np0) { let (a, b) = (self.copia_p[i].as_ref().map(|c| (c.layer, c.z, c.del)), (self.sc.piezas[i].layer, self.sc.piezas[i].z, self.sc.piezas[i].del));
                if a != Some(b) { self.cambia_orden(Ref::P(i)); } else { self.cambia(Ref::P(i)); } }
        }
        for i in 0..self.sc.cajas.len() {
            let cambio = match &self.copia_c[i] { None => true, Some(c) => !self.tocada_c[i] && !igual_caja(c, &self.sc.cajas[i]) };
            if cambio || (i >= nc0) { let (a, b) = (self.copia_c[i].as_ref().map(|c| (c.layer, c.z, c.del, c.doc_clean)), (self.sc.cajas[i].layer, self.sc.cajas[i].z, self.sc.cajas[i].del, self.sc.cajas[i].doc_clean));
                if a != Some(b) { self.cambia_orden(Ref::C(i)); } else { self.cambia(Ref::C(i)); } }
        }
    }
    fn poner(&mut self, c: &Copia) {
        self.sincronizar();
        let (np, nc) = (self.sc.piezas.len(), self.sc.cajas.len());
        for i in c.piezas.len()..np { self.cambia_orden(Ref::P(i)); }
        self.sc.piezas.truncate(c.piezas.len()); self.copia_p.truncate(c.piezas.len()); self.tocada_p.truncate(c.piezas.len()); self.caminos.truncate(c.piezas.len());
        self.bb_p.truncate(c.piezas.len()); self.rango_p.truncate(c.piezas.len());
        for (i, a) in c.piezas.iter().enumerate() {
            let igual = i < np && !self.tocada_p[i] && self.copia_p[i].as_ref().map_or(false, |x| Arc::ptr_eq(x, a));
            let t_igual = self.tr.get(&a.id) == c.tr.get(&a.id);
            if igual && t_igual { continue; }
            if i >= self.sc.piezas.len() { self.sc.piezas.push((**a).clone()); self.ajustar_largos(); } else { self.sc.piezas[i] = (**a).clone(); }
            self.cambia_orden(Ref::P(i));
            self.copia_p[i] = Some(a.clone());
        }
        for i in c.cajas.len()..nc { self.cambia_orden(Ref::C(i)); }
        self.sc.cajas.truncate(c.cajas.len()); self.copia_c.truncate(c.cajas.len()); self.tocada_c.truncate(c.cajas.len()); self.bb_c.truncate(c.cajas.len()); self.rango_c.truncate(c.cajas.len());
        for (i, a) in c.cajas.iter().enumerate() {
            let igual = i < nc && !self.tocada_c[i] && self.copia_c[i].as_ref().map_or(false, |x| Arc::ptr_eq(x, a));
            if igual { continue; }
            if i >= self.sc.cajas.len() { self.sc.cajas.push((**a).clone()); self.ajustar_largos(); } else { self.sc.cajas[i] = (**a).clone(); }
            self.cambia_orden(Ref::C(i));
            self.copia_c[i] = Some(a.clone());
        }
        self.tr = c.tr.clone(); self.sc.pend = c.pend.clone(); self.sc.n_fondo = c.n_fondo; self.sc.doc = c.doc.clone();
        // las piezas restauradas quedan iguales a su copia
        for i in 0..self.sc.piezas.len() { self.tocada_p[i] = false; } for i in 0..self.sc.cajas.len() { self.tocada_c[i] = false; }
        let (np, nc) = (self.sc.piezas.len(), self.sc.cajas.len());
        self.sel.retain(|r| match *r { Ref::P(i) => i < np && !self.sc.piezas[i].del, Ref::C(i) => i < nc && !self.sc.cajas[i].del });
    }
    /// edCommit: guarda la escena antes de un cambio.
    pub fn guardar(&mut self) { self.gesto = None; let f = self.foto(); self.hist.push(f); if self.hist.len() > 200 { self.hist.remove(0); } self.fut.clear(); }
    pub fn deshacer(&mut self) -> bool {
        self.gesto = None;
        if self.tx.is_some() { self.terminar_texto(); }
        let Some(c) = self.hist.pop() else { return false };
        let f = self.foto(); self.fut.push(f); self.poner(&c); true
    }
    pub fn rehacer(&mut self) -> bool {
        self.gesto = None;
        if self.tx.is_some() { self.terminar_texto(); }
        let Some(c) = self.fut.pop() else { return false };
        let f = self.foto(); self.hist.push(f); self.poner(&c); true
    }
    /// La última copia guardada (para comprobar que deshacer deja la escena exactamente así).
    pub fn ultima(&self, de_fut: bool) -> Option<&Copia> { if de_fut { self.fut.last() } else { self.hist.last() } }
    /// ¿La escena es igual a esta copia, elemento a elemento? Devuelve cuántos difieren.
    pub fn distintos_de(&self, c: &Copia) -> usize {
        let mut n = (self.sc.piezas.len() as isize - c.piezas.len() as isize).unsigned_abs() + (self.sc.cajas.len() as isize - c.cajas.len() as isize).unsigned_abs();
        for (a, b) in self.sc.piezas.iter().zip(&c.piezas) { if !igual_pieza(a, b) || self.tr.get(&a.id) != c.tr.get(&b.id) { n += 1; } }
        for (a, b) in self.sc.cajas.iter().zip(&c.cajas) { if !igual_caja(a, b) { n += 1; } }
        n
    }
    /// Cancelar: todo como al abrir.
    pub fn cancelar(&mut self) { self.tx = None; if let Some(c) = self.inicio.clone() { self.poner(&c); } self.hist.clear(); self.fut.clear(); self.sel.clear(); self.mostrar_todo(); }
    /// ¿Hay cambios desde que se abrió?
    pub fn hay_cambios(&self) -> bool { self.inicio.as_ref().map_or(false, |c| self.distintos_de(c) > 0) }

    // ------------------------------------------------------------------------------------------------ mover, flechas, borrar
    /// Empieza a arrastrar lo elegido: guarda la escena y la posición de partida.
    pub fn empezar_mover(&mut self) -> Vec<(Ref, f64, f64)> {
        self.guardar();
        self.sel.iter().map(|&r| { let (dx, dy) = self.desplazado(r); (r, dx, dy) }).collect()
    }
    fn desplazado(&self, r: Ref) -> (f64, f64) {
        match r { Ref::P(i) => self.t_de(i).map_or((0.0, 0.0), |t| (t.dx, t.dy)), Ref::C(i) => self.sc.cajas[i].t.as_ref().map_or((0.0, 0.0), |t| (t.dx, t.dy)) }
    }
    fn poner_desplazado(&mut self, r: Ref, dx: f64, dy: f64) {
        match r {
            Ref::P(i) => { let id = self.sc.piezas[i].id.clone(); let t = self.tr.entry(id).or_default(); t.dx = dx; t.dy = dy; }
            Ref::C(i) => { let e = &mut self.sc.cajas[i]; let t = e.t.get_or_insert(Giro { dx: 0.0, dy: 0.0, rot: 0.0 }); t.dx = dx; t.dy = dy; }
        }
        self.cambia(r);
    }
    /// Mientras se arrastra: lo elegido, movido (mx, my) desde donde empezó.
    pub fn mover(&mut self, inicio: &[(Ref, f64, f64)], mx: f64, my: f64) { for &(r, dx, dy) in inicio { self.poner_desplazado(r, dx + mx, dy + my); } }
    /// Al soltar: si no se movió, la copia guardada sobra; las cajas de texto movidas pasan el movimiento a su x, y (tbBake).
    pub fn soltar(&mut self, movido: bool) {
        if !movido { self.hist.pop(); return; }
        for r in self.sel.clone() { if let Ref::C(i) = r { self.hornear(i); } }
    }
    fn hornear(&mut self, i: usize) {
        let Some(fu) = self.cat.clone() else { return }; let cat = fu.cat();
        let e = &mut self.sc.cajas[i];
        let Some(t) = e.t.as_mut() else { return };
        if t.dx == 0.0 && t.dy == 0.0 { return; }
        e.x = tf(e.x + t.dx, 3); e.y = tf(e.y + t.dy, 3); t.dx = 0.0; t.dy = 0.0;
        if t.rot == 0.0 { e.t = None; }
        e.bb = ed::maquetar(e, cat).caja;
        // una línea del documento movida deja de ser las letras de la recreación: sus letras se esconden y lo de detrás se
        // reconstruye (docTouch)
        if self.sc.cajas[i].is_doc && self.sc.cajas[i].doc_clean { self.sc.cajas[i].doc_free = true; ed::touch_ya(&mut self.sc, i); recrear_texto::fondo::al_dia(&mut self.sc); }
        self.cambia(Ref::C(i)); self.sincronizar();
    }
    /// Las flechas: lo elegido, 1 px de pantalla (10 con Mayús). `k`: píxeles de pantalla por píxel de la escena.
    pub fn flecha(&mut self, dx: f64, dy: f64, mayus: bool, k: f64) {
        if self.sel.is_empty() { return; }
        let f = if mayus { 10.0 } else { 1.0 } / k.max(1.0);
        self.guardar();
        for r in self.sel.clone() { let (x, y) = self.desplazado(r); self.poner_desplazado(r, x + dx * f, y + dy * f); if let Ref::C(i) = r { self.hornear(i); } }
    }
    /// Borrar lo elegido (eDel).
    pub fn borrar(&mut self) {
        if self.sel.is_empty() { return; }
        self.guardar();
        for r in std::mem::take(&mut self.sel) { match r { Ref::P(i) => self.sc.piezas[i].del = true, Ref::C(i) => self.sc.cajas[i].del = true } self.cambia_orden(r); }
    }
    /// Cambia el color de lo elegido (inspector). Un texto del documento pasa a ser texto con ese color (sus letras se
    /// esconden y lo de detrás se reconstruye): antes el color cambiaba en la caja, que no se pinta, y no se veía nada.
    pub fn color(&mut self, hex: &str) {
        if self.sel.is_empty() { return; }
        self.guardar_gesto("color");
        for r in self.sel.clone() { match r { Ref::P(i) => self.sc.piezas[i].fill = hex.to_uppercase(), Ref::C(i) => { self.sc.cajas[i].fill = hex.to_uppercase(); self.tocar_doc(i); } } self.cambia(r); }
        self.sincronizar();
    }
    /// Guarda la escena para deshacer, salvo si es otro cambio seguido de lo mismo (arrastrar el tamaño, elegir colores):
    /// así un gesto se deshace de una vez y no llena el historial.
    fn guardar_gesto(&mut self, que: &str) {
        let seguido = self.gesto.as_ref().map_or(false, |(q, t)| q == que && t.elapsed().as_secs_f64() < 1.5) && !self.hist.is_empty();
        if !seguido { self.guardar(); }
        self.gesto = Some((que.to_string(), std::time::Instant::now()));
    }
    /// Una línea del documento que cambia de aspecto deja de ser las letras de la recreación: sus letras se esconden y lo
    /// de detrás se reconstruye (docTouch), una vez.
    fn tocar_doc(&mut self, i: usize) {
        if self.sc.cajas[i].is_doc && self.sc.cajas[i].doc_clean {
            self.sc.cajas[i].doc_free = true;
            if ed::touch(&mut self.sc, i) { recrear_texto::fondo::al_dia(&mut self.sc); }
            self.cambia_orden(Ref::C(i));
        }
    }
    /// Cambia el estilo de los textos elegidos (inspector): familia, grosor, cursiva, tamaño, interletraje y ancho.
    pub fn estilo(&mut self, c: &Estilo) {
        let Some(fu) = self.cat.clone() else { return }; let cat = fu.cat();
        let cajas: Vec<usize> = self.sel.iter().filter_map(|r| if let Ref::C(i) = r { Some(*i) } else { None }).filter(|&i| !self.sc.cajas[i].del).collect();
        if cajas.is_empty() { return; }
        let que = format!("estilo {:?}", (c.font.is_some(), c.wt.is_some(), c.it.is_some(), c.size.is_some(), c.tracking.is_some(), c.esc.is_some()));
        self.guardar_gesto(&que);
        for i in cajas {
            {
                let e = &mut self.sc.cajas[i];
                if let Some(f) = &c.font { if cat.familia(f).is_some() { e.font = f.clone(); } }
                if let Some(w) = c.wt { e.wt = w; }
                if let Some(v) = c.it { e.it = v; }
                if let Some(s) = c.size { e.size = tf(s.clamp(1.0, 2000.0), 3); }
                if let Some(t) = c.tracking { e.tracking = tf(t, 3); }
                if let Some(k) = c.esc { e.esc = tf(k.clamp(0.2, 5.0), 4); }
                e.bb = ed::maquetar(e, cat).caja;
            }
            self.tocar_doc(i);
            self.cambia(Ref::C(i));
        }
        self.sincronizar();
    }
    /// Cambia el texto entero de una caja de una vez (el campo del inspector), como si se escribiera en ella.
    pub fn poner_texto(&mut self, i: usize, s: &str) {
        let Some(fu) = self.cat.clone() else { return }; let cat = fu.cat();
        if self.sc.cajas[i].del || self.sc.cajas[i].plain() == s { return; }
        if self.tx.is_some() { self.terminar_texto(); }
        self.guardar();
        if self.sc.cajas[i].is_doc {
            let uid = self.sc.cajas[i].uid.clone();
            ed::set_text(&mut self.sc, &uid, s, cat);
            recrear_texto::fondo::al_dia(&mut self.sc);
        } else {
            let e = &mut self.sc.cajas[i];
            e.segs = vec![s.to_string()]; e.bb = ed::maquetar(e, cat).caja;
            self.cambia(Ref::C(i));
        }
        self.sincronizar();
    }
    /// Lleva lo elegido a (x, y): la esquina de su caja (inspector, eX/eY).
    pub fn poner_xy(&mut self, x: Option<f64>, y: Option<f64>) {
        let Some(c) = self.caja_sel() else { return };
        self.guardar();
        let (ddx, ddy) = (x.map_or(0.0, |v| v - c[0]), y.map_or(0.0, |v| v - c[1]));
        for r in self.sel.clone() { let (a, b) = self.desplazado(r); self.poner_desplazado(r, a + ddx, b + ddy); if let Ref::C(i) = r { self.hornear(i); } }
    }
    /// La caja de un elemento movido o girado, sin márgenes (x0, y0, x1, y1): la de su dibujo o la de su texto maquetado.
    fn caja_justa(&self, r: Ref) -> [f64; 4] {
        match r {
            Ref::P(i) => { let e = &self.sc.piezas[i]; esquinas(e.bb, (e.bb[0] + e.bb[2] / 2.0, e.bb[1] + e.bb[3] / 2.0), &self.t_de(i).copied().unwrap_or_default(), 0.0) }
            Ref::C(i) => { let e = &self.sc.cajas[i]; let bx = self.cat.as_ref().map_or(e.bb, |c| ed::maquetar(e, c.cat()).caja);
                let t = e.t.as_ref().map(|g| T { dx: g.dx, dy: g.dy, sx: 1.0, sy: 1.0, rot: g.rot }).unwrap_or_default(); esquinas(bx, (e.bb[0] + e.bb[2] / 2.0, e.bb[1] + e.bb[3] / 2.0), &t, 0.0) }
        }
    }
    /// Alinea lo elegido con la caja de todo lo elegido, o lo reparte con el mismo hueco entre una cosa y la siguiente (las
    /// de los extremos no se mueven). Una zona borrada se mueve entera. Devuelve si movió algo.
    pub fn alinear(&mut self, como: Alinear) -> bool {
        // las cosas que se mueven juntas: una zona borrada (su relleno) es una sola
        let mut unidades: Vec<Vec<Ref>> = vec![];
        for &r in &self.sel {
            let tag = if let Ref::P(i) = r { self.sc.piezas[i].fondo.clone().filter(|t| t.starts_with("zona:")) } else { None };
            match tag.and_then(|t| unidades.iter().position(|u| matches!(u[0], Ref::P(k) if self.sc.piezas[k].fondo.as_deref() == Some(t.as_str())))) {
                Some(k) => unidades[k].push(r), None => unidades.push(vec![r]),
            }
        }
        let n = unidades.len();
        if n < 2 || (matches!(como, Alinear::RepartirH | Alinear::RepartirV) && n < 3) { return false; }
        if self.tx.is_some() { self.terminar_texto(); }
        let cajas: Vec<[f64; 4]> = unidades.iter().map(|u| u.iter().fold(None, |b, &r| Some(une(b, self.caja_justa(r)))).unwrap()).collect();
        let t = cajas.iter().fold(None, |b, &c| Some(une(b, c))).unwrap();
        let mut d = vec![(0.0, 0.0); n];
        match como {
            Alinear::Izquierda => for k in 0..n { d[k].0 = t[0] - cajas[k][0]; },
            Alinear::Derecha => for k in 0..n { d[k].0 = t[2] - cajas[k][2]; },
            Alinear::CentroH => for k in 0..n { d[k].0 = (t[0] + t[2]) / 2.0 - (cajas[k][0] + cajas[k][2]) / 2.0; },
            Alinear::Arriba => for k in 0..n { d[k].1 = t[1] - cajas[k][1]; },
            Alinear::Abajo => for k in 0..n { d[k].1 = t[3] - cajas[k][3]; },
            Alinear::CentroV => for k in 0..n { d[k].1 = (t[1] + t[3]) / 2.0 - (cajas[k][1] + cajas[k][3]) / 2.0; },
            Alinear::RepartirH | Alinear::RepartirV => {
                let h = como == Alinear::RepartirH; let (a, b) = if h { (0, 2) } else { (1, 3) };
                let mut orden: Vec<usize> = (0..n).collect();
                orden.sort_by(|&p, &q| (cajas[p][a] + cajas[p][b]).partial_cmp(&(cajas[q][a] + cajas[q][b])).unwrap());
                let ocupado: f64 = cajas.iter().map(|c| c[b] - c[a]).sum();
                let hueco = ((t[b] - t[a]) - ocupado) / (n - 1) as f64;
                let mut x = cajas[orden[0]][a];
                for &k in &orden { let v = x - cajas[k][a]; if h { d[k].0 = v; } else { d[k].1 = v; } x += cajas[k][b] - cajas[k][a] + hueco; }
            }
        }
        if d.iter().all(|v| v.0.abs() < 1e-9 && v.1.abs() < 1e-9) { return false; }
        self.guardar();
        for (u, (dx, dy)) in unidades.iter().zip(d) {
            if dx.abs() < 1e-9 && dy.abs() < 1e-9 { continue; }
            for &r in u { let (a, b) = self.desplazado(r); self.poner_desplazado(r, a + dx, b + dy); if let Ref::C(i) = r { self.hornear(i); } }
        }
        true
    }

    /// La caja de lo elegido (x, y, ancho, alto), sin márgenes.
    pub fn caja_sel(&self) -> Option<[f64; 4]> {
        let mut b: Option<[f64; 4]> = None;
        for &r in &self.sel { b = Some(une(b, self.caja_justa(r))); }
        b.map(|b| [b[0], b[1], b[2] - b[0], b[3] - b[1]])
    }

    // ------------------------------------------------------------------------------------------------ capas
    /// La fila del panel de capas a la que pertenece un elemento.
    pub fn capa_de(&self, r: Ref) -> Capa {
        match r {
            Ref::C(i) => Capa::Texto(i),
            Ref::P(i) => {
                let e = &self.sc.piezas[i];
                if let Some(t) = e.fondo.as_deref().filter(|t| t.starts_with("zona:")) { return Capa::Zona(t.to_string()); }
                if let Some(u) = e.doc_of.as_deref().filter(|u| !u.is_empty()) { if let Some(k) = self.sc.cajas.iter().position(|c| !c.del && c.uid == u) { return Capa::Texto(k); } }
                if e.by == "mano" { Capa::Pieza(i) } else { Capa::Recreacion }
            }
        }
    }
    /// Las filas del panel de capas, de delante a atrás: cada texto, el relleno de cada zona borrada, cada pieza puesta a
    /// mano y, abajo del todo, la recreación entera (miles de piezas, en una sola fila).
    pub fn capas(&self) -> Vec<Fila> {
        let mut filas: Vec<Fila> = vec![];
        let mut de_caja: HashMap<&str, usize> = HashMap::new();
        for (i, c) in self.sc.cajas.iter().enumerate() {
            if c.del { continue; }
            if !c.uid.is_empty() { de_caja.insert(c.uid.as_str(), filas.len()); }
            filas.push(Fila { capa: Capa::Texto(i), n: 0, orden: (c.layer, c.z) });
        }
        let mut zonas: HashMap<&str, usize> = HashMap::new(); let mut n_rec = 0;
        for (i, e) in self.sc.piezas.iter().enumerate() {
            if e.del || e.layer == CAPA_OCULTA { continue; }
            if let Some(t) = e.fondo.as_deref().filter(|t| t.starts_with("zona:")) {
                let k = *zonas.entry(t).or_insert_with(|| { filas.push(Fila { capa: Capa::Zona(t.to_string()), n: 0, orden: (e.layer, e.z) }); filas.len() - 1 });
                let f = &mut filas[k]; f.n += 1; if (e.layer, e.z) > f.orden { f.orden = (e.layer, e.z); }
            } else if let Some(&k) = e.doc_of.as_deref().and_then(|u| de_caja.get(u)) { filas[k].n += 1; }
            else if e.by == "mano" { filas.push(Fila { capa: Capa::Pieza(i), n: 1, orden: (e.layer, e.z) }); }
            else { n_rec += 1; }
        }
        for f in filas.iter_mut() { if matches!(f.capa, Capa::Texto(_)) { f.n += 1; } }
        filas.sort_by(|a, b| b.orden.partial_cmp(&a.orden).unwrap_or(std::cmp::Ordering::Equal));
        if n_rec > 0 { filas.push(Fila { capa: Capa::Recreacion, n: n_rec, orden: (0, f64::NEG_INFINITY) }); }
        filas
    }
    /// Lo que se elige (y se reordena) con una fila: el texto, todo el relleno de la zona o la pieza. La recreación, nada.
    pub fn miembros(&self, c: &Capa) -> Vec<Ref> {
        match c {
            Capa::Texto(i) => if *i < self.sc.cajas.len() && !self.sc.cajas[*i].del { vec![Ref::C(*i)] } else { vec![] },
            Capa::Zona(t) => (0..self.sc.piezas.len()).filter(|&k| !self.sc.piezas[k].del && self.sc.piezas[k].fondo.as_deref() == Some(t.as_str())).map(Ref::P).collect(),
            Capa::Pieza(i) => if *i < self.sc.piezas.len() && !self.sc.piezas[*i].del { vec![Ref::P(*i)] } else { vec![] },
            Capa::Recreacion => vec![],
        }
    }
    /// Lo que se oculta o se bloquea con una fila: con un texto del documento, también sus letras (las piezas que lo dibujan).
    fn miembros_vista(&self, c: &Capa) -> Vec<Ref> {
        let mut v = self.miembros(c);
        if let Capa::Texto(i) = c { if let Some(u) = self.sc.cajas.get(*i).map(|c| c.uid.clone()).filter(|u| !u.is_empty()) {
            v.extend((0..self.sc.piezas.len()).filter(|&k| !self.sc.piezas[k].del && self.sc.piezas[k].doc_of.as_deref() == Some(u.as_str())).map(Ref::P));
        } }
        v
    }
    fn id_de(&self, r: Ref) -> &str { match r { Ref::P(i) => &self.sc.piezas[i].id, Ref::C(i) => &self.sc.cajas[i].id } }
    /// ¿Está oculta la fila? (un relleno, si lo está su primera pieza: se oculta entero)
    pub fn capa_oculta(&self, c: &Capa) -> bool {
        if *c == Capa::Recreacion { return self.rec_oculta; }
        self.miembros(c).first().map_or(false, |&r| match r { Ref::P(_) => self.ocultas_p.contains(self.id_de(r)), Ref::C(_) => self.ocultas_c.contains(self.id_de(r)) })
    }
    /// ¿Está bloqueada la fila? (solo se ve: no se elige en el lienzo ni en el panel)
    pub fn capa_bloqueada(&self, c: &Capa) -> bool {
        if *c == Capa::Recreacion { return self.rec_bloqueada; }
        self.miembros(c).first().map_or(false, |&r| match r { Ref::P(_) => self.bloq_p.contains(self.id_de(r)), Ref::C(_) => self.bloq_c.contains(self.id_de(r)) })
    }
    /// ¿Hay algo oculto o bloqueado en el panel?
    pub fn hay_ocultas(&self) -> bool { self.rec_oculta || !self.ocultas_p.is_empty() || !self.ocultas_c.is_empty() }
    pub fn hay_bloqueadas(&self) -> bool { self.rec_bloqueada || !self.bloq_p.is_empty() || !self.bloq_c.is_empty() }
    /// Un elemento se oculta o se vuelve a ver: su zona se repinta (no cambia la escena: no toca las copias para deshacer).
    fn cambia_vista(&mut self, r: Ref) { if let Some(b) = self.bb(r) { self.sucio.push(b); } self.nuevos.push(r); self.sucio_orden = true; }
    fn todo_vista(&mut self) { self.sucio_orden = true; self.sucio.push([0.0, 0.0, self.lienzo.w as f64, self.lienzo.h as f64]); }
    /// Oculta (o vuelve a enseñar) una fila del panel. Solo cambia lo que se ve: lo exportado y el SVG la llevan igual.
    pub fn ocultar(&mut self, c: &Capa, si: bool) {
        if self.tx.is_some() { self.terminar_texto(); }
        if *c == Capa::Recreacion {
            if self.rec_oculta == si { return; }
            self.rec_oculta = si; self.todo_vista();
            if si { let s: Vec<Ref> = self.sel.iter().copied().filter(|&r| !matches!(r, Ref::P(i) if self.es_rec(i))).collect(); self.sel = s; }
            return;
        }
        let refs = self.miembros_vista(c);
        for &r in &refs {
            let id = self.id_de(r).to_string();
            let set = match r { Ref::P(_) => &mut self.ocultas_p, Ref::C(_) => &mut self.ocultas_c };
            let cambia = if si { set.insert(id) } else { set.remove(&id) };
            if cambia { self.cambia_vista(r); }
        }
        if si { self.sel.retain(|r| !refs.contains(r)); }
    }
    /// Bloquea (o desbloquea) una fila del panel: se ve, pero no se elige.
    pub fn bloquear(&mut self, c: &Capa, si: bool) {
        if *c == Capa::Recreacion {
            self.rec_bloqueada = si;
            if si { let s: Vec<Ref> = self.sel.iter().copied().filter(|&r| !matches!(r, Ref::P(i) if self.es_rec(i))).collect(); self.sel = s; }
            return;
        }
        let refs = self.miembros_vista(c);
        if si && self.tx.as_ref().map_or(false, |t| refs.contains(&Ref::C(t.i))) { self.terminar_texto(); }
        for &r in &refs {
            let id = self.id_de(r).to_string();
            let set = match r { Ref::P(_) => &mut self.bloq_p, Ref::C(_) => &mut self.bloq_c };
            if si { set.insert(id); } else { set.remove(&id); }
        }
        if si { self.sel.retain(|r| !refs.contains(r)); }
    }
    /// Todo a la vista y sin bloquear (al salir del Estudio: lo exportado lleva todas las capas). Hay que repintar después.
    pub fn mostrar_todo(&mut self) {
        let habia = self.hay_ocultas();
        self.ocultas_p.clear(); self.ocultas_c.clear(); self.bloq_p.clear(); self.bloq_c.clear(); self.rec_oculta = false; self.rec_bloqueada = false;
        if habia { self.todo_vista(); }
    }
    /// Un clic en una fila del panel: elige lo suyo (Mayús: lo añade o lo quita). Lo oculto o bloqueado no se elige.
    pub fn elegir_capa(&mut self, c: &Capa, mayus: bool) -> bool {
        if self.capa_oculta(c) || self.capa_bloqueada(c) { return false; }
        let g = self.miembros(c); if g.is_empty() { return false; }
        if self.tx.is_some() { self.terminar_texto(); }
        if mayus { if g.iter().all(|r| self.sel.contains(r)) { self.sel.retain(|q| !g.contains(q)); } else { for q in g { if !self.sel.contains(&q) { self.sel.push(q); } } } }
        else { self.sel = g; }
        true
    }
    fn z_de(&self, r: Ref) -> (u8, f64) { match r { Ref::P(i) => (self.sc.piezas[i].layer, self.sc.piezas[i].z), Ref::C(i) => (self.sc.cajas[i].layer, self.sc.cajas[i].z) } }
    /// Los elementos de una capa de pintado en su orden (el de rehacer_orden: z, y a igual z las piezas antes que los textos).
    fn elementos_capa(&self, l: u8) -> Vec<Ref> {
        let mut els: Vec<(f64, Ref)> = self.sc.piezas.iter().enumerate().filter(|(_, e)| !e.del && e.layer == l).map(|(i, e)| (e.z, Ref::P(i)))
            .chain(self.sc.cajas.iter().enumerate().filter(|(_, e)| !e.del && e.layer == l).map(|(i, e)| (e.z, Ref::C(i)))).collect();
        els.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        els.into_iter().map(|x| x.1).collect()
    }
    /// Pone un bloque de elementos de la capa `l` justo después de `tras` (None: al principio, detrás de todo), con z entre
    /// las de sus vecinos (si no caben, se numera la capa de nuevo). Devuelve si cambió el orden.
    fn colocar(&mut self, l: u8, bloque: &[Ref], tras: Option<Ref>) -> bool {
        let todos = self.elementos_capa(l);
        let (blo, otros): (Vec<Ref>, Vec<Ref>) = todos.iter().partition(|r| bloque.contains(r));
        if blo.is_empty() { return false; }
        let pos = match tras { None => 0, Some(t) => match otros.iter().position(|&r| r == t) { Some(k) => k + 1, None => return false } };
        let nuevo: Vec<Ref> = otros[..pos].iter().chain(&blo).chain(&otros[pos..]).copied().collect();
        if nuevo == todos { return false; }
        let (lo, hi) = (pos.checked_sub(1).map(|k| self.z_de(otros[k]).1), otros.get(pos).map(|&r| self.z_de(r).1));
        let n = blo.len() as f64;
        let zs: Option<Vec<f64>> = match (lo, hi) {
            (Some(a), None) => Some((0..blo.len()).map(|k| (a + 1.0 + k as f64).floor()).collect()),
            (None, Some(b)) => Some((0..blo.len()).map(|k| (b - n + k as f64).floor()).collect()),
            (Some(a), Some(b)) => { let zs: Vec<f64> = (0..blo.len()).map(|k| a + (b - a) * (k as f64 + 1.0) / (n + 1.0)).collect();
                if zs.iter().all(|&z| z > a && z < b) && zs.windows(2).all(|w| w[1] > w[0]) { Some(zs) } else { None } }
            (None, None) => return false,
        };
        // con z enteras arriba o abajo del todo; entre dos vecinos, en medio; si no caben, toda la capa de nuevo (desde su z más baja)
        let zs_ok = zs.filter(|zs| (lo.map_or(true, |a| zs[0] > a)) && (hi.map_or(true, |b| zs[zs.len() - 1] < b)));
        let cambios: Vec<(Ref, f64)> = match zs_ok {
            Some(zs) => blo.iter().copied().zip(zs).collect(),
            None => { let base = self.z_de(todos[0]).1.floor(); nuevo.iter().enumerate().map(|(k, &r)| (r, base + k as f64)).filter(|&(r, z)| self.z_de(r).1 != z).collect() }
        };
        let muchos = cambios.len() > 300;
        for (r, z) in cambios { match r { Ref::P(i) => self.sc.piezas[i].z = z, Ref::C(i) => self.sc.cajas[i].z = z } self.cambia_orden(r); }
        // muchos elementos (la capa numerada de nuevo): se repinta todo de una vez (la zona entera va primero y absorbe las demás)
        if muchos { self.sucio.clear(); self.todo_vista(); }
        true
    }
    /// Cambia el orden de lo elegido dentro de su capa de pintado: al frente, una fila arriba, una abajo o al fondo (como
    /// Ctrl+Mayús+], Ctrl+], Ctrl+[ y Ctrl+Mayús+[ de Photoshop). Es un cambio de la escena: se deshace. Una zona borrada va
    /// entera; subir y bajar pasan por encima o por debajo de la fila de al lado del panel en la misma capa.
    pub fn ordenar(&mut self, como: Orden) -> bool {
        if self.sel.is_empty() { return false; }
        if self.tx.is_some() { self.terminar_texto(); }
        // las unidades: la fila de cada cosa elegida (una pieza de la recreación va sola)
        let mut unidades: Vec<(Capa, Vec<Ref>)> = vec![];
        for &r in &self.sel {
            let c = match self.capa_de(r) { Capa::Recreacion => match r { Ref::P(i) => Capa::Pieza(i), _ => continue }, c => c };
            if unidades.iter().any(|u| u.0 == c) { continue; }
            let m = if let (Capa::Pieza(i), Ref::P(_)) = (&c, r) { vec![Ref::P(*i)] } else { self.miembros(&c) };
            if !m.is_empty() { unidades.push((c, m)); }
        }
        if unidades.is_empty() { return false; }
        let fut = self.fut.clone(); self.guardar();
        let mut cambio = false;
        match como {
            Orden::AlFrente | Orden::AlFondo => {
                let mut capas: Vec<u8> = unidades.iter().flat_map(|u| u.1.iter().map(|&r| self.z_de(r).0)).collect(); capas.sort(); capas.dedup();
                for l in capas {
                    let bloque: Vec<Ref> = unidades.iter().flat_map(|u| u.1.iter().copied()).filter(|&r| self.z_de(r).0 == l).collect();
                    let tras = if como == Orden::AlFondo { None } else { self.elementos_capa(l).into_iter().filter(|r| !bloque.contains(r)).last() };
                    if como == Orden::AlFrente && tras.is_none() { continue; }
                    cambio |= self.colocar(l, &bloque, tras);
                }
            }
            Orden::Subir | Orden::Bajar => {
                let elegidas: Vec<Capa> = unidades.iter().map(|u| u.0.clone()).collect();
                // de arriba abajo al subir, de abajo arriba al bajar (para que una unidad no salte a otra elegida)
                let mut orden_u = unidades.clone();
                orden_u.sort_by(|a, b| { let (za, zb) = (a.1.iter().map(|&r| self.z_de(r)).fold((0, f64::NEG_INFINITY), |m, z| if z > m { z } else { m }), b.1.iter().map(|&r| self.z_de(r)).fold((0, f64::NEG_INFINITY), |m, z| if z > m { z } else { m }));
                    let o = zb.partial_cmp(&za).unwrap_or(std::cmp::Ordering::Equal); if como == Orden::Subir { o } else { o.reverse() } });
                for (c, m) in orden_u {
                    let filas = self.capas();
                    let Some(k) = filas.iter().position(|f| f.capa == c) else { continue };
                    let l = m.iter().map(|&r| self.z_de(r)).fold((0u8, f64::NEG_INFINITY), |a, z| if z > a { z } else { a }).0;
                    // la fila de al lado en el panel, en la misma capa de pintado
                    let vecina = if como == Orden::Subir { filas[..k].iter().rev().find(|f| f.capa != Capa::Recreacion && f.orden.0 == l) }
                        else { filas[k + 1..].iter().find(|f| f.capa != Capa::Recreacion && f.orden.0 == l) };
                    let Some(v) = vecina else { continue };
                    if elegidas.contains(&v.capa) { continue; }
                    let vm: Vec<Ref> = self.miembros(&v.capa).into_iter().filter(|&r| self.z_de(r).0 == l).collect();
                    if vm.is_empty() { continue; }
                    let bloque: Vec<Ref> = m.iter().copied().filter(|&r| self.z_de(r).0 == l).collect();
                    let els: Vec<Ref> = self.elementos_capa(l).into_iter().filter(|r| !bloque.contains(r)).collect();
                    let tras = if como == Orden::Subir { els.iter().rposition(|r| vm.contains(r)).map(|p| els[p]) }
                        else { els.iter().position(|r| vm.contains(r)).and_then(|p| p.checked_sub(1)).map(|p| els[p]) };
                    if como == Orden::Subir && tras.is_none() { continue; }
                    cambio |= self.colocar(l, &bloque, tras);
                }
            }
        }
        if !cambio { self.hist.pop(); self.fut = fut; return false; }
        self.sincronizar();
        true
    }

    // ------------------------------------------------------------------------------------------------ texto
    /// tbCreate: una caja de texto nueva en (x, top), con la fuente y el tamaño de la última usada (o Montserrat al 6 % del lado
    /// menor), y empieza a escribir en ella. Devuelve su índice.
    pub fn texto_nuevo(&mut self, x: f64, top: f64) -> Option<usize> {
        let fu = self.cat.clone()?; let cat = fu.cat();
        if self.tx.is_some() { self.terminar_texto(); }
        let fam = if cat.familia("Montserrat").is_some() { "Montserrat".to_string() } else { cat.familias.first()?.nombre.clone() };
        let size = (self.sc.w.min(self.sc.h) * 0.06).round().max(12.0);
        let mut e = Caja::nueva(x, top, &fam, 400, size, "#111111", 0.0, "");
        e.by = "mano"; e.layer = CAPA_TEXTOS;
        // la línea base, a la altura de las letras por debajo de top (tbM(...).a)
        let asc = ed::cara_de_it(cat, &fam, 400, false).map(|c| c.lineas().0).unwrap_or(0.8) * size;
        e.y = tf(top + asc, 2);
        self.guardar();
        let i = self.anadir(e, cat);
        self.sel = vec![Ref::C(i)];
        self.tx = Some(Escribiendo { i, texto: vec![], cursor: 0, nueva: true, antes: String::new(), fondo_pendiente: false });
        Some(i)
    }
    /// Copia lo elegido (Ctrl+C) para pegarlo luego. Devuelve el texto de los textos copiados (para el portapapeles).
    pub fn copiar(&mut self) -> String {
        if self.tx.is_some() { self.terminar_texto(); }
        self.copiado = self.sel.iter().map(|&r| match r {
            Ref::P(i) => (Some((self.sc.piezas[i].clone(), self.t_de(i).copied().unwrap_or_default())), None),
            Ref::C(i) => (None, Some(self.sc.cajas[i].clone())),
        }).collect();
        self.sel.iter().filter_map(|r| if let Ref::C(i) = r { Some(self.sc.cajas[*i].plain()) } else { None }).collect::<Vec<_>>().join("\n")
    }
    /// Duplica lo elegido (Ctrl+D): lo mismo que copiar y pegar.
    pub fn duplicar(&mut self) -> usize { if self.sel.is_empty() { return 0; } let _ = self.copiar(); self.pegar() }
    /// Pega lo copiado 10 px abajo a la derecha de donde estaba, encima de todo, y lo deja elegido (Ctrl+V; otra vez, otros
    /// 10 px). Un texto del documento se pega como texto suelto con su estilo (el original se queda como estaba).
    pub fn pegar(&mut self) -> usize {
        // las fuentes solo hacen falta para los textos: las piezas se pegan también sin ellas
        let fu = self.cat.clone();
        if self.copiado.is_empty() || (fu.is_none() && self.copiado.iter().all(|c| c.0.is_none())) { return 0; }
        if self.tx.is_some() { self.terminar_texto(); }
        self.guardar();
        let num = |s: &str| s.chars().filter(|c| c.is_ascii_digit()).collect::<String>().parse::<f64>().unwrap_or(0.0);
        let mut mid = self.sc.piezas.iter().map(|x| num(&x.id)).chain(self.sc.cajas.iter().map(|x| num(&x.id))).fold(0.0, f64::max) as u64;
        let mut mz = self.sc.piezas.iter().map(|x| x.z).chain(self.sc.cajas.iter().map(|x| x.z)).fold(0.0, f64::max);
        let mut nueva = vec![];
        for (p, c) in self.copiado.iter_mut() {
            mid += 1; mz += 1.0;
            if let Some((p, t)) = p {
                t.dx += 10.0; t.dy += 10.0;
                let mut q = p.clone(); q.id = format!("e{mid}"); q.uid = format!("u{mid}"); q.z = mz; q.del = false; q.exacta = false; q.doc_of = None; q.doc_cover = None; q.fondo = None; q.by = "mano";
                if q.layer == CAPA_OCULTA { q.layer = q.doc_layer.unwrap_or(CAPA_TEXTOS); } q.doc_layer = None;
                self.tr.insert(q.id.clone(), *t);
                self.sc.piezas.push(q); nueva.push(Ref::P(self.sc.piezas.len() - 1));
            }
            if let (Some(c), Some(fu)) = (c, fu.as_ref()) {
                let cat = fu.cat();
                c.x = tf(c.x + 10.0, 3); c.y = tf(c.y + 10.0, 3);
                let mut e = c.clone(); e.id = format!("e{mid}"); e.uid = format!("u{mid}"); e.z = mz; e.del = false; e.by = "mano"; e.layer = CAPA_TEXTOS;
                e.is_doc = false; e.doc_clean = false; e.doc_free = true; e.doc_room = None; e.doc_geo.clear(); e.doc_text.clear(); e.doc_offs.clear(); e.doc_merged = None;
                e.sem = Default::default(); e.edit = Default::default();
                e.bb = ed::maquetar(&e, cat).caja;
                self.sc.cajas.push(e); nueva.push(Ref::C(self.sc.cajas.len() - 1));
            }
        }
        self.ajustar_largos();
        for &r in &nueva { self.cambia_orden(r); }
        self.sel = nueva; self.sel.len()
    }
    /// Los textos que contienen `q` (con `exacto`, distinguiendo mayúsculas y minúsculas), en orden de lectura.
    pub fn buscar(&self, q: &str, exacto: bool) -> Vec<usize> {
        if q.is_empty() { return vec![]; }
        let mut v: Vec<usize> = (0..self.sc.cajas.len()).filter(|&i| !self.sc.cajas[i].del && cambiar(&self.sc.cajas[i].plain(), q, "", exacto).1 > 0).collect();
        v.sort_by(|&a, &b| { let (p, q) = (&self.sc.cajas[a].bb, &self.sc.cajas[b].bb); (p[1] + p[3] / 2.0).partial_cmp(&(q[1] + q[3] / 2.0)).unwrap().then(p[0].partial_cmp(&q[0]).unwrap()) });
        v
    }
    /// Cambia `q` por `por` en un texto, o en todos (None), de una vez para deshacer. Devuelve cuántas veces lo cambió.
    pub fn reemplazar(&mut self, q: &str, por: &str, exacto: bool, solo: Option<usize>) -> usize {
        let Some(fu) = self.cat.clone() else { return 0 }; let cat = fu.cat();
        let cuales: Vec<usize> = match solo { Some(i) => vec![i], None => self.buscar(q, exacto) };
        let cambios: Vec<(usize, String, usize)> = cuales.into_iter().filter(|&i| !self.sc.cajas[i].del).map(|i| { let (s, n) = cambiar(&self.sc.cajas[i].plain(), q, por, exacto); (i, s, n) }).filter(|c| c.2 > 0).collect();
        if cambios.is_empty() { return 0; }
        if self.tx.is_some() { self.terminar_texto(); }
        self.guardar();
        let mut total = 0;
        for (i, s, n) in cambios {
            total += n;
            if self.sc.cajas[i].is_doc { let uid = self.sc.cajas[i].uid.clone(); ed::set_text(&mut self.sc, &uid, &s, cat); }
            else { let e = &mut self.sc.cajas[i]; e.segs = vec![s]; e.bb = ed::maquetar(e, cat).caja; self.cambia(Ref::C(i)); }
        }
        recrear_texto::fondo::al_dia(&mut self.sc);
        self.sincronizar();
        total
    }

    /// Un texto pegado de fuera (Ctrl+V con texto en el portapapeles): un texto nuevo en (x, top) con el estilo del último
    /// texto elegido, si lo hay.
    pub fn pegar_texto(&mut self, s: &str, x: f64, top: f64) -> Option<usize> {
        let s = s.trim_end_matches(['\n', '\r']); if s.trim().is_empty() { return None; }
        let estilo = self.sel.iter().find_map(|r| if let Ref::C(i) = r { Some(self.sc.cajas[*i].clone()) } else { None });
        let i = self.texto_nuevo(x, top)?;
        if let (Some(e), Some(fu)) = (estilo, self.cat.clone()) {
            let cat = fu.cat(); let d = &mut self.sc.cajas[i];
            let asc0 = ed::cara_caja(cat, d).map(|c| c.lineas().0).unwrap_or(0.8) * d.size;
            d.font = e.font; d.wt = e.wt; d.it = e.it; d.size = e.size; d.fill = e.fill; d.tracking = e.tracking; d.esc = e.esc;
            let asc = ed::cara_caja(cat, d).map(|c| c.lineas().0).unwrap_or(0.8) * d.size;
            d.y = tf(d.y - asc0 + asc, 2);
        }
        self.escribir(s); self.terminar_texto(); self.sel = vec![Ref::C(i)];
        Some(i)
    }

    /// EscenaDoc::add: id y z nuevos (el mayor + 1) y su caja.
    fn anadir(&mut self, mut e: Caja, cat: &Catalogo) -> usize {
        let num = |s: &str| s.chars().filter(|c| c.is_ascii_digit()).collect::<String>().parse::<f64>().unwrap_or(0.0);
        let mid = self.sc.piezas.iter().map(|x| num(&x.id)).chain(self.sc.cajas.iter().map(|x| num(&x.id))).fold(0.0, f64::max);
        let mz = self.sc.piezas.iter().map(|x| x.z).chain(self.sc.cajas.iter().map(|x| x.z)).fold(0.0, f64::max);
        e.id = format!("e{}", mid as u64 + 1); e.z = mz + 1.0; e.bb = ed::maquetar(&e, cat).caja;
        self.sc.cajas.push(e); let i = self.sc.cajas.len() - 1;
        self.ajustar_largos(); self.cambia_orden(Ref::C(i)); i
    }
    /// Empezar a escribir en una caja que ya existe (doble clic): guarda la escena una vez (tbEditStart). `cursor`: dónde, en letras.
    pub fn editar_texto(&mut self, i: usize, cursor: Option<usize>) {
        if self.tx.as_ref().map_or(false, |t| t.i == i) { return; }
        if self.tx.is_some() { self.terminar_texto(); }
        if self.sc.cajas[i].del { return; }
        self.guardar();
        let t: Vec<char> = self.sc.cajas[i].plain().chars().collect(); let n = t.len();
        self.tx = Some(Escribiendo { i, cursor: cursor.unwrap_or(n).min(n), antes: self.sc.cajas[i].plain(), texto: t, nueva: false, fondo_pendiente: false });
        self.sel = vec![Ref::C(i)];
    }
    /// Escribe en la caja en la que se está escribiendo.
    pub fn escribir(&mut self, s: &str) {
        let Some(tx) = self.tx.as_mut() else { return };
        for c in s.chars() { tx.texto.insert(tx.cursor, c); tx.cursor += 1; }
        self.aplicar_texto();
    }
    pub fn borrar_letra(&mut self, atras: bool) {
        let Some(tx) = self.tx.as_mut() else { return };
        if atras { if tx.cursor == 0 { return; } tx.cursor -= 1; tx.texto.remove(tx.cursor); } else { if tx.cursor >= tx.texto.len() { return; } tx.texto.remove(tx.cursor); }
        self.aplicar_texto();
    }
    pub fn cursor(&mut self, a: isize, fin: Option<bool>) {
        let Some(tx) = self.tx.as_mut() else { return };
        tx.cursor = match fin { Some(true) => tx.texto.len(), Some(false) => 0, None => (tx.cursor as isize + a).clamp(0, tx.texto.len() as isize) as usize };
    }
    fn aplicar_texto(&mut self) {
        let Some(fu) = self.cat.clone() else { return }; let cat = fu.cat();
        let (i, s) = { let tx = self.tx.as_ref().unwrap(); (tx.i, tx.texto.iter().collect::<String>()) };
        if self.sc.cajas[i].is_doc {
            // una línea del documento: el mismo cambio que hace la edición del texto (cabe en su sitio, sus letras se esconden);
            // lo de detrás se reconstruye al parar de escribir o al terminar (p19)
            let uid = self.sc.cajas[i].uid.clone();
            ed::set_text(&mut self.sc, &uid, &s, cat);
            if let Some(tx) = self.tx.as_mut() { tx.fondo_pendiente = true; }
            self.sincronizar();
        } else {
            let e = &mut self.sc.cajas[i];
            e.segs = vec![s]; e.bb = ed::maquetar(e, cat).caja;
            self.cambia(Ref::C(i));
        }
    }
    /// Reconstruye lo de detrás de los textos cambiados (lo que la web hace al dejar de teclear).
    pub fn fondo(&mut self) {
        if let Some(tx) = self.tx.as_mut() { tx.fondo_pendiente = false; }
        if self.sc.pend.is_empty() { return; }
        recrear_texto::fondo::al_dia(&mut self.sc);
        self.sincronizar();
    }
    /// tbEditEnd: una caja nueva que se queda vacía se descarta (y su copia sobra); una que no cambió, también su copia.
    pub fn terminar_texto(&mut self) {
        let Some(tx) = self.tx.take() else { return };
        let i = tx.i; let s: String = tx.texto.iter().collect();
        if s.trim().is_empty() {
            if tx.nueva {
                // la caja se quita de la lista (la última que se añadió)
                self.cambia_orden(Ref::C(i));
                self.sc.cajas.remove(i); self.copia_c.remove(i); self.tocada_c.remove(i); self.bb_c.remove(i); self.rango_c.remove(i);
                self.sel.clear(); self.hist.pop(); self.sucio_orden = true;
            } else { self.sc.cajas[i].del = true; self.cambia_orden(Ref::C(i)); self.sel.retain(|r| *r != Ref::C(i)); }
        } else if !tx.nueva && s == tx.antes { self.hist.pop(); }
        self.fondo();
    }
}

/// Pinta el papel y estos elementos, en su orden (lzPintaEls), como editable::pintar.
fn pintar_refs(cv: &skia_safe::Canvas, sc: &EscenaDoc, tr: &HashMap<String, T>, caminos: &[Option<Path>], cat: &Option<Arc<dyn Fuentes>>, refs: &[Ref], zona: Option<[f64; 4]>) {
    let mut bg = skia_safe::Paint::default(); bg.set_color(lienzo::color(&sc.background));
    cv.draw_rect(skia_safe::Rect::from_wh(sc.w.round() as f32, sc.h.round() as f32), &bg);
    for &r in refs {
        match r {
            Ref::P(i) => { let e = &sc.piezas[i]; lienzo::pintar_pieza(cv, e, caminos[i].as_ref(), tr.get(&e.id), zona); }
            Ref::C(i) => { let e = &sc.cajas[i]; if e.doc_clean { continue; } if let Some(cat) = cat { lienzo::pintar_caja(cv, e, cat.cat()); } }
        }
    }
}

/// Las cuatro esquinas de una caja (x, y, ancho, alto) movida, escalada y girada alrededor del pivote, con margen.
fn esquinas(bb: [f64; 4], piv: (f64, f64), t: &T, m: f64) -> [f64; 4] {
    let (x, y, w, h) = (bb[0], bb[1], bb[2], bb[3]); let a = t.rot.to_radians(); let (c, s) = (a.cos(), a.sin());
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for (xx, yy) in [(x, y), (x + w, y), (x + w, y + h), (x, y + h)] {
        let (u, v) = ((xx - piv.0) * t.sx, (yy - piv.1) * t.sy); let (qx, qy) = (piv.0 + t.dx + u * c - v * s, piv.1 + t.dy + u * s + v * c);
        b = [b[0].min(qx), b[1].min(qy), b[2].max(qx), b[3].max(qy)];
    }
    [b[0] - m, b[1] - m, b[2] + m, b[3] + m]
}
/// De un punto de la escena al sistema de la pieza (sin su movimiento): tbLocal / lzToque.
fn local(p: (f64, f64), bb: [f64; 4], t: &T) -> (f64, f64) {
    if t.es_id() { return p; }
    let (px, py) = (bb[0] + bb[2] / 2.0, bb[1] + bb[3] / 2.0); let a = -t.rot.to_radians(); let (c, s) = (a.cos(), a.sin());
    let (x, y) = (p.0 - px - t.dx, p.1 - py - t.dy);
    (px + (x * c - y * s) / if t.sx == 0.0 { 1.0 } else { t.sx }, py + (x * s + y * c) / if t.sy == 0.0 { 1.0 } else { t.sy })
}
fn igual_nodos(a: &[Vec<recrear_nucleo::nucleo::Node>], b: &[Vec<recrear_nucleo::nucleo::Node>]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(p, q)| p.len() == q.len() && p.iter().zip(q).all(|(m, n)| m.x == n.x && m.y == n.y && m.ix == n.ix && m.iy == n.iy && m.ox == n.ox && m.oy == n.oy))
}
/// `s` con cada `q` cambiado por `por` (sin `exacto`, sin distinguir mayúsculas y minúsculas), y cuántas veces.
pub fn cambiar(s: &str, q: &str, por: &str, exacto: bool) -> (String, usize) {
    if q.is_empty() { return (s.to_string(), 0); }
    if exacto { let n = s.matches(q).count(); return (s.replace(q, por), n); }
    let (sc, qc): (Vec<char>, Vec<char>) = (s.chars().collect(), q.chars().collect());
    let igual = |a: char, b: char| a == b || a.to_lowercase().eq(b.to_lowercase());
    let (mut out, mut n, mut i) = (String::with_capacity(s.len()), 0, 0);
    while i < sc.len() {
        if i + qc.len() <= sc.len() && (0..qc.len()).all(|k| igual(sc[i + k], qc[k])) { out.push_str(por); n += 1; i += qc.len(); } else { out.push(sc[i]); i += 1; }
    }
    (out, n)
}

pub fn igual_pieza(a: &Pieza, b: &Pieza) -> bool {
    a.id == b.id && a.uid == b.uid && a.z == b.z && a.fill == b.fill && a.bb == b.bb && a.layer == b.layer && a.doc_of == b.doc_of && a.del == b.del && a.runs == b.runs
        && a.fondo == b.fondo && a.doc_cover == b.doc_cover && a.doc_layer == b.doc_layer && a.by == b.by && a.exacta == b.exacta && igual_nodos(&a.paths, &b.paths)
}
pub fn igual_caja(a: &Caja, b: &Caja) -> bool {
    // Caja no tiene PartialEq: su forma de depuración tiene todos los campos con todos los decimales
    format!("{a:?}") == format!("{b:?}")
}

#[cfg(test)]
mod pruebas_reemplazar {
    use super::cambiar;
    #[test]
    fn cambia_sin_distinguir_mayusculas_y_cuenta() {
        assert_eq!(cambiar("Juan Pérez y JUAN pérez", "juan pérez", "Ana López", false), ("Ana López y Ana López".to_string(), 2));
        assert_eq!(cambiar("Juan Pérez y JUAN pérez", "Juan Pérez", "Ana", true), ("Ana y JUAN pérez".to_string(), 1));
        assert_eq!(cambiar("2025-2025", "2025", "2026", false), ("2026-2026".to_string(), 2));
        assert_eq!(cambiar("Ñandú", "ñ", "n", false), ("nandú".to_string(), 1));
        assert_eq!(cambiar("abc", "", "x", false), ("abc".to_string(), 0));
        assert_eq!(cambiar("aaa", "aa", "b", false), ("ba".to_string(), 1));
    }
}
