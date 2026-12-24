//! Segmentación por aristas de contraste. El vector son regiones conexas,
//! nunca una figura por píxel. Los residuos se contabilizan por separado.
use recrear_nucleo::nucleo::{Element, Loop, Node, Result_};
use std::collections::HashMap;
struct Bosque {
    padre: Vec<u32>,
    area: Vec<u32>,
    interna: Vec<u8>,
}

impl Bosque {
    fn raiz(&mut self, mut i: usize) -> usize {
        while self.padre[i] as usize != i {
            let p = self.padre[i] as usize;
            self.padre[i] = self.padre[p];
            i = p;
        }
        i
    }
    fn unir(&mut self, a: usize, b: usize, d: u8, finalizar: bool) {
        let (mut i, mut j) = (self.raiz(a), self.raiz(b));
        if i == j {
            return;
        }
        if self.area[i] < self.area[j] {
            std::mem::swap(&mut i, &mut j);
        }
        if finalizar {
            if self.area[j] >= 6 {
                return;
            }
        } else if [i, j]
            .into_iter()
            .any(|k| u32::from(d.saturating_sub(self.interna[k])) * self.area[k] > 92)
        {
            return;
        }
        self.padre[j] = i as u32;
        self.area[i] += self.area[j];
        self.interna[i] = d;
    }
}

// Cada bit es un lado del píxel, recorrido con el interior a la derecha.
// En vértices compartidos la prioridad del giro mantiene los huecos.
pub(super) fn seguir<T: Copy + Eq>(
    mask: &mut [u8],
    etiquetas: &[T],
    w: usize,
    h: usize,
    i: usize,
    dir: usize,
) -> Result<Loop, String> {
    let etiqueta = etiquetas[i];
    let x = (i % w) as i32;
    let y = (i / w) as i32;
    let dx = [1, 0, -1, 0];
    let dy = [0, 1, 0, -1];
    let ux = [0, 1, 1, 0];
    let uy = [0, 0, 1, 1];
    let mut x = x + ux[dir];
    let mut y = y + uy[dir];
    let origen = (x, y);
    let mut d = dir;
    let mut k = i;
    let mut puntos = vec![[x as f64, y as f64]];
    loop {
        mask[k] &= !(1 << d);
        x += dx[d];
        y += dy[d];
        if (x, y) == origen {
            break;
        }
        let previo = d;
        let mut salida = None;
        for v in [(d + 1) % 4, d, (d + 3) % 4] {
            let a = (x - ux[v]) as usize;
            let b = (y - uy[v]) as usize;
            if a < w && b < h {
                let j = b * w + a;
                if etiquetas[j] == etiqueta && mask[j] & (1 << v) != 0 {
                    salida = Some((j, v));
                    break;
                }
            }
        }
        (k, d) = salida.ok_or("No se pudo cerrar un contorno de color.")?;
        if previo != d {
            puntos.push([x as f64, y as f64]);
        }
    }
    Ok(puntos)
}

fn segmentar(im: &[u8], w: usize, h: usize, alfa: bool) -> Result<Bosque, String> {
    segmentar_con_pesos(im,w,h,alfa,None)
}

pub(super) fn etiquetas_bordes(im: &[u8], w: usize, h: usize, pesos: &[[u8;2]]) -> Result<Vec<u32>,String> {
    Ok(segmentar_con_pesos(im,w,h,true,Some(pesos))?.padre)
}

fn segmentar_con_pesos(im: &[u8], w: usize, h: usize, alfa: bool, pesos: Option<&[[u8;2]]>) -> Result<Bosque, String> {
    let n = w.checked_mul(h).ok_or("Tamaño inválido")?;
    if n == 0 || n > 4_000_000 || im.len() != n * 4 || pesos.is_some_and(|p|p.len()!=n) {
        return Err(
            "Para la segmentación por regiones abre un recorte de hasta 4 millones de píxeles."
                .into(),
        );
    }
    let mut g = Bosque {
        padre: (0..n as u32).collect(),
        area: vec![1; n],
        interna: vec![0; n],
    };
    let mut aristas: Vec<Vec<u32>> = (0..256).map(|_| Vec::new()).collect();
    let color = |i: usize| [im[4 * i], im[4 * i + 1], im[4 * i + 2]];
    for i in 0..n {
        let c = color(i);
        for (k, j) in [(0, i + 1), (1, i + w)] {
            if j >= n || (k == 0 && j % w == 0) {
                continue;
            }
            let d = if let Some(p) = pesos {
                p[i][k]
            } else {
                let b = color(j);
                let d = (0..3).map(|s| c[s].abs_diff(b[s])).max().unwrap();
                if alfa { d.max(im[4*i+3].abs_diff(im[4*j+3])) } else { d }
            };
            aristas[d as usize].push((i * 2 + k) as u32);
        }
    }
    for finaliza in [false, true] {
        for (d, a) in aristas.iter().enumerate() {
            for &arista in a {
                let i = (arista / 2) as usize;
                g.unir(
                    i,
                    i + if arista % 2 == 0 { 1 } else { w },
                    d as u8,
                    finaliza,
                );
            }
        }
    }
    drop(aristas);
    for i in 0..n {
        g.padre[i] = g.raiz(i) as u32;
    }
    Ok(g)
}

pub(super) fn etiquetas(im: &[u8], w: usize, h: usize) -> Result<Vec<u32>, String> {
    Ok(segmentar(im,w,h,false)?.padre)
}

pub(super) fn etiquetas_rgba(im: &[u8], w: usize, h: usize) -> Result<Vec<u32>, String> {
    Ok(segmentar(im,w,h,true)?.padre)
}

pub fn analizar(im: &[u8], w: usize, h: usize) -> Result<Result_, String> {
    let g=segmentar(im,w,h,false)?;
    let n=w*h;
    let color = |i: usize| [im[4 * i], im[4 * i + 1], im[4 * i + 2]];
    let mayor = (0..n)
        .filter(|&i| g.padre[i] as usize == i)
        .max_by_key(|&i| g.area[i])
        .unwrap();
    let etiquetas = g.padre;
    let mut ids = HashMap::new();
    let mut regiones: Vec<(Vec<Loop>, [u64; 3], u64)> = Vec::new();
    let mut mask = vec![0u8; n];
    for (i, &k) in etiquetas.iter().enumerate() {
        let indice = *ids.entry(k).or_insert_with(|| {
            regiones.push((Vec::new(), [0; 3], 0));
            regiones.len() - 1
        });
        let (_, suma, total) = &mut regiones[indice];
        for (s, b) in suma.iter_mut().zip(color(i)) {
            *s += u64::from(b);
        }
        *total += 1;
        if k as usize == mayor {
            continue;
        }
        if i < w || etiquetas[i - w] != k {
            mask[i] |= 1;
        }
        if i % w == w - 1 || etiquetas[i + 1] != k {
            mask[i] |= 2;
        }
        if i + w >= n || etiquetas[i + w] != k {
            mask[i] |= 4;
        }
        if i % w == 0 || etiquetas[i - 1] != k {
            mask[i] |= 8;
        }
    }
    for i in 0..n {
        while mask[i] != 0 {
            let d = mask[i].trailing_zeros() as usize;
            let curva = seguir(&mut mask, &etiquetas, w, h, i, d)?;
            regiones[ids[&etiquetas[i]]].0.push(curva);
        }
    }
    let bg = ids[&(mayor as u32)];
    let mut inks = vec![];
    let mut elements = vec![];
    for (ink, (loops, s, n)) in regiones.into_iter().enumerate() {
        let c = s.map(|x| ((x + n / 2) / n) as u8);
        let fill = format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]);
        inks.push(fill.clone());
        if ink == bg {
            continue;
        }
        let paths = loops
            .iter()
            .map(|l| {
                l.iter()
                    .map(|&[x, y]| Node {
                        x,
                        y,
                        ix: x,
                        iy: y,
                        ox: x,
                        oy: y,
                    })
                    .collect()
            })
            .collect();
        elements.push(Element {
            ink,
            paths,
            loops,
            tile: 0,
            fill,
        });
    }
    let order = std::iter::once(bg)
        .chain((0..inks.len()).filter(|k| *k != bg))
        .collect();
    Ok(Result_ {
        w,
        h,
        background: inks[bg].clone(),
        tintas: inks.len(),
        inks,
        elements,
        order,
        sigma: 0.,
        tau: 0.,
        added: 0,
        descartadas: vec![],
        tol: 0.,
    })
}
