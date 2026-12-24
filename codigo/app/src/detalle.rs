//! Contornos de forma libre. Las imágenes de análisis se descartan al
//! completar el mapa. Cada muestra conserva el RGBA del original.
use crate::{grafo_capas, regiones};
type Color = [u8; 4];
fn guia(rgba: &[u8], w: usize, h: usize, paso: usize) -> Vec<Color> {
    if paso == 1 {
        return rgba
            .chunks_exact(4)
            .map(|p| {
                let a = u32::from(p[3]);
                let v = |k: usize| ((u32::from(p[k]) * a + 127) / 255) as u8;
                [v(0), v(1), v(2), p[3]]
            })
            .collect();
    }
    let mut salida = Vec::with_capacity(w.div_ceil(paso) * h.div_ceil(paso));
    for y in (0..h).step_by(paso) {
        for x in (0..w).step_by(paso) {
            let mut s = [0u32; 4];
            let mut n = 0;
            for v in y..(y + paso).min(h) {
                for u in x..(x + paso).min(w) {
                    let i = 4 * (v * w + u);
                    let a = u32::from(rgba[i + 3]);
                    for j in 0..3 {
                        s[j] += u32::from(rgba[i + j]) * a;
                    }
                    s[3] += a * 255;
                    n += 255;
                }
            }
            salida.push(s.map(|q| ((q + n / 2) / n) as u8));
        }
    }
    salida
}
fn suavizar(p: &[Color], w: usize, h: usize, r: usize) -> Vec<Color> {
    let f = |a: &[Color], d: usize, m: usize| -> Vec<Color> {
        (0..a.len())
            .map(|i| {
                let t = i / d % m;
                let j = i - d * r.min(t);
                let k = i + d * r.min(m - 1 - t);
                std::array::from_fn(|c| {
                    ((u16::from(a[j][c]) + 2 * u16::from(a[i][c]) + u16::from(a[k][c]) + 2) / 4)
                        as u8
                })
            })
            .collect()
    };
    f(&f(p, 1, w), w, h)
}
#[inline]
fn salto(a: Color, b: Color) -> u32 {
    let q = |k: usize| u32::from(a[k].abs_diff(b[k]));
    let (r, g, b) = (q(0), q(1), q(2));
    q(3).max((r + g + b + r.max(g).max(b) + 2) / 4)
}
// Estimar sobre cada pareja de vecinos el contraste puntual y el
// sostenido. Las comparaciones se centran siempre en la misma arista.

fn barreras(p: &[Color], w: usize, h: usize, normalizar: bool) -> Vec<[u8; 2]> {
    let mut v = vec![[0u16; 2]; p.len()];
    let mut esc = p.to_vec();
    let filtros = if normalizar {
        [(0, 7), (1, 7), (2, 5), (4, 4), (8, 2)]
    } else {
        [(0, 4), (1, 4), (2, 3), (4, 2), (8, 1)]
    };
    for (r, z) in filtros {
        if r > 0 {
            esc = suavizar(&esc, w, h, (r / 2).max(1));
        }
        for (eje, (l, t, dx, dy)) in [(w, h, 1, w), (h, w, w, 1)].into_iter().enumerate() {
            for y in 0..t {
                for x in 0..l - 1 {
                    let i = y * dy + x * dx;
                    let a = i - x.min(r) * dx;
                    let b = i + (1 + (l - x - 2).min(r)) * dx;
                    let s = salto(esc[a], esc[b]);
                    let izq = i - x.min(3 * r + 1) * dx;
                    let der = i + (1 + (l - x - 2).min(3 * r + 1)) * dx;
                    let ruido = salto(esc[a], esc[izq]) + salto(esc[b], esc[der]);
                    let nivel = if normalizar {
                        (s * 200) / (32 + s + ruido)
                    } else {
                        s
                    };
                    v[i][eje] += z * nivel as u16;
                }
            }
        }
    }
    v.into_iter()
        .map(|q| {
            q.map(|a| {
                if normalizar {
                    ((a * 2) / 25).min(255) as u8
                } else {
                    ((a + 7) / 14) as u8
                }
            })
        })
        .collect()
}

fn segmentos(
    p: &[Color],
    w: usize,
    h: usize,
    k: usize,
    b: &[[u8; 2]],
) -> Result<(Vec<u32>, usize), String> {
    let suav = suavizar(p, w, h, 1);
    let reg = regiones::etiquetas_bordes(suav.as_flattened(), w, h, b)?;
    let n = reg
        .iter()
        .enumerate()
        .filter(|(i, r)| **r as usize == *i)
        .count();
    let m = grafo_capas::agrupar_detalle(suav.as_flattened(), w, h, &reg, k, b)?;
    Ok((m, n))
}

// Histograma tridimensional suavizado. Contrastar la frecuencia relativa
// en el marco con la de toda la escena reduce la influencia de la textura.
fn cromatico(p: &[Color], w: usize, h: usize) -> Vec<f32> {
    const B: usize = 32;
    let n = p.len();
    let cubo =
        |c: Color| ((c[0] as usize >> 3) * B + (c[1] as usize >> 3)) * B + (c[2] as usize >> 3);
    // Un solo cubo puede superar 2^24 muestras. Mantener en f64 los
    // recuentos y las seis pasadas de suavizado antes de normalizar.
    let mut hist = vec![[0f64; 2]; B * B * B];
    let r = (w.min(h) / 24).max(1);
    let mut exterior = 0;
    for (i, &c) in p.iter().enumerate() {
        let (x, y) = (i % w, i / w);
        let borde = x.min(w - 1 - x).min(y.min(h - 1 - y)) < r;
        let v = &mut hist[cubo(c)];
        v[0] += 1.;
        if borde {
            v[1] += 1.;
            exterior += 1;
        }
    }
    for d in [1, B, B * B] {
        for _ in 0..2 {
            let mut s = hist.clone();
            for (i, q) in s.iter_mut().enumerate() {
                let x = i / d % B;
                let a = if x > 0 { i - d } else { i };
                let b = if x < B - 1 { i + d } else { i };
                for k in 0..2 {
                    q[k] = (2. * hist[i][k] + hist[a][k] + hist[b][k]) * 0.25;
                }
            }
            hist = s;
        }
    }
    let f = n as f64 / exterior as f64;
    let tabla: Vec<f32> = hist
        .iter()
        .map(|&[a, b]| ((a + 0.5) / (a + f * b + 1.)) as f32)
        .collect();
    p.iter().map(|&c| tabla[cubo(c)]).collect()
}

// Sumar primero las columnas y después la ventana horizontal. Solo se
// redondea una vez, con el área efectiva del rectángulo recortado.
fn media(p: &[Color], w: usize, h: usize, radio: usize) -> Vec<Color> {
    let mut salida = vec![[0; 4]; p.len()];
    let mut columnas = vec![[0u64; 4]; w];
    let (mut arriba, mut abajo) = (0, 0);
    for y in 0..h {
        while arriba < y.saturating_sub(radio) {
            for (col, c) in columnas.iter_mut().zip(&p[arriba * w..][..w]) {
                for k in 0..4 {
                    col[k] -= u64::from(c[k]);
                }
            }
            arriba += 1;
        }
        while abajo < h.min(y + radio + 1) {
            for (col, c) in columnas.iter_mut().zip(&p[abajo * w..][..w]) {
                for k in 0..4 {
                    col[k] += u64::from(c[k]);
                }
            }
            abajo += 1;
        }
        let mut suma = [0u64; 4];
        let (mut izq, mut der) = (0, 0);
        for x in 0..w {
            while izq < x.saturating_sub(radio) {
                for k in 0..4 {
                    suma[k] -= columnas[izq][k];
                }
                izq += 1;
            }
            while der < w.min(x + radio + 1) {
                for k in 0..4 {
                    suma[k] += columnas[der][k];
                }
                der += 1;
            }
            let area = ((abajo - arriba) * (der - izq)) as u64;
            salida[y * w + x] = suma.map(|v| ((v + area / 2) / area) as u8);
        }
    }
    salida
}
fn figura(p: &[Color], w: usize, h: usize, b: &[[u8; 2]]) -> Vec<u32> {
    let a = cromatico(p, w, h);

    let suave = suavizar(p, w, h, 1);
    let campo = media(&suave, w, h, (w.min(h) / 45).clamp(8, 65));
    let mut val = Vec::with_capacity(p.len());
    for i in 0..p.len() {
        let x = (i % w) as f32 / w as f32 - 0.5;
        let y = (i / w) as f32 / h as f32 - 0.5;
        let dif = salto(suave[i], campo[i]) as f32;
        let d = dif / (dif + 32.);
        val.push(0.5 * (a[i] + d) + 0.08 * (0.5 - 2. * (x * x + y * y)));
    }
    drop(a);
    drop(campo);
    drop(suave);
    // Umbral iterativo entre medias de primer plano y fondo.
    let mut umbral = 0.5;
    let mut med = [0.; 2];
    for _ in 0..12 {
        let mut s = [0f64; 2];
        let mut n = [0; 2];
        for &v in &val {
            let k = usize::from(v > umbral);
            s[k] += v as f64;
            n[k] += 1;
        }
        if n[0] == 0 || n[1] == 0 {
            break;
        }
        med = [(s[0] / n[0] as f64) as f32, (s[1] / n[1] as f64) as f32];
        umbral = (med[0] + med[1]) * 0.5;
    }
    let rango = (med[1] - med[0]).max(0.05);
    umbral += 0.3 * rango;
    for v in &mut val {
        *v = (*v - umbral) / rango;
    }
    let q = 1.1;
    let mut m: Vec<u32> = val.iter().map(|&s| u32::from(s > 0.)).collect();
    for paso in 0..6 {
        let mut cambio = false;
        for j in 0..m.len() {
            let i = if paso % 2 == 0 { j } else { m.len() - 1 - j };
            let mut s = val[i];
            let voto =
                |t: usize, v: u8| (2. * m[t] as f32 - 1.) * q / (1. + (v as f32 / 25.).powi(2));
            if i % w > 0 {
                s += voto(i - 1, b[i - 1][0]);
            }
            if i % w < w - 1 {
                s += voto(i + 1, b[i][0]);
            }
            if i >= w {
                s += voto(i - w, b[i - w][1]);
            }
            if i < m.len() - w {
                s += voto(i + w, b[i][1]);
            }
            let r = u32::from(s > 0.);
            if r != m[i] {
                m[i] = r;
                cambio = true;
            }
        }
        if !cambio {
            break;
        }
    }
    drop(val);
    perfilar(p, w, h, b, &mut m, 4);
    islas(p, w, h, &mut m);
    m
}

pub(super) fn marco_exacto(rgba: &[u8], w: usize, h: usize) -> bool {
    w > 2
        && h > 2
        && rgba[3] == 255
        && (0..w)
            .chain((h - 1) * w..h * w)
            .chain((1..h - 1).flat_map(|y| [y * w, y * w + w - 1]))
            .all(|i| rgba[4 * i..4 * i + 4] == rgba[..4])
}

pub(crate) fn separar(
    rgba: &[u8],
    w: usize,
    h: usize,
    k: usize,
) -> Result<(Vec<u32>, usize, usize), String> {
    let n = w.checked_mul(h).ok_or("Dimensiones inválidas.")?;
    if n == 0 || n > 24_000_000 || rgba.len() != 4 * n || !(2..=64).contains(&k) {
        return Err("Imagen o número de capas inválido.".into());
    }
    let mut paso = 1;
    while w.div_ceil(paso) * h.div_ceil(paso) > 4_000_000 && k > 2 {
        paso += 1;
    }
    let (an, al) = (w.div_ceil(paso), h.div_ceil(paso));
    let p = guia(rgba, w, h, paso);
    if paso == 1 && p.iter().all(|&v| v == p[0]) {
        return Ok((vec![0; n], 1, 1));
    }
    if k == 2 {
        // Solo cuando el marco tiene un color exacto se conserva su
        // pertenencia literal, incluidos los huecos dentro de la figura.
        if marco_exacto(rgba, w, h) {
            return Ok((p.iter().map(|v| u32::from(*v != p[0])).collect(), 2, 1));
        }
        let b = barreras(&p, w, h, false);
        let m = figura(&p, w, h, &b);
        let regiones = if m.iter().any(|&k| k != m[0]) { 2 } else { 1 };
        return Ok((m, regiones, 1));
    }
    let b = barreras(&p, an, al, true);
    let (m, total) = combinar(&p, an, al, k, &b)?;
    let mut mapa = if paso == 1 {
        m
    } else {
        (0..n)
            .map(|i| m[(i / w / paso) * an + (i % w) / paso])
            .collect()
    };
    if paso == 1 {
        perfilar(&p, w, h, &b, &mut mapa, 4);
    } else {
        // Solo el grafo se reduce. Los contornos compiten de nuevo en la
        // rejilla nativa para evitar que hereden el tamaño de los bloques.
        drop(b);
        drop(p);
        let nativa = guia(rgba, w, h, 1);
        let barrera = barreras(&nativa, w, h, true);
        perfilar(&nativa, w, h, &barrera, &mut mapa, paso * 2 + 2);
    }
    crate::ajuste_bordes::refinar(rgba, w, h, &mut mapa);
    Ok((mapa, total, paso))
}

// Medias locales a ambos lados de una costura móvil. Cuando el contraste
// deja ambigua la posición, se favorece el lado al que ya pertenece.
fn perfilar(p: &[Color], w: usize, h: usize, b: &[[u8; 2]], m: &mut [u32], n: usize) {
    if w < 3 || h < 3 {
        return;
    }
    for paso in 0..n {
        let mut cambios = 0;
        let radio = if paso < 2 { 5 } else { 3 };
        for j in w + 1..p.len() - w - 1 {
            let i = if paso % 2 == 0 { j } else { p.len() - 1 - j };
            let (x, y) = (i % w, i / w);
            if x == 0 || x == w - 1 {
                continue;
            }
            let a = m[i];
            let mut q = a;
            let vecinos = [i - 1, i + 1, i - w, i + w];
            for l in vecinos {
                if m[l] != a {
                    q = m[l];
                    break;
                }
            }
            if q == a {
                continue;
            }
            let mut area = [0; 2];
            let mut sum = [[0i32; 4]; 2];
            for v in y.saturating_sub(radio)..=(y + radio).min(h - 1) {
                for u in x.saturating_sub(radio)..=(x + radio).min(w - 1) {
                    let id = v * w + u;
                    if id == i || (m[id] != a && m[id] != q) {
                        continue;
                    }
                    let t = usize::from(m[id] == q);
                    area[t] += 1;
                    for c in 0..4 {
                        sum[t][c] += p[id][c] as i32;
                    }
                }
            }
            if area[0] == 0 || area[1] == 0 {
                continue;
            }
            let dist = |k: usize| {
                let mut v = 0;
                for c in 0..4 {
                    let d = (sum[k][c] + area[k] / 2) / area[k] - p[i][c] as i32;
                    v += d * d;
                }
                v
            };
            let mut gana = dist(0).min(24000) - dist(1).min(24000);
            for (v, d) in vecinos
                .into_iter()
                .zip([b[i - 1][0], b[i][0], b[i - w][1], b[i][1]])
            {
                let fuerza = 100 + 26000 / (20 + d as i32);
                if m[v] == q {
                    gana += fuerza;
                }
                if m[v] == a {
                    gana -= fuerza;
                }
            }
            if gana > 256 {
                m[i] = q;
                cambios += 1;
            }
        }
        if cambios == 0 {
            break;
        }
    }
}

// Las islas pequeñas con poco soporte tienden a corresponder a textura.
// Si el cambio a través del borde domina a los cambios dentro y fuera,
// conservarlas aunque sean estrechas y estén completamente rodeadas.
fn islas(p: &[Color], w: usize, h: usize, m: &mut [u32]) {
    let n = m.len();
    let maximo = (n / 1200).clamp(40, 8192);
    let mut lista = Vec::<u32>::new();
    let mut visto = vec![false; n];
    for id in [1, 0] {
        visto.fill(false);
        for i in 0..n {
            if visto[i] || m[i] != id {
                continue;
            }
            lista.clear();
            lista.push(i as u32);
            visto[i] = true;
            let mut j = 0;
            let mut marco = false;
            let (mut soporte, mut num) = (0u64, 0u64);
            while j < lista.len() {
                let t = lista[j] as usize;
                j += 1;
                let (x, y) = (t % w, t / w);
                if x == 0 || y == 0 || x + 1 == w || y + 1 == h {
                    marco = true
                }
                for v in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                    for u in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                        let k = v * w + u;
                        if m[k] == id {
                            if !visto[k] {
                                visto[k] = true;
                                lista.push(k as u32);
                            }
                        } else if lista.len() < maximo && (x == u || y == v) {
                            let s = salto(p[k], p[t]);
                            let a = if x > 0 && x + 1 < w && y > 0 && y + 1 < h {
                                2 * t - k
                            } else {
                                t
                            };
                            let b = if u > 0 && u + 1 < w && v > 0 && v + 1 < h {
                                2 * k - t
                            } else {
                                k
                            };
                            let ruido = salto(p[t], p[a]) + salto(p[k], p[b]);
                            soporte += u64::from(256 * s / (16 + s + ruido));
                            num += 1;
                        }
                    }
                }
            }
            if lista.len() >= maximo || num == 0 || marco {
                continue;
            }
            let s = soporte / num;
            let umbral = if s >= 110 {
                maximo / 64
            } else if s >= 84 {
                maximo / 16
            } else if s >= 60 {
                maximo / 4
            } else {
                maximo
            };
            if lista.len() < umbral.max(6) {
                for &i in &lista {
                    m[i as usize] = 1 - id;
                }
            }
        }
    }
}

fn combinar(
    p: &[Color],
    w: usize,
    h: usize,
    k: usize,
    b: &[[u8; 2]],
) -> Result<(Vec<u32>, usize), String> {
    // Acuerdo de cuatro niveles de suavizado sobre la misma cuadrícula.
    let mut acumulado = vec![[0u16; 2]; p.len()];
    for t in [0, 1, 2, 3] {
        let d: Vec<_> = if t == 0 {
            p.to_vec()
        } else {
            suavizar(p, w, h, t)
        };
        let eb = if t == 0 {
            b.to_vec()
        } else {
            barreras(&d, w, h, true)
        };
        let (m, _) = segmentos(&d, w, h, k, &eb)?;
        for i in 0..m.len() {
            if i % w != w - 1 && m[i] != m[i + 1] {
                acumulado[i][0] += 1;
            }
            if i + w < m.len() && m[i] != m[i + w] {
                acumulado[i][1] += 1;
            }
        }
    }
    let fuerza = 25u8;
    let v: Vec<_> = acumulado
        .iter()
        .zip(b)
        .map(|(a, b)| std::array::from_fn(|i| b[i].saturating_add((a[i] as u8) * fuerza)))
        .collect();
    segmentos(p, w, h, k, &v)
}
