//! Reconstrucción de rampas a partir del marco exterior, con cuantización
//! de 8 bits. El llamante verifica píxel por píxel el modelo propuesto.
use super::Color;

pub(super) enum Gradiente {
    Plano {
        x: usize,
        y: usize,
        tramos: [[i32; 4]; 3],
    },
    Radial {
        x: f64,
        y: f64,
        canales: [[f64; 2]; 3],
    },
}

impl Gradiente {
    pub(super) fn color(&self, u: usize, v: usize) -> Color {
        match self {
            Self::Plano { x, y, tramos } => {
                let (i, j) = ((u - x) as i32, (v - y) as i32);
                tramos.map(|[a, b, c, d]| (a * i + b * j + c).div_euclid(d).clamp(0, 255) as u8)
            }
            Self::Radial { x, y, canales } => {
                let r = ((u as f64 - x).powi(2) + (v as f64 - y).powi(2)).sqrt();
                canales.map(|[m, b]| (b + (m * r).round()).clamp(0., 255.) as u8)
            }
        }
    }
}

// En cada componente buscamos z = floor((a*x + b*y + c) / d). Cada
// observación z acota c en un intervalo de enteros de anchura d. Exigir
// una intersección de un solo entero resuelve los empates de redondeo.
fn plano(puntos: &[(i32, i32, Color)], k: usize, ancho: i32, alto: i32) -> Option<[i32; 4]> {
    let (mut sx, mut sy, mut xx, mut yy) = (0i64, 0i64, 0i64, 0i64);
    for &(i, j, c) in puntos {
        let (x, y) = ((2 * i - ancho) as i64, (2 * j - alto) as i64);
        sx += x * c[k] as i64;
        sy += y * c[k] as i64;
        xx += x * x;
        yy += y * y;
    }
    // El marco es simétrico en los dos ejes. Las columnas centradas
    // son ortogonales y se puede ajustar cada pendiente por separado.
    for d in 1..=32 {
        let a = (2. * d as f64 * sx as f64 / xx as f64).round() as i32;
        let b = (2. * d as f64 * sy as f64 / yy as f64).round() as i32;
        let (mut lo, mut hi) = (i32::MIN, i32::MAX);
        for &(i, j, c) in puntos {
            let v = d * c[k] as i32 - a * i - b * j;
            lo = lo.max(v);
            hi = hi.min(v + d - 1);
            if lo > hi {
                break;
            }
        }
        if lo == hi {
            return Some([a, b, lo, d]);
        }
    }
    None
}

// Una sección de un degradado radial crece o decrece a ambos lados de su
// centro. Las dos filas opuestas deben señalar el mismo eje de simetría.
fn eje(n: usize, muestra: impl Fn(usize) -> Color) -> Option<f64> {
    for k in 0..3 {
        let valores = (0..n).map(|i| muestra(i)[k]).collect::<Vec<_>>();
        let mn = *valores.iter().min()?;
        let mx = *valores.iter().max()?;
        if mx - mn < 6 {
            continue;
        }
        for extremo in [mn, mx] {
            let p = valores.iter().position(|&v| v == extremo)?;
            let q = valores.iter().rposition(|&v| v == extremo)?;
            let centro = p + q;
            if p == 0 || q + 1 == n {
                continue;
            }
            if (centro.saturating_sub(n - 1)..=centro / 2)
                .all(|i| valores[i] == valores[centro - i])
            {
                return Some(centro as f64 / 2.);
            }
        }
    }
    None
}

pub(super) fn ajustar(
    [x0, y0, x1, y1]: [usize; 4],
    [mx, my]: [usize; 2],
    color: &impl Fn(usize, usize) -> Color,
) -> Option<Gradiente> {
    let (a, b, c, d) = (x0 - mx, x1 + mx, y0 - my, y1 + my);
    let (w, h) = (b - a, d - c);
    if w.max(h) > 1024 || w.min(h) < 32 {
        return None;
    }
    // Descartar contrastes bruscos antes de reservar memoria. Las
    // transiciones de alta frecuencia pertenecen al detector de patrones.
    let suave = |p: Color, q: Color| (0..3).all(|k| p[k].abs_diff(q[k]) <= 8);
    if !(a + 1..b).all(|i| suave(color(i - 1, c), color(i, c)))
        || !(c + 1..d).all(|j| suave(color(a, j - 1), color(a, j)))
    {
        return None;
    }
    let mut puntos = Vec::with_capacity(w * h - (x1 - x0) * (y1 - y0));
    for y in c..d {
        let franjas = if (y0..y1).contains(&y) {
            [a..x0, x1..b]
        } else {
            [a..b, b..b]
        };
        for x in franjas.into_iter().flatten() {
            puntos.push(((x - a) as i32, (y - c) as i32, color(x, y)));
        }
    }
    let fit = |k| plano(&puntos, k, (w - 1) as i32, (h - 1) as i32);
    if let (Some(r), Some(g), Some(b)) = (fit(0), fit(1), fit(2)) {
        return Some(Gradiente::Plano {
            x: a,
            y: c,
            tramos: [r, g, b],
        });
    }
    let ex = |j| eje(w, |i| color(i + a, j));
    let ey = |i| eje(h, |j| color(i, j + c));
    let x = ex(y0 - 1)?;
    let y = ey(x0 - 1)?;
    if x != ex(y1)? || y != ey(x1)? {
        return None;
    }
    let (mut sr, mut sr2, mut s, mut cr) = (0., 0., [0.; 3], [0.; 3]);
    for &(i, j, p) in &puntos {
        let r = ((i as f64 - x).powi(2) + (j as f64 - y).powi(2)).sqrt();
        sr += r;
        sr2 += r * r;
        for k in 0..3 {
            s[k] += p[k] as f64;
            cr[k] += r * p[k] as f64;
        }
    }
    let n = puntos.len() as f64;
    let var = sr2 - sr * sr / n;
    if var < 1. {
        return None;
    }
    let canales = [0, 1, 2].map(|k| {
        let pendiente = (cr[k] - sr * s[k] / n) / var;
        // Preservar rampas con pasos fraccionarios sencillos. Es solo
        // una hipótesis hasta comprobar todos los lados del marco.
        let m = (1..=32)
            .map(|den| (pendiente * den as f64).round() / den as f64)
            .min_by(|a, b| (a - pendiente).abs().total_cmp(&(b - pendiente).abs()))
            .unwrap();
        [m, ((s[k] - m * sr) / n).round()]
    });
    if canales.iter().any(|&[_, b]| !(0.0..=255.0).contains(&b)) {
        return None;
    }
    Some(Gradiente::Radial {
        x: x + a as f64,
        y: y + c as f64,
        canales,
    })
}
