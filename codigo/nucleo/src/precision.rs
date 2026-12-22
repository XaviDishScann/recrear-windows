//! «Precisión máxima» nativa (p17 de index.html), determinista y en paralelo.
//!
//! 1. Afinado con retroalimentación: en cada nodo junto a un píxel que no coincide se prueban movimientos de 0,5 a 0,06 px
//!    (normal y tangente del borde); cada intento se pinta con Skia, igual que la vista, y se mide contra el Original en la
//!    ventana del nodo. Solo se queda si baja la diferencia. Rondas mientras gane.
//!    Diferencias con la app, a propósito: el mapa de fallos es a tamaño real (la app lo reduce a 1600 px), no hay tope de
//!    tiempo (la app corta a los 30 min, y por eso su resultado depende de la máquina) y las tandas que no se tocan se
//!    procesan a la vez en todos los hilos. El orden de trabajo sale solo de la escena, así que el resultado es el mismo con
//!    1 hilo o con 24.
//! 2. Corrección exacta: cada píxel que aún difiere, en el lienzo o en el SVG, lleva su color exacto en tramos de 1 px de alto
//!    (capa «Corrección exacta»). Se comprueba volviendo a pintar todo de las dos maneras: tiene que dar 0 píxeles distintos.
mod ensayo;
use crate::nucleo::{Node, Result_};
use crate::svg::n2;
use rayon::prelude::*;
use skia_safe::{surfaces, AlphaType, ClipOp, Color, ColorType, IRect, Image, ImageInfo, Paint, Path, PathBuilder, PathFillType, Rect};
use std::collections::HashMap;

#[derive(Clone)]
pub struct Pieza { pub id: usize, pub fill: [u8; 3], pub paths: Vec<Vec<Node>>, pub bb: [f64; 4] }

/// La escena que pinta la vista: el fondo, las piezas (de abajo arriba) y, tras la corrección, sus tramos exactos.
#[derive(Clone)]
pub struct Escena { pub w: usize, pub h: usize, pub bg: [u8; 3], pub bg_hex: String, pub piezas: Vec<Pieza>, pub exacta: Vec<([u8; 3], Vec<u32>)> }

fn hex3(s: &str) -> Option<[u8; 3]> {
    if s.len() != 7 || !s.starts_with('#') { return None; }
    let v = u32::from_str_radix(&s[1..], 16).ok()?; Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}
fn hexs(c: [u8; 3]) -> String { format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]) }

/// vpBox: la caja de una pieza con sus asas.
fn caja_pieza(paths: &[Vec<Node>]) -> [f64; 4] {
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for sp in paths { for q in sp { for (x, y) in [(q.x, q.y), (q.ix, q.iy), (q.ox, q.oy)] { x0 = x0.min(x); y0 = y0.min(y); x1 = x1.max(x); y1 = y1.max(y); } } }
    [x0, y0, x1 - x0, y1 - y0]
}

impl Escena {
    /// Como recreateFiel + validateScene: subtrazados con ≥ 3 nodos finitos, piezas con color HEX y algún subtrazado.
    pub fn de(r: &Result_) -> Escena {
        let mut piezas = Vec::new();
        for (i, e) in r.elements.iter().enumerate() {
            let paths: Vec<Vec<Node>> = e.paths.iter().filter(|sp| sp.len() >= 3 && sp.iter().all(|q| [q.x, q.y, q.ix, q.iy, q.ox, q.oy].iter().all(|v| v.is_finite())))
                .map(|sp| sp.iter().map(|q| Node { x: q.x + 0.0, y: q.y + 0.0, ix: q.ix + 0.0, iy: q.iy + 0.0, ox: q.ox + 0.0, oy: q.oy + 0.0 }).collect()).collect();
            if paths.is_empty() { continue; }
            let Some(fill) = hex3(&e.fill.to_uppercase()) else { continue };
            let bb = caja_pieza(&paths);
            piezas.push(Pieza { id: i + 1, fill, paths, bb });
        }
        let bg_hex = r.background.to_uppercase();
        Escena { w: r.w, h: r.h, bg: hex3(&bg_hex).unwrap_or([255, 255, 255]), bg_hex, piezas, exacta: Vec::new() }
    }

    /// El SVG como lo escribe sceneSVG: la recreación y, encima, la capa «Corrección exacta».
    pub fn svg(&self) -> String {
        let (w, h) = (self.w as f64, self.h as f64);
        let mut s = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\">\n<rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"{}\"/>\n",
            n2(w), n2(h), crate::jsm::num_str(w), crate::jsm::num_str(h), n2(w), n2(h), self.bg_hex);
        let mut parts: Vec<String> = Vec::with_capacity(self.piezas.len() + self.exacta.len());
        for p in &self.piezas {
            let mut d = String::new();
            for sp in &p.paths {
                d.push('M'); d.push_str(&n2(sp[0].x)); d.push(' '); d.push_str(&n2(sp[0].y));
                for k in 1..=sp.len() { let q = &sp[k % sp.len()]; d.push('L'); d.push_str(&n2(q.x)); d.push(' '); d.push_str(&n2(q.y)); }
                d.push('Z');
            }
            parts.push(format!("<path id=\"e{}\" fill-rule=\"evenodd\" fill=\"{}\" d=\"{}\"/>", p.id, hexs(p.fill), d));
        }
        for (k, (c, runs)) in self.exacta.iter().enumerate() {
            let mut d = String::with_capacity(runs.len() * 8);
            for r in runs.chunks(3) { d.push_str(&format!("M{} {}h{}v1h-{}z", r[0], r[1], r[2], r[2])); }
            parts.push(format!("<path id=\"px{}\" fill-rule=\"evenodd\" fill=\"{}\" d=\"{}\"/>", k + 1, hexs(*c), d));
        }
        s.push_str(&parts.join("\n")); s.push_str("\n</svg>\n"); s
    }
}

fn color(c: [u8; 3]) -> Color { Color::from_rgb(c[0], c[1], c[2]) }

/// El trazado de la vista (paintScene/elPath): curvas con todos los decimales, o el del SVG (2 decimales, tramos rectos).
pub fn camino(paths: &[Vec<Node>], svg: bool) -> Path {
    camino_de(paths.iter(), svg)
}

fn camino_de<'a>(paths: impl Iterator<Item = &'a Vec<Node>>, svg: bool) -> Path {
    let mut pb = PathBuilder::new();
    for sp in paths {
        let n = sp.len();
        if svg {
            let r2 = |v: f64| (crate::jsm::round(v * 100.0) / 100.0) as f32;
            pb.move_to((r2(sp[0].x), r2(sp[0].y)));
            for k in 1..=n { let b = &sp[k % n]; pb.line_to((r2(b.x), r2(b.y))); }
        } else {
            pb.move_to((sp[0].x as f32, sp[0].y as f32));
            for k in 0..n { let (a, b) = (&sp[k], &sp[(k + 1) % n]); pb.cubic_to((a.ox as f32, a.oy as f32), (b.ix as f32, b.iy as f32), (b.x as f32, b.y as f32)); }
        }
        pb.close();
    }
    let mut p = pb.detach(); p.set_fill_type(PathFillType::EvenOdd); p
}

fn pintura(c: [u8; 3]) -> Paint { let mut pa = Paint::default(); pa.set_anti_alias(true); pa.set_color(color(c)); pa }

/// La escena entera pintada (RGBA sin premultiplicar, opaca) en un solo lienzo del tamaño de la imagen, como la vista.
/// (Probado: pintarla por bandas en paralelo NO da los mismos bytes; Skia corta distinto las piezas que cruzan el borde
/// de un lienzo. Por eso el lienzo es siempre entero; el paralelismo está en el afinado, no aquí.)
pub fn pintar(sc: &Escena, svg: bool) -> Vec<u8> {
    let (w, h) = (sc.w, sc.h);
    let mut out = vec![0u8; w * h * 4];
    pintar_ventana(sc, 0, 0, w as i32, h as i32, svg, &mut out);
    out
}

/// Los dos pintados a la vez: (lienzo, SVG).
pub fn pintar_ambos(sc: &Escena) -> (Vec<u8>, Vec<u8>) { rayon::join(|| pintar(sc, false), || pintar(sc, true)) }

/// Pinta la ventana (x0, y0, ww, wh) de la escena en `dst` (RGBA sin premultiplicar).
fn pintar_ventana(sc: &Escena, x0: i32, y0: i32, ww: i32, wh: i32, svg: bool, dst: &mut [u8]) {
    let mut s = surfaces::raster_n32_premul((ww, wh)).expect("lienzo");
    let cv = s.canvas();
    cv.translate((-x0 as f32, -y0 as f32));
    let mut bg = Paint::default(); bg.set_color(color(sc.bg)); cv.draw_rect(Rect::from_xywh(0.0, 0.0, sc.w as f32, sc.h as f32), &bg);
    let (fx0, fy0, fx1, fy1) = (x0 as f64 - 2.0, y0 as f64 - 2.0, (x0 + ww) as f64 + 2.0, (y0 + wh) as f64 + 2.0);
    for p in &sc.piezas {
        if p.bb[0] > fx1 || p.bb[1] > fy1 || p.bb[0] + p.bb[2] < fx0 || p.bb[1] + p.bb[3] < fy0 { continue; }
        cv.draw_path(&camino(&p.paths, svg), &pintura(p.fill));
    }
    // la corrección exacta: rectángulos de 1 px alineados a la rejilla (fillRect en el lienzo, «M x y h w v1 h-w z» en el SVG)
    for (c, runs) in &sc.exacta {
        let pa = pintura(*c);
        for r in runs.chunks(3) {
            let (x, y, l) = (r[0] as i32, r[1] as i32, r[2] as i32);
            if y < y0 || y >= y0 + wh || x >= x0 + ww || x + l <= x0 { continue; }
            cv.draw_rect(Rect::from_xywh(x as f32, y as f32, l as f32, 1.0), &pa);
        }
    }
    let info = ImageInfo::new((ww, wh), ColorType::RGBA8888, AlphaType::Unpremul, None);
    assert!(s.read_pixels(&info, dst, (ww * 4) as usize, (0, 0)));
}


#[derive(Default, Debug, Clone)]
pub struct Registro { pub rondas: usize, pub probados: usize, pub movidos: usize, pub malos0: usize, pub malos: usize, pub olas: usize,
    pub pixeles: usize, pub tramos: usize, pub colores: usize, pub piezas_exactas: usize, pub quedan: usize, pub quedan_svg: usize, pub total: usize,
    pub ms_afinado: u128, pub ms_exacta: u128, pub ms: u128,
    /// el afinado paró antes de acabar (se pidió o se acabó su tiempo); lo afinado se queda
    pub parado: bool }

/// Control de un afinado largo (nativo): por dónde va (ronda, tandas de nodos de la ronda, píxeles que no coinciden y
/// los que lleva arreglados) y si hay que parar, porque se pidió o porque llegó el tope que se puso (sin tope si no se
/// pone ninguno; se puede poner o quitar con el afinado en marcha). Parar a medias no estropea nada: lo afinado se queda
/// y la corrección exacta deja igualmente la recreación igual al Original. Sin él, en una foto o un documento grande el
/// afinado podía pasar de una hora sin decir nada.
pub struct Control {
    pub cancelar: AtomicBool,
    inicio: std::time::Instant,
    /// tope en ms desde `inicio` (0 = sin tope)
    tope_ms: AtomicU64,
    ronda: AtomicUsize,
    tandas: AtomicUsize,
    hechas: AtomicUsize,
    nodos: AtomicUsize,
    ms_ronda: AtomicU64,
    malos0: AtomicUsize,
    malos: AtomicUsize,
    arreglados: AtomicUsize,
    movidos: AtomicUsize,
    /// 0: afinando; 1: la corrección exacta (lo que queda tras parar o acabar)
    pub fase: AtomicUsize,
}
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed};
impl Default for Control {
    fn default() -> Control {
        Control { cancelar: AtomicBool::new(false), inicio: std::time::Instant::now(), tope_ms: AtomicU64::new(0), ronda: AtomicUsize::new(0), tandas: AtomicUsize::new(0),
            hechas: AtomicUsize::new(0), nodos: AtomicUsize::new(0), ms_ronda: AtomicU64::new(0), malos0: AtomicUsize::new(0), malos: AtomicUsize::new(0),
            arreglados: AtomicUsize::new(0), movidos: AtomicUsize::new(0), fase: AtomicUsize::new(0) }
    }
}
/// Por dónde va un afinado (una foto de su Control).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Progreso {
    /// ronda en curso (1..=12; 0 antes de empezar)
    pub ronda: usize,
    /// tandas de nodos de la ronda y las ya probadas
    pub tandas: usize, pub hechas: usize,
    /// nodos candidatos de la ronda
    pub nodos: usize,
    /// ms desde el inicio y desde el inicio de la ronda
    pub ms: u64, pub ms_ronda: u64,
    /// píxeles que no coincidían al empezar y en la última cuenta exacta (al empezar la ronda y cada 20 s), y los arreglados
    /// desde esa cuenta (estimado: lo que bajó la zona de cada nodo movido)
    pub malos0: usize, pub malos: usize, pub arreglados: usize,
    /// nodos movidos en total
    pub movidos: usize,
    /// tope puesto (ms desde el inicio; 0 = sin tope), si se pidió parar y la fase (0 afinando, 1 corrección exacta)
    pub tope_ms: u64, pub parando: bool, pub fase: usize,
}
impl Progreso {
    /// Lo que va de la ronda, de 0 a 1.
    pub fn parte(&self) -> f64 { if self.tandas == 0 { 0.0 } else { self.hechas as f64 / self.tandas as f64 } }
    /// Lo que falta de la ronda en ms al ritmo que lleva (None hasta tener ritmo).
    pub fn falta_ronda_ms(&self) -> Option<u64> {
        if self.hechas < 32 || self.ms_ronda < 1500 || self.tandas == 0 { return None; }
        Some(((self.tandas - self.hechas.min(self.tandas)) as f64 * self.ms_ronda as f64 / self.hechas as f64) as u64)
    }
    /// Píxeles que no coinciden ahora: la última cuenta exacta menos lo arreglado desde entonces (como mucho 20 s de estimado).
    pub fn malos_ahora(&self) -> usize { self.malos.saturating_sub(self.arreglados) }
}
impl Control {
    /// Con un tope de `s` segundos desde ahora.
    pub fn con_limite(s: f64) -> Control { let c = Control::default(); c.poner_tope(Some(s)); c }
    /// Pone (Some: segundos desde el inicio) o quita (None) el tope; vale con el afinado en marcha.
    pub fn poner_tope(&self, s: Option<f64>) { self.tope_ms.store(s.map_or(0, |s| ((s.max(0.0) * 1000.0) as u64).max(1)), Relaxed); }
    /// ¿Hay que parar? (se pidió o se llegó al tope)
    pub fn parar(&self) -> bool {
        if self.cancelar.load(Relaxed) { return true; }
        let t = self.tope_ms.load(Relaxed); t > 0 && self.inicio.elapsed().as_millis() as u64 >= t
    }
    fn ms(&self) -> u64 { self.inicio.elapsed().as_millis() as u64 }
    fn empezar_ronda(&self, r: usize, malos: usize) {
        if r == 1 { self.malos0.store(malos, Relaxed); }
        self.malos.store(malos, Relaxed); self.arreglados.store(0, Relaxed);
        self.tandas.store(0, Relaxed); self.hechas.store(0, Relaxed); self.nodos.store(0, Relaxed);
        self.ms_ronda.store(self.ms(), Relaxed); self.ronda.store(r, Relaxed);
    }
    /// Por dónde va.
    pub fn progreso(&self) -> Progreso {
        let ms = self.ms();
        Progreso { ronda: self.ronda.load(Relaxed), tandas: self.tandas.load(Relaxed), hechas: self.hechas.load(Relaxed), nodos: self.nodos.load(Relaxed),
            ms, ms_ronda: ms.saturating_sub(self.ms_ronda.load(Relaxed)), malos0: self.malos0.load(Relaxed), malos: self.malos.load(Relaxed),
            arreglados: self.arreglados.load(Relaxed), movidos: self.movidos.load(Relaxed), tope_ms: self.tope_ms.load(Relaxed),
            parando: self.cancelar.load(Relaxed), fase: self.fase.load(Relaxed) }
    }
}

const PASOS: [f64; 4] = [0.5, 0.25, 0.125, 0.0625];
const MG: f64 = 2.0 + 4.0 * 0.5;
/// Lo que puede cambiar alrededor de las cajas de una tanda al mover sus nodos (desplazamiento máximo y suavizado).
const HOLGURA: f64 = 6.0;

type Caja = [i64; 4]; // x, y, w, h

fn caja_nodo(sp: &[Node], i: usize, w: usize, h: usize) -> Caja {
    let n = sp.len(); let (q, pr, nx) = (&sp[i], &sp[(i + n - 1) % n], &sp[(i + 1) % n]);
    let xs = [pr.x, pr.ox, q.ix, q.x, q.ox, nx.ix, nx.x]; let ys = [pr.y, pr.oy, q.iy, q.y, q.oy, nx.iy, nx.y];
    let mn = |v: &[f64]| v.iter().cloned().fold(f64::INFINITY, f64::min); let mx = |v: &[f64]| v.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let x0 = ((mn(&xs) - MG).floor() as i64).max(0); let y0 = ((mn(&ys) - MG).floor() as i64).max(0);
    let x1 = ((mx(&xs) + MG).ceil() as i64).min(w as i64); let y1 = ((mx(&ys) + MG).ceil() as i64).min(h as i64);
    [x0, y0, x1 - x0, y1 - y0]
}

/// Índice de 64 px de las piezas (pmIndice): qué piezas tocan una ventana, en orden de pintado.
struct Indice { cel: HashMap<(i64, i64), Vec<usize>>, todas: Vec<usize> }
impl Indice {
    /// `margen`: cuánto puede crecer la caja de una pieza antes de volver a hacer el índice. Con margen, el índice da un
    /// superconjunto y `piezas` filtra con la caja de ese momento: la misma lista que un índice hecho al instante.
    fn de(sc: &Escena, margen: f64) -> Indice {
        let c = 64.0; let mut cel: HashMap<(i64, i64), Vec<usize>> = HashMap::new(); let mut todas = Vec::new();
        for (k, p) in sc.piezas.iter().enumerate() {
            let b0 = p.bb; let b = [b0[0] - margen, b0[1] - margen, b0[2] + 2.0 * margen, b0[3] + 2.0 * margen];
            if (b[2] / c + 1.0) * (b[3] / c + 1.0) > 400.0 { todas.push(k); continue; }
            for cy in (b[1] / c).floor() as i64..=((b[1] + b[3]) / c).floor() as i64 { for cx in (b[0] / c).floor() as i64..=((b[0] + b[2]) / c).floor() as i64 { cel.entry((cx, cy)).or_default().push(k); } }
        }
        Indice { cel, todas }
    }
    fn piezas(&self, sc: &Escena, x: f64, y: f64, w: f64, h: f64) -> Vec<usize> {
        let c = 64.0; let mut v = self.todas.clone();
        for cy in (y / c).floor() as i64..=((y + h) / c).floor() as i64 { for cx in (x / c).floor() as i64..=((x + w) / c).floor() as i64 { if let Some(a) = self.cel.get(&(cx, cy)) { v.extend_from_slice(a); } } }
        v.sort_unstable(); v.dedup();
        v.retain(|&k| { let b = sc.piezas[k].bb; b[0] < x + w + 1.0 && b[0] + b[2] > x - 1.0 && b[1] < y + h + 1.0 && b[1] + b[3] > y - 1.0 });
        v
    }
}

struct Tanda { pieza: usize, nodos: Vec<(usize, usize)>, pri: f64 }

/// Las zonas de cada tanda incluyen la holgura del desplazamiento y del suavizado.
/// El pase hacia delante fija la primera ola posible. El inverso reserva las mismas
/// dependencias por celda, pero reparte el trabajo independiente entre olas poco
/// pobladas al final. No depende del número de hilos, ni cambia los pasos del ajuste.
fn planificar(zonas: &[[usize; 4]], ancho: usize, alto: usize) -> Vec<Vec<usize>> {
    use std::collections::BTreeSet;
    let mut celdas = vec![0usize; ancho * alto];
    let filas = |[x0, y0, x1, y1]: [usize; 4]| {
        (y0..=y1).map(move |y| y * ancho + x0..y * ancho + x1 + 1)
    };
    let mut ola = Vec::with_capacity(zonas.len());
    let mut carga = Vec::new();
    for &z in zonas {
        let nivel = filas(z).flat_map(|r| &celdas[r]).copied().max().unwrap_or(0);
        for r in filas(z) { celdas[r].fill(nivel + 1); }
        if nivel == carga.len() { carga.push(0usize); }
        carga[nivel] += 1;
        ola.push(nivel);
    }
    if carga.len() > 1 {
        let media = zonas.len().div_ceil(carga.len());
        let mut libres: BTreeSet<_> = (0..carga.len()).filter(|&i| carga[i] < media).collect();
        celdas.fill(carga.len());
        for (z, o) in zonas.iter().zip(&mut ola).rev() {
            if libres.is_empty() { break; }
            if carga[*o] > media {
                // No se puede adelantar ni sobrepasar a la próxima tanda que lee esta zona.
                let limite = filas(*z).flat_map(|r| &celdas[r]).copied().min().unwrap_or(carga.len());
                if let Some(&destino) = libres.range(*o + 1..limite).next_back() {
                    carga[*o] -= 1;
                    carga[destino] += 1;
                    if carga[destino] == media { libres.remove(&destino); }
                    *o = destino;
                }
            }
            for r in filas(*z) { celdas[r].fill(*o); }
        }
    }
    let mut olas: Vec<_> = carga.into_iter().map(Vec::with_capacity).collect();
    for (i, o) in ola.into_iter().enumerate() { olas[o].push(i); }
    olas
}

/// Una tanda (pmPieza): hasta 16 nodos de una pieza. Devuelve los nodos movidos (subtrazado, índice, nodo nuevo).
/// Devuelve los nodos movidos, sus nuevas posiciones y los píxeles que dejaron de no coincidir en la zona de cada uno.
fn afinar_tanda(sc: &Escena, idx: &Indice, t: &Tanda, original: &[u8], thr: i32, detalle: bool) -> (usize, Vec<(usize, usize, Node)>, usize) {
    let pz = &sc.piezas[t.pieza];
    let cajas: Vec<(usize, usize, Caja)> = t.nodos.iter().map(|&(s, i)| (s, i, caja_nodo(&pz.paths[s], i, sc.w, sc.h))).filter(|c| c.2[2] >= 2 && c.2[3] >= 2 && c.2[2] * c.2[3] <= 160000).collect();
    if cajas.is_empty() { return (0, vec![], 0); }
    let wx = cajas.iter().map(|c| c.2[0]).min().unwrap(); let wy = cajas.iter().map(|c| c.2[1]).min().unwrap();
    let ww = cajas.iter().map(|c| c.2[0] + c.2[2]).max().unwrap() - wx; let wh = cajas.iter().map(|c| c.2[1] + c.2[3]).max().unwrap() - wy;
    if ww * wh > 4_000_000 { return (0, vec![], 0); }
    let todas = idx.piezas(sc, wx as f64, wy as f64, ww as f64, wh as f64);
    let (wwi, whi) = (ww as i32, wh as i32);
    // lo de debajo (con el fondo) y lo de encima, pintados una vez
    let mut sb = surfaces::raster_n32_premul((wwi, whi)).expect("lienzo");
    let mut sa = surfaces::raster_n32_premul((wwi, whi)).expect("lienzo");
    {
        let (cb, ca) = (sb.canvas(), sa.canvas());
        cb.clear(color(sc.bg)); ca.clear(Color::TRANSPARENT);
        cb.translate((-wx as f32, -wy as f32)); ca.translate((-wx as f32, -wy as f32));
        for &k in &todas { if k == t.pieza { continue; } let p = &sc.piezas[k]; let c = camino(&p.paths, false); if k < t.pieza { cb.draw_path(&c, &pintura(p.fill)); } else { ca.draw_path(&c, &pintura(p.fill)); } }
    }
    let base = sb.image_snapshot();
    // Una capa superior vacía no altera el fondo. Evita componerla en cada ensayo.
    let encima: Option<Image> = todas.last().is_some_and(|&k| k > t.pieza).then(|| sa.image_snapshot());
    let mut g = surfaces::raster_n32_premul((wwi, whi)).expect("lienzo");
    let mut paths = pz.paths.clone();
    // nativo: cada prueba dibuja solo los trozos (subtrazados) de la pieza que tocan la zona del nodo: uno que no la toca
    // no cambia ningún píxel de ella (con cualquier regla de relleno), y una pieza con miles de nodos se redibujaba entera
    // en cada una de las ~30 pruebas de cada nodo. La caja de cada trozo, con margen para lo que se mueven sus nodos.
    let caja_trozo: Vec<[f64; 4]> = pz.paths.iter().map(|sp| { let (mut a, mut b, mut c, mut d) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for q in sp { for (x, y) in [(q.x, q.y), (q.ix, q.iy), (q.ox, q.oy)] { a = a.min(x); b = b.min(y); c = c.max(x); d = d.max(y); } } [a - 8.0, b - 8.0, c + 8.0, d + 8.0] }).collect();
    let entera = paths.len() < 2 || std::env::var_os("RECREAR_PM_ENTERA").is_some();
    let tinta = pintura(pz.fill);
    let mut curva = ensayo::Curva::default();
    let mut visibles: Vec<_> = if entera { (0..paths.len()).collect() } else { Vec::new() };
    let mut movidos = 0usize; let mut cambios = Vec::new(); let mut arreglados = 0usize;
    // En detalle, evitar intercambiar un píxel exacto por una mejora de otro.
    let menor = |u: (usize, usize, i64), v: (usize, usize, i64)| {
        if detalle { u.0 <= v.0 && u.1 <= v.1 && u.2 < v.2 } else { u < v }
    };
    let formato = g.image_info().color_type();
    let info = |w: i32, h: i32| ImageInfo::new((w, h), formato, AlphaType::Premul, None);
    let mut buf = Vec::new();
    for ci in 0..cajas.len() {
        let (s, i, c) = cajas[ci];
        let (sx, sy, sw, sh) = ((c[0] - wx) as i32, (c[1] - wy) as i32, c[2] as i32, c[3] as i32);
        let mut refpx = { let mut v = vec![0u8; (sw * sh * 4) as usize]; for r in 0..sh as usize { let o = ((c[1] as usize + r) * sc.w + c[0] as usize) * 4; v[r * sw as usize * 4..(r + 1) * sw as usize * 4].copy_from_slice(&original[o..o + sw as usize * 4]); } v };
        // N32 es BGRA en Windows. Una sola permutación de la referencia evita
        // convertir y copiar toda la ventana en cada ensayo. El fondo es opaco.
        buf.resize(refpx.len(), 0);
        if formato == ColorType::BGRA8888 {
            for p in refpx.chunks_exact_mut(4) { p.swap(0, 2); }
        }
        let info_lectura = info(sw, sh);
        let zona = [c[0] as f64, c[1] as f64, (c[0] + c[2]) as f64, (c[1] + c[3]) as f64];
        // Las cajas conservan su margen durante todos los intentos de un nodo.
        // Filtrar una vez y leer los vértices actuales evita clonar todos los trazados en cada paso.
        if !entera {
            visibles.clear();
            visibles.extend(caja_trozo.iter().enumerate().filter_map(|(j,b)|
                (j == s || b[0] < zona[2] && b[2] > zona[0] && b[1] < zona[3] && b[3] > zona[1]).then_some(j)));
        }
        curva.preparar(&paths, &visibles, s, i);
        let mut err = |paths: &[Vec<Node>], g: &mut skia_safe::Surface, buf: &mut Vec<u8>| -> (usize, usize, i64) {
            let cv = g.canvas(); cv.save();
            cv.clip_irect(IRect::from_xywh(sx, sy, sw, sh), ClipOp::Intersect);
            cv.draw_image(&base, (0, 0), None);
            cv.translate((-wx as f32, -wy as f32));
            let trazado = curva.probar(&paths[s][i], i == 0);
            cv.draw_path(&trazado, &tinta);
            cv.translate((wx as f32, wy as f32));
            if let Some(capa) = &encima { cv.draw_image(capa, (0, 0), None); }
            cv.restore();
            assert!(g.read_pixels(&info_lectura, buf, (sw * 4) as usize, (sx, sy)));
            ensayo::error(buf, &refpx, thr, detalle)
        };
        let n = paths[s].len();
        let (q, pr, nx) = (paths[s][i].clone(), paths[s][(i + n - 1) % n].clone(), paths[s][(i + 1) % n].clone());
        let (mut tx, mut ty) = (q.ox - q.ix, q.oy - q.iy);
        if crate::jsm::hypot2(tx, ty) < 1e-6 { tx = nx.x - pr.x; ty = nx.y - pr.y; }
        let tl = { let v = crate::jsm::hypot2(tx, ty); if v == 0.0 { 1.0 } else { v } }; tx /= tl; ty /= tl;
        let ini = err(&paths, &mut g, &mut buf); let mut e0 = ini;
        let mueve = |paths: &mut Vec<Vec<Node>>, dx: f64, dy: f64| { let q = &mut paths[s][i]; q.x += dx; q.y += dy; q.ix += dx; q.iy += dy; q.ox += dx; q.oy += dy; };
        let pasos: &[f64] = if detalle { &[0.125, 0.0625, 0.03125, 0.015625] } else { &PASOS };
        for &paso in pasos {
            for (ux, uy) in [(-ty, tx), (tx, ty)] {
                let mut prueba = |ux: f64, uy: f64, paths: &mut Vec<Vec<Node>>, e0: &mut (usize, usize, i64)| -> bool {
                    let mut mejoro = false;
                    for _ in 0..4 { mueve(paths, ux * paso, uy * paso); let e1 = err(paths, &mut g, &mut buf); if menor(e1, *e0) { *e0 = e1; mejoro = true; } else { mueve(paths, -ux * paso, -uy * paso); break; } }
                    mejoro
                };
                if !prueba(ux, uy, &mut paths, &mut e0) { prueba(-ux, -uy, &mut paths, &mut e0); }
            }
        }
        if e0 != ini { movidos += 1; arreglados += ini.0 - e0.0.min(ini.0); cambios.push((s, i, paths[s][i].clone())); }
    }
    (movidos, cambios, arreglados)
}

/// El bucle de afinado y la corrección exacta. `thr`: el umbral de la vista (max(1, tol/100·255)).
pub fn precision_maxima(sc: &mut Escena, original: &[u8], tol: f64) -> Registro { precision_maxima_con(sc, original, tol, &Control::default()) }
/// precision_maxima con su control (progreso, parar, tiempo máximo). RECREAR_DEPURA_PM cuenta cada ronda.
pub fn precision_maxima_con(sc: &mut Escena, original: &[u8], tol: f64, ctl: &Control) -> Registro {
    let t0 = std::time::Instant::now();
    let (mut log, cmp) = afinar_contornos_con(sc, original, tol, ctl);
    corregir(sc, original, &*cmp, &mut log, t0);
    log
}
/// Comparar el render completo. Las ventanas de nodos pueden solaparse.
fn medir_detalle(px: &[u8], original: &[u8]) -> (usize, usize, i64) {
    assert_eq!(px.len(), original.len());
    px.chunks(640_000).zip(original.chunks(640_000)).map(|(p,q)| {
        let (fuera, _, s2) = ensayo::error(p, q, 8, true);
        let distintos = p.chunks_exact(4).zip(q.chunks_exact(4)).filter(|(a,b)| a != b).count();
        (fuera, distintos, s2)
    }).fold((0,0,0), |a,b| (a.0+b.0, a.1+b.1, a.2+b.2))
}

#[test]
fn auditoria_cuenta_exactos_umbral_y_magnitud() {
    let px = [8,0,0,255, 0,9,2,255, 0,0,0,255];
    let original = [0,0,0,255, 0,0,0,255, 0,0,0,255];
    assert_eq!(medir_detalle(&px, &original), (1, 2, 149));
}

/// Solo el afinado de los contornos (sin la corrección exacta, para quien la hace aparte, como la app), con su control.
pub fn afinar_contornos(sc: &mut Escena, original: &[u8], tol: f64, ctl: &Control) -> Registro { afinar_contornos_con(sc, original, tol, ctl).0 }
fn afinar_contornos_con<'a>(sc: &mut Escena, original: &'a [u8], tol: f64, ctl: &Control) -> (Registro, Box<dyn crate::comparar::Sesion + 'a>) {
    let t0 = std::time::Instant::now(); let mut log = Registro::default();
    let dep = std::env::var_os("RECREAR_DEPURA_PM").is_some();
    let thr = (tol / 100.0 * 255.0).max(1.0) as i32;
    let (w, h) = (sc.w, sc.h);
    // las comparaciones a tamaño real (en la CPU, o en la GPU si hay un comparador instalado: mismo resultado)
    let cmp = crate::comparar::sesion(original, w, h);
    let mut detalle = false;
    let mut previo = None;
    for r in 1..=12 {
        if ctl.parar() { log.parado = true; break; }
        // el mapa de lo que no coincide, a tamaño real, y su tabla de sumas
        let px = previo.take().unwrap_or_else(|| pintar(sc, false));
        let (m, malos) = cmp.mapa(&px, thr);
        let referencia = detalle.then(|| medir_detalle(&px, original));
        let mut anteriores = Vec::new();
        drop(px);
        if r == 1 { log.malos0 = malos; } log.malos = malos;
        ctl.empezar_ronda(r, malos);
        if malos == 0 { break; }
        let mut ii = vec![0u32; (w + 1) * (h + 1)];
        for y in 0..h { let mut f = 0u32; for x in 0..w { f += m[y * w + x] as u32; ii[(y + 1) * (w + 1) + x + 1] = ii[y * (w + 1) + x + 1] + f; } }
        let cuenta = |x0: f64, y0: f64, x1: f64, y1: f64| -> u32 {
            let a = (x0.floor() as i64).clamp(0, w as i64) as usize; let b = (y0.floor() as i64).clamp(0, h as i64) as usize;
            let c = (x1.ceil() as i64).clamp(0, w as i64) as usize; let d = (y1.ceil() as i64).clamp(0, h as i64) as usize;
            if c <= a || d <= b { 0 } else { ii[d * (w + 1) + c] + ii[b * (w + 1) + a] - ii[b * (w + 1) + c] - ii[d * (w + 1) + a] }
        };
        // candidatos: nodos con fallos en su ventana, primero los de más fallo por coste
        let mut cand: Vec<(usize, usize, usize, f64)> = sc.piezas.par_iter().enumerate().flat_map_iter(|(k, p)| {
            let ne: usize = p.paths.iter().map(|sp| sp.len()).sum(); let coste = 1.0 + ne as f64 / 40.0; let mut v = Vec::new();
            for (s, sp) in p.paths.iter().enumerate() { let n = sp.len(); for i in 0..n {
                let (q, pr, nx) = (&sp[i], &sp[(i + n - 1) % n], &sp[(i + 1) % n]);
                let xs = [pr.x, pr.ox, q.ix, q.x, q.ox, nx.ix, nx.x]; let ys = [pr.y, pr.oy, q.iy, q.y, q.oy, nx.iy, nx.y];
                let mn = |v: &[f64]| v.iter().cloned().fold(f64::INFINITY, f64::min); let mx = |v: &[f64]| v.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
                let c = cuenta(mn(&xs) - 1.5, mn(&ys) - 1.5, mx(&xs) + 1.5, mx(&ys) + 1.5);
                if c > 0 { v.push((k, s, i, c as f64 / coste)); }
            } }
            v
        }).collect();
        // orden estable y total: prioridad, y a igualdad la posición en la escena
        cand.par_sort_unstable_by(|a, b| b.3.partial_cmp(&a.3).unwrap().then((a.0, a.1, a.2).cmp(&(b.0, b.1, b.2))));
        drop(ii); drop(m);
        log.rondas = r;
        // tandas de hasta 16 nodos seguidos de una pieza
        let mut por: Vec<Vec<(usize, usize, f64)>> = vec![Vec::new(); sc.piezas.len()]; let mut orden = Vec::new();
        for c in &cand { if por[c.0].is_empty() { orden.push(c.0); } por[c.0].push((c.1, c.2, c.3)); }
        let mut tandas: Vec<Tanda> = Vec::new();
        for k in orden { let mut l = std::mem::take(&mut por[k]); l.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
            for t in l.chunks(16) { tandas.push(Tanda { pieza: k, nodos: t.iter().map(|c| (c.0, c.1)).collect(), pri: t.iter().map(|c| c.2).fold(f64::NEG_INFINITY, f64::max) }); } }
        tandas.par_sort_unstable_by(|a, b| b.pri.partial_cmp(&a.pri).unwrap().then(a.pieza.cmp(&b.pieza)).then(a.nodos[0].cmp(&b.nodos[0])));
        // olas: una tanda va después de cualquier tanda anterior (por prioridad) cuya zona toque la suya; las de una ola
        // no se tocan entre sí y se afinan a la vez. Las olas salen solo de la escena: mismo resultado con cualquier número de hilos
        let celda = 16i64; let (cw, ch) = ((w as i64 + celda - 1) / celda + 1, (h as i64 + celda - 1) / celda + 1);
        let zonas: Vec<_> = tandas.par_iter().map(|t| {
            let pz = &sc.piezas[t.pieza];
            let (mut x0, mut y0, mut x1, mut y1) = (i64::MAX, i64::MAX, i64::MIN, i64::MIN);
            for &(s, i) in &t.nodos {
                let c = caja_nodo(&pz.paths[s], i, w, h);
                x0 = x0.min(c[0]); y0 = y0.min(c[1]); x1 = x1.max(c[0] + c[2]); y1 = y1.max(c[1] + c[3]);
            }
            let hz = HOLGURA as i64;
            [(x0 - hz).clamp(0, w as i64) / celda, (y0 - hz).clamp(0, h as i64) / celda,
             (x1 + hz).clamp(0, w as i64) / celda, (y1 + hz).clamp(0, h as i64) / celda].map(|v| v as usize)
        }).collect();
        let mut olas = planificar(&zonas, cw as usize, ch as usize);
        let hilos = rayon::current_num_threads().max(1);
        if hilos > 1 {
            // Mantener la secuencia entre zonas dependientes. Dentro de una ola,
            // atender antes los trabajos largos y dejar los cortos para repartir.
            for ola in &mut olas {
                if ola.len() > hilos {
                    ola.sort_unstable_by_key(|&ti| {
                        let t = &tandas[ti];
                        let [x,y,u,v] = zonas[ti];
                        let coste = t.nodos.iter().map(|&(s,_)| sc.piezas[t.pieza].paths[s].len() + 32).sum::<usize>();
                        (std::cmp::Reverse(coste + (u+1-x)*(v+1-y)), ti)
                    });
                }
            }
        }
        drop(zonas);
        log.olas += olas.len();
        let candidatos = cand.len();
        drop(cand); drop(por);
        ctl.tandas.store(tandas.len(), Relaxed); ctl.nodos.store(candidatos, Relaxed);
        if dep { eprintln!("  afinado ronda {r}: {} píxeles malos, {} nodos candidatos en {} tandas y {} olas ({} ms)", log.malos, candidatos, tandas.len(), olas.len(), t0.elapsed().as_millis()); }
        let mut movidos = 0usize;
        // un nodo está en una sola tanda por ronda y se mueve como mucho 4 pasos por paso en cada una de dos direcciones
        // perpendiculares: 4·ΣPASOS·√2 ≈ 5,3 px. Con 8 px de margen basta un índice por ronda (antes, uno por ola)
        let idx = Indice::de(sc, 8.0);
        // cada 20 s, la cuenta exacta de lo que no coincide (para enseñar cómo va; no cambia el afinado)
        let mut medido = std::time::Instant::now();
        for ola in &olas {
            if ctl.parar() { log.parado = true; break; }
            let cursor = AtomicUsize::new(0);
            let res: Vec<_> = (0..ola.len()).into_par_iter().with_max_len(1).map(|_| {
                let ti = ola[cursor.fetch_add(1, Relaxed)];
                if ctl.parar() { return (ti, 0, vec![]); }
                let (mv, cambios, arreglados) = afinar_tanda(sc, &idx, &tandas[ti], original, thr, detalle);
                ctl.hechas.fetch_add(1, Relaxed); ctl.arreglados.fetch_add(arreglados, Relaxed); ctl.movidos.fetch_add(mv, Relaxed);
                (ti, mv, cambios) }).collect();
            for (ti, mv, cambios) in res {
                log.probados += tandas[ti].nodos.len();
                if mv > 0 {
                    movidos += mv;
                    let k = tandas[ti].pieza;
                    let p = &mut sc.piezas[k];
                    for (s, i, q) in cambios {
                        let anterior = std::mem::replace(&mut p.paths[s][i], q);
                        if detalle { anteriores.push((k, s, i, anterior)); }
                    }
                    p.bb = caja_pieza(&p.paths);
                }
            }
            if medido.elapsed().as_secs() >= 20 { ctl.malos.store(cmp.distintos(&pintar(sc, false), thr), Relaxed); ctl.arreglados.store(0, Relaxed); medido = std::time::Instant::now(); }
        }
        if let Some(a) = referencia {
            if movidos > 0 {
                let px = pintar(sc, false);
                let b = medir_detalle(&px, original);
                let tras = cmp.distintos(&px, thr);
                if tras > malos || b.0 > a.0 || b.1 > a.1 || b.2 > a.2 {
                    for (k, s, i, q) in anteriores { sc.piezas[k].paths[s][i] = q; }
                    for p in &mut sc.piezas { p.bb = caja_pieza(&p.paths); }
                    ctl.movidos.fetch_sub(movidos, Relaxed);
                } else {
                    log.movidos += movidos;
                    log.malos = tras;
                }
            }
            break;
        }
        log.movidos += movidos;
        if log.parado {
            if movidos > 0 { log.malos = cmp.distintos(&pintar(sc, false), thr); }
            break;
        }
        if movidos == 0 {
            // Aunque ningún salto de 1/16 sirva, uno de 1/64 puede mejorar el borde.
            detalle = true;
            continue;
        }
        let px = pintar(sc, false); let tras = cmp.distintos(&px, thr);
        ctl.malos.store(tras, Relaxed); ctl.arreglados.store(0, Relaxed);
        let mejora = log.malos.saturating_sub(tras) as f64;
        let minimo = 0.01 * log.malos as f64;
        log.malos = tras;
        // Una última pasada subpíxel dentro del límite de 12 rondas.
        detalle = mejora <= minimo;
        previo = Some(px);
    }
    if ctl.ronda.load(Relaxed) == 0 { log.malos = cmp.distintos(&pintar(sc, false), thr); }
    ctl.malos.store(log.malos, Relaxed);
    ctl.arreglados.store(0, Relaxed);
    log.ms_afinado = t0.elapsed().as_millis();
    (log, cmp)
}

/// Solo la corrección exacta, sin afinar los contornos: 0 píxeles distintos al momento (la recreación de «Recrear»).
pub fn solo_exacta(sc: &mut Escena, original: &[u8]) -> Registro {
    let t0 = std::time::Instant::now(); let mut log = Registro::default();
    let cmp = crate::comparar::sesion(original, sc.w, sc.h);
    log.malos0 = cmp.distintos(&pintar(sc, false), 0); log.malos = log.malos0;
    corregir(sc, original, &*cmp, &mut log, t0);
    log
}

fn corregir(sc: &mut Escena, original: &[u8], cmp: &dyn crate::comparar::Sesion, log: &mut Registro, t0: std::time::Instant) {
    let (w, h) = (sc.w, sc.h);
    // la corrección exacta: tramos de píxeles seguidos que difieren (en el lienzo o en el SVG) con el mismo color en el Original
    let t1 = std::time::Instant::now();
    sc.exacta.clear();
    let (rl, rs) = pintar_ambos(sc);
    // mk[p] = 1 si el lienzo o el SVG no tienen el color exacto del Original en el píxel p
    let mk = cmp.corregir(&rl, &rs); drop((rl, rs));
    let filas: Vec<Vec<(u32, u32, u32, u32)>> = (0..h).into_par_iter().map(|y| {
        let mut v = Vec::new(); let mut x = 0usize;
        while x < w { let mut i = (y * w + x) * 4;
            if mk[y * w + x] == 0 { x += 1; continue; }
            let c = (original[i] as u32) << 16 | (original[i + 1] as u32) << 8 | original[i + 2] as u32; let xs = x;
            loop { x += 1; i += 4; if x >= w { break; } let c2 = (original[i] as u32) << 16 | (original[i + 1] as u32) << 8 | original[i + 2] as u32; if c2 != c || mk[y * w + x] == 0 { break; } }
            v.push((c, xs as u32, y as u32, (x - xs) as u32));
        }
        v
    }).collect();
    let mut por_color: Vec<(u32, Vec<u32>)> = Vec::new(); let mut donde: HashMap<u32, usize> = HashMap::new();
    for f in &filas { for &(c, x, y, l) in f { let k = *donde.entry(c).or_insert_with(|| { por_color.push((c, Vec::new())); por_color.len() - 1 });
        por_color[k].1.extend_from_slice(&[x, y, l]); log.pixeles += l as usize; log.tramos += 1; } }
    log.colores = por_color.len();
    for (c, todos) in por_color { let rgb = [(c >> 16) as u8, (c >> 8) as u8, c as u8]; for t in todos.chunks(3 * 2000) { sc.exacta.push((rgb, t.to_vec())); } }
    log.piezas_exactas = sc.exacta.len();
    // comprobación: todo pintado de nuevo de las dos maneras
    let (vl, vs) = pintar_ambos(sc);
    log.quedan = cmp.distintos(&vl, 0);
    log.quedan_svg = cmp.distintos(&vs, 0);
    log.total = w * h; log.ms_exacta = t1.elapsed().as_millis(); log.ms = t0.elapsed().as_millis();
}

/// La corrección exacta para cualquier recreación ya pintada (la usa el motor anterior). Un píxel lleva su color exacto si
/// difiere del Original o si algún vecino suyo (3 × 3) tiene otro color en el pintado: por ahí pasa un borde, y otro
/// programa que pinte el SVG puede suavizarlo distinto. Así el SVG queda igual al Original en cualquier visor que pinte
/// los rellenos opacos sin borde con su color exacto, no solo en el pintor de la app.
pub fn exacta_robusta(base: &[u8], original: &[u8], w: usize, h: usize) -> Vec<([u8; 3], Vec<u32>)> {
    let px = |i: usize| -> u32 { (base[i] as u32) << 16 | (base[i + 1] as u32) << 8 | base[i + 2] as u32 };
    let ori = |i: usize| -> u32 { (original[i] as u32) << 16 | (original[i + 1] as u32) << 8 | original[i + 2] as u32 };
    let malo = |x: usize, y: usize| -> bool {
        let i = (y * w + x) * 4; if px(i) != ori(i) { return true; }
        let c = px(i);
        for dy in -1i64..=1 { for dx in -1i64..=1 {
            let (xx, yy) = (x as i64 + dx, y as i64 + dy);
            if xx < 0 || yy < 0 || xx >= w as i64 || yy >= h as i64 { continue; }
            if px((yy as usize * w + xx as usize) * 4) != c { return true; }
        } }
        false
    };
    // la máscara puede venir hecha de la GPU (mismo resultado bit a bit); si no, se mira píxel a píxel
    let mk = crate::comparar::vecinos(base, original, w, h);
    let malo = |x: usize, y: usize| -> bool {
        // La vecindad no incluye el exterior del lienzo. En la primera y
        // última fila/columna otro rasterizador puede redondear el recorte
        // de una curva de forma distinta aunque todos los vecinos coincidan.
          if x == 0 || y == 0 || x + 1 == w || y + 1 == h ||
              match &mk { Some(m) => m[y * w + x] != 0, None => malo(x, y) } {
              return true;
          }
          // Una curva subpíxel puede variar un nivel en otro visor aunque el
          // pintor local redondee todo el entorno al color del fondo. Proteger
          // también el borde de los detalles que solo quedan en el original.
          let c = ori((y * w + x) * 4);
          for fila in (y - 1)..=(y + 1) {
              let i = (fila * w + x) * 4;
              if ori(i - 4) != c || ori(i) != c || ori(i + 4) != c { return true; }
          }
          false
    };
    let filas: Vec<Vec<(u32, u32, u32, u32)>> = (0..h).into_par_iter().map(|y| {
        let mut v = Vec::new(); let mut x = 0usize;
        while x < w {
            if !malo(x, y) { x += 1; continue; }
            let c = ori((y * w + x) * 4); let xs = x;
            loop { x += 1; if x >= w || ori((y * w + x) * 4) != c || !malo(x, y) { break; } }
            v.push((c, xs as u32, y as u32, (x - xs) as u32));
        }
        v
    }).collect();
    let mut por_color: Vec<(u32, Vec<u32>)> = Vec::new(); let mut donde: HashMap<u32, usize> = HashMap::new();
    for f in &filas { for &(c, x, y, l) in f { let k = *donde.entry(c).or_insert_with(|| { por_color.push((c, Vec::new())); por_color.len() - 1 }); por_color[k].1.extend_from_slice(&[x, y, l]); } }
    let mut out = Vec::new();
    for (c, todos) in por_color { let rgb = [(c >> 16) as u8, (c >> 8) as u8, c as u8]; for t in todos.chunks(3 * 2000) { out.push((rgb, t.to_vec())); } }
    out
}

/// Pinta los tramos exactos sobre un pintado RGBA (rectángulos de 1 px alineados a la rejilla: el color queda tal cual).
pub fn aplicar_exacta(px: &mut [u8], w: usize, exacta: &[([u8; 3], Vec<u32>)]) {
    for (c, runs) in exacta { for r in runs.chunks(3) { for x in r[0]..r[0] + r[2] { let i = (r[1] as usize * w + x as usize) * 4; px[i] = c[0]; px[i + 1] = c[1]; px[i + 2] = c[2]; px[i + 3] = 255; } } }
}

/// Añade la capa «Corrección exacta» al final de un SVG (antes de su `</svg>`), con el mismo formato que la de «Precisión máxima».
pub fn svg_con_exacta(svg: &str, exacta: &[([u8; 3], Vec<u32>)]) -> String {
    let Some(fin) = svg.rfind("</svg>") else { return svg.to_string() };
    let mut s = String::with_capacity(svg.len() + exacta.iter().map(|e| e.1.len() * 6).sum::<usize>());
    s.push_str(&svg[..fin]);
    for (k, (c, runs)) in exacta.iter().enumerate() {
        s.push_str(&format!("<path id=\"px{}\" fill-rule=\"evenodd\" fill=\"{}\" d=\"", k + 1, hexs(*c)));
        for r in runs.chunks(3) { s.push_str(&format!("M{} {}h{}v1h-{}z", r[0], r[1], r[2], r[2])); }
        s.push_str("\"/>\n");
    }
    s.push_str(&svg[fin..]); s
}

#[cfg(test)]
mod pruebas_control {
    use super::*;
    #[test]
    fn correccion_cubre_borde_detalle_y_conserva_zona_uniforme() {
        let base = [207, 207, 207, 255].repeat(9 * 9);
        let mut original = base.clone();
        original[4 * (4 * 9 + 4)] = 206;
        let correccion = exacta_robusta(&base, &original, 9, 9);
        let mut salida = vec![0; base.len()];
        aplicar_exacta(&mut salida, 9, &correccion);
        for y in 0..9 {
            for x in 0..9 {
                let i = 4 * (y * 9 + x);
                let cubierto = x == 0 || x == 8 || y == 0 || y == 8 ||
                    ((3..=5).contains(&x) && (3..=5).contains(&y));
                assert_eq!(salida[i], if cubierto { original[i] } else { 0 });
            }
        }
    }
    #[test]
    fn sin_tope_no_para_y_el_tope_se_pone_y_se_quita_en_marcha() {
        let c = Control::default();
        assert!(!c.parar());
        c.poner_tope(Some(0.0)); // tope ya pasado: para
        std::thread::sleep(std::time::Duration::from_millis(5));
        assert!(c.parar());
        c.poner_tope(None); assert!(!c.parar());
        c.poner_tope(Some(3600.0)); assert!(!c.parar());
        c.cancelar.store(true, Relaxed); assert!(c.parar());
    }
    #[test]
    fn el_progreso_cuenta_la_ronda_y_lo_que_falta() {
        let c = Control::default();
        c.empezar_ronda(1, 1000);
        c.tandas.store(200, Relaxed); c.hechas.store(50, Relaxed); c.arreglados.store(120, Relaxed);
        let p = c.progreso();
        assert_eq!((p.ronda, p.malos0, p.malos, p.malos_ahora()), (1, 1000, 1000, 880));
        assert!((p.parte() - 0.25).abs() < 1e-9);
        // a 50 tandas en 2 s, las 150 que faltan son 6 s
        let p = Progreso { ms_ronda: 2000, ..p };
        assert_eq!(p.falta_ronda_ms(), Some(6000));
        // sin ritmo todavía, no se inventa
        assert_eq!(Progreso { hechas: 3, ..p }.falta_ronda_ms(), None);
        // la ronda 2 empieza con lo que quedó y no toca lo del principio
        c.empezar_ronda(2, 700);
        let q = c.progreso();
        assert_eq!((q.ronda, q.malos0, q.malos, q.arreglados, q.hechas, q.tandas), (2, 1000, 700, 0, 0, 0));
    }
}

#[cfg(test)]
mod pruebas_plan {
    use super::planificar;

    #[test]
    fn una_cadena_larga_no_acapara_el_final() {
        let mut zonas = vec![[0,0,0,0]; 20];
        zonas.extend((1..=180).map(|x| [x,0,x,0]));
        let olas = planificar(&zonas, 181, 1);
        assert_eq!(olas.len(), 20);
        for (i, ola) in olas.iter().enumerate() {
            assert_eq!(ola.len(), 10);
            assert!(ola.contains(&i));
        }
    }

    #[test]
    fn cada_tanda_una_vez_y_mismo_orden_en_toda_celda_compartida() {
        assert!(planificar(&[], 1, 1).is_empty());
        let mut semilla = 419u32;
        let mut azar = |n: usize| { semilla = semilla.wrapping_mul(1664525).wrapping_add(1013904223); (semilla >> 12) as usize % n };
        for n in [1, 2, 19, 200, 2000] {
            let zonas: Vec<_> = (0..n).map(|_| {
                let (x,y) = (azar(20), azar(20));
                [x, y, x + azar(6), y + azar(6)]
            }).collect();
            let plan = planificar(&zonas, 25, 25);
            let mut vistos = vec![false; n];
            let mut ultima = [None; 625];
            for (nivel, olas) in plan.iter().enumerate() {
                for &i in olas {
                    assert!(!std::mem::replace(&mut vistos[i], true));
                    let [a,b,c,d] = zonas[i];
                    for y in b..=d { for x in a..=c {
                        let k = 25*y+x;
                        if let Some((j, o)) = ultima[k] { assert!(j < i && o < nivel); }
                        ultima[k] = Some((i,nivel));
                    }}
                }
            }
            assert!(vistos.into_iter().all(|v| v));
        }
    }
}
