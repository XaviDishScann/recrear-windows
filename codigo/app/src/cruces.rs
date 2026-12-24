//! Hipótesis geométricas para detectar oclusiones en trazos curvos.
use std::f64::consts::{PI, TAU};
type V = [f64; 2];
fn sum(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1]]
}
fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1]]
}
fn mul(a: V, t: f64) -> V {
    [a[0] * t, a[1] * t]
}
fn punto(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn giro(a: V) -> V {
    [-a[1], a[0]]
}
fn norm(a: V) -> f64 {
    punto(a, a).sqrt()
}
fn angulo(t: f64) -> V {
    let (s, c) = t.sin_cos();
    [c, s]
}
#[derive(Clone, Copy, Default)]
struct Tensor {
    xx: f32,
    xy: f32,
    yy: f32,
}
struct Campo {
    w: usize,
    h: usize,
    t: Vec<Tensor>,
}
impl Campo {
    fn nuevo(rgba: &[u8], w: usize, h: usize) -> Self {
        let n = w * h;
        let mut t = vec![Tensor::default(); n];
        let mut f: Vec<[i32; 4]> = rgba
            .chunks_exact(4)
            .map(|p| {
                let a = i32::from(p[3]);
                let val = |k: usize| (i32::from(p[k]) * a + 127) / 255;
                [val(0), val(1), val(2), a]
            })
            .collect();
        let mut tmp = f.clone();
        for _ in 0..2 {
            for (paso, len) in [(1, w), (w, h)] {
                for i in 0..n {
                    let x = i / paso % len;
                    let a = if x > 0 { i - paso } else { i };
                    let b = if x + 1 < len { i + paso } else { i };
                    for c in 0..4 {
                        tmp[i][c] = (f[a][c] + 2 * f[i][c] + f[b][c] + 2) / 4;
                    }
                }
                std::mem::swap(&mut f, &mut tmp);
            }
        }
        drop(tmp);
        // Tensor multicanal de las primeras y segundas derivadas. Una línea
        // delgada da evidencia aunque sus dos caras tengan el mismo color.
        for y in 2..h - 2 {
            for x in 2..w - 2 {
                let i = y * w + x;
                let (mut xx, mut xy, mut yy) = (0., 0., 0.);
                for c in 0..4 {
                    let p = |ix: usize| f[ix][c] as f32;
                    let gx = p(i + 2) - p(i - 2);
                    let gy = p(i + 2 * w) - p(i - 2 * w);
                    let hxx = p(i + 2) + p(i - 2) - 2. * p(i);
                    let hyy = p(i + 2 * w) + p(i - 2 * w) - 2. * p(i);
                    let hxy = 0.25
                        * (p(i + 2 + 2 * w) + p(i - 2 - 2 * w)
                            - p(i + 2 - 2 * w)
                            - p(i - 2 + 2 * w));
                    xx += gx * gx + hxx * hxx + hxy * hxy;
                    yy += gy * gy + hyy * hyy + hxy * hxy;
                    xy += gx * gy + hxy * (hxx + hyy);
                }
                let k = 1. / (xx + yy + 3. * 24. * 24.);
                t[i] = Tensor {
                    xx: xx * k,
                    xy: xy * k,
                    yy: yy * k,
                };
            }
        }
        Self { w, h, t }
    }
    #[inline(always)]
    fn val(&self, p: V, n: V) -> f64 {
        let (x, y) = ((p[0] + 0.5) as usize, (p[1] + 0.5) as usize);
        if p[0] < -0.5 || p[1] < -0.5 || x >= self.w || y >= self.h {
            return 0.;
        }
        let a = self.t[y * self.w + x];
        let (u, v) = (n[0] as f32, n[1] as f32);
        let s = (a.xx - a.yy) * (u * u - v * v) + 4. * a.xy * u * v;
        f64::from(s)
    }
    fn fino(&self, p: V, n: V) -> f64 {
        let (x, y) = (p[0].floor(), p[1].floor());
        let (u, v) = (p[0] - x, p[1] - y);
        let l = |t| self.val([x, t], n) * (1. - u) + self.val([x + 1., t], n) * u;
        l(y) * (1. - v) + l(y + 1.) * v
    }
}

#[derive(Clone, Copy, Debug)]
struct Disco {
    o: V,
    r: f64,
    cal: f64,
}
fn afinar<const N: usize>(
    mut c: [f64; N],
    mut paso: [f64; N],
    niveles: usize,
    f: impl Fn([f64; N]) -> f64,
) -> ([f64; N], f64) {
    let mut mejor = f(c);
    for _ in 0..niveles {
        for _ in 0..8 {
            let previo = mejor;
            for i in 0..N {
                let origen = c;
                for s in [-1., 1.] {
                    let mut p = origen;
                    p[i] += s * paso[i];
                    let v = f(p);
                    if v > mejor {
                        mejor = v;
                        c = p;
                    }
                }
            }
            if mejor == previo {
                break;
            }
        }
        for v in &mut paso {
            *v *= 0.5;
        }
    }
    (c, mejor)
}

fn discos(c: &Campo, limite: usize) -> Vec<Disco> {
    let dirs: Vec<V> = (0..128).map(|i| angulo(TAU * i as f64 / 128.)).collect();
    let mut lista = vec![];
    let mut paso = 1;
    while paso * 16 <= c.w.min(c.h) {
        // Acumulador de centros por radio. Cada muestra vota a lo largo de
        // la dirección propia principal del tensor. Sin muestreo aleatorio.
        let (w, h) = (c.w.div_ceil(paso), c.h.div_ceil(paso));
        let mut votos = vec![0i32; w * h];
        let mut muestras = Vec::new();
        for y in (2..c.h - 2).step_by(paso) {
            for x in (2..c.w - 2).step_by(paso) {
                let m = c.t[y * c.w + x];
                let a = m.xx - m.yy;
                let b = 2. * m.xy;
                let valor = (a * a + b * b).sqrt();
                if valor < 0.18 {
                    continue;
                }
                let dir = angulo(0.5 * f64::from(b).atan2(f64::from(a)));
                muestras.push((x / paso, y / paso, dir, (valor * 255.) as i32));
            }
        }
        for r in 8..16 {
            if r * paso * 2 > c.w.min(c.h) {
                break;
            }
            votos.fill(0);
            for &(x, y, u, p) in &muestras {
                let dx = (u[0] * r as f64).round() as isize;
                let dy = (u[1] * r as f64).round() as isize;
                for s in [-1, 1] {
                    let a = (x as isize + s * dx) as usize;
                    let b = (y as isize + s * dy) as usize;
                    if a < w && b < h {
                        votos[b * w + a] += p;
                    }
                }
            }
            let mut candidatos = vec![];
            for y in r..h.saturating_sub(r) {
                for x in r..w.saturating_sub(r) {
                    let i = y * w + x;
                    if votos[i] < 300 {
                        continue;
                    }
                    let v = |i| votos[i - 1] + 2 * votos[i] + votos[i + 1];
                    let q = v(i - w) + 2 * v(i) + v(i + w);
                    candidatos.push((q, i));
                }
            }
            candidatos.sort_unstable_by(|a, b| b.cmp(a));
            let mut cnt = 0;
            for (_, i) in candidatos.into_iter().take(160) {
                let o = [((i % w) * paso) as f64, ((i / w) * paso) as f64];
                let radio = (r * paso) as f64;
                let f = |[x, y, r]: [f64; 3]| {
                    let mut s = 0.;
                    for &d in dirs.iter().step_by(4) {
                        s += c.val(sum([x, y], mul(d, r)), d);
                    }
                    s / 32.
                };
                let ([x, y, rr], cal) = afinar([o[0], o[1], radio], [paso as f64 * 0.5; 3], 3, f);
                if cal > 0.19 && rr > 7. {
                    lista.push(Disco {
                        o: [x, y],
                        r: rr,
                        cal,
                    });
                    cnt += 1;
                }
                if cnt > 32 {
                    break;
                }
            }
        }
        paso *= 2;
    }
    for d in &mut lista {
        let f = |[x, y, r]: [f64; 3]| {
            dirs.iter()
                .map(|&v| c.fino(sum([x, y], mul(v, r)), v))
                .sum::<f64>()
                / dirs.len() as f64
        };
        let ([x, y, r], cal) = afinar([d.o[0], d.o[1], d.r], [1.; 3], 5, f);
        *d = Disco { o: [x, y], r, cal };
    }
    let punt = |d: &Disco| d.cal * d.r.sqrt();
    lista.sort_by(|a, b| punt(b).total_cmp(&punt(a)));
    let mut res: Vec<Disco> = vec![];
    for d in lista {
        if d.cal >= 0.18
            && d.r >= 8.
            && !res.iter().any(|m| norm(sub(d.o, m.o)) < m.r.max(d.r) * 0.5)
        {
            // El máximo local del acumulador puede variar si un recorte
            // desplaza la rejilla de submuestreo. Se exploran las fases de
            // medio píxel en los tres parámetros desde una base entera.
            let [x, y] = d.o.map(f64::round);
            let radio = d.r.round();
            let f = |[a, b, r]: [f64; 3]| {
                dirs.iter()
                    .map(|&v| c.fino(sum([a, b], mul(v, r)), v))
                    .sum::<f64>()
                    / dirs.len() as f64
            };
            let mut mejor = Disco {
                cal: f64::NEG_INFINITY,
                ..d
            };
            for i in -2..=2 {
                for j in -2..=2 {
                    for k in -2..=2 {
                        let ini = [
                            x + j as f64 * 0.5,
                            y + i as f64 * 0.5,
                            radio + k as f64 * 0.5,
                        ];
                        let ([a, b, r], cal) = afinar(ini, [1.; 3], 5, f);
                        if cal > mejor.cal {
                            mejor = Disco { o: [a, b], r, cal };
                        }
                    }
                }
            }
            res.push(if mejor.cal + 0.003 >= d.cal { mejor } else { d });
            if res.len() == limite {
                break;
            }
        }
    }
    res
}
#[derive(Clone, Copy, Debug)]
struct Elipse {
    o: V,
    u: V,
    a: f64,
    b: f64,
}
impl Elipse {
    fn en(&self, x: f64, y: f64) -> V {
        sum(self.o, sum(mul(self.u, x), mul(giro(self.u), y)))
    }
    fn coordenadas(&self, p: V) -> V {
        let q = sub(p, self.o);
        [punto(q, self.u) / self.a, punto(q, giro(self.u)) / self.b]
    }
}
#[derive(Clone, Copy, Debug)]
struct Cruce {
    d: Disco,
    e: Elipse,
    i: Elipse,
    cal: f64,
}

// Semillas de posición, orientación y curvatura en el interior del disco.
fn tangentes(c: &Campo, d: Disco) -> Vec<(f64, f64)> {
    let mut candidatos = vec![];
    let pasos = (d.r * PI).round().clamp(90., 360.) as usize;
    for j in 0..pasos {
        let t = j as f64 * TAU / pasos as f64;
        let u = angulo(t);
        let v = giro(u);
        for k in (1..=(d.r * 0.89) as usize).step_by((d.r / 160.).ceil() as usize) {
            let o = sum(d.o, mul(v, k as f64));
            for curva in [0., 0.125, 0.25] {
                let mut suma = 0.;
                for i in -12..=12 {
                    let x = i as f64 * 0.055;
                    let p = sum(o, sum(mul(u, d.r * x), mul(v, -curva * d.r * x * x)));
                    let n = sum(v, mul(u, 2. * curva * x));
                    suma += c.val(p, n) / punto(n, n);
                }
                candidatos.push((suma, t, k as f64));
            }
        }
    }
    candidatos.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut mejores: Vec<(f64, f64)> = vec![];
    for (s, t, z) in candidatos {
        if s < 25. * 0.24 || mejores.len() == 18 {
            break;
        }
        if !mejores
            .iter()
            .any(|&(a, b)| (a - t).cos() > 0.992 && (b - z).abs() < d.r * 0.11)
        {
            mejores.push((t, z));
        }
    }
    mejores
}

// Dos tramos de la curva que pasa por delante y dos de la que queda
// detrás. Se excluyen las muestras que el cuerpo ocultaría por geometría.
fn arcos(c: &Campo, d: Disco, e: Elipse, muestra: &[V], fino: bool) -> [f64; 3] {
    let v = giro(e.u);
    let mut suma = [0.; 3];
    let mut num = [0; 3];
    for &[x, y] in muestra {
        let p = e.en(e.a * x, e.b * y);
        let q = sub(p, d.o);
        let dentro = punto(q, q) < d.r * d.r;
        if y < 0. && dentro {
            continue;
        }
        let k = if dentro {
            0
        } else if x > 0. {
            1
        } else {
            2
        };
        let n = sum(mul(e.u, e.b * x), mul(v, e.a * y));
        let f = if fino { c.fino(p, n) } else { c.val(p, n) };
        suma[k] += f / punto(n, n);
        num[k] += 1;
    }
    std::array::from_fn(|i| suma[i] / (num[i].max((muestra.len() / 14).max(1)) as f64))
}
fn nota(s: [f64; 3]) -> f64 {
    0.4 * s[0] + 0.3 * (s[1] + s[2])
}
fn curva(d: Disco, [t, h, v, a, b]: [f64; 5]) -> Elipse {
    let u = angulo(t);
    Elipse {
        o: sum(d.o, sum(mul(u, h), mul(giro(u), v))),
        u,
        a,
        b,
    }
}

// Primero se puntúan arcos cortos. El refinamiento subpíxel se reserva
// para los mejores candidatos y exige que la elipse interior quede anidada.
fn buscar(c: &Campo, d: Disco) -> Option<Cruce> {
    let r = d.r;
    let direcciones = |n: usize| {
        (0..n)
            .map(|i| angulo(TAU * (i as f64 + 0.5) / n as f64))
            .collect::<Vec<_>>()
    };
    let corta = direcciones(48);
    let media = direcciones(112);
    let larga = direcciones(360);
    let mut todos = vec![];
    for (t, z) in tangentes(c, d) {
        let mut grupo = vec![];
        for i in -5..=5 {
            let v = i as f64 * r * 0.05;
            let b = z - v;
            if !(r * 0.075..r * 1.1).contains(&b) {
                continue;
            }
            for j in -3..=3 {
                let h = j as f64 * r * 0.085;
                for l in 1..=32 {
                    let a = r * (1. + l as f64 * 0.08);
                    let q = [t, h, v, a, b];
                    let s = nota(arcos(c, d, curva(d, q), &corta, false));
                    if s > 0.18 {
                        grupo.push((s, q));
                    }
                }
            }
        }
        grupo.sort_by(|a, b| b.0.total_cmp(&a.0));
        todos.extend(grupo.into_iter().take(18));
    }
    todos.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut candidatos = vec![];
    for (_, q) in todos.into_iter().take(180) {
        let f = |v: [f64; 5]| {
            if v[3] < r
                || v[4] < r * 0.06
                || v[3] > 4. * r
                || v[1].abs() > r * 0.45
                || v[2].abs() > r * 0.5
            {
                return -1.;
            }
            nota(arcos(c, d, curva(d, v), &media, false))
        };
        let (p, cal) = afinar(q, [0.025, r * 0.06, r * 0.04, r * 0.04, r * 0.04], 4, f);
        if cal > 0.23 {
            candidatos.push((cal, p));
        }
    }
    candidatos.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut lista = vec![];
    let mut vistos = Vec::<[f64; 5]>::new();
    for (_, p) in candidatos {
        if vistos.iter().any(|q| {
            (p[0] - q[0]).cos() > 0.9997
                && (p[3] - q[3]).abs() < r * 0.06
                && (p[4] - q[4]).abs() + (p[2] - q[2]).abs() < r * 0.07
        }) {
            continue;
        }
        vistos.push(p);
        let f = |v: [f64; 5]| {
            if v[3] < r
                || v[4] < r * 0.06
                || v[3] > 4. * r
                || v[1].abs() > r * 0.45
                || v[2].abs() > r * 0.5
            {
                return -1.;
            }
            nota(arcos(c, d, curva(d, v), &larga, true))
        };
        let (p, cal) = afinar(p, [0.015, r * 0.03, r * 0.03, r * 0.03, r * 0.03], 6, f);
        let e = curva(d, p);
        lista.push((cal, e));
        if lista.len() > 68 {
            break;
        }
    }
    let mut mejor = None;
    let mut cal = 0.;
    for &(s, e) in &lista {
        for &(j, i) in &lista {
            if e.a <= i.a || e.b <= i.b || punto(e.u, i.u) < 0.99 {
                continue;
            }
            let ca = norm(sub(e.o, i.o)) / r;
            let dist = e.b - i.b + punto(sub(e.o, i.o), giro(e.u));
            if ca > 0.45 || dist < 3.0 || e.a - i.a < 3. {
                continue;
            }
            if corta.iter().any(|&[x, y]| {
                let q = e.coordenadas(i.en(i.a * x, i.b * y));
                punto(q, q) > 1.02
            }) {
                continue;
            }
            let amplitud = (e.a * e.b - i.a * i.b) / (d.r * d.r);
            let forma = (e.b / e.a - i.b / i.a).abs();
            let val = (s + j) * 0.4 + 0.2 * s.min(j) - ca * 0.16 - forma * 0.5
                + 0.1 * amplitud.min(2.).sqrt();
            if val > cal {
                cal = val;
                mejor = Some(Cruce { d, e, i, cal });
            }
        }
    }
    mejor
}
fn codigo(p: V, cr: Cruce) -> u8 {
    let q = sub(p, cr.d.o);
    let dentro = punto(q, q) <= cr.d.r * cr.d.r;
    let v = cr.e.coordenadas(p);
    let m = punto(v, v);
    let j = cr.i.coordenadas(p);
    if m <= 1. && punto(j, j) > 1. && (!dentro || v[1] >= 0.) {
        2
    } else if dentro {
        1
    } else {
        0
    }
}
type C = [f64; 3];
struct Color<'a> {
    src: &'a [u8],
    w: usize,
    h: usize,
}
impl Color<'_> {
    fn color(&self, p: V) -> C {
        let x = p[0].clamp(0., (self.w - 1) as f64);
        let y = p[1].clamp(0., (self.h - 1) as f64);
        let (ix, iy) = ((x as usize).min(self.w - 2), (y as usize).min(self.h - 2));
        let i = (self.w * iy + ix) * 4;
        let (u, v) = (x - ix as f64, y - iy as f64);
        std::array::from_fn(|k| {
            let rgb =
                |j: usize| f64::from(self.src[j + k]) * f64::from(self.src[j + 3]) * (1. / 255.);
            let lerp = |j| rgb(j) * (1. - u) + rgb(j + 4) * u;
            lerp(i) * (1. - v) + lerp(i + 4 * self.w) * v
        })
    }
}
fn evidencia(im: &Color, d: Disco, e: Elipse, dirs: &[V]) -> f64 {
    let mut total = 0.;
    let mut num = 0;
    for g in dirs.chunks(8) {
        let mut s = [[0.; 3]; 3];
        let mut n = 0;
        for &[x, y] in g {
            let p = e.en(e.a * x, e.b * y);
            let q = sub(p, d.o);
            if y < 0. && punto(q, q) < d.r * d.r {
                continue;
            }
            let normal = sum(mul(e.u, e.b * x), mul(giro(e.u), e.a * y));
            let ofs = mul(normal, 2.5 / norm(normal));
            for (t, k) in [sub(p, ofs), p, sum(p, ofs)].into_iter().enumerate() {
                let c = im.color(k);
                for l in 0..3 {
                    s[t][l] += c[l];
                }
            }
            n += 1;
        }
        if n == 0 {
            continue;
        }
        let mut grad = 0.;
        let mut cresta = 0.;
        for j in 0..3 {
            grad += (s[0][j] - s[2][j]).powi(2);
            cresta += (s[0][j] + s[2][j] - 2. * s[1][j]).powi(2);
        }
        let g = (grad + (cresta * 0.75)).sqrt() / n as f64;
        total += n as f64 * g / (g + 64.);
        num += n;
    }
    total / num.max(1) as f64
}
// El perfil RGB distingue cambios de material de crestas delgadas.
fn pulir(im: &Color, cr: Cruce) -> Cruce {
    let d = cr.d;
    let a = cr.e;
    let dirs: Vec<V> = (0..768)
        .map(|j| angulo(TAU * (j as f64 + 0.5) / 768.))
        .collect();
    let refinar = |e: Elipse| {
        let f = |[x, y, t, a, b]: [f64; 5]| {
            if (x - e.o[0]).abs().max((y - e.o[1]).abs()) > 0.2 * d.r
                || (a - e.a).abs() > 0.2 * e.a
                || (b - e.b).abs() > 0.3 * e.b
                || b < 2.
            {
                return -1.;
            }
            evidencia(
                im,
                d,
                Elipse {
                    o: [x, y],
                    u: angulo(t),
                    a,
                    b,
                },
                &dirs,
            )
        };
        let t = e.u[1].atan2(e.u[0]);
        let ini = [e.o[0], e.o[1], t, e.a, e.b];
        let ([x, y, t, a, b], _) = afinar(ini, [2., 2., 0.02, 4., 2.], 6, f);
        Elipse {
            o: [x, y],
            u: angulo(t),
            a,
            b,
        }
    };
    Cruce {
        e: refinar(a),
        i: refinar(cr.i),
        ..cr
    }
}

fn croma(c: C) -> C {
    let l = (c[0] + c[1] + c[2]) / 3.;
    c.map(|x| x - l)
}
fn dot(a: C, b: C) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
#[derive(Clone, Copy, Debug)]
struct Caja {
    x: usize,
    y: usize,
    r: usize,
    b: usize,
}
impl Caja {
    fn ancho(self) -> usize {
        self.r - self.x
    }
    fn alto(self) -> usize {
        self.b - self.y
    }
    fn punto(self, i: usize) -> V {
        [
            (self.x + i % self.ancho()) as f64,
            (self.y + i / self.ancho()) as f64,
        ]
    }
    fn contiene(self, p: V) -> bool {
        (self.x..self.r).contains(&(p[0] as usize)) && (self.y..self.b).contains(&(p[1] as usize))
    }
}
fn limites(im: &Color, cr: Cruce) -> Caja {
    let e = cr.e;
    let margen = (cr.d.r * 0.35).ceil().max(6.);
    let eje = |k: usize, l: usize| {
        let w = (e.a * e.u[k]).hypot(e.b * e.u[1 - k]);
        let a = (e.o[k] - w).min(cr.d.o[k] - cr.d.r);
        let b = (e.o[k] + w).max(cr.d.o[k] + cr.d.r);
        ((a - margen) as usize, ((b + margen).ceil() as usize).min(l))
    };
    let (x, r) = eje(0, im.w);
    let (y, b) = eje(1, im.h);
    Caja { x, y, r, b }
}
// Apertura y cierre separables para agrupar superficies continuas sin
// proyectar su color sobre el contorno del objeto.
fn morf(m: &mut Vec<bool>, w: usize, radio: usize, dilatar: bool) {
    let mut v = vec![false; m.len()];
    for (paso, len) in [(1, w), (w, m.len() / w)] {
        for (i, a) in v.iter_mut().enumerate() {
            let j = i / paso % len;
            let r = if dilatar {
                (i - j.min(radio) * paso)..=(i + (len - j - 1).min(radio) * paso)
            } else {
                if j < radio || j + radio >= len {
                    *a = false;
                    continue;
                }
                i - radio * paso..=i + radio * paso
            };
            *a = r.step_by(paso).any(|k| m[k] == dilatar) == dilatar;
        }
        std::mem::swap(m, &mut v);
    }
}
fn rectangulos(mut mask: Vec<bool>, roi: Caja, r: f64) -> Vec<Caja> {
    let w = roi.ancho();
    let mut result = Vec::new();
    morf(&mut mask, w, 1, false);
    morf(&mut mask, w, 1, true);
    morf(&mut mask, w, 2, true);
    morf(&mut mask, w, 2, false);
    let mut cola = vec![];
    for i in 0..mask.len() {
        if !mask[i] {
            continue;
        }
        mask[i] = false;
        cola.clear();
        cola.push(i);
        let (mut x, mut y, mut a, mut b) = (w, roi.alto(), 0, 0);
        let mut j = 0;
        while j < cola.len() {
            let p = cola[j];
            j += 1;
            x = x.min(p % w);
            a = a.max(p % w);
            y = y.min(p / w);
            b = b.max(p / w);
            // El cierre deja un margen vacío.
            for t in [p - 1, p + 1, p - w, p + w] {
                if mask[t] {
                    mask[t] = false;
                    cola.push(t);
                }
            }
        }
        if (cola.len() as f64) < 0.08 * r * r
            || (a - x).min(b - y) < 5
            || cola.len() * 5 < (a - x + 1) * (b - y + 1) * 3
        {
            continue;
        }
        let mut sx = vec![0; w];
        let mut sy = vec![0; roi.alto()];
        for &p in &cola {
            sx[p % w] += 1;
            sy[p / w] += 1;
        }
        let limite = |s: &[usize], ancho| {
            let ok = |v: &usize| *v * 5 >= ancho;
            Some((s.iter().position(ok)?, s.iter().rposition(ok)? + 1))
        };
        if let (Some((x0, x1)), Some((y0, y1))) = (limite(&sx, b - y + 1), limite(&sy, a - x + 1)) {
            result.push(Caja {
                x: roi.x + x0,
                y: roi.y + y0,
                r: roi.x + x1,
                b: roi.y + y1,
            });
        }
    }
    result
}
fn oclusiones(im: &Color, cr: Cruce, roi: Caja) -> Vec<Caja> {
    let cnt = roi.ancho() * roi.alto();
    let mut dir = [0.; 3];
    let mut num = 0.;
    for i in 0..cnt {
        let p = roi.punto(i);
        if norm(sub(p, cr.d.o)) > cr.d.r {
            continue;
        }
        let q = croma(im.color(p));
        let mag = dot(q, q).sqrt().max(16.);
        for k in 0..3 {
            dir[k] += q[k] / mag
        }
        num += 1.;
    }
    let l = dot(dir, dir).sqrt();
    if l <= num * 0.22 {
        return vec![];
    }
    dir = dir.map(|v| v / l);
    let mut liso = vec![false; cnt];
    let mut opuesto = vec![false; cnt];
    for i in 0..cnt {
        let p = roi.punto(i);
        let mut m = [0.; 3];
        let mut s = [0.; 3];
        for y in -1..=1 {
            for x in -1..=1 {
                let c = im.color(sum(p, [x as f64, y as f64]));
                for k in 0..3 {
                    m[k] += c[k] / 9.;
                    s[k] += c[k] * c[k] / 9.;
                }
            }
        }
        let var = (0..3)
            .map(|k| (s[k] - m[k] * m[k]).abs().sqrt())
            .sum::<f64>()
            / 3.;
        let c = im.color(p);
        let amp = c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2]);
        let proj = dot(m, dir);
        liso[i] = var < 14. && amp > 9. && proj < 16.;
        opuesto[i] = proj < -46.;
    }
    let mut rects = rectangulos(liso, roi, cr.d.r);
    rects.extend(rectangulos(opuesto, roi, cr.d.r));
    for lado in [-1., 1.] {
        if let Some(c) = recorte(im, cr, roi, dir, lado, &rects) {
            rects.extend(costura(im, cr, roi, c, dir));
        }
    }
    rects
}

fn recorte(im: &Color, cr: Cruce, zona: Caja, dir: C, lado: f64, previas: &[Caja]) -> Option<Caja> {
    let long = cr.d.r;
    let radio = (long * 0.14).round().max(3.) as usize;
    let dims = [zona.ancho(), zona.alto()];
    let mut vals = dims.map(|n| vec![(0., 0usize); n]);
    for i in 0..zona.ancho() * zona.alto() {
        let p = zona.punto(i);
        let v = cr.e.coordenadas(p);
        if previas.iter().any(|c| c.contiene(p))
            || v[0] * lado <= 0.
            || punto(v, v) > 1.
            || norm(sub(p, cr.d.o)) < long
            || codigo(p, cr) != 2
        {
            continue;
        }
        let q = dot(dir, im.color(p)).clamp(-64., 64.);
        for (k, x) in [i % zona.ancho(), i / zona.ancho()].into_iter().enumerate() {
            vals[k][x].0 += q;
            vals[k][x].1 += 1;
        }
    }
    let mut mejor = 0.;
    let mut limite = None;
    for k in 0..2 {
        let datos = &vals[k];
        let n = datos.len();
        if n <= 2 * radio {
            continue;
        }
        let rev = cr.e.u[k] * lado < 0.;
        let mut acum = vec![(0., 0usize); n + 1];
        for j in 0..n {
            let (s, c) = datos[if rev { n - 1 - j } else { j }];
            acum[j + 1] = (acum[j].0 + s, acum[j].1 + c);
        }
        let media = |i: usize, j: usize| {
            let (s, num) = (acum[j].0 - acum[i].0, acum[j].1 - acum[i].1);
            (s / num.max(1) as f64, num)
        };
        for j in radio..n - radio {
            let (a, na) = media(j - radio, j);
            let (b, nb) = media(j, j + radio);
            if na.min(nb) < 2 * radio * radio || a < 16. || b > 10. || a - b < 12. {
                continue;
            }
            let (fin, nf) = media(j + radio, n);
            if fin > 3. || nf < radio * radio {
                continue;
            }
            let coord = if rev { n - j } else { j };
            let origen = if k == 0 { zona.x } else { zona.y };
            let corte = origen + coord;
            if (cr.d.o[k] - corte as f64).abs() < long + 1. {
                continue;
            }
            let val = (a - b) * (na.min(nb) as f64).sqrt();
            if val > mejor {
                mejor = val;
                let mut caja = zona;
                match (k, rev) {
                    (0, false) => caja.x = corte,
                    (0, true) => caja.r = corte,
                    (_, false) => caja.y = corte,
                    (_, true) => caja.b = corte,
                }
                limite = Some(caja);
            }
        }
    }
    limite
}

// Buscar una costura continua cuando una transición debilita el color
// dominante del objeto. Las etiquetas y la dirección se deducen de la imagen.
fn costura(im: &Color, cr: Cruce, z: Caja, c: Caja, dir: C) -> Vec<Caja> {
    let k = usize::from(c.x == z.x && c.r == z.r);
    let rev = if k == 0 { c.x == z.x } else { c.y == z.y };
    let ini = if k == 0 { z.y } else { z.x };
    let fin = if k == 0 { z.b } else { z.r };
    let borde = match (k, rev) {
        (0, false) => c.x,
        (0, true) => c.r,
        (_, false) => c.y,
        (_, true) => c.b,
    };
    let signo = if rev { -1. } else { 1. };
    let radio = (cr.d.r * 0.15).round().clamp(3., 20.) as usize;
    let n = radio * 2 + 1;
    let mut comp = [0, 1, 2];
    comp.sort_by(|&a, &b| dir[b].total_cmp(&dir[a]));
    if dir[comp[0]] - dir[comp[1]] < 0.2 {
        return vec![c];
    }
    let pos = |t: f64, d: f64| {
        let x = borde as f64 - 0.5 + d * signo;
        if k == 0 { [x, t] } else { [t, x] }
    };
    let mut energia = vec![0.; (fin - ini) * n];
    for t in ini..fin {
        let mut acumulada = 0.;
        let punto = pos(t as f64, 0.);
        let visible = codigo(punto, cr) == 2;
        for j in 0..n {
            let off = j as f64 - radio as f64;
            if j > 0 && visible {
                let (mut dif, mut pot) = (0., 0.);
                for l in -4..=4 {
                    let q = im.color(pos(t as f64 + l as f64, off - 0.5));
                    let v = q[comp[0]] - 0.75 * q[comp[1]] - 0.25 * q[comp[2]];
                    dif += v;
                    pot += v * v;
                }
                let media = dif / 9.;
                let error = ((pot / 9. - media * media).max(0.) / 8.).sqrt();
                acumulada -= ((media - error * 0.75) / 16.).clamp(-0.6, 0.6);
            }
            energia[(t - ini) * n + j] = acumulada
                + if visible {
                    0.5 * (off / radio as f64).powi(2)
                } else {
                    0.2 * off * off
                };
        }
    }
    let largo = fin - ini;
    // Recursión hacia delante y atrás sobre las transiciones de la curva.
    // Normalizar cada fila evita desbordamientos en contornos largos.
    let sigma = 2.;
    let mut f = vec![1.; n * largo];
    let mut b = vec![1.; n * largo];
    for (rev, ptr) in [(false, &mut f), (true, &mut b)] {
        for u in 1..largo {
            let t = if rev { largo - 1 - u } else { u };
            let ant = if rev { t + 1 } else { t - 1 };
            let mut z = 0.;
            for j in 0..n {
                let mut s = 0.;
                for k in j.saturating_sub(3)..=(j + 3).min(n - 1) {
                    let d = k.abs_diff(j) as f64;
                    let val = energia[ant * n + k] + d * (0.65 + 1.35 * d);
                    s += ptr[ant * n + k] * (-val / sigma).exp();
                }
                ptr[t * n + j] = s;
                z += s;
            }
            for j in 0..n {
                ptr[t * n + j] /= z;
            }
        }
    }
    let mut camino = vec![0.; largo];
    for t in 0..largo {
        let mut z = 0.;
        for j in 0..n {
            let i = t * n + j;
            let p = f[i] * b[i] * (-energia[i] / sigma).exp();
            camino[t] += p * (j as f64 - radio as f64);
            z += p;
        }
        camino[t] /= z;
    }
    // Suavizado simétrico. Conserva los cambios sostenidos frente
    // a las fluctuaciones de textura en una fila individual.
    let mut result = Vec::<Caja>::new();
    for t in (ini..fin).rev() {
        let p = t - ini;
        let mut peso = 0.;
        let mut acum = 0.;
        for k in p.saturating_sub(radio)..=(p + radio).min(camino.len() - 1) {
            let u = (radio + 1 - k.abs_diff(p)) as f64;
            peso += u;
            acum += u * camino[k];
        }
        let x = (borde as f64 + signo * acum / peso).round() as usize;
        let mut b = c;
        if k == 0 {
            b.y = t;
            b.b = t + 1;
            if rev { b.r = x } else { b.x = x }
        } else {
            b.x = t;
            b.r = t + 1;
            if rev { b.b = x } else { b.y = x }
        }
        if let Some(a) = result.last_mut() {
            if k == 0 && a.x == b.x && a.r == b.r {
                a.y = t;
                continue;
            }
            if k == 1 && a.y == b.y && a.b == b.b {
                a.x = t;
                continue;
            }
        }
        result.push(b);
    }
    result
}

fn resolver(mut m: [[f64; 6]; 5]) -> [f64; 5] {
    // Eliminación de Gauss con regularización en las coordenadas locales.
    for k in 0..5 {
        let diag = m[k][k];
        for j in k..6 {
            m[k][j] /= diag;
        }
        for i in 0..5 {
            if i == k {
                continue;
            }
            let q = m[i][k];
            for j in k..6 {
                m[i][j] -= q * m[k][j];
            }
        }
    }
    m.map(|row| row[5])
}
fn luminosidad(c: C) -> f64 {
    (c[0] + c[1] + c[2]) / 3.
}
fn perfil(im: &Color, p: V, n: V) -> (f64, f64) {
    let v = giro(n);
    let media = |z: f64| {
        let mut s = 0.;
        for i in -2..=2 {
            let q = sum(p, sum(mul(v, i as f64 * 0.86), mul(n, z)));
            s += luminosidad(im.color(q));
        }
        s / 5.
    };
    let (a, b, c) = (media(-2.5), media(0.), media(2.5));
    let oscuro = (a.min(c) - b).max(0.);
    let claro = (b - a.max(c)).max(0.);
    (oscuro, claro)
}
// Regresión de mínimos cuadrados ponderados sobre las normales de la curva.
// Cada iteración vuelve a estimar el desplazamiento de las crestas visibles.
fn trazo(im: &Color, cr: Cruce, cajas: &[Caja]) -> (Cruce, bool) {
    let e = cr.e;
    let mut total = [0., 0.];
    for j in -24..=24 {
        let x = 0.7 * cr.d.r * (j as f64) / 24. / e.a;
        let y = (1. - x * x).sqrt();
        let n = sum(mul(e.u, x * e.b), mul(giro(e.u), y * e.a));
        let p = e.en(x * e.a, y * e.b);
        let n = mul(n, 1. / norm(n));
        let mut max = [0f64; 2];
        for i in -4..=4 {
            let (a, b) = perfil(im, sum(p, mul(n, i as f64)), n);
            max[0] = max[0].max(a);
            max[1] = max[1].max(b);
        }
        total[0] += max[0];
        total[1] += max[1];
    }
    let oscuro = total[0] > total[1];
    let amplitud = total[0].max(total[1]) / 49.;
    if amplitud < 40. {
        return (cr, false);
    }
    let refinar = |ini: Elipse| {
        let mut e = ini;
        for paso in 0..10 {
            let r = if paso < 4 {
                (0.2 * cr.d.r).clamp(5., 18.)
            } else if paso < 7 {
                5.
            } else {
                2.5
            };
            let mut m = [[0.; 6]; 5];
            for (i, row) in m.iter_mut().enumerate() {
                row[i] = 0.4;
            }
            for j in 0..512 {
                let [x, y] = angulo((j as f64 + 0.5) * TAU / 512.);
                let p = e.en(x * e.a, y * e.b);
                if (y < 0. && norm(sub(p, cr.d.o)) < cr.d.r) || cajas.iter().any(|b| b.contiene(p))
                {
                    continue;
                }
                let v = giro(e.u);
                let n = sum(mul(e.u, e.b * x), mul(v, e.a * y));
                let n = mul(n, 1. / norm(n));
                let mut mejor = 0.;
                let mut dist = 0.;
                let k = (2. * r) as i32;
                for l in -k..=k {
                    let off = l as f64 * 0.5;
                    let (a, b) = perfil(im, sum(p, mul(n, off)), n);
                    let s = (if oscuro { a } else { b }) / (1. + (off / r).powi(2));
                    if s > mejor {
                        mejor = s;
                        dist = off;
                    }
                }
                if mejor < amplitud * 0.32 {
                    continue;
                }
                let peso = (mejor / amplitud).min(1.4).powi(2);
                let (u, v) = (punto(e.u, n), punto(v, n));
                let g = [n[0], n[1], x * v - y * e.b / e.a * u, x * u, y * v, dist];
                for i in 0..5 {
                    for j in 0..6 {
                        m[i][j] += peso * g[i] * g[j];
                    }
                }
            }
            let [a, b, t, da, db] = resolver(m);
            let u = angulo(e.u[1].atan2(e.u[0]) + t / e.a);
            let nuevo = Elipse {
                o: sum(e.o, [a, b]),
                u,
                a: e.a + da,
                b: e.b + db,
            };
            if norm(sub(nuevo.o, ini.o)) > 0.3 * cr.d.r
                || da.abs() > r
                || db.abs() > r
                || nuevo.a < cr.d.r
                || nuevo.b < 3.
            {
                break;
            }
            e = nuevo;
        }
        e
    };
    (
        Cruce {
            e: refinar(cr.e),
            i: refinar(cr.i),
            ..cr
        },
        true,
    )
}
fn distancia(e: Elipse, q: V) -> f64 {
    (punto(q, q) - 1.) * 0.5 / (q[0] / e.a).hypot(q[1] / e.b).max(1e-9)
}
fn etiqueta(p: V, cr: Cruce, fuerte: bool) -> u8 {
    let v = cr.e.coordenadas(p);
    let j = cr.i.coordenadas(p);
    let r = norm(sub(p, cr.d.o)) - cr.d.r;
    let dentro = r <= if fuerte { 0.5 } else { 0. };
    // Distancia algebraica de primer orden en píxeles. El trazo
    // de contacto pertenece a la banda que pasa por delante.
    let contacto = r <= 1. && j[1] >= 0.;
    let exterior = if contacto { 1. } else { 0.25 };
    let interior = if contacto || fuerte { -1. } else { 0.25 };
    if distancia(cr.e, v) <= exterior && distancia(cr.i, j) > interior && (!dentro || j[1] >= 0.) {
        2
    } else if dentro {
        1
    } else {
        0
    }
}

// El mapa usa cero para el resto y dos etiquetas consecutivas por cruce.
// Una respuesta vacía devuelve el control al método general de Objetos.
pub(crate) fn separar(
    rgba: &[u8],
    w: usize,
    h: usize,
    objetivo: usize,
) -> Option<(Vec<u8>, usize)> {
    let np = w.checked_mul(h)?;
    if w.min(h) < 32 || np > 24_000_000 || np.checked_mul(4)? != rgba.len() || objetivo < 3 {
        return None;
    }
    let campo = Campo::nuevo(rgba, w, h);
    let im = Color { src: rgba, w, h };
    let mut lista = vec![];
    for d in discos(&campo, objetivo.clamp(20, 64)) {
        if d.cal < 0.42 || d.r < 14. {
            continue;
        }
        let Some(cr) = buscar(&campo, d) else {
            continue;
        };
        if cr.e.a < 1.5 * d.r || cr.e.a < 2. * cr.e.b || cr.cal < 0.48 {
            continue;
        }
        lista.push(cr);
    }
    if lista.is_empty() {
        return None;
    }
    drop(campo);
    lista.sort_by(|a, b| b.cal.total_cmp(&a.cal));
    let mut mapa = vec![0; np];
    let mut capas = 1;
    for inicio in lista {
        let cr = pulir(&im, inicio);
        let roi = limites(&im, cr);
        let rects = oclusiones(&im, cr, roi);
        let (cr, fuerte) = trazo(&im, cr, &rects);
        let mut visibles = [0; 3];
        if !coherente(cr) {
            continue;
        }
        let zona = limites(&im, cr);
        let mut conflicto = false;
        let mut objetos = vec![0; zona.ancho() * zona.alto()];
        for (i, v) in objetos.iter_mut().enumerate() {
            let p = zona.punto(i);
            let j = (p[1] as usize) * w + p[0] as usize;
            if rgba[4 * j + 3] == 0 {
                continue;
            }
            let k = etiqueta(p, cr, fuerte);
            if k == 0 || rects.iter().any(|r| r.contiene(p)) {
                continue;
            }
            if mapa[j] != 0 {
                conflicto = true;
                break;
            }
            *v = k;
            visibles[k as usize] += 1;
        }
        if conflicto || (visibles[1].min(visibles[2]) as f64) < cr.d.r * cr.d.r * 0.12 {
            continue;
        }
        for (i, k) in objetos.into_iter().enumerate() {
            if k == 0 {
                continue;
            }
            let p = zona.punto(i);
            mapa[(p[1] as usize) * w + p[0] as usize] = capas as u8 - 1 + k;
        }
        capas += 2;
        if capas + 2 > objetivo.min(64) {
            break;
        }
    }
    (capas > 1).then_some((mapa, capas))
}
fn coherente(cr: Cruce) -> bool {
    if cr.e.a <= cr.i.a || cr.e.b <= cr.i.b || punto(cr.e.u, cr.i.u) < 0.98 {
        return false;
    }
    (0..64).all(|k| {
        let [x, y] = angulo(TAU * (k as f64) / 64.);
        let q = cr.e.coordenadas(cr.i.en(x * cr.i.a, y * cr.i.b));
        punto(q, q) < 1.
    })
}
