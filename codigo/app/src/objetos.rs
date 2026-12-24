//! Separación de superficies por contraste local y persistencia direccional.
//! La guía RGBA premultiplicada se descarta al crear la partición.

use crate::{grafo_capas, regiones};

#[derive(Clone, Copy)]
struct Orden {
    inicio: isize,
    dx: isize,
    dy: isize,
}

impl Orden {
    fn indice(self, x: usize, y: usize) -> usize {
        (self.inicio + self.dx * x as isize + self.dy * y as isize) as usize
    }
}

/// Elegir el mismo sistema de coordenadas para el grafo, las reducciones y
/// los desempates ante giros rectos o reflejos. Los momentos usan todo el
/// lienzo. Solo si empatan se comparan las muestras en orden lexicográfico.
/// Una imagen con simetría exacta puede admitir varios órdenes equivalentes.
fn orientacion(im: &[u8], w: usize, h: usize) -> Orden {
    let (mut mx, mut my) = (0i64, 0i64);
    for (y, fila) in im.chunks_exact(4 * w).enumerate() {
        let mut masa_fila = 0i64;
        for (x, p) in fila.chunks_exact(4).enumerate() {
            let masa =
                (i64::from(p[0]) + 2 * i64::from(p[1]) + i64::from(p[2]) + 1) * i64::from(p[3]);
            mx += masa * ((2 * x + 1) as i64 - w as i64);
            masa_fila += masa;
        }
        my += masa_fila * ((2 * y + 1) as i64 - h as i64);
    }
    let (ancho, alto) = (w.max(h), w.min(h));
    let mut opciones = Vec::with_capacity(8);
    for transponer in [false, true] {
        if (transponer && w > h) || (!transponer && h > w) {
            continue;
        }
        let (sx, sy, a, b) = if transponer {
            (w as isize, 1, my, mx)
        } else {
            (1, w as isize, mx, my)
        };
        for u in [-1isize, 1] {
            for v in [-1isize, 1] {
                let dx = u * sx;
                let dy = v * sy;
                let inicio =
                    (-dx).max(0) * (ancho - 1) as isize + (-dy).max(0) * (alto - 1) as isize;
                opciones.push(((a * u as i64, b * v as i64), Orden { inicio, dx, dy }));
            }
        }
    }
    opciones
        .into_iter()
        .max_by(|(ma, a), (mb, b)| {
            ma.cmp(mb).then_with(|| {
                for y in 0..alto {
                    for x in 0..ancho {
                        let i = 4 * a.indice(x, y);
                        let j = 4 * b.indice(x, y);
                        let cmp = im[i..i + 4].cmp(&im[j..j + 4]);
                        if !cmp.is_eq() {
                            return cmp;
                        }
                    }
                }
                std::cmp::Ordering::Equal
            })
        })
        .unwrap()
        .1
}

pub(super) fn interpretar(
    im: &[u8],
    w: usize,
    h: usize,
    objetivo: usize,
    asignar: impl FnOnce(&[u8], usize, usize, usize, bool) -> Result<(Vec<u32>, usize, usize), String>,
) -> Result<(Vec<u32>, usize, usize, bool), String> {
    let orden = orientacion(im, w, h);
    let (ancho, alto) = (w.max(h), w.min(h));
    let directo = orden.dx == 1 && orden.dy == w as isize && ancho == w;
    let mut copia = Vec::new();
    let datos = if directo {
        im
    } else {
        copia.reserve_exact(im.len());
        for y in 0..alto {
            for x in 0..ancho {
                let i = 4 * orden.indice(x, y);
                copia.extend_from_slice(&im[i..i + 4]);
            }
        }
        &copia
    };
    let (mapa, total, paso, siluetas) = if let Some((mapa, total, paso)) =
        crate::siluetas::detectar(datos, ancho, alto, objetivo)
    {
        (mapa, total, paso, true)
    } else {
        let (mut mapa, total, paso) = asignar(datos, ancho, alto, objetivo, true)?;
        crate::ajuste_bordes::refinar(datos, ancho, alto, &mut mapa);
        (mapa, total, paso, false)
    };
    if directo {
        return Ok((mapa, total, paso, siluetas));
    }
    drop(copia);
    let mut original = vec![0; mapa.len()];
    for y in 0..alto {
        for x in 0..ancho {
            original[orden.indice(x, y)] = mapa[y * ancho + x];
        }
    }
    Ok((original, total, paso, siluetas))
}

fn suavizar(im: &[u8], w: usize, h: usize) -> Vec<u8> {
    // Filtro binomial separable, con extensión constante en los extremales.
    let eje = |src: &[u8], paso: usize, ancho: usize| {
        let mut dst = vec![0; src.len()];
        for i in 0..w * h {
            let pos = i / paso % ancho;
            let a = if pos > 0 { i - paso } else { i };
            let b = if pos + 1 < ancho { i + paso } else { i };
            for c in 0..4 {
                let p = |j: usize| u16::from(src[4 * j + c]);
                dst[4 * i + c] = ((p(a) + 2 * p(i) + p(b) + 2) / 4) as u8;
            }
        }
        dst
    };
    eje(&eje(im, 1, w), w, h)
}

// Diferencia entre dos franjas de dos muestras. Acotar antes de acumular
// evita que un único trazo intenso cuente tanto como una arista sostenida.
fn perfil(im: &[u8], i: usize, paso: usize, x: usize, ancho: usize) -> [i16; 4] {
    let a = if x == 0 { i } else { i - paso };
    let b = if x + 2 == ancho {
        i + paso
    } else {
        i + 2 * paso
    };
    std::array::from_fn(|c| {
        let p = |j: usize| i32::from(im[4 * j + c]);
        let salto = p(i) - p(i + paso);
        let d = p(a) - p(b) + 3 * salto;
        // Una textura oscila a ambos lados de la transición. Descontar esa
        // variación evita premiar el contraste de un motivo repetido.
        let variacion = (p(a) - p(i)).abs() + (p(i + paso) - p(b)).abs();
        (255 * d / (32 + d.abs() + 2 * variacion)) as i16
    })
}

// Cada fila se desplaza según la pendiente. Una suma móvil a lo largo de
// las filas mide cuánto persiste la misma transición de color. La coordenada
// de la pendiente es relativa a la normal local, con ambos ejes intercambiables.
fn continuidad(im: &[u8], w: usize, h: usize, eje: usize, pesos: &mut [[u8; 2]], escala: usize) {
    let (ancho, alto, dx, dy) = if eje == 0 { (w, h, 1, w) } else { (h, w, w, 1) };
    if ancho < 2 || alto < 9 {
        return;
    }
    let r = (alto.min(ancho) / 12).clamp(8, 24).min((alto - 1) / 2);
    let m = ancho - 1;
    let mut senal = Vec::with_capacity(alto * m);
    for y in 0..alto {
        for x in 0..m {
            senal.push(perfil(im, y * dy + x * dx, dx, x, ancho));
        }
    }
    let apoyo = medir(&senal, m, alto, (r * escala / 2).min((alto - 1) / 2));
    for y in 0..alto {
        for x in 0..m {
            let i = y * dy + x * dx;
            let a = u32::from(apoyo[y * m + x]);
            let b = (a * a / 192).min(255) as u8;
            pesos[i][eje] = pesos[i][eje].max(b);
            if y + 1 < alto {
                for u in [x.checked_sub(1), (x + 1 < m).then_some(x + 1)]
                    .into_iter()
                    .flatten()
                {
                    let t = a.min(u32::from(apoyo[(y + 1) * m + u]));
                    let j = y * dy + x.max(u) * dx;
                    pesos[j][1 - eje] = pesos[j][1 - eje].max((t * t / 256) as u8);
                }
            }
        }
    }
}

fn medir(senal: &[[i16; 4]], m: usize, alto: usize, r: usize) -> Vec<u8> {
    debug_assert!(r <= 48);
    let pasos = r.min(32) as isize;
    let mut apoyo = vec![0u8; alto * m];
    let suma_len = m + alto;
    let mut suma = vec![[0i16; 4]; suma_len];
    for pendiente in -pasos..=pasos {
        suma.fill([0; 4]);
        let offset = |y: usize| {
            let v = (y as isize * pendiente + pasos / 2).div_euclid(pasos);
            (if pendiente < 0 { alto as isize } else { 0 } + v) as usize
        };
        for y in 0..alto + r {
            if y > 2 * r {
                let fila = y - 2 * r - 1;
                let k = offset(fila);
                for (s, q) in suma[k..k + m].iter_mut().zip(&senal[fila * m..]) {
                    for c in 0..4 {
                        s[c] -= q[c];
                    }
                }
            }
            if y < alto {
                let k = offset(y);
                for (s, q) in suma[k..k + m].iter_mut().zip(&senal[y * m..]) {
                    for c in 0..4 {
                        s[c] += q[c];
                    }
                }
            }
            if y >= r {
                let fila = y - r;
                let k = offset(fila);
                let largo = (alto.min(y + 1) - y.saturating_sub(2 * r)) as u32;
                // División entera exacta con recíproco por fila. Hay como
                // máximo 97 muestras y g <= 255*largo. El sesgo es menor
                // que 1/largo, sin llegar al próximo entero.
                let inverso = (1u32 << 24).div_ceil(largo);
                for (s, v) in suma[k..k + m].iter().zip(&mut apoyo[fila * m..]) {
                    let g = s[0]
                        .unsigned_abs()
                        .max(s[1].unsigned_abs())
                        .max(s[2].unsigned_abs())
                        .max(s[3].unsigned_abs());
                    *v = (*v).max(((u32::from(g) * inverso) >> 24) as u8);
                }
            }
        }
    }
    apoyo
}

fn contraste(im: &[u8], suave: &[u8], w: usize, h: usize) -> Vec<[u8; 2]> {
    let n = w * h;
    let mut pesos = vec![[0u8; 2]; n];
    for i in 0..n {
        for (k, j) in [(0, i + 1), (1, i + w)] {
            if j >= n || (k == 0 && j % w == 0) {
                continue;
            }
            // La respuesta fina ancla las curvas. La de escala mayor reduce
            // la influencia de textura de alta frecuencia y ruido aislado.
            let magnitud = |buf: &[u8]| {
                (0..3)
                    .map(|c| u16::from(buf[4 * i + c].abs_diff(buf[4 * j + c])))
                    .max()
                    .unwrap()
            };
            let alfa = im[4 * i + 3].abs_diff(im[4 * j + 3]);
            pesos[i][k] = alfa.max(((magnitud(im) + 3 * magnitud(suave) + 2) / 4) as u8);
        }
    }

    pesos
}

fn indice(i: usize, w: usize, h: usize, sentido: usize) -> usize {
    let x = if sentido & 1 == 0 {
        i % w
    } else {
        w - 1 - i % w
    };
    let y = if sentido & 2 == 0 {
        i / w
    } else {
        h - 1 - i / w
    };
    y * w + x
}

// Los votos se depositan siempre en las coordenadas de la guía canónica.
// La numeración de las capas no interviene en el acuerdo entre hipótesis.
fn votar(
    im: &[u8],
    w: usize,
    h: usize,
    objetivo: usize,
    sentido: usize,
) -> Result<Vec<[u8; 2]>, String> {
    let n = w * h;
    let idx = |i| indice(i, w, h, sentido);
    let mut reflejo = Vec::new();
    let im = if sentido == 0 {
        im
    } else {
        reflejo.reserve_exact(im.len());
        for i in 0..n {
            let j = 4 * idx(i);
            reflejo.extend_from_slice(&im[j..j + 4]);
        }
        &reflejo
    };
    let suave = suavizar(im, w, h);
    let pesos = contraste(im, &suave, w, h);
    let mut acuerdo = vec![[0u8; 2]; n];
    for escala in [1, 2, 4] {
        let mut campo = pesos.clone();
        for eje in 0..2 {
            continuidad(im, w, h, eje, &mut campo, escala);
        }
        let r = regiones::etiquetas_bordes(&suave, w, h, &campo)?;
        let p = grafo_capas::agrupar_con_bordes(&suave, w, h, &r, objetivo, Some(&campo))?;
        for i in 0..n {
            for (k, j) in [(0, i + 1), (1, i + w)] {
                if j < n && (k != 0 || j % w != 0) && p[idx(i)] != p[idx(j)] {
                    acuerdo[i][k] += 1;
                }
            }
        }
    }

    Ok(acuerdo)
}
pub(super) fn separar(
    im: &[u8],
    w: usize,
    h: usize,
    objetivo: usize,
) -> Result<(Vec<u32>, usize), String> {
    let n = w.checked_mul(h).ok_or("Dimensiones fuera de intervalo")?;
    if !(1..=4_000_000).contains(&n) || im.len() != n * 4 {
        return Err("Guía de objetos inválida.".into());
    }

    // Cuatro sentidos y tres radios. La suma en enteros es independiente
    // del orden de finalización. Limitamos los grafos residentes en memoria.
    let lotes = if n > 2_000_000 { 2 } else { 4 };
    let hilos = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(lotes);
    let mut acuerdo = vec![[0u8; 2]; n];
    for inicio in (0..4).step_by(hilos) {
        std::thread::scope(|scope| -> Result<(), String> {
            let mut trabajos = Vec::new();
            for sentido in inicio..(inicio + hilos).min(4) {
                let tarea = move || votar(im, w, h, objetivo, sentido);
                trabajos.push(
                    std::thread::Builder::new()
                        .spawn_scoped(scope, tarea)
                        .map_err(|e| format!("Error al iniciar el cálculo de objetos. {e}"))?,
                );
            }
            for t in trabajos {
                let votos = t
                    .join()
                    .map_err(|_| "No se pudo calcular el mapa de objetos.")??;
                for (a, b) in acuerdo.iter_mut().zip(votos) {
                    a[0] += b[0];
                    a[1] += b[1];
                }
            }
            Ok(())
        })?;
    }
    let suave = suavizar(im, w, h);
    let mut pesos = contraste(im, &suave, w, h);
    for (p, v) in pesos.iter_mut().zip(acuerdo) {
        for k in 0..2 {
            p[k] = p[k].saturating_add(v[k] * 16);
        }
    }
    let regiones = regiones::etiquetas_bordes(&suave, w, h, &pesos)?;
    let total = regiones
        .iter()
        .enumerate()
        .filter(|(i, r)| **r as usize == *i)
        .count();
    let grupos = grafo_capas::agrupar_con_bordes(&suave, w, h, &regiones, objetivo, Some(&pesos))?;
    Ok((grupos, total))
}
