//! Segmentación de superficies recurrentes con cierres por conectividad.
//! Entrada: ancho y alto u32 LE, luego BGR8. Salida: etiquetas u16 LE.
use std::io::{self, Read, Write};
type Tinta = [u8; 3];

#[inline]
fn color(v: &[u8], i: usize) -> Tinta {
    [v[3 * i], v[3 * i + 1], v[3 * i + 2]]
}
#[inline]
fn distancia(a: Tinta, b: Tinta) -> u8 {
    a[0].abs_diff(b[0])
        .max(a[1].abs_diff(b[1]))
        .max(a[2].abs_diff(b[2]))
}
#[derive(Clone, Default)]
struct Modo {
    sitios: u128,
    n: u32,
    borde: u32,
    suma: [u64; 3],
}
impl Modo {
    fn tinta(&self) -> Tinta {
        self.suma
            .map(|x| ((x + u64::from(self.n / 2)) / u64::from(self.n)) as u8)
    }
    fn ver(&mut self, v: Tinta, sitio: usize, margen: bool) {
        self.n += 1;
        self.borde += u32::from(margen);
        self.sitios |= 1u128 << sitio;
        for k in 0..3 {
            self.suma[k] += u64::from(v[k]);
        }
    }
}
struct Planos {
    exterior: Option<Tinta>,
    soporte: Vec<Tinta>,
}
// Histograma BGR de cinco bits por canal con soporte en una malla 16x8.
// La presencia mayoritaria en el marco identifica la superficie exterior.
// Una segunda familia de tonos debe ser extensa y compatible con la
// dirección de variación cromática de sus dos tonos más frecuentes.
fn planos(im: &[u8], w: usize, h: usize, frac: u32, extent: u32, vers: u32) -> Planos {
    let mut hist = vec![Modo::default(); 32768];
    for y in 0..h {
        let fila = 16 * (8 * y / h);
        for x in 0..w {
            let p = color(im, y * w + x);
            let idx =
                (p[0] as usize >> 3) * 1024 + (p[1] as usize >> 3) * 32 + (p[2] as usize >> 3);
            hist[idx].ver(
                p,
                fila + 16 * x / w,
                y == 0 || y + 1 == h || x == 0 || x + 1 == w,
            );
        }
    }
    let n = w * h;
    let pe = hist.iter().map(|v| v.borde).sum::<u32>();
    let exterior = hist
        .iter()
        .max_by_key(|v| v.borde)
        .filter(|v| v.borde > pe / 2)
        .map(Modo::tinta);
    let mut modos: Vec<_> = hist
        .iter()
        .filter(|v| v.n > 0 && exterior.is_none_or(|e| distancia(e, v.tinta()) >= 8))
        .collect();
    modos.sort_by_key(|v| std::cmp::Reverse(v.n));
    let mut soporte = Vec::new();
    if let Some(m) = modos.first() {
        let extension = m.sitios.count_ones();
        if extension >= 48 && m.n as usize > n / 7 {
            let a = m.tinta();
            let b = modos.get(1).map(|v| v.tinta()).unwrap_or(a);
            let delta = [0usize, 1, 2].map(|i| i64::from(b[i]) - i64::from(a[i]));
            let d = delta.iter().map(|q| q * q).sum::<i64>();
            for v in modos {
                if v.n < (n as u32 / frac).max(2) {
                    break;
                }
                if v.sitios.count_ones() < extent {
                    continue;
                }
                let t = v.tinta();
                let vec = [0usize, 1, 2].map(|i| i64::from(t[i]) - i64::from(a[i]));
                let proy = vec.iter().zip(delta).map(|(q, k)| q * k).sum::<i64>();
                let norm = vec.iter().map(|q| q * q).sum::<i64>();
                let cercano =
                    d > 0 && (norm * d - proy * proy) <= i64::from(vers) * i64::from(vers) * d;
                if vers == 0 || cercano || distancia(a, t) < 18 || t == b {
                    soporte.push(t);
                }
            }
        }
    }
    Planos { exterior, soporte }
}
fn clases(im: &[u8], caras: &Planos, radio: u8) -> Vec<u8> {
    let mut cache = vec![255u8; 1 << 24];
    let mut m = Vec::with_capacity(im.len() / 3);
    for i in 0..im.len() / 3 {
        let v = color(im, i);
        let k = u32::from_le_bytes([v[0], v[1], v[2], 0]) as usize;
        if cache[k] == 255 {
            cache[k] = if caras.exterior.is_some_and(|e| distancia(e, v) <= 1) {
                0
            } else if caras.soporte.iter().any(|&e| distancia(e, v) <= radio) {
                1
            } else {
                2
            };
        }
        m.push(cache[k]);
    }
    m
}
fn lineal() -> [i32; 256] {
    std::array::from_fn(|k| {
        let a = k as f64 / 255.;
        let f = if a <= 0.04045 {
            a / 12.92
        } else {
            ((a + 0.055) / 1.055).powf(2.4)
        };
        (16383. * f).round() as i32
    })
}
// Se resuelve la mezcla solo entre superficies diferentes. La luz lineal
// permite comparar el peso de cada extremo antes de discretizar el centro.
fn corregir(im: &[u8], w: usize, h: usize, m: &mut Vec<u8>, prof: usize) {
    if w < 7 || h < 7 {
        return;
    }
    let lut = lineal();
    let mut res = m.clone();
    for y in 3..h - 3 {
        for x in 3..w - 3 {
            let i = y * w + x;
            let q = m[i];
            if m[i - 1] == q && m[i + 1] == q && m[i - w] == q && m[i + w] == q {
                continue;
            }
            let v = color(im, i);
            let mut mejor = 0;
            for s in [1, w, w + 1, w - 1] {
                for r in 1..=prof.min(2) {
                    let a = i - s * r;
                    let b = i + s * r;
                    if m[a] == m[b] {
                        continue;
                    }
                    let iz = color(im, a);
                    let der = color(im, b);
                    if v == iz || v == der {
                        continue;
                    }
                    let d = i32::from(distancia(iz, der));
                    let ruido = i32::from(distancia(iz, color(im, a - s)))
                        + i32::from(distancia(der, color(im, b + s)));
                    let valor = 2 * d - ruido - 4 * r as i32;
                    if valor <= mejor {
                        continue;
                    }
                    let mut norm = 0i64;
                    let mut prod = 0i64;
                    let mut mag = 0i64;
                    for k in 0..3 {
                        let l = lut[iz[k] as usize];
                        let dif = i64::from(lut[der[k] as usize] - l);
                        let t = i64::from(lut[v[k] as usize] - l);
                        norm += dif * dif;
                        prod += dif * t;
                        mag += t * t;
                    }
                    if prod < 0
                        || prod > norm
                        || mag * norm - prod * prod > norm * (96 * 96 + norm / 1000)
                    {
                        continue;
                    }
                    res[i] = if 2 * prod <= norm { m[a] } else { m[b] };
                    mejor = valor;
                }
            }
        }
    }
    *m = res;
}
fn raiz(p: &mut [u32], mut i: u32) -> u32 {
    while p[i as usize] != i {
        let q = p[p[i as usize] as usize];
        p[i as usize] = q;
        i = q;
    }
    i
}
fn grupos(m: &[u8], w: usize) -> (Vec<u32>, usize) {
    let mut p = Vec::with_capacity(m.len());
    for i in 0..m.len() {
        let acepta = |j: usize| m[i] == m[j];
        let iz = i % w > 0 && acepta(i - 1);
        let ar = i >= w && acepta(i - w);
        let a = if iz {
            p[i - 1]
        } else if ar {
            p[i - w]
        } else {
            i as u32
        };
        if iz && ar && p[i - w] != a {
            let b = p[i - w];
            let k = raiz(&mut p, a);
            let l = raiz(&mut p, b);
            p[k.max(l) as usize] = k.min(l);
        }
        p.push(a);
    }
    let mut n = 0usize;
    for i in 0..m.len() {
        if p[i] == i as u32 {
            p[i] = n as u32;
            n += 1;
        } else {
            p[i] = p[p[i] as usize];
        }
    }
    (p, n)
}
#[derive(Default, Clone, Copy)]
struct Componente {
    area: u32,
    frente: u32,
    contacto: [u32; 3],
    caja: [usize; 4],
}
// El cociente 2 área / perímetro estima el ancho de una franja larga.
// Las bandas de baja ocupación se integran en la cara de mayor contacto.
// Los huecos se evalúan sobre la misma partición inicial, sin cascadas.
fn cerrar(m: &mut [u8], w: usize, h: usize, umbral: usize, hueco: usize) {
    let (p, n) = grupos(m, w);
    if n > m.len() / 2 {
        return;
    }
    let mut nodos = vec![Componente::default(); n];
    for i in 0..m.len() {
        let r = &mut nodos[p[i] as usize];
        let x = i % w;
        let y = i / w;
        if r.area == 0 {
            r.caja = [x, y, x, y];
        }
        r.caja = [
            r.caja[0].min(x),
            r.caja[1].min(y),
            r.caja[2].max(x),
            r.caja[3].max(y),
        ];
        r.area += 1;
        for j in [
            if i % w > 0 { i - 1 } else { i },
            if i >= w { i - w } else { i },
        ] {
            if m[i] == m[j] {
                continue;
            }
            for (a, b) in [(i, j), (j, i)] {
                let u = &mut nodos[p[a] as usize];
                u.frente += 1;
                u.contacto[m[b] as usize] += 1;
            }
        }
    }
    let esp = (w.min(h) * umbral / 1000).max(1) as u64;
    for i in 0..m.len() {
        let r = &nodos[p[i] as usize];
        let area = u64::from(r.area);
        let per = u64::from(r.frente);
        let tam = (r.caja[2] - r.caja[0] + 1) * (r.caja[3] - r.caja[1] + 1);
        if m[i] == 2 && tam > w * h / 2 && tam > 8 * area as usize && r.contacto[1] > 0 {
            m[i] = 1;
        } else if m[i] == 2 && (2 * area < esp * per || area < esp * esp * 4) {
            m[i] = if r.contacto[0] > r.contacto[1] { 0 } else { 1 };
        } else if m[i] == 1
            && r.contacto[0] == 0
            && (area < esp * esp * 4 || 4 * area < esp * per * hueco as u64)
        {
            m[i] = 2;
        }
    }
}

fn salida(m: &[u8], (idx, n): (Vec<u32>, usize)) -> io::Result<()> {
    let mut buf = Vec::<u8>::with_capacity(2 * m.len());
    for (i, &v) in idx.iter().enumerate() {
        let id = if n <= 65536 {
            v as u16
        } else {
            u16::from(m[i])
        };
        buf.extend_from_slice(&id.to_le_bytes());
    }
    io::stdout().lock().write_all(&buf)
}
fn main() -> io::Result<()> {
    let mut entrada = io::stdin().lock();
    let mut cab = [0u8; 8];
    entrada.read_exact(&mut cab)?;
    let w = u32::from_le_bytes(cab[..4].try_into().unwrap()) as usize;
    let h = u32::from_le_bytes(cab[4..].try_into().unwrap()) as usize;
    let n = w
        .checked_mul(h)
        .filter(|&v| v > 0 && v < 1 << 29)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Dimensiones inválidas"))?;
    let mut im = vec![0u8; 3 * n];
    entrada.read_exact(&mut im)?;
    let caras = planos(&im, w, h, 38, 16, 16);
    let mut m = clases(&im, &caras, 12);
    corregir(&im, w, h, &mut m, 1);
    cerrar(&mut m, w, h, 4, 1);
    let mapa = grupos(&m, w);
    salida(&m, mapa)
}
