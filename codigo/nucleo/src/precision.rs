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
    pub ms_afinado: u128, pub ms_exacta: u128, pub ms: u128 }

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

/// Una tanda (pmPieza): hasta 16 nodos de una pieza. Devuelve los nodos movidos (subtrazado, índice, nodo nuevo).
fn afinar_tanda(sc: &Escena, idx: &Indice, t: &Tanda, original: &[u8], thr: i32) -> (usize, Vec<(usize, usize, Node)>) {
    let pz = &sc.piezas[t.pieza];
    let cajas: Vec<(usize, usize, Caja)> = t.nodos.iter().map(|&(s, i)| (s, i, caja_nodo(&pz.paths[s], i, sc.w, sc.h))).filter(|c| c.2[2] >= 2 && c.2[3] >= 2 && c.2[2] * c.2[3] <= 160000).collect();
    if cajas.is_empty() { return (0, vec![]); }
    let wx = cajas.iter().map(|c| c.2[0]).min().unwrap(); let wy = cajas.iter().map(|c| c.2[1]).min().unwrap();
    let ww = cajas.iter().map(|c| c.2[0] + c.2[2]).max().unwrap() - wx; let wh = cajas.iter().map(|c| c.2[1] + c.2[3]).max().unwrap() - wy;
    if ww * wh > 4_000_000 { return (0, vec![]); }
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
    let base = sb.image_snapshot(); let encima: Image = sa.image_snapshot();
    let mut g = surfaces::raster_n32_premul((wwi, whi)).expect("lienzo");
    let mut paths = pz.paths.clone();
    let pinta_e = |paths: &[Vec<Node>]| camino(paths, false);
    let mut movidos = 0usize; let mut cambios = Vec::new();
    let menor = |u: (usize, usize, i64), v: (usize, usize, i64)| u.0 < v.0 || (u.0 == v.0 && (u.1 < v.1 || (u.1 == v.1 && u.2 < v.2)));
    let info = |w: i32, h: i32| ImageInfo::new((w, h), ColorType::RGBA8888, AlphaType::Unpremul, None);
    let mut buf = Vec::new();
    for ci in 0..cajas.len() {
        let (s, i, c) = cajas[ci];
        let (sx, sy, sw, sh) = ((c[0] - wx) as i32, (c[1] - wy) as i32, c[2] as i32, c[3] as i32);
        let refpx = { let mut v = vec![0u8; (sw * sh * 4) as usize]; for r in 0..sh as usize { let o = ((c[1] as usize + r) * sc.w + c[0] as usize) * 4; v[r * sw as usize * 4..(r + 1) * sw as usize * 4].copy_from_slice(&original[o..o + sw as usize * 4]); } v };
        buf.resize((sw * sh * 4) as usize, 0);
        let mut err = |paths: &[Vec<Node>], g: &mut skia_safe::Surface, buf: &mut Vec<u8>| -> (usize, usize, i64) {
            let cv = g.canvas(); cv.save();
            cv.clip_irect(IRect::from_xywh(sx, sy, sw, sh), ClipOp::Intersect);
            cv.draw_image(&base, (0, 0), None);
            cv.translate((-wx as f32, -wy as f32)); cv.draw_path(&pinta_e(paths), &pintura(pz.fill)); cv.translate((wx as f32, wy as f32));
            cv.draw_image(&encima, (0, 0), None);
            cv.restore();
            assert!(g.read_pixels(&info(sw, sh), buf, (sw * 4) as usize, (sx, sy)));
            let (mut nv, mut nf, mut s2) = (0usize, 0usize, 0i64);
            for (p, q) in buf.chunks(4).zip(refpx.chunks(4)) {
                let (a, b, cc) = (p[0] as i64 - q[0] as i64, p[1] as i64 - q[1] as i64, p[2] as i64 - q[2] as i64);
                let d = a.abs().max(b.abs()).max(cc.abs()); s2 += a * a + b * b + cc * cc; if d > 6 { nf += 1; if d > thr as i64 { nv += 1; } }
            }
            (nv, nf, s2)
        };
        let n = paths[s].len();
        let (q, pr, nx) = (paths[s][i].clone(), paths[s][(i + n - 1) % n].clone(), paths[s][(i + 1) % n].clone());
        let (mut tx, mut ty) = (q.ox - q.ix, q.oy - q.iy);
        if crate::jsm::hypot2(tx, ty) < 1e-6 { tx = nx.x - pr.x; ty = nx.y - pr.y; }
        let tl = { let v = crate::jsm::hypot2(tx, ty); if v == 0.0 { 1.0 } else { v } }; tx /= tl; ty /= tl;
        let ini = err(&paths, &mut g, &mut buf); let mut e0 = ini;
        let mueve = |paths: &mut Vec<Vec<Node>>, dx: f64, dy: f64| { let q = &mut paths[s][i]; q.x += dx; q.y += dy; q.ix += dx; q.iy += dy; q.ox += dx; q.oy += dy; };
        for paso in PASOS {
            for (ux, uy) in [(-ty, tx), (tx, ty)] {
                let mut prueba = |ux: f64, uy: f64, paths: &mut Vec<Vec<Node>>, e0: &mut (usize, usize, i64)| -> bool {
                    let mut mejoro = false;
                    for _ in 0..4 { mueve(paths, ux * paso, uy * paso); let e1 = err(paths, &mut g, &mut buf); if menor(e1, *e0) { *e0 = e1; mejoro = true; } else { mueve(paths, -ux * paso, -uy * paso); break; } }
                    mejoro
                };
                if !prueba(ux, uy, &mut paths, &mut e0) { prueba(-ux, -uy, &mut paths, &mut e0); }
            }
        }
        if e0 != ini { movidos += 1; cambios.push((s, i, paths[s][i].clone())); }
    }
    (movidos, cambios)
}

/// El bucle de afinado y la corrección exacta. `thr`: el umbral de la vista (max(1, tol/100·255)).
pub fn precision_maxima(sc: &mut Escena, original: &[u8], tol: f64) -> Registro {
    let t0 = std::time::Instant::now(); let mut log = Registro::default();
    let thr = (tol / 100.0 * 255.0).max(1.0) as i32;
    let (w, h) = (sc.w, sc.h);
    // las comparaciones a tamaño real (en la CPU, o en la GPU si hay un comparador instalado: mismo resultado)
    let cmp = crate::comparar::sesion(original, w, h);
    for r in 1..=12 {
        // el mapa de lo que no coincide, a tamaño real, y su tabla de sumas
        let px = pintar(sc, false);
        let (m, malos) = cmp.mapa(&px, thr);
        if r == 1 { log.malos0 = malos; } log.malos = malos;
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
        cand.sort_by(|a, b| b.3.partial_cmp(&a.3).unwrap().then((a.0, a.1, a.2).cmp(&(b.0, b.1, b.2))));
        log.rondas = r;
        // tandas de hasta 16 nodos seguidos de una pieza
        let mut por: Vec<Vec<(usize, usize, f64)>> = vec![Vec::new(); sc.piezas.len()]; let mut orden = Vec::new();
        for c in &cand { if por[c.0].is_empty() { orden.push(c.0); } por[c.0].push((c.1, c.2, c.3)); }
        let mut tandas: Vec<Tanda> = Vec::new();
        for k in orden { let mut l = std::mem::take(&mut por[k]); l.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
            for t in l.chunks(16) { tandas.push(Tanda { pieza: k, nodos: t.iter().map(|c| (c.0, c.1)).collect(), pri: t.iter().map(|c| c.2).fold(f64::NEG_INFINITY, f64::max) }); } }
        tandas.sort_by(|a, b| b.pri.partial_cmp(&a.pri).unwrap().then(a.pieza.cmp(&b.pieza)).then(a.nodos[0].cmp(&b.nodos[0])));
        // olas: una tanda va después de cualquier tanda anterior (por prioridad) cuya zona toque la suya; las de una ola
        // no se tocan entre sí y se afinan a la vez. Las olas salen solo de la escena: mismo resultado con cualquier número de hilos
        let celda = 16i64; let (cw, ch) = ((w as i64 + celda - 1) / celda + 1, (h as i64 + celda - 1) / celda + 1);
        let mut ola_celda = vec![0u32; (cw * ch) as usize]; let mut olas: Vec<Vec<usize>> = Vec::new();
        for (ti, t) in tandas.iter().enumerate() {
            let pz = &sc.piezas[t.pieza]; let (mut x0, mut y0, mut x1, mut y1) = (i64::MAX, i64::MAX, i64::MIN, i64::MIN);
            for &(s, i) in &t.nodos { let c = caja_nodo(&pz.paths[s], i, w, h); x0 = x0.min(c[0]); y0 = y0.min(c[1]); x1 = x1.max(c[0] + c[2]); y1 = y1.max(c[1] + c[3]); }
            let hz = HOLGURA as i64; let (a, b, c, d) = (((x0 - hz).max(0)) / celda, ((y0 - hz).max(0)) / celda, ((x1 + hz).min(w as i64)) / celda, ((y1 + hz).min(h as i64)) / celda);
            let mut o = 0u32; for cy in b..=d { for cx in a..=c { o = o.max(ola_celda[(cy * cw + cx) as usize]); } }
            for cy in b..=d { for cx in a..=c { ola_celda[(cy * cw + cx) as usize] = o + 1; } }
            if olas.len() <= o as usize { olas.push(Vec::new()); } olas[o as usize].push(ti);
        }
        log.olas += olas.len();
        let mut movidos = 0usize;
        // un nodo está en una sola tanda por ronda y se mueve como mucho 4 pasos por paso en cada una de dos direcciones
        // perpendiculares: 4·ΣPASOS·√2 ≈ 5,3 px. Con 8 px de margen basta un índice por ronda (antes, uno por ola)
        let idx = Indice::de(sc, 8.0);
        for ola in &olas {
            let res: Vec<(usize, Vec<(usize, usize, Node)>)> = ola.par_iter().map(|&ti| afinar_tanda(sc, &idx, &tandas[ti], original, thr)).collect();
            for (&ti, (mv, cambios)) in ola.iter().zip(res) {
                log.probados += tandas[ti].nodos.len();
                if mv > 0 { movidos += mv; let p = &mut sc.piezas[tandas[ti].pieza]; for (s, i, q) in cambios { p.paths[s][i] = q; } p.bb = caja_pieza(&p.paths); }
            }
        }
        log.movidos += movidos;
        if movidos == 0 { break; }
        let px = pintar(sc, false); let tras = cmp.distintos(&px, thr);
        if (log.malos - tras.min(log.malos)) as f64 <= 0.01 * log.malos as f64 { log.malos = tras; break; }
    }
    log.malos = cmp.distintos(&pintar(sc, false), thr);
    log.ms_afinado = t0.elapsed().as_millis();
    corregir(sc, original, &*cmp, &mut log, t0);
    log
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
    let malo = |x: usize, y: usize| -> bool { match &mk { Some(m) => m[y * w + x] != 0, None => malo(x, y) } };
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
