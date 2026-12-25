//! Ajuste de una curva ornamental aislada, a partir de RGBA sin metadatos.
//! El orden de recorrido en los cruces no se presupone conocido.
use super::{curva::Curva, escena::Foto};
use std::f64::consts::{PI, TAU};

const AISLAR: &str =
    "Se necesita una sola curva ornamental completa, sobre un fondo liso o transparente.";
const INCIERTO: &str = "No se pudo confirmar una curva de dos armónicos. La imagen queda intacta.";
const UMBRAL: u8 = 128;
type V = [f64; 2];

pub(super) struct Modelo {
    pub curva: Curva,
    pub tinta: Vec<u8>,
    pub candidatos: usize,
}
fn premul(c: &[u8]) -> [i32; 4] {
    let a = c[3] as i32;
    let f = |i: usize| (c[i] as i32 * a + 127) / 255;
    [f(0), f(1), f(2), a]
}
fn mediana(mut v: Vec<i32>) -> i32 {
    let n = v.len() / 2;
    *v.select_nth_unstable(n).1
}
fn aislar(f: &Foto) -> Result<(Vec<u8>, [u8; 3]), String> {
    let (w, h) = (f.w, f.h);
    if w.min(h) < 48 || w > 24000 || h > 24000 || w * h > 24_000_000 || f.rgba.len() != 4 * w * h {
        return Err(AISLAR.into());
    }
    let orilla: Vec<_> = (0..w)
        .flat_map(|x| [x, (h - 1) * w + x])
        .chain((0..h).flat_map(|y| [y * w, y * w + w - 1]))
        .map(|i| premul(&f.rgba[i * 4..]))
        .collect();
    let bg: [i32; 4] = std::array::from_fn(|k| mediana(orilla.iter().map(|c| c[k]).collect()));
    let contraste = |c: [i32; 4]| {
        (0..4)
            .map(|k| (bg[k] - c[k]).unsigned_abs() as u8)
            .max()
            .unwrap()
    };
    if orilla.iter().filter(|&&c| contraste(c) > 25).count() * 12 > orilla.len() {
        return Err(AISLAR.into());
    }
    let mut hist = [0usize; 256];
    let mut tinta: Vec<u8> = f
        .rgba
        .chunks_exact(4)
        .map(|p| {
            let d = contraste(premul(p));
            hist[d as usize] += 1;
            d
        })
        .collect();
    let mut suma = 0;
    let pico = (1..=255)
        .rev()
        .find(|&i| {
            suma += hist[i];
            suma >= (w * h / 20000).max(32)
        })
        .unwrap_or(0);
    if pico < 32 {
        return Err(AISLAR.into());
    }
    let mut cuantos = 0;
    let mut canales = [[0usize; 256]; 3];
    for (p, px) in tinta.iter_mut().zip(f.rgba.chunks_exact(4)) {
        if usize::from(*p) * 100 >= pico * 98 {
            for i in 0..3 {
                canales[i][px[i] as usize] += 1;
            }
            cuantos += 1u64;
        }
        *p = ((usize::from(*p) * 255 + pico / 2) / pico).min(255) as u8;
    }
    let n = tinta.iter().filter(|&&x| x >= UMBRAL).count();
    if n < w.min(h) / 2 || n * 10 > w * h * 4 {
        return Err(AISLAR.into());
    }
    let color = canales.map(|canal| {
        let mut suma = 0;
        canal
            .iter()
            .position(|&c| {
                suma += c;
                suma > cuantos as usize / 2
            })
            .unwrap_or(0) as u8
    });
    Ok((tinta, color))
}

// Intersecciones subpíxel del isocontorno de cobertura con la retícula.
// El ajuste final usa el tamaño de origen, también en imágenes grandes.
fn limites(t: &[u8], w: usize) -> Result<Vec<V>, String> {
    let mut v = Vec::new();
    for (i, &a) in t.iter().enumerate() {
        let x = i % w;
        let y = i / w;
        for (j, d) in [(i + 1, 0), (i + w, 1)] {
            if j >= t.len() || d == 0 && x + 1 == w {
                continue;
            }
            let b = t[j];
            if (a >= UMBRAL) == (b >= UMBRAL) {
                continue;
            }
            let mut p = [x as f64 + 0.5, y as f64 + 0.5];
            p[d] += (127.5 - a as f64) / (b as f64 - a as f64);
            v.push(p);
            if v.len() > 750000 {
                return Err(AISLAR.into());
            }
        }
    }
    if v.len() < 80 {
        return Err(AISLAR.into());
    }
    Ok(v)
}

fn tinta_central(t: &[u8], w: usize, centro: V) -> bool {
    let (x, y) = (centro[0] as isize, centro[1] as isize);
    (-1..=1).any(|j| {
        (-1..=1).any(|i| {
            t.get(((y + j) * w as isize + x + i) as usize)
                .is_some_and(|&a| a >= UMBRAL)
        })
    })
}
struct Inicio {
    centro: V,
    exterior: f64,
    interior: f64,
    ancho: f64,
    angulos: Vec<(i32, f64)>,
}
fn simetrias(t: &[u8], w: usize, borde: &[V]) -> Result<Inicio, String> {
    let mut centro = [0., 0.];
    let mut masa = 0.;
    for (i, &p) in t.iter().enumerate().filter(|(_, p)| **p > 40) {
        let a = p as f64 / 255.;
        centro[0] += a * ((i % w) as f64 + 0.5);
        centro[1] += a * ((i / w) as f64 + 0.5);
        masa += a;
    }
    centro = centro.map(|p| p / masa);
    let ancho = (8. * masa / (PI * borde.len() as f64)).max(0.6);
    let mut radios: Vec<_> = borde
        .iter()
        .map(|p| {
            let x = p[0] - centro[0];
            let y = p[1] - centro[1];
            ((x * x + y * y).sqrt(), x, y)
        })
        .collect();
    radios.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    let n = radios.len();
    let extremo = radios[n - 1 - n / 1000].0;
    let exterior = extremo - ancho * 0.5;
    let mut interior = radios[n / 1000].0 + ancho * 0.5;
    if exterior < 16. || ancho > exterior * 0.16 || interior > exterior * 0.98 {
        return Err(INCIERTO.into());
    }
    if tinta_central(t, w, centro) || interior < ancho * 2.5 || radios[0].0 <= ancho * 2. {
        interior = 0.;
    }
    // Momentos circulares del anillo exterior. El argumento estima la
    // fase global y su módulo propone órdenes de simetría independientes.
    let mut frecuencias = [(0., 0.); 57];
    let banda = (exterior * 0.006).max(1.2);
    let mut suma = 0.;
    for &(r, x, y) in radios.iter().rev() {
        if r < extremo - banda * 4. {
            break;
        }
        let a = (-(extremo - r).max(0.) / banda).exp();
        let (u, v) = (x / r, y / r);
        let (mut c, mut s) = (a, 0.);
        for f in &mut frecuencias {
            f.0 += c;
            f.1 += s;
            (c, s) = (u * c - v * s, v * c + u * s)
        }
        suma += a;
    }
    let mut opciones: Vec<_> = frecuencias
        .iter()
        .enumerate()
        .skip(2)
        .map(|(i, &(x, y))| {
            (
                (x * x + y * y).sqrt() / suma,
                i as i32,
                y.atan2(x) / i as f64,
            )
        })
        .filter(|m| m.0 > 0.135)
        .collect();
    opciones.sort_by(|a, b| b.0.total_cmp(&a.0));
    if opciones.is_empty() {
        return Err(INCIERTO.into());
    }
    let angulos = opciones
        .into_iter()
        .take(7)
        .map(|(_, n, g)| (n, g))
        .collect();
    Ok(Inicio {
        centro,
        exterior,
        interior,
        ancho,
        angulos,
    })
}

// Transformada de distancia chamfer para descartar combinaciones de frecuencias.
// La rejilla reducida se descarta antes de medir el resultado.
struct Mapa {
    d: Vec<f32>,
    w: usize,
    h: usize,
    z: f64,
}
impl Mapa {
    fn nuevo(t: &[u8], w: usize, h: usize) -> Self {
        let z = (880. / w.max(h) as f64).min(1.);
        let (an, al) = (
            (w as f64 * z).ceil() as usize + 2,
            (h as f64 * z).ceil() as usize + 2,
        );
        let mut d = vec![9999f32; an * al];
        for (i, &a) in t.iter().enumerate().filter(|(_, a)| **a > 64) {
            let x = ((i % w) as f64 * z) as usize + 1;
            let y = ((i / w) as f64 * z) as usize + 1;
            d[y * an + x] = d[y * an + x].min(1. - a as f32 / 255.);
        }
        let diag = std::f32::consts::SQRT_2;
        for i in an + 1..d.len() - an - 1 {
            d[i] = d[i]
                .min(1. + d[i - 1].min(d[i - an]))
                .min(diag + d[i - an - 1].min(d[i - an + 1]));
        }
        for i in (an + 1..d.len() - an - 1).rev() {
            d[i] = d[i]
                .min(1. + d[i + 1].min(d[i + an]))
                .min(diag + d[i + an - 1].min(d[i + an + 1]));
        }
        Self { d, w: an, h: al, z }
    }
    fn distancia(&self, x: f64, y: f64) -> f64 {
        let (x, y) = (x * self.z + 0.5, y * self.z + 0.5);
        if x < 0. || y < 0. || x >= (self.w - 1) as f64 || y >= (self.h - 1) as f64 {
            return 50.;
        }
        let i = x as usize + y as usize * self.w;
        let (a, b) = (x.fract() as f32, y.fract() as f32);
        let linea = |i: usize| self.d[i] * (1. - a) + self.d[i + 1] * a;
        ((1. - b) * linea(i) + b * linea(i + self.w)) as f64
    }
}
fn coprimos(mut a: i32, mut b: i32) -> bool {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a.abs() == 1
}
fn unidades(t: f64, c: &Curva) -> [f64; 4] {
    let (s, u) = (c.giro + t * c.k as f64).sin_cos();
    let (v, w) = (c.giro + t * c.m as f64).sin_cos();
    [u, s, w, v]
}
fn punto(u: [f64; 4], c: &Curva) -> V {
    let a = c.radio / (1. + c.mezcla);
    [
        c.cx + a * (u[0] + c.mezcla * u[2]),
        c.cy + a * (u[1] + c.mezcla * u[3]),
    ]
}
fn candidatos(inicio: &Inicio, mapa: &Mapa, color: [u8; 3]) -> Vec<Curva> {
    let mut lista = vec![];
    for &(n, giro) in &inicio.angulos {
        for k in 1i32..=24 {
            if !coprimos(k, n) {
                continue;
            }
            for m in [k - n, k + n] {
                if m == 0 || m.abs() > 32 {
                    continue;
                }
                let r = inicio.exterior;
                let ri = inicio.interior;
                let mezcla = ((r - ri) / (r + ri)).clamp(0.01, 1.);
                if mezcla == 1. && k > m.abs() {
                    continue;
                }
                let mut c = Curva {
                    cx: inicio.centro[0],
                    cy: inicio.centro[1],
                    radio: r,
                    mezcla,
                    giro,
                    k,
                    m,
                    grosor: inicio.ancho,
                    color,
                    ajuste_inicial: None,
                    banda: None,
                };
                let mut mejor = f64::INFINITY;
                let mut fase = giro;
                let pasos = 1021;
                let puntos: Vec<_> = (0..pasos)
                    .map(|i| {
                        let [x, y] = punto(unidades(i as f64 * TAU / pasos as f64, &c), &c);
                        [x - c.cx, y - c.cy]
                    })
                    .collect();
                for delta in [0., -0.02, 0.02, -0.06, 0.06, -0.14, 0.14] {
                    let ang = delta * TAU / n as f64;
                    let (s, u) = ang.sin_cos();
                    let costo = puntos
                        .iter()
                        .map(|&[x, y]| {
                            mapa.distancia(c.cx + x * u - y * s, c.cy + y * u + x * s)
                                .min(40.)
                        })
                        .sum::<f64>()
                        / pasos as f64;
                    if costo < mejor {
                        mejor = costo;
                        fase = giro + ang;
                    }
                }
                c.giro = fase;
                lista.push((mejor, c));
            }
        }
    }
    lista.sort_by(|a, b| a.0.total_cmp(&b.0));
    lista.into_iter().take(6).map(|(_, c)| c).collect()
}

// Sistema de mínimos cuadrados amortiguado para seis parámetros.
// Se escala el incremento angular por el radio para trabajar en píxeles.
fn resolver(mut a: [[f64; 7]; 6]) -> Option<[f64; 6]> {
    for (i, f) in a.iter_mut().enumerate() {
        f[i] += 0.001;
    }
    for i in 0..6 {
        let j = (i..6).max_by(|&r, &s| a[r][i].abs().total_cmp(&a[s][i].abs()))?;
        a.swap(i, j);
        let piv = a[i][i];
        if piv.abs() < 1e-10 {
            return None;
        }
        for x in &mut a[i] {
            *x /= piv
        }
        let p = a[i];
        for (k, f) in a.iter_mut().enumerate() {
            if k == i {
                continue;
            }
            let d = f[i];
            for h in i..7 {
                f[h] -= d * p[h];
            }
        }
    }
    Some(a.map(|r| r[6]))
}
struct Malla {
    paso: f64,
    izq: f64,
    arriba: f64,
    n: usize,
    celdas: Vec<Vec<usize>>,
    nodos: Vec<(V, [f64; 4])>,
}
impl Malla {
    fn nueva(c: &Curva, fina: bool) -> Self {
        let paso = (c.radio / if fina { 95. } else { 32. })
            .max(c.grosor * 1.2)
            .max(3.);
        let n = (2. * c.radio / paso).ceil() as usize + 6;
        let mut m = Self {
            paso,
            izq: c.cx - c.radio - 3. * paso,
            arriba: c.cy - c.radio - 3. * paso,
            n,
            celdas: vec![vec![]; n * n],
            nodos: vec![],
        };
        // Para una cuerda el error queda acotado por h² max|z''|/8.
        let a = c.radio / (1. + c.mezcla);
        let aceleracion = a * ((c.k * c.k) as f64 + c.mezcla * (c.m * c.m) as f64);
        let velocidad = a * (c.k as f64 + c.mezcla * c.m.abs() as f64);
        let error = if fina { 0.007 } else { 0.085 };
        let muestras = (TAU
            * (aceleracion / (8. * error))
                .sqrt()
                .max(velocidad * 2. / paso))
        .ceil() as usize;
        for j in 0..=muestras {
            let u = unidades(j as f64 * TAU / muestras as f64, c);
            let p = punto(u, c);
            m.nodos.push((p, u));
            if j == 0 {
                continue;
            }
            let q = m.nodos[j - 1].0;
            let (x, y) = m.celda([(q[0] + p[0]) * 0.5, (q[1] + p[1]) * 0.5]);
            m.celdas[y * n + x].push(j - 1);
        }
        m
    }
    fn celda(&self, p: V) -> (usize, usize) {
        (
            ((p[0] - self.izq) / self.paso) as usize,
            ((p[1] - self.arriba) / self.paso) as usize,
        )
    }
    fn cercana(&self, p: V) -> Option<(V, [f64; 4], f64)> {
        let (x, y) = self.celda(p);
        if x < 1 || y < 1 || x >= self.n - 1 || y >= self.n - 1 {
            return None;
        }
        let mut mejor = self.paso * self.paso;
        let mut hit = None;
        for fila in y - 1..=y + 1 {
            for celda in &self.celdas[fila * self.n + x - 1..=fila * self.n + x + 1] {
                for &j in celda {
                    let a = self.nodos[j].0;
                    let b = self.nodos[j + 1].0;
                    let (u, v) = (b[0] - a[0], b[1] - a[1]);
                    let (r, s) = (p[0] - a[0], p[1] - a[1]);
                    let t = ((r * u + s * v) / (u * u + v * v).max(1e-18)).clamp(0., 1.);
                    let d = (r - t * u).powi(2) + (s - t * v).powi(2);
                    if d < mejor {
                        mejor = d;
                        hit = Some((j, t, [r - t * u, s - t * v]));
                    }
                }
            }
        }
        let (j, t, v) = hit?;
        let u = std::array::from_fn(|k| self.nodos[j].1[k] * (1. - t) + self.nodos[j + 1].1[k] * t);
        Some((v, u, mejor.sqrt()))
    }
}

// Gauss-Newton robusto sobre los dos lados visibles del trazo. En un cruce
// sólo la rama más próxima delimita la unión de los trazos.
fn refinar(c: &mut Curva, borde: &[V], fina: bool) -> f64 {
    let salto = (borde.len() / if fina { 32000 } else { 2600 }).max(1);
    let lim = (c.grosor * 0.6).max(0.8);
    let mut costo = 1e10;
    for _ in 0..if fina { 10 } else { 5 } {
        let mapa = Malla::nueva(c, fina);
        let mut a = [[0.; 7]; 6];
        let mut cuenta = 0;
        costo = 0.;
        for &p in borde.iter().step_by(salto) {
            cuenta += 1;
            let Some(([vx, vy], [u, v, s, t], d)) = mapa.cercana(p) else {
                costo += 4. * lim;
                continue;
            };
            let res = d - 0.5 * c.grosor;
            costo += res.abs().min(4. * lim);
            if d < 1e-8 {
                continue;
            }
            let (nx, ny) = (vx / d, vy / d);
            let j = [
                nx,
                ny,
                nx * u + ny * v,
                nx * s + ny * t,
                ((p[0] - c.cx) * ny - (p[1] - c.cy) * nx) / c.radio,
                1.,
                res,
            ];
            let peso = 1. / (1. + (res / lim).powi(2));
            for i in 0..6 {
                for k in i..7 {
                    a[i][k] += j[i] * peso * j[k];
                }
            }
        }
        costo /= cuenta as f64;
        for i in 0..6 {
            for k in 0..i {
                a[i][k] = a[k][i];
            }
        }
        let Some(d) = resolver(a) else { break };
        let max = d.iter().copied().map(f64::abs).fold(0., f64::max);
        if max < 0.0003 {
            break;
        }
        let factor = (mapa.paso * 0.8 / max).min(1.);
        let [dx, dy, da, db, dg, dh] = d.map(|x| x * factor);
        let r = c.radio / (1. + c.mezcla);
        let ra = r + da;
        let rb = r * c.mezcla + db;
        if ra <= 0. || rb <= 0. {
            break;
        }
        c.cx += dx;
        c.cy += dy;
        c.giro += dg / c.radio;
        c.radio = ra + rb;
        c.mezcla = (rb / ra).clamp(0.01, 1.);
        c.grosor = (c.grosor + 2. * dh).clamp(0.3, lim * 3.0);
    }
    costo
}
// Separa anotaciones desconectadas de una curva continua. Unicamente
// se eliminan del ajuste componentes pequeños si predomina uno claramente.
fn aislar_principal(t: &mut std::borrow::Cow<'_, [u8]>, w: usize) {
    let total = t.iter().filter(|&&p| p >= 24).count();
    if !(100..=2_500_000).contains(&total) {
        return;
    }
    let mut vistos = vec![false; t.len()];
    let mut grupo = Vec::new();
    for inicio in 0..t.len() {
        if t[inicio] < 24 || vistos[inicio] {
            continue;
        }
        grupo.clear();
        grupo.push(inicio);
        vistos[inicio] = true;
        let mut k = 0;
        while k < grupo.len() {
            let i = grupo[k];
            k += 1;
            let x = i % w;
            for y in (i / w).saturating_sub(1)..=(i / w + 1).min(t.len() / w - 1) {
                for a in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                    let j = y * w + a;
                    if !vistos[j] && t[j] >= 24 {
                        vistos[j] = true;
                        grupo.push(j);
                    }
                }
            }
        }
        if grupo.len() == total {
            return;
        }
        if grupo.len() * 5 > total * 4 {
            vistos.fill(false);
            for i in grupo {
                vistos[i] = true;
            }
            for (b, p) in vistos.into_iter().zip(t.to_mut()) {
                if !b && *p >= 24 {
                    *p = 0
                }
            }
            return;
        }
    }
}
pub(super) fn ajustar(f: &Foto) -> Result<Modelo, String> {
    let (tinta, color) = aislar(f)?;
    // Los ejes y marcadores de otro color pueden sesgar el centro y los
    // radios del motivo. Se excluyen sólo del ajuste, nunca de las métricas.
    let transparente = f
        .rgba
        .chunks_exact(4)
        .take(f.w)
        .filter(|p| p[3] < 8)
        .count()
        > f.w / 2;
    let mut mascara = std::borrow::Cow::Borrowed(tinta.as_slice());
    if transparente {
        for (i, px) in f.rgba.chunks_exact(4).enumerate() {
            if px[3] > 16 && (0..3).any(|j| px[j].abs_diff(color[j]) > 38) {
                mascara.to_mut()[i] = 0;
            }
        }
    }
    aislar_principal(&mut mascara, f.w);
    let borde = limites(&mascara, f.w)?;
    let inicio = simetrias(&mascara, f.w, &borde)?;
    let mapa = Mapa::nuevo(&mascara, f.w, f.h);
    let lista = candidatos(&inicio, &mapa, color);
    let n = lista.len();
    let mut resultados: Vec<_> = lista
        .into_iter()
        .map(|mut c| {
            let err = refinar(&mut c, &borde, false);
            (err, c)
        })
        .collect();
    resultados.sort_by(|a, b| a.0.total_cmp(&b.0));
    let Some((_, mut curva)) = resultados.into_iter().next() else {
        return Err(INCIERTO.into());
    };
    let error = refinar(&mut curva, &borde, true);
    curva.validar(f.w as f32, f.h as f32)?;
    if error > 0.65 * curva.grosor.max(1.0) {
        return Err(INCIERTO.into());
    }
    Ok(Modelo {
        curva,
        tinta,
        candidatos: n,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rechaza_entradas_incompletas() {
        for (w, h) in [(0, 0), (32, 32), (128, 128), (usize::MAX, 100)] {
            assert!(ajustar(&Foto { w, h, rgba: vec![] }).is_err());
        }
    }
    #[test]
    fn sistema_con_pivoteo() {
        let mut a = [[0.; 7]; 6];
        for i in 0..6 {
            a[i][i] = 100.;
            a[i][6] = 100. * (i + 1) as f64;
        }
        a.swap(2, 5);
        let r = resolver(a).unwrap();
        assert!(
            r.iter()
                .enumerate()
                .all(|(i, &x)| (x - (i + 1) as f64).abs() < 0.0001)
        );
    }
    #[test]
    fn periodicidad() {
        assert!(coprimos(5, -8) && coprimos(1, 2) && !coprimos(6, 15));
    }
}
