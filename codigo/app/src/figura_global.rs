//! Figura y fondo por concentración espacial del color y caminos óptimos
//! de dos estados a resolución nativa. No presupone una silueta concreta.
mod linea;
mod soporte;
const B: usize = 32;
fn cubo(p: &[u8]) -> usize {
    (p[0] as usize >> 3) * B * B + (p[1] as usize >> 3) * B + (p[2] as usize >> 3)
}
fn salto(a: &[u8], b: &[u8]) -> u32 {
    let r = u32::from(a[0].abs_diff(b[0]));
    let g = u32::from(a[1].abs_diff(b[1]));
    let b = u32::from(a[2].abs_diff(b[2]));
    (r + g + b + r.max(g).max(b) + 2) / 4
}
// Por celda RGB, acumular frecuencia, frecuencia en el marco y
// momentos de posición. La varianza espacial distingue el color
// de una región compacta del color repartido por todo el lienzo.
fn fondo(rgba: &[u8], w: usize, h: usize) -> Vec<f32> {
    let mut hist = vec![[0.; 5]; B * B * B];
    let radio = (w.min(h) / 24).max(1);
    let mut exterior = 0;
    for (i, p) in rgba.chunks_exact(4).enumerate() {
        let (x, y) = (i % w, i / w);
        let borde = x.min(w - x - 1).min(y.min(h - y - 1)) < radio;
        let v = &mut hist[cubo(p)];
        let (x, y) = (x as f64 / w as f64 - 0.5, y as f64 / h as f64 - 0.5);
        v[0] += 1.;
        if borde {
            v[1] += 1.;
            exterior += 1;
        }
        v[2] += x;
        v[3] += y;
        v[4] += x * x + y * y;
    }
    for eje in [1, B, B * B] {
        for _ in 0..2 {
            let mut tmp = hist.clone();
            for (i, p) in tmp.iter_mut().enumerate() {
                let x = i / eje % B;
                let a = if x == 0 { i } else { i - eje };
                let b = if x == B - 1 { i } else { i + eje };
                for j in 0..5 {
                    p[j] = (2. * hist[i][j] + hist[a][j] + hist[b][j]) * 0.25;
                }
            }
            hist = tmp;
        }
    }
    let esc = (w * h) as f64 / exterior as f64;
    hist.iter()
        .map(|&[n, e, x, y, r]| {
            let dens = (n + 0.5) / (n + esc * e + 1.);
            let dispersion = if n > 0. {
                (r - (x * x + y * y) / n) / n
            } else {
                0.
            };
            (0.75 * dens + 0.25 * (1. - 4. * dispersion).clamp(0., 1.)) as f32
        })
        .collect()
}
fn aristas<const TEXTURA: bool>(rgba: &[u8], i: usize, paso: usize, pos: usize, tam: usize) -> f32 {
    let muestra = |u: usize| &rgba[4 * u..4 * u + 3];
    let diferencia = |a: usize, b: usize| salto(muestra(a), muestra(b)) as f32;
    let a = i - paso * pos.min(2);
    let b = i + paso * (tam - pos - 1).min(3);
    let s = diferencia(i, i + paso);
    let t = diferencia(a, b);
    // Combinar gradiente puntual y transición sostenida. Reducir la
    // evidencia de una frontera si hay textura a ambos lados.
    let g = if TEXTURA {
        let z = diferencia(a, i) + diferencia(b, i + paso);
        (0.7 * s + 0.3 * t) * (1. + 0.6 / (1. + z / 18.)) / 1.3
    } else {
        (s + t) * 0.5
    };
    0.2 + 15. / (1. + (g / 18.).powi(2))
}
fn depurar<const TEXTURA: bool>(m: &mut [u32], w: usize, h: usize) {
    let mut vistos = vec![false; m.len()];
    let mut pila = Vec::new();
    let maximo = (m.len() / if TEXTURA { 2000 } else { 1200 }).clamp(30, 3000);
    for i in 0..m.len() {
        if vistos[i] {
            continue;
        }
        let etiqueta = m[i];
        pila.clear();
        pila.push(i as u32);
        vistos[i] = true;
        let mut cursor = 0;
        while cursor < pila.len() {
            let j = pila[cursor] as usize;
            cursor += 1;
            let (x, y) = (j % w, j / w);
            for v in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                for u in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                    let q = v * w + u;
                    if !vistos[q] && m[q] == etiqueta {
                        vistos[q] = true;
                        pila.push(q as u32);
                    }
                }
            }
        }
        if pila.len() < maximo.min(m.len()) {
            for &q in &pila {
                m[q as usize] = 1 - etiqueta;
            }
        }
    }
}
pub(crate) fn separar<const TEXTURA: bool>(rgba: &[u8], w: usize, h: usize) -> Vec<u32> {
    let Some(n) = w.checked_mul(h) else {
        return Vec::new();
    };
    if !(1..=24_000_000).contains(&n) || rgba.len() != 4 * n {
        return Vec::new();
    }
    let tabla = fondo(rgba, w, h);
    let radio = (w.min(h) / 45).clamp(5, 50);
    let mut val = vec![0f32; n];
    let mut suma = 0f64;
    let mut cuadrados = 0f64;
    // Promedio del entorno mediante sumas móviles. Los bordes del
    // lienzo reciben el divisor de la ventana efectiva, sin relleno.
    let muestra = |i: usize, j: usize| -> u32 {
        if j < 3 {
            return u32::from(rgba[4 * i + j]);
        }
        if !TEXTURA {
            return 0;
        }
        let rgb = &rgba[4 * i..4 * i + 3];
        u32::from(rgb[0]).pow(2) + u32::from(rgb[1]).pow(2) + u32::from(rgb[2]).pow(2)
    };
    let mut columnas = vec![[0u32; 4]; w];
    for y in 0..h {
        if y == 0 {
            for v in 0..radio.min(h) {
                for (x, c) in columnas.iter_mut().enumerate() {
                    for j in 0..4 {
                        c[j] += muestra(v * w + x, j);
                    }
                }
            }
        }
        let mut local = [0u32; 4];
        for (x, c) in columnas.iter_mut().enumerate() {
            for j in 0..4 {
                if y > radio {
                    c[j] -= muestra((y - radio - 1) * w + x, j);
                }
                if y + radio < h {
                    c[j] += muestra((y + radio) * w + x, j);
                }
                if x < radio {
                    local[j] += c[j];
                }
            }
        }
        for x in 0..w {
            for j in 0..4 {
                if x > radio {
                    local[j] -= columnas[x - radio - 1][j];
                }
                if x + radio < w {
                    local[j] += columnas[x + radio][j];
                }
            }
            let area = (((x + radio + 1).min(w) - x.saturating_sub(radio))
                * ((y + radio + 1).min(h) - y.saturating_sub(radio))) as u32;
            let media = [0, 1, 2].map(|k| ((local[k] + area / 2) / area) as u8);
            let i = y * w + x;

            let desv = if TEXTURA {
                // Varianza media local de los tres canales. Conservar los
                // numeradores enteros para evitar cancelación en poco contraste.
                // En una ventana de hasta 101 × 101, 3 × 255² × 101² cabe en u32.
                let centro = [0, 1, 2]
                    .map(|k| u64::from(local[k]).pow(2))
                    .iter()
                    .sum::<u64>();
                let var = u64::from(area) * u64::from(local[3]) - centro;
                ((var as f64) / (3. * f64::from(area).powi(2))).sqrt() as f32
            } else {
                0.
            };
            let px = &rgba[4 * i..4 * i + 3];
            let d = salto(px, &media) as f32;
            let r = (x as f32 / w as f32 - 0.5).powi(2) + (y as f32 / h as f32 - 0.5).powi(2);
            let v = if TEXTURA {
                0.3 * tabla[cubo(px)] + (1. - 0.3) * d / (d + 10.0 + desv * 0.5) - 0.1 * r
            } else {
                0.4 * tabla[cubo(px)] + 0.6 * d / (d + 45.) - 0.15 * r
            };
            val[i] = v;
            suma += v as f64;
            cuadrados += f64::from(v).powi(2);
        }
    }
    let media = suma / n as f64;
    let sigma = (cuadrados / n as f64 - media * media)
        .max(0.)
        .sqrt()
        .max(0.025) as f32;
    for v in &mut val {
        *v = (*v - media as f32) / sigma - 1.1;
    }
    // Diferencia de costes óptimos por camino. Para dos etiquetas, el
    // mensaje saliente de la recurrencia de programación dinámica es
    // clip(coste local + mensaje anterior, -coste de salto, coste de salto).
    // Se combinan los cuatro sentidos simétricamente. Este agregado
    // aproxima un problema bidimensional, no certifica su óptimo.
    let mut respuesta = vec![0f32; n];
    for (tam, filas, paso, salto) in [(w, h, 1, w), (h, w, w, 1)] {
        let mut limites = vec![0f32; tam];
        for y in 0..filas {
            let mut previo = 0f32;
            for x in 0..tam - 1 {
                let i = y * salto + x * paso;
                let lim = aristas::<TEXTURA>(rgba, i, paso, x, tam);
                limites[x] = lim;
                previo = (val[i] + previo).clamp(-lim, lim);
                respuesta[i + paso] += previo;
            }
            previo = 0.;
            for x in (0..tam - 1).rev() {
                let i = y * salto + x * paso;
                let lim = limites[x];
                previo = (val[i + paso] + previo).clamp(-lim, lim);
                respuesta[i] += previo;
            }
        }
    }
    let mut m: Vec<_> = val
        .iter()
        .zip(respuesta)
        .map(|(&u, v)| u32::from(u + v * 0.5 > 0.))
        .collect();
    if TEXTURA {
        linea::cadenas(rgba, w, h, &val, &mut m);
    }
    drop(val);
    depurar::<TEXTURA>(&mut m, w, h);
    perfilar::<TEXTURA, false>(rgba, &mut m, w, h);
    if TEXTURA {
        soporte::filtrar(&mut m, rgba, w, h);
        perfilar::<true, true>(rgba, &mut m, w, h);
    }
    m
}
// Ajustar las dos distribuciones a ambos lados del contorno sin
// incluir el propio píxel en la estimación. Los radios decrecen y
// el orden se invierte entre rondas para limitar el sesgo direccional.
fn perfilar<const TEXTURA: bool, const ACTIVO: bool>(
    rgba: &[u8],
    m: &mut [u32],
    w: usize,
    h: usize,
) {
    if w < 3 || h < 3 {
        return;
    }
    // Segundo ajuste inspirado en la fuerza de expansión de Cohen.
    // Se atenúa en figuras pequeñas para limitar el ensanchamiento de hilos.
    let escala = if ACTIVO {
        let fraccion = m.iter().sum::<u32>() as f32 / m.len() as f32;
        (fraccion * 16.).min(1.)
    } else {
        0.
    };
    let rondas = if ACTIVO { 18 } else { 9 };
    for ronda in 0..rondas {
        let radio = if ACTIVO {
            if ronda < rondas * 2 / 3 { 6 } else { 4 }
        } else if ronda < 3 {
            10
        } else if ronda < 6 {
            6
        } else {
            3
        };
        let mut cambios = 0;
        for j in w + 1..m.len() - w - 1 {
            let i = if ronda % 2 == 0 { j } else { m.len() - 1 - j };
            let x = i % w;
            let y = i / w;
            if x == 0 || x + 1 == w {
                continue;
            }
            let vec = [i - 1, i + 1, i - w, i + w];
            if vec.iter().all(|&j| m[j] == m[i]) {
                continue;
            }
            let mut cuentas = [0u32; 2];
            let mut medias = [[0u32; 3]; 2];
            let mut cuadrados = [0u32; 2];
            for v in y.saturating_sub(radio)..=(y + radio).min(h - 1) {
                for u in x.saturating_sub(radio)..=(x + radio).min(w - 1) {
                    let a = v * w + u;
                    if a == i {
                        continue;
                    }
                    let k = m[a] as usize;
                    cuentas[k] += 1;
                    for j in 0..3 {
                        let z = rgba[4 * a + j] as u32;
                        medias[k][j] += z;
                        cuadrados[k] += z * z;
                    }
                }
            }
            if cuentas.contains(&0) {
                continue;
            }
            let actual = &rgba[4 * i..4 * i + 3];
            let dist = |k: usize| -> f32 {
                let mut d = 0.;
                for j in 0..3 {
                    d += (medias[k][j] as f32 / cuentas[k] as f32 - actual[j] as f32).powi(2);
                }
                d
            };
            let mut s = if TEXTURA {
                // Varianza por canal común dentro de cada clase, regularizada
                // para que las zonas planas no tengan confianza ilimitada.
                let var = |k: usize| -> f32 {
                    let n = cuentas[k] as f32;
                    ((cuadrados[k] as f32 / n
                        - medias[k]
                            .iter()
                            .map(|&q| (q as f32 / n).powi(2))
                            .sum::<f32>())
                        / 3.)
                        .max(0.)
                        + 1000.0f32
                };
                let v0 = var(0);
                let v1 = var(1);
                let med = (v0 * v1).sqrt();
                // Diferencia de -2 log(verosimilitud) entre dos gaussianas
                // isotrópicas RGB, reescalada en unidades de distancia².
                (dist(0) / v0 - dist(1) / v1 + 3. * (v0 / v1).ln()) * med
            } else {
                dist(0) - dist(1)
            }
            .clamp(-24000., 24000.);
            if ACTIVO {
                // La presión local depende del soporte de primer plano
                // entre los vecinos. El píxel examinado queda fuera.
                let proporcion = cuentas[1] as f32 / (cuentas[0] + cuentas[1]) as f32;
                let fuerza = 1800. * proporcion * 2.;
                s += fuerza * escala;
            }
            let peso = if ACTIVO { 85. / 100. } else { 1. };
            for j in vec {
                let g = salto(actual, &rgba[4 * j..4 * j + 3]) as f32;
                let a = 80. + 2100. / (1. + (g / 30.).powi(2));
                s += (if m[j] == 1 { a } else { -a }) * peso;
            }
            if ACTIVO {
                // El contacto diagonal pesa aproximadamente 1/sqrt(2)
                // respecto al contacto horizontal o vertical.
                for j in [i - w - 1, i - w + 1, i + w - 1, i + w + 1] {
                    let g = salto(actual, &rgba[4 * j..4 * j + 3]) as f32;
                    let a = 80. + 2100. / (1. + (g / 30.).powi(2));
                    s += (if m[j] == 1 { a } else { -a }) * (60. / 100.);
                }
            }
            if s.abs() > 160. && u32::from(s > 0.) != m[i] {
                m[i] = 1 - m[i];
                cambios += 1;
            }
        }
        if cambios == 0 {
            break;
        }
    }
}
