//! Continúa una regla geométrica solo si explica sin tolerancia todo el marco visible.
//! Esto verifica la regla en el contexto, no garantiza qué había detrás del objeto.
use std::collections::{HashMap, HashSet};

mod gradientes;

type Color = [u8; 3];
type Tramos = (Vec<Color>, Vec<Vec<i32>>);

pub(super) fn tramos(
    px: &[u8],
    w: usize,
    h: usize,
    [x0, y0, x1, y1]: [usize; 4],
) -> Option<Tramos> {
    if w.checked_mul(h)?.checked_mul(4)? != px.len() || x0 >= x1 || x1 > w || y0 >= y1 || y1 > h {
        return None;
    }
    let (a, b) = (x0.saturating_sub(36), (x1 + 36).min(w));
    let (c, d) = (y0.saturating_sub(36), (y1 + 36).min(h));
    let (mx, my) = ((x0 - a).min(b - x1), (y0 - c).min(d - y1));
    if mx.min(my) < 8 {
        return None;
    }
    let color = |x: usize, y: usize| {
        debug_assert!(x < x0 || x >= x1 || y < y0 || y >= y1);
        let i = 4 * (y * w + x);
        [px[i], px[i + 1], px[i + 2]]
    };
    let coincide = |predecir: &dyn Fn(usize, usize) -> Color| {
        for y in c..d {
            let visibles = if (y0..y1).contains(&y) {
                [a..x0, x1..b]
            } else {
                [a..b, b..b]
            };
            for x in visibles.into_iter().flatten() {
                if px[4 * (y * w + x) + 3] != 255 || color(x, y) != predecir(x, y) {
                    return false;
                }
            }
        }
        true
    };
    // El motivo se obtiene de una franja exterior. Exigimos al menos tres
    // repeticiones completas a cada lado y la misma fase a través del hueco.
    // Período 1 en un eje permite un degradado discreto arbitrario en el otro.
    let horizontal = |x, y, p| color(a + (x - a) % p, y);
    let vertical = |x, y, p| color(x, c + (y - c) % p);
    let mut periodo_x = (1..=mx / 3).find(|&p| coincide(&|x, y| horizontal(x, y, p)));
    let mut periodo_y = (1..=my / 3).find(|&p| coincide(&|x, y| vertical(x, y, p)));

    // Una tabla de paso irregular puede no tener período en ningún eje.
    // Solo prolongamos reglas finas del mismo color sobre papel uniforme.
    let papel = color(a, c);
    let tabla = |x, y| {
        let fila = color(a, y);
        if fila == papel { color(x, c) } else { fila }
    };
    // Para bandas oblicuas se recorre la recta digital hacia atrás hasta
    // su primer píxel del marco. Su color debe coincidir en toda la recta
    // visible, incluso al otro lado del hueco. Nunca se interpola el ángulo.
    let diagonal = |x: usize, y: usize, (dx, dy, baja): (usize, usize, bool)| {
        let hasta_borde = if baja { y - c } else { d - 1 - y };
        let k = ((x - a) / dx).min(hasta_borde / dy);
        color(x - k * dx, if baja { y - k * dy } else { y + k * dy })
    };
    // Si cada eje aporta un incremento de color independiente, cada fila
    // es una traslación de la primera. Exigir que ambos ejes muestren al
    // menos seis tonos en los extremos evita extrapolar cruces aislados.
    let suma = |x, y| {
        let (u, v) = (color(x, c), color(a, y));
        [0, 1, 2].map(|j| (u[j] as i16 + v[j] as i16 - papel[j] as i16).clamp(0, 255) as u8)
    };
    let mut gradiente = None;
    let mut paso = None;
    let mut aditivo = false;
    if periodo_x.is_none() && periodo_y.is_none() {
        let mut tinta = None;
        let es_tabla = reglas((x0..x1).map(|x| color(x, c)), papel, &mut tinta)
            && reglas((y0..y1).map(|y| color(a, y)), papel, &mut tinta)
            && (a..x0).chain(x1..b).all(|x| color(x, c) == papel)
            && (c..y0).chain(y1..d).all(|y| color(a, y) == papel)
            && coincide(&tabla);
        if !es_tabla {
            // Un píxel aislado en una esquina no demuestra una orientación.
            // Exigir variación en ambos ejes junto al hueco.
            let varia_x = (x0..x1).any(|x| {
                color(x, y0 - 1) != color(x + 1, y0 - 1) || color(x, y1) != color(x + 1, y1)
            });
            let varia_y = (y0..y1).any(|y| {
                color(x0 - 1, y) != color(x0 - 1, y + 1) || color(x1, y) != color(x1, y + 1)
            });
            if varia_x && varia_y {
                let max_x = (mx / 3).min(5);
                let max_y = (my / 3).min(5);
                paso = (1..=max_x)
                    .flat_map(|dx| {
                        (1..=max_y).flat_map(move |dy| [(dx, dy, true), (dx, dy, false)])
                    })
                    .find(|&p| coincide(&|x, y| diagonal(x, y, p)));
            }
            if paso.is_none() {
                aditivo = coincide(&suma)
                    && (a..x0)
                        .chain(x1..b)
                        .map(|x| color(x, c))
                        .collect::<HashSet<_>>()
                        .len()
                        >= 6
                    && (c..y0)
                        .chain(y1..d)
                        .map(|y| color(a, y))
                        .collect::<HashSet<_>>()
                        .len()
                        >= 6;
                if !aditivo {
                    // Un período mayor necesita más contexto. Medirlo solo si
                    // fallan las reglas cortas para no invalidar un patrón local.
                    let zona = [x0, y0, x1, y1];
                    let px_largo = periodo_largo(
                        zona,
                        w,
                        false,
                        &|x, y| px[4 * (y * w + x) + 3] == 255,
                        &color,
                    );
                    let py_largo = periodo_largo(
                        zona,
                        h,
                        true,
                        &|x, y| px[4 * (y * w + x) + 3] == 255,
                        &color,
                    );
                    if px_largo.is_some() || py_largo.is_some() {
                        periodo_x = px_largo.filter(|&p| coincide(&|x, y| horizontal(x, y, p)));
                        periodo_y = py_largo.filter(|&p| coincide(&|x, y| vertical(x, y, p)));
                        if periodo_x.is_none() && periodo_y.is_none() {
                            return None;
                        }
                    } else {
                        let g = gradientes::ajustar(zona, [mx, my], &color)?;
                        if !coincide(&|x, y| g.color(x, y)) {
                            return None;
                        }
                        gradiente = Some(g);
                    }
                }
            }
        }
    }

    // Guardar los tonos sin la cuantización de paleta, con el mismo límite
    // de piezas que el relleno general. Todos los tramos quedan en la zona.
    let mut indice = HashMap::new();
    let (mut paleta, mut filas): Tramos = (vec![], vec![]);
    for y in y0..y1 {
        for x in x0..x1 {
            let rgb = match (periodo_x, periodo_y) {
                (Some(p), Some(q)) => {
                    let rgb = horizontal(x, y, p);
                    if rgb != vertical(x, y, q) {
                        return None;
                    }
                    rgb
                }
                (Some(p), None) => horizontal(x, y, p),
                (None, Some(q)) => vertical(x, y, q),
                (None, None) => match paso {
                    Some(p) => diagonal(x, y, p),
                    None if aditivo => suma(x, y),
                    None => gradiente
                        .as_ref()
                        .map_or_else(|| tabla(x, y), |g| g.color(x, y)),
                },
            };
            let j = *indice.entry(rgb).or_insert_with(|| {
                paleta.push(rgb);
                filas.push(vec![]);
                paleta.len() - 1
            });
            if j >= 256 {
                return None;
            }
            let (x, y) = (x as i32, y as i32);
            let fila = &mut filas[j];
            let n = fila.len();
            if n > 0 && fila[n - 2] == y && fila[n - 3] + fila[n - 1] == x {
                fila[n - 1] += 1;
            } else {
                fila.extend([x, y, 1]);
            }
        }
    }
    Some((paleta, filas))
}

// Comprueba tres ciclos completos a cada lado de la máscara y la fase
// a través del hueco, más las dos franjas transversales. El marco se
// amplía únicamente a lo largo del eje estudiado, hasta 96 px por lado.
fn periodo_largo(
    [x0, y0, x1, y1]: [usize; 4],
    longitud: usize,
    vertical: bool,
    opaco: &impl Fn(usize, usize) -> bool,
    color: &impl Fn(usize, usize) -> Color,
) -> Option<usize> {
    let (a, b, c, d) = if vertical {
        (y0, y1, x0, x1)
    } else {
        (x0, x1, y0, y1)
    };
    let maximo = (a.min(longitud - b) / 3).min(32);
    let posicion = |u, v| if vertical { (v, u) } else { (u, v) };
    (13..=maximo).find(|&p| {
        let inicio = a - p * 3;
        let fin = b + p * 3;
        for v in c.saturating_sub(8)..d + 8 {
            let franjas = if (c..d).contains(&v) {
                [inicio..a, b..fin]
            } else {
                [inicio..fin, fin..fin]
            };
            for u in franjas.into_iter().flatten() {
                let (x, y) = posicion(u, v);
                let (i, j) = posicion(inicio + (u - inicio) % p, v);
                if !opaco(x, y) || color(x, y) != color(i, j) {
                    return false;
                }
            }
        }
        true
    })
}

fn reglas(
    borde: impl ExactSizeIterator<Item = Color>,
    papel: Color,
    tinta: &mut Option<Color>,
) -> bool {
    let largo = borde.len();
    let (mut n, mut ancho, mut lineas) = (0, 0, 0);
    for rgb in borde {
        if rgb == papel {
            ancho = 0;
        } else {
            if rgb != *tinta.get_or_insert(rgb) || ancho >= 4 {
                return false;
            }
            if ancho == 0 {
                lineas += 1;
            }
            ancho += 1;
            n += 1;
        }
    }
    lineas >= 2 && n * 5 <= largo
}
