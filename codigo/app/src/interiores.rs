//! Propone una partición más fina que el límite de capas y después
//! agrupa zonas comparando distribuciones de color y contraste de contacto.
//! El emparejamiento puede reunir fragmentos que no se tocan si el
//! coeficiente de Bhattacharyya de sus histogramas es al menos 0,65.
//! La hipótesis de apariencia común no demuestra identidad semántica.
use crate::detalle;

// En cada contacto se compara el salto entre lados con la variación
// de cada lado por separado. Con textura repetida el denominador crece.
// i y j son vecinos axiales, con j antes de i en orden de lectura.
fn evidencia(rgba: &[u8], w: usize, h: usize, i: usize, j: usize) -> u64 {
    let paso = i - j;
    let (largo, pos) = if paso == 1 && w > 1 {
        (w, i % w)
    } else {
        (h, i / w)
    };
    let dif = |u: usize, v: usize| {
        (0..3)
            .map(|k| u64::from(rgba[4 * u + k].abs_diff(rgba[4 * v + k])))
            .sum::<u64>()
            / 3
    };
    let respuesta = |radio: usize| {
        let izq = |r: usize| j - (pos - 1).min(r) * paso;
        let der = |r: usize| i + (largo - 1 - pos).min(r) * paso;
        let (p, q) = (izq(radio), der(radio));
        let salto = dif(p, q);
        let exterior = 2 * radio + 1;
        let ruido = dif(izq(exterior), p) + dif(q, der(exterior));
        110 * salto / (salto + 20 + ruido)
    };
    (respuesta(1) + respuesta(4) + respuesta(9)) / 3
}

fn reducir(rgba: &[u8], w: usize, h: usize, k: usize, m: &mut [u32]) {
    let escala = 65.;
    let conex = 45.;
    let n = (m.iter().copied().max().unwrap_or(0) + 1) as usize;
    if n <= k {
        return;
    }
    // Histograma RGB de ocho divisiones por canal y 512 celdas.
    let mut hist = vec![[0u32; 512]; n];
    let mut areas = vec![0u32; n];
    let mut aristas = vec![vec![(0u32, 0u64); n]; n];
    let mut borde = |i: usize, j: usize| {
        let (a, b) = (m[i] as usize, m[j] as usize);
        if a == b {
            return;
        }
        let g = evidencia(rgba, w, h, i, j);
        for (a, b) in [(a, b), (b, a)] {
            aristas[a][b].0 += 1;
            aristas[a][b].1 += g.min(90);
        }
    };
    for i in 0..w * h {
        let [r, g, b] = [0, 1, 2].map(|j| rgba[i * 4 + j] as usize >> 5);
        let id = m[i] as usize;
        hist[id][r * 64 + g * 8 + b] += 1;
        areas[id] += 1;
        if i % w != 0 {
            borde(i, i - 1);
        }
        if i >= w {
            borde(i, i - w);
        }
    }
    // Conservar la relación entre los índices previos y la partición final.
    let mut ids: Vec<_> = (0..n).collect();
    let mut costos = vec![vec![0.; n]; n];
    // Error de fusión. La disimilitud de color usa 1 - BC y la
    // evidencia del contacto usa la media de respuestas multiescala truncadas.
    // Candidatos no contiguos con débil afinidad quedan excluidos.
    let calc =
        |a: usize, b: usize, hist: &[[u32; 512]], areas: &[u32], aristas: &[Vec<(u32, u64)>]| {
            let x = f64::from(areas[a]);
            let y = f64::from(areas[b]);
            let mut sim = 0.;
            for i in 0..512 {
                sim += (f64::from(hist[a][i]) * f64::from(hist[b][i])).sqrt();
            }
            let color = 1. - sim / (x * y).sqrt();
            let (lon, suma) = aristas[a][b];
            let presencia = if lon > 0 {
                suma as f64 / lon as f64
            } else {
                conex
            };
            if lon == 0 && sim < (x * y).sqrt() * 0.65 {
                f64::INFINITY
            } else {
                // La masa reducida limita el coste de absorber una región
                // diminuta en una extensa, sin eliminarla solo por su área.
                let masa = (x * y / (x + y)).sqrt();
                (escala * color + presencia) * masa.powf(0.2)
            }
        };
    for a in 0..n {
        for b in 0..a {
            if areas[a] > 0 && areas[b] > 0 {
                costos[a][b] = calc(a, b, &hist, &areas, &aristas);
            }
        }
    }
    for _ in k..areas.iter().filter(|&&x| x != 0).count() {
        let mut best = (f64::INFINITY, n, n);
        for a in 0..n {
            if areas[a] == 0 {
                continue;
            }
            for b in 0..a {
                if areas[b] == 0 {
                    continue;
                }
                let p = costos[a][b];
                if p < best.0 {
                    best = (p, a, b);
                }
            }
        }
        let (_, a, b) = best;
        for i in 0..512 {
            hist[a][i] += hist[b][i];
        }
        areas[a] += areas[b];
        areas[b] = 0;
        for i in 0..n {
            if areas[i] == 0 || i == a {
                continue;
            }
            aristas[a][i].0 += aristas[b][i].0;
            aristas[a][i].1 += aristas[b][i].1;
            aristas[i][a] = aristas[a][i];
            costos[a.max(i)][a.min(i)] = calc(a, i, &hist, &areas, &aristas);
        }
        for p in &mut ids {
            if *p == b {
                *p = a;
            }
        }
    }
    let mut orden: Vec<_> = (0..n).filter(|&j| areas[j] > 0).collect();
    orden.sort_by_key(|&i| std::cmp::Reverse(areas[i]));
    let mut ordenados = vec![0u32; n];
    for (id, i) in orden.into_iter().enumerate() {
        ordenados[i] = id as u32;
    }
    for p in m {
        *p = ordenados[ids[*p as usize]];
    }
}

pub(crate) fn separar(
    rgba: &[u8],
    w: usize,
    h: usize,
    k: usize,
) -> Result<(Vec<u32>, usize, usize), String> {
    if !(3..=64).contains(&k) {
        return Err("Interiores necesita de 3 a 64 capas.".into());
    }
    if rgba.chunks_exact(4).any(|p| p[3] != 255) {
        return detalle::separar(rgba, w, h, k);
    }
    let (mut mapa, total, paso) = detalle::separar(rgba, w, h, (5 * k).min(64))?;
    reducir(rgba, w, h, k, &mut mapa);
    pulir(rgba, w, h, &mut mapa);
    Ok((mapa, total, paso))
}

fn salto_local(rgb: &[u8], i: usize, j: usize) -> f32 {
    let mut s = 0.;
    for t in 0..3 {
        s += (rgb[4 * i + t] as f32 - rgb[4 * j + t] as f32).powi(2);
    }
    (s / 3.).sqrt()
}
/// Ajusta fronteras multietiqueta de imágenes opacas. Usa únicamente el color
/// original y el mapa estimado. El número de etiquetas se mantiene constante.
fn pulir(rgb: &[u8], w: usize, h: usize, m: &mut [u32]) {
    if w < 3
        || h < 3
        || w.checked_mul(h) != Some(m.len())
        || m.len().checked_mul(4) != Some(rgb.len())
        || m.iter().any(|&v| v >= 64)
        || rgb.chunks_exact(4).any(|p| p[3] != 255)
    {
        return;
    }
    let r = 15usize;
    let suav = 20f32;
    let detalle = 35f32;
    let diag = 0.70f32;
    let base = 0.15f32;
    let vueltas = 12;
    let mut area = [0usize; 64];
    for &v in m.iter() {
        area[v as usize] += 1;
    }
    for paso in 0..vueltas {
        let mut cambios = 0;
        for a in w + 1..m.len() - w - 1 {
            let i = if paso % 2 == 0 { a } else { m.len() - 1 - a };
            let x = i % w;
            let y = i / w;
            if x == 0 || x + 1 == w {
                continue;
            }
            let vecinos = [
                i - 1,
                i + 1,
                i - w,
                i + w,
                i - w - 1,
                i - w + 1,
                i + w - 1,
                i + w + 1,
            ];
            let origen = m[i];
            if area[origen as usize] <= 1 || vecinos[..4].iter().all(|&v| m[v] == origen) {
                continue;
            }
            // Sólo se permite adoptar la etiqueta de un vecino axial.
            let mut candidatos = [origen; 5];
            let mut n = 1;
            for &v in &vecinos[..4] {
                if !candidatos[..n].contains(&m[v]) {
                    candidatos[n] = m[v];
                    n += 1;
                }
            }
            // Estimación local por clase, excluyendo el píxel bajo examen.
            let mut suma = [[0u32; 3]; 5];
            let mut cuenta = [0u32; 5];
            let mut cuadrados = [0u32; 5];
            {
                for v in y.saturating_sub(r)..=(y + r).min(h - 1) {
                    for u in x.saturating_sub(r)..=(x + r).min(w - 1) {
                        let j = v * w + u;
                        if j == i {
                            continue;
                        }
                        let Some(k) = candidatos[..n].iter().position(|&id| id == m[j]) else {
                            continue;
                        };
                        for t in 0..3 {
                            let x = rgb[4 * j + t] as u32;
                            suma[k][t] += x;
                            cuadrados[k] += x * x;
                        }
                        cuenta[k] += 1;
                    }
                }
            }
            // Potts con ocho vecinos. Penaliza menos los cambios de etiqueta
            // a través de un contraste fuerte.
            let pesos: [f32; 8] = std::array::from_fn(|j| {
                let g = salto_local(rgb, i, vecinos[j]);
                let f = if j < 4 { 1. } else { diag };
                suav * f * (base + 1. / (1. + (g / detalle).powi(2)))
            });
            let mut coste = f32::INFINITY;
            let mut destino = origen;
            for k in 0..n {
                let mut v = 0.;
                if cuenta[k] != 0 {
                    for t in 0..3 {
                        v += (suma[k][t] as f32 / cuenta[k] as f32 - rgb[4 * i + t] as f32).powi(2);
                    }
                    // Verosimilitud de una clase con varianza isotrópica
                    // regularizada. Se resta la constante de la clase plana.
                    let z = cuenta[k] as f32;
                    let var = ((cuadrados[k] as f32 / z
                        - suma[k].iter().map(|&x| (x as f32 / z).powi(2)).sum::<f32>())
                        / 3.)
                        .max(0.);
                    let piso = 700.;
                    let den = 1. + var / piso;
                    v = (v / den + 3. * piso * den.ln()).sqrt();
                }
                for j in 0..8 {
                    if m[vecinos[j]] != candidatos[k] {
                        v += pesos[j];
                    }
                }
                if v + 0.5 < coste {
                    coste = v;
                    destino = candidatos[k];
                }
            }
            if origen != destino {
                area[origen as usize] -= 1;
                area[destino as usize] += 1;
                m[i] = destino;
                cambios += 1;
            }
        }
        if cambios == 0 {
            break;
        }
    }
}
