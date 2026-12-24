//! Objetos separados sobre un soporte casi uniforme de cualquier color.
//! Solo se acepta el atajo si el marco aporta evidencia de un fondo común
//! y la cantidad de componentes significativos cabe en el límite solicitado.
mod geometria;

fn distancia(p: &[u8], base: [u8; 4]) -> u8 {
    if base[3] == 0 {
        return p[3];
    }
    (0..4).map(|c| p[c].abs_diff(base[c])).max().unwrap()
}

fn umbral(im: &[u8], w: usize, h: usize) -> Option<([u8; 4], u8)> {
    let marco = (0..w)
        .chain((h - 1) * w..h * w)
        .chain((1..h - 1).flat_map(|y| [y * w, y * w + w - 1]));
    let n = 2 * (w + h) - 4;
    let mut hist = [[0usize; 256]; 4];
    for i in marco.clone() {
        for c in 0..4 {
            hist[c][im[4 * i + c] as usize] += 1;
        }
    }
    let percentil = |cuentas: &[usize; 256], corte: usize| {
        let mut s = 0;
        cuentas
            .iter()
            .position(|&q| {
                s += q;
                s >= corte
            })
            .unwrap() as u8
    };
    let base = hist.map(|v| percentil(&v, n / 2));
    let mut saltos = [0usize; 256];
    for i in marco {
        saltos[distancia(&im[4 * i..], base) as usize] += 1;
    }
    let ruido = percentil(&saltos, (n * 95).div_ceil(100));
    // Un fondo que cambia mucho a lo largo del marco requiere el grafo.
    if ruido > 8 || (1..255).contains(&base[3]) {
        return None;
    }
    Some((base, if base[3] == 0 { 0 } else { (3 * ruido).max(12) }))
}

fn cerrar_huecos(m: &mut [u8], w: usize, h: usize, pila: &mut Vec<u32>) {
    // Sellar brechas solo dentro de la misma componente. Un corredor
    // estrecho entre objetos distintos debe seguir siendo fondo.
    let mut id = 2u8;
    for i in 0..m.len() {
        if m[i] != 1 {
            continue;
        }
        if id == 255 {
            // Demasiados fragmentos. Omitir el cierre y conservar la máscara.
            for v in m {
                *v = u8::from(*v != 0);
            }
            return;
        }
        pila.clear();
        pila.push(i as u32);
        m[i] = id;
        inundar(m, w, pila, 1, id);
        if pila.len() >= 6 {
            id += 1;
        } else {
            for &j in pila.iter() {
                m[j as usize] = 255;
            }
        }
    }
    let max = 2 * w.min(h).div_ceil(512).min(4);
    for (ancho, alto, dx, dy) in [(w, h, 1, w), (h, w, w, 1)] {
        for y in 0..alto {
            let mut desde = None;
            for x in 0..ancho {
                let clase = m[y * dy + x * dx];
                if clase == 0 {
                    continue;
                }
                if let Some((a, previa)) = desde
                    && clase == previa
                    && clase != 255
                    && x - a <= max
                    && y > 0
                    && y + 1 < alto
                    && (a..x).all(|u| {
                        let j = y * dy + u * dx;
                        [m[j - dy], m[j + dy]].iter().all(|&v| v == 0 || v == clase)
                    })
                {
                    for u in a..x {
                        m[y * dy + u * dx] = clase;
                    }
                }
                desde = Some((x + 1, clase));
            }
        }
    }
    for v in m {
        *v = u8::from(*v != 0);
    }
}

fn inundar(m: &mut [u8], w: usize, pila: &mut Vec<u32>, buscado: u8, nuevo: u8) {
    let mut n = 0;
    while n < pila.len() {
        let i = pila[n] as usize;
        n += 1;
        let vecinos = [
            i.wrapping_sub(w),
            i + w,
            if i % w != 0 { i - 1 } else { i },
            if (i + 1) % w != 0 { i + 1 } else { i },
        ];
        for j in vecinos {
            if j < m.len() && m[j] == buscado {
                m[j] = nuevo;
                pila.push(j as u32);
            }
        }
    }
}

// Un único arco de cada clase en el anillo. Proteger agujeros, puentes
// y los extremos de trazos, incluso cuando cambia más de una muestra.
fn simple(m: &[u8], w: usize, i: usize) -> bool {
    let mut anterior = m[i - w - 1];
    let (mut cambios, mut unos) = (0, 0);
    for j in [
        i - w,
        i - w + 1,
        i + 1,
        i + w + 1,
        i + w,
        i + w - 1,
        i - 1,
        i - w - 1,
    ] {
        cambios += u8::from(anterior != m[j]);
        anterior = m[j];
        unos += anterior;
    }
    cambios == 2 && (2..=6).contains(&unos)
}

// Corregir oscilaciones de hasta dos muestras en tramos rectos. Se
// requiere apoyo por separado en las dos direcciones de la tangente.
fn estabilizar(m: &mut [u8], im: &[u8], w: usize, h: usize, base: [u8; 4], t: u8) {
    let previo = m.to_vec();
    const R: usize = 8;
    for (ancho, alto, dx, dy) in [(w, h, 1, w), (h, w, w, 1)] {
        for y in R..alto.saturating_sub(R) {
            for x in 4..ancho - 3 {
                let i = y * dy + x * dx;
                let izq = previo[i - dx];
                let der = previo[i];
                if izq == der || previo[i - 3 * dx] != izq || previo[i + 2 * dx] != der {
                    continue;
                }
                let mut votos = [[0u8; 5]; 2];
                for d in 1..=R {
                    for (k, j) in [i - d * dy, i + d * dy].into_iter().enumerate() {
                        for q in [2, 1, 3, 0, 4] {
                            let p = j + q * dx - 2 * dx;
                            if previo[p - 2 * dx] == izq
                                && previo[p - dx] == izq
                                && previo[p] == der
                                && previo[p + dx] == der
                            {
                                votos[k][q] += 1;
                                break;
                            }
                        }
                    }
                }
                for q in [1, 3, 0, 4] {
                    if votos[0][q] < 5 || votos[1][q] < 5 {
                        continue;
                    }
                    for k in 0..q.abs_diff(2) {
                        let j = if q > 2 { i + k * dx } else { i - (k + 1) * dx };
                        if m[j] != previo[j]
                            || im[4 * j + 3] != base[3]
                            || distancia(&im[4 * j..], base) > 3 * t
                            || !simple(m, w, j)
                        {
                            break;
                        }
                        m[j] ^= 1;
                    }
                    break;
                }
            }
        }
    }
}

pub(super) fn detectar(
    im: &[u8],
    w: usize,
    h: usize,
    maximo: usize,
) -> Option<(Vec<u32>, usize, usize)> {
    if w < 8 || h < 8 || maximo < 2 {
        return None;
    }
    let (base, t) = umbral(im, w, h)?;
    let n = w * h;
    let alfa = base[3] == 0;
    if !alfa && im.chunks_exact(4).any(|p| p[3] != 255) {
        return None;
    }
    let mut mapa: Vec<u8> = im
        .chunks_exact(4)
        .map(|p| u8::from(distancia(p, base) > t))
        .collect();
    let mut pila = Vec::new();
    if !alfa {
        cerrar_huecos(&mut mapa, w, h, &mut pila);
        pila.clear();
        // Inundar desde el exterior, protegiendo los espacios internos
        // claros. Con transparencia se respeta directamente el canal alfa.
        for i in (0..w)
            .chain(n - w..n)
            .chain((1..h - 1).flat_map(|y| [y * w, y * w + w - 1]))
        {
            if mapa[i] == 0 {
                mapa[i] = 3;
                pila.push(i as u32);
            }
        }
        inundar(&mut mapa, w, &mut pila, 0, 3);
        if pila.len() < n / 32 {
            return None;
        }
        for v in &mut mapa {
            *v = u8::from(*v != 3);
        }
        estabilizar(&mut mapa, im, w, h, base, t);
    }
    // 0 = fondo. 1 = pendiente de visitar. Las componentes empiezan en 2.
    let mut areas = Vec::new();
    let minimo = if alfa { 1 } else { n.div_ceil(100_000).max(6) };
    for i in 0..n {
        if mapa[i] != 1 {
            continue;
        }
        pila.clear();
        pila.push(i as u32);
        let id = (2 + areas.len()) as u8;
        mapa[i] = id;
        inundar(&mut mapa, w, &mut pila, 1, id);
        if pila.len() < minimo {
            for &j in &pila {
                mapa[j as usize] = 0;
            }
            continue;
        }
        if areas.len() + 1 + usize::from(!alfa) > maximo {
            return None;
        }
        areas.push((pila.len(), id));
    }
    drop(pila);
    if areas.is_empty() {
        return None;
    }
    if !alfa {
        geometria::ajustar(im, w, h, base, &mut mapa, &mut areas);
        areas.push((mapa.iter().filter(|&&v| v == 0).count(), 0));
    }
    areas.sort_by_key(|&(a, _)| std::cmp::Reverse(a));
    let mut clave = [0u32; 66];
    for (k, &(_, id)) in areas.iter().enumerate() {
        clave[id as usize] = k as u32;
    }
    Some((
        mapa.into_iter().map(|v| clave[v as usize]).collect(),
        areas.len(),
        1,
    ))
}
