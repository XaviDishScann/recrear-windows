//! Partición no supervisada de píxeles con conectividad axial.
//! Entrada: w y h u32 LE, seguidos de 3*w*h bytes BGR en orden por filas.
//! Salida: w*h etiquetas u16 LE. No se leen referencias, rutas ni metadatos.
use std::io::{self, Read, Write};
const VACIO: u32 = u32::MAX;
const COLORES: usize = 1 << 16;
enum Modo {
    Rgb(u8),
    Regiones(u32),
}
fn modo() -> Result<Modo, &'static str> {
    let mut args = std::env::args().skip(1);
    let nombre = args.next().ok_or("Falta el modo rgb o regiones")?;
    let valor = args.next();
    if args.next().is_some() {
        return Err("Demasiados argumentos");
    }
    match nombre.as_str() {
        "rgb" => Ok(Modo::Rgb(
            valor
                .as_deref()
                .unwrap_or("24")
                .parse()
                .map_err(|_| "Umbral RGB fuera de 0..255")?,
        )),
        "regiones" => Ok(Modo::Regiones(u32::from(
            valor
                .as_deref()
                .unwrap_or("256")
                .parse::<u16>()
                .map_err(|_| "Escala fuera de 0..65535")?,
        ))),
        _ => Err("Elige rgb o regiones"),
    }
}

struct Zonas {
    raiz: Vec<u32>,
    area: Vec<u32>,
    total: usize,
}
impl Zonas {
    fn nuevas(n: usize) -> Self {
        Self {
            raiz: (0..n as u32).collect(),
            area: vec![1; n],
            total: n,
        }
    }
    #[inline]
    fn buscar(&mut self, mut i: u32) -> u32 {
        while self.raiz[i as usize] != i {
            let p = self.raiz[i as usize];
            let q = self.raiz[p as usize];
            self.raiz[i as usize] = q;
            i = q;
        }
        i
    }
    #[inline]
    fn juntar(&mut self, mut a: u32, mut b: u32) -> u32 {
        if a == b {
            return a;
        }
        if self.area[a as usize] < self.area[b as usize] {
            std::mem::swap(&mut a, &mut b);
        }
        let tamanio = self.area[b as usize];
        self.area[a as usize] += tamanio;
        self.raiz[b as usize] = a;
        self.total -= 1;
        a
    }
    #[inline]
    fn conectar(&mut self, i: usize, j: usize) {
        let a = self.buscar(i as u32);
        let b = self.buscar(j as u32);
        self.juntar(a, b);
    }
    fn aplanar(&mut self) {
        for i in 0..self.raiz.len() {
            let q = self.buscar(i as u32);
            self.raiz[i] = q;
        }
    }
}
#[inline]
fn dis(im: &[u8], i: usize, j: usize) -> u8 {
    let (a, b) = (3 * i, 3 * j);
    im[a]
        .abs_diff(im[b])
        .max(im[a + 1].abs_diff(im[b + 1]))
        .max(im[a + 2].abs_diff(im[b + 2]))
}
fn contactos(w: usize, n: usize, mut f: impl FnMut(usize, usize, usize, usize, u32)) {
    // Extremo superior o izquierdo, paso, posición en la línea, longitud, eje.
    for fila in (0..n).step_by(w) {
        for i in fila..fila + w - 1 {
            f(i, 1, i - fila, w, 0);
        }
        if fila + w < n {
            for i in fila..fila + w {
                f(i, w, fila / w, n / w, 1);
            }
        }
    }
}
fn umbral(im: &[u8], w: usize, k: u8) -> Zonas {
    let n = im.len() / 3;
    let mut z = Zonas::nuevas(n);
    contactos(w, n, |i, s, _, _, _| {
        if dis(im, i, i + s) <= k {
            z.conectar(i, i + s);
        }
    });
    z
}

// Aproximación sRGB -> luz lineal Q14. La proyección y el residuo se
// evalúan en enteros con margen en i64 para los productos de normas.
fn tabla() -> [i32; 256] {
    std::array::from_fn(|q| {
        let v = q as f64 / 255.;
        let l = if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        };
        (l * 16383.).round() as i32
    })
}
#[inline]
fn mezcla(im: &[u8], lut: &[i32; 256], i: usize, a: usize, b: usize) -> Option<usize> {
    let mut norma = 0i64;
    let mut prod = 0i64;
    let mut distancia = 0i64;
    for canal in 0..3 {
        let x = lut[im[3 * a + canal] as usize];
        let u = i64::from(lut[im[3 * b + canal] as usize] - x);
        let v = i64::from(lut[im[3 * i + canal] as usize] - x);
        norma += u * u;
        prod += u * v;
        distancia += v * v;
    }
    if prod <= 0 || prod >= norma {
        return None;
    }
    // Descartar los colores ajenos al segmento cromático, incluso si
    // su proyección está entre ambos prototipos.
    if distancia * norma - prod * prod > norma * (84 * 84 + norma / 1600) {
        return None;
    }
    Some(if prod * 2 <= norma { a } else { b })
}
fn transiciones(im: &[u8], w: usize) -> Vec<u8> {
    let h = im.len() / 3 / w;
    let mut guia = im.to_vec();
    if w < 7 || h < 7 {
        return guia;
    }
    let lut = tabla();
    for y in 3..h - 3 {
        for x in 3..w - 3 {
            let i = y * w + x;
            if dis(im, i, i - 1) == 0
                && dis(im, i, i + 1) == 0
                && dis(im, i, i - w) == 0
                && dis(im, i, i + w) == 0
            {
                continue;
            }
            let mut mejor = 0i32;
            let mut elegido = i;
            for s in [1, w, w - 1, w + 1] {
                let iz = dis(im, i, i - s);
                let de = dis(im, i, i + s);
                if iz == 0 || de == 0 || iz.max(de) < 7 {
                    continue;
                }
                for radio in 1..=2 {
                    let (a, b) = (i - s * radio, i + s * radio);
                    let salto = dis(im, a, b);
                    if salto < 14 {
                        continue;
                    }
                    let ruido = dis(im, a, a - s).max(dis(im, b, b + s));
                    if ruido > 5 + salto / 5 {
                        continue;
                    }
                    let score = i32::from(salto) - 2 * i32::from(ruido) - (radio as i32 - 1) * 4;
                    if score <= mejor {
                        continue;
                    }
                    if let Some(q) = mezcla(im, &lut, i, a, b) {
                        mejor = score;
                        elegido = q;
                    }
                }
            }
            if elegido != i {
                guia[3 * i..3 * i + 3].copy_from_slice(&im[3 * elegido..3 * elegido + 3]);
            }
        }
    }
    guia
}

// Contraste entre dos vecinos frente a la variación de cada lado.
// Los radios se recortan en los extremos de la fila o columna.
#[inline]
fn barrera(im: &[u8], i: usize, s: usize, x: usize, l: usize) -> u8 {
    let j = i + s;
    let salto = u32::from(dis(im, i, j));
    if salto == 0 {
        return 0;
    }
    let a = i - s * x.min(1);
    let b = j + s * (l - 2 - x).min(1);
    let u = i - s * x.min(3);
    let v = j + s * (l - 2 - x).min(3);
    let corto = u32::from(dis(im, a, b));
    let largo = u32::from(dis(im, u, v));
    let ruido = u32::from(dis(im, a, i))
        + u32::from(dis(im, j, b))
        + (u32::from(dis(im, u, a)) + u32::from(dis(im, b, v))) / 2;
    let estable = 2 * corto + largo;
    let confianza = 32 + estable + salto;
    // Una costura persistente conserva su magnitud. En textura repetitiva,
    // sin apoyo lateral, el contraste interno domina y reduce su peso.
    let peso = salto * (2 * confianza + ruido) / (2 * (confianza + ruido));
    peso.max(1) as u8
}
fn regiones(im: &[u8], w: usize, k: u32) -> Zonas {
    let n = im.len() / 3;
    if k == 0 {
        return umbral(im, w, 0);
    }
    let guia = transiciones(im, w);
    let mut z = Zonas::nuevas(n);
    let mut aristas: Vec<Vec<u32>> = (0..256).map(|_| Vec::new()).collect();
    contactos(w, n, |i, s, x, l, eje| {
        let d = barrera(&guia, i, s, x, l);
        if d == 0 {
            z.conectar(i, i + s);
        } else {
            aristas[d as usize].push(((i as u32) << 1) | eje);
        }
    });
    drop(guia);
    let mut interno = vec![0u8; n];
    let piso = (k / 32).min(30);
    let extremos = |z: &mut Zonas, e: u32| {
        let i = e >> 1;
        let j = i + if e & 1 == 0 { 1 } else { w as u32 };
        (z.buscar(i), z.buscar(j))
    };
    // Felzenszwalb-Huttenlocher con suelo de contraste configurable.
    // El recorrido de cada cubeta sigue estrictamente el orden de inserción.
    for (d, v) in aristas.iter().enumerate().skip(1) {
        let peso = (d as u32).saturating_sub(piso);
        for &e in v {
            let (a, b) = extremos(&mut z, e);
            if a == b {
                continue;
            }
            let admite = |r: u32| {
                u64::from(peso.saturating_sub(u32::from(interno[r as usize])))
                    * u64::from(z.area[r as usize])
                    <= u64::from(k)
            };
            if admite(a) && admite(b) {
                let unida = z.juntar(a, b);
                interno[unida as usize] = peso as u8;
            }
        }
    }
    drop(interno);
    // Las zonas minúsculas se absorben por el contacto más débil. Las
    // líneas de contraste fuerte conservan su identidad si tienen soporte.
    let minimo = (k / 4).clamp(2, 2048);
    for (d, v) in aristas.into_iter().enumerate().skip(1) {
        let limite = if d > 112 { (minimo / 8).max(2) } else { minimo };
        for e in v {
            let (a, b) = extremos(&mut z, e);
            if a != b && z.area[a as usize].min(z.area[b as usize]) < limite {
                z.juntar(a, b);
            }
        }
    }
    z
}

// Si sobran componentes, reutilizamos etiquetas solo entre regiones que
// no se tocan. El orden decreciente de grados asegura que siempre haya color:
// 65536 vecinos previos de grado >=65536 exigirían al menos 2^32
// incidencias. La cuadrícula admitida tiene estrictamente menos de 2^32.
fn colorear(z: &mut Zonas, w: usize) {
    let n = z.raiz.len();
    let grado = &mut z.area;
    grado.fill(0);
    contactos(w, n, |i, s, _, _, _| {
        let a = z.raiz[i] as usize;
        let b = z.raiz[i + s] as usize;
        if a != b {
            grado[a] += 1;
            grado[b] += 1;
        }
    });
    let mut grupos = vec![0usize; COLORES + 1];
    for i in 0..n {
        if z.raiz[i] as usize == i {
            grupos[(grado[i] as usize).min(COLORES)] += 1;
        }
    }
    let mut pos = 0usize;
    for v in grupos.iter_mut().rev() {
        let n_cubo = *v;
        *v = pos;
        pos += n_cubo;
    }
    let mut orden = vec![0u32; z.total];
    let mut sig: Vec<u32> = (0..n as u32).collect();
    for i in 0..n {
        let r = z.raiz[i] as usize;
        if i == r {
            let d = (grado[i] as usize).min(COLORES);
            orden[grupos[d]] = i as u32;
            grupos[d] += 1;
        } else {
            sig[i] = sig[r];
            sig[r] = i as u32;
        }
    }
    let colores = grado;
    colores.fill(VACIO);
    let mut usados = vec![VACIO; COLORES];
    for (numero, r) in orden.into_iter().enumerate() {
        let mut i = r as usize;
        let mut visitar = |v: usize| {
            let col = colores[z.raiz[v] as usize];
            if col != VACIO {
                usados[col as usize] = r;
            }
        };
        loop {
            if i % w != 0 {
                visitar(i - 1);
            }
            if i % w != w - 1 {
                visitar(i + 1);
            }
            if i >= w {
                visitar(i - w);
            }
            if i + w < n {
                visitar(i + w);
            }
            i = sig[i] as usize;
            if i == r as usize {
                break;
            }
        }
        let mut col = numero % COLORES;
        while usados[col] == r {
            col = (col + 1) % COLORES;
        }
        colores[r as usize] = col as u32;
    }
}
fn emitir(mut z: Zonas, w: usize, mut salida: impl Write) -> io::Result<()> {
    z.aplanar();
    if z.total > COLORES {
        colorear(&mut z, w);
    } else {
        z.area.fill(VACIO);
        let mut sig = 0u32;
        for &q in &z.raiz {
            if z.area[q as usize] == VACIO {
                z.area[q as usize] = sig;
                sig += 1;
            }
        }
    }
    let mut bloque = Vec::with_capacity(131072);
    for pix in z.raiz.chunks(65536) {
        bloque.clear();
        for &r in pix {
            bloque.extend_from_slice(&(z.area[r as usize] as u16).to_le_bytes());
        }
        salida.write_all(&bloque)?;
    }
    salida.flush()
}

fn main() -> io::Result<()> {
    let modo = modo().map_err(|s| io::Error::new(io::ErrorKind::InvalidInput, s))?;
    let mut entrada = io::stdin().lock();
    let mut cabecera = [0u8; 8];
    entrada.read_exact(&mut cabecera)?;
    let w = u32::from_le_bytes(cabecera[..4].try_into().unwrap()) as usize;
    let h = u32::from_le_bytes(cabecera[4..].try_into().unwrap()) as usize;
    let n = w
        .checked_mul(h)
        .filter(|&v| v > 0 && v < (1usize << 30))
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Dimensiones inválidas"))?;
    let mut bgr = vec![0u8; n * 3];
    entrada.read_exact(&mut bgr)?;
    let z = match modo {
        Modo::Rgb(k) => umbral(&bgr, w, k),
        Modo::Regiones(k) => regiones(&bgr, w, k),
    };
    drop(bgr);
    emitir(z, w, io::stdout().lock())
}
