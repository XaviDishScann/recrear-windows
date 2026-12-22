//! Cada intento altera un único nodo, sus dos asas y, al cerrar, el punto inicial.
//! Conservamos los demás puntos ya convertidos a f32 exactamente como en camino().
use super::Node;
use skia_safe::{Path, PathFillType, PathVerb, Point};

#[derive(Default)]
pub(super) struct Curva {
    puntos: Vec<Point>,
    verbos: Vec<PathVerb>,
    inicio: usize,
    final_sp: usize,
}

impl Curva {
    pub(super) fn preparar(&mut self, paths: &[Vec<Node>], visibles: &[usize], s: usize, i: usize) {
        self.puntos.clear();
        self.verbos.clear();
        for &j in visibles {
            let sp = &paths[j];
            let n = sp.len();
            if j == s {
                self.inicio = self.puntos.len() + 3 * i;
                self.final_sp = self.puntos.len() + 3 * n;
            }
            self.verbos.push(PathVerb::Move);
            for (k, q) in sp.iter().enumerate() {
                self.puntos.push(Point::new(q.x as f32, q.y as f32));
                self.puntos.push(Point::new(q.ox as f32, q.oy as f32));
                let sig = &sp[(k + 1) % n];
                self.puntos.push(Point::new(sig.ix as f32, sig.iy as f32));
                self.verbos.push(PathVerb::Cubic);
            }
            self.verbos.push(PathVerb::Close);
            self.puntos.push(Point::new(sp[0].x as f32, sp[0].y as f32));
        }
    }

    pub(super) fn probar(&mut self, q: &Node, primero: bool) -> Path {
        let k = self.inicio;
        let cierre = if primero { self.final_sp } else { k };
        self.puntos[k] = Point::new(q.x as f32, q.y as f32);
        self.puntos[k + 1] = Point::new(q.ox as f32, q.oy as f32);
        self.puntos[cierre - 1] = Point::new(q.ix as f32, q.iy as f32);
        if primero {
            self.puntos[cierre] = self.puntos[k];
        }
        Path::raw(
            &self.puntos,
            &self.verbos,
            &[],
            PathFillType::EvenOdd,
            false,
        )
    }
}

/// Una ventana tiene como máximo 160 000 píxeles. Dos acumuladores de 32 bits
/// bastan para los recuentos, los cuadrados requieren un total de 64 bits.
#[inline]
pub(super) fn error(buf: &[u8], referencia: &[u8], umbral: i32, detalle: bool) -> (usize, usize, i64) {
    let (mut nv, mut nf, mut s2) = (0u32, 0u32, 0i64);
    let umbral = umbral.max(6);
    // En la pasada final también contamos las diferencias de un solo nivel.
    let fino = if detalle { 0 } else { 6 };
    for (p, q) in buf.chunks_exact(4).zip(referencia.chunks_exact(4)) {
        let a = p[0] as i32 - q[0] as i32;
        let b = p[1] as i32 - q[1] as i32;
        let c = p[2] as i32 - q[2] as i32;
        let d = a.abs().max(b.abs()).max(c.abs());
        s2 += (a * a + b * b + c * c) as i64;
        nf += (d > fino) as u32;
        nv += (d > umbral) as u32;
    }
    (nv as usize, nf as usize, s2)
}
