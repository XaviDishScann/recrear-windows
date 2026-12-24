//! Refinamiento variacional sobre las etiquetas visibles de Detalle.
//!
//! E(L) = suma_i D_i(L_i) + suma_{i~j} w_ij [L_i != L_j].
//! La evidencia y las distribuciones locales se calculan a partir de
//! la partición inicial. Nunca se adaptan a la solución de un barrido.
//! Así, todos los movimientos se comparan con la misma función de coste.
mod corte;
mod evidencia;

const SIN_NODO: u32 = u32::MAX;
const SIN_DATOS: u32 = u32::MAX;
// Siete bits fraccionarios en ambos términos antes de construir el grafo.
// El coste máximo de un enlace es 256 × 128 y cabe en un u16.
const ESCALA: u32 = 128;
const RADIO: usize = 5;
const ANCHO: u8 = 4;
// Límite de vértices por red residual, independiente del tamaño del lienzo.
const BLOQUE: usize = 120_000;

struct Campo<'a> {
    rgba: &'a [u8],
    w: usize,
    h: usize,
    inicial: Vec<u8>,
    pesos: Vec<[u16; 2]>,
}

impl Campo<'_> {
    fn vecinos(&self, i: usize) -> [(usize, u32); 4] {
        let x = i % self.w;
        let izq = if x > 0 { i - 1 } else { i };
        let arriba = if i >= self.w { i - self.w } else { i };
        let der = if x + 1 < self.w { i + 1 } else { i };
        let abajo = if i + self.w < self.inicial.len() {
            i + self.w
        } else {
            i
        };
        [
            (izq, u32::from(self.pesos[izq][0])),
            (der, u32::from(self.pesos[i][0])),
            (arriba, u32::from(self.pesos[arriba][1])),
            (abajo, u32::from(self.pesos[i][1])),
        ]
    }

    // Marcar los lados del contorno y propagar la distancia Manhattan.
    // Las muestras parcialmente transparentes y un punto interior de cada
    // región se mantienen fijos para no vaciar una etiqueta visible.
    fn banda(&self, marcas: Option<&[u8]>) -> Vec<u32> {
        let n = self.inicial.len();
        let mut d = vec![ANCHO + 1; n];
        for i in 0..n {
            if self.rgba[4 * i + 3] != 255 {
                continue;
            }
            for j in [(i % self.w != 0).then(|| i - 1), i.checked_sub(self.w)]
                .into_iter()
                .flatten()
            {
                if self.rgba[4 * j + 3] != 255 {
                    continue;
                }
                if self.inicial[i] != self.inicial[j] {
                    d[i] = 0;
                    d[j] = 0;
                }
            }
        }
        for i in 0..n {
            if self.rgba[4 * i + 3] != 255 {
                continue;
            }
            if i % self.w != 0 {
                d[i] = d[i].min(d[i - 1] + 1);
            }
            if i >= self.w {
                d[i] = d[i].min(d[i - self.w] + 1);
            }
        }
        let mut ancla = [None::<usize>; 64];
        for i in (0..n).rev() {
            if self.rgba[4 * i + 3] != 255 {
                continue;
            }
            if (i + 1) % self.w != 0 {
                d[i] = d[i].min(d[i + 1] + 1);
            }
            if i + self.w < n {
                d[i] = d[i].min(d[i + self.w] + 1);
            }
            if marcas.is_some() {
                continue;
            }
            let t = &mut ancla[self.inicial[i] as usize];
            if t.is_none_or(|j| d[i] >= d[j]) {
                *t = Some(i);
            }
        }
        for i in ancla.into_iter().flatten() {
            d[i] = ANCHO + 1;
        }
        d.into_iter()
            .enumerate()
            .filter_map(|(i, t)| {
                (t < ANCHO && marcas.is_none_or(|m| m[i] == 0)).then_some(i as u32)
            })
            .collect()
    }

    fn datos(&self, i: usize) -> [u32; 64] {
        // Estimar ambos lados sin incluir la muestra que se decide.
        // Un ancho de once muestras incluye toda la banda de candidatos.
        let (x, y) = (i % self.w, i / self.w);
        let mut datos = [Momentos::default(); 64];
        let mut clases = 0u64;
        for v in y.saturating_sub(RADIO)..=(y + RADIO).min(self.h - 1) {
            for u in x.saturating_sub(RADIO)..=(x + RADIO).min(self.w - 1) {
                let j = v * self.w + u;
                if i == j || self.rgba[4 * j + 3] != 255 {
                    continue;
                }
                let k = self.inicial[j] as usize;
                clases |= 1u64 << k;
                datos[k].agregar(&self.rgba[4 * j..4 * j + 3]);
            }
        }
        let mut coste = [SIN_DATOS; 64];
        let propio = self.inicial[i] as usize;
        // Una marca sin otra muestra de la misma clase no proporciona
        // estadística de contraste local. En ese caso se conserva.
        if datos[propio].n == 0 {
            coste[propio] = 0;
            return coste;
        }
        let p = &self.rgba[4 * i..4 * i + 3];
        while clases != 0 {
            let k = clases.trailing_zeros() as usize;
            clases &= clases - 1;
            if k != propio && datos[k].n < 2 {
                continue;
            }
            coste[k] = datos[k].penalizacion(p) + if k == propio { 0 } else { 32 * ESCALA };
        }
        coste
    }
}

#[derive(Default, Clone, Copy)]
struct Momentos {
    n: u32,
    suma: [u32; 3],
    cuadrados: [u32; 3],
    productos: [u32; 3],
}
impl Momentos {
    fn agregar(&mut self, p: &[u8]) {
        self.n += 1;
        for (c, &v) in p.iter().enumerate() {
            let a = u32::from(v);
            self.suma[c] += a;
            self.cuadrados[c] += a * a;
        }
        let [r, g, b] = [p[0], p[1], p[2]].map(u32::from);
        self.productos[0] += r * g;
        self.productos[1] += r * b;
        self.productos[2] += g * b;
    }
    // -2 log f_t(x) salvo una constante. Student multivariante, ν=4,
    // dimensión 3. La matriz de escala Σ = cov(RGB) + σ²I es definida
    // positiva incluso para una superficie plana o un único vecino.
    fn penalizacion(&self, p: &[u8]) -> u32 {
        const SIGMA: f64 = 12.;
        let n = f64::from(self.n);
        // Calcular los numeradores en enteros antes de dividir. El
        // término cruzado puede ser negativo (canales anticorrelacionados).
        let cov = |i: usize, j: usize, producto: u32| {
            let v = i64::from(self.n) * i64::from(producto)
                - i64::from(self.suma[i]) * i64::from(self.suma[j]);
            v as f64 / (n * n)
        };
        let [a, b, c] = [0, 1, 2].map(|i| cov(i, i, self.cuadrados[i]) + SIGMA * SIGMA);
        let [rg, rb, gb] = self.productos;
        // Cholesky Σ = L Lᵀ. La distancia de Mahalanobis al cuadrado
        // es ||z||² para L z = x - μ, sin formar la inversa de Σ.
        let l00 = a.sqrt();
        let l10 = cov(0, 1, rg) / l00;
        let l20 = cov(0, 2, rb) / l00;
        let l11 = (-l10).mul_add(l10, b).sqrt();
        let l21 = (-l20).mul_add(l10, cov(1, 2, gb)) / l11;
        let l22 = (-l21).mul_add(l21, (-l20).mul_add(l20, c)).sqrt();
        let [x, y, z] = [0, 1, 2].map(|i| (f64::from(p[i]) * n - f64::from(self.suma[i])) / n);
        let z0 = x / l00;
        let z1 = (-l10).mul_add(z0, y) / l11;
        let z2 = (-l21).mul_add(z1, (-l20).mul_add(z0, z)) / l22;
        let d2 = z0 * z0 + z1 * z1 + z2 * z2;
        let log_det = 2. * (l00 * l11 * l22 / SIGMA.powi(3)).ln();
        let valor = log_det + 7. * (d2 / 4.).ln_1p();
        (16. * f64::from(ESCALA) * valor).round() as u32
    }
}

// En un movimiento de expansión, cada punto conserva su etiqueta
// o adopta alfa. Si se analizan dos clases en una sola red, ambos
// extremos pueden elegir directamente entre 0 y 1.
fn potts(a: u8, b: u8, peso: u32) -> (u32, u32) {
    if a == b { (0, 2 * peso) } else { (peso, peso) }
}

struct Red {
    costes: Vec<[u32; 2]>,
    enlaces: Vec<(u32, u32, u32)>,
}
impl Red {
    fn energia(&self, decision: &[bool]) -> u64 {
        let local: u64 = self
            .costes
            .iter()
            .zip(decision)
            .map(|(c, &b)| u64::from(c[usize::from(b)]))
            .sum();
        local
            + self
                .enlaces
                .iter()
                .map(|&(i, j, w)| {
                    if decision[i as usize] != decision[j as usize] {
                        u64::from(w)
                    } else {
                        0
                    }
                })
                .sum::<u64>()
    }
}

struct Bloque<'a> {
    indices: &'a [u32],
    costes: Vec<[u32; 64]>,
    etiquetas: u64,
}
impl<'a> Bloque<'a> {
    fn nuevo(c: &Campo, indices: &'a [u32]) -> Self {
        let mut etiquetas = 0;
        let costes = indices
            .iter()
            .map(|&i| {
                let coste = c.datos(i as usize);
                for (k, &v) in coste.iter().enumerate() {
                    if v != SIN_DATOS {
                        etiquetas |= 1u64 << k;
                    }
                }
                coste
            })
            .collect();
        Self {
            indices,
            costes,
            etiquetas,
        }
    }

    fn mover(&self, c: &Campo, actual: &mut [u8], ids: &mut [u32], alfa: Option<u8>) -> bool {
        let mut puntos = Vec::new();
        let mut antes = Vec::new();
        let mut red = Red {
            costes: Vec::new(),
            enlaces: Vec::new(),
        };
        for (&i, tabla) in self.indices.iter().zip(&self.costes) {
            let i = i as usize;
            let l = actual[i];
            let opciones = if let Some(a) = alfa { [l, a] } else { [0, 1] };
            let costes = opciones.map(|k| tabla[k as usize]);
            if opciones[0] == opciones[1] || costes.contains(&SIN_DATOS) {
                continue;
            }
            ids[i] = puntos.len() as u32;
            puntos.push((i, opciones));
            antes.push(l == opciones[1]);
            red.costes.push(costes.map(|v| 2 * v));
        }
        if puntos.is_empty() {
            return false;
        }
        for (t, &(i, opciones)) in puntos.iter().enumerate() {
            for (j, peso) in c.vecinos(i) {
                if j == i || peso == 0 || c.rgba[4 * j + 3] == 0 {
                    continue;
                }
                if ids[j] == SIN_NODO {
                    // Los extremos fuera de la red siguen participando
                    // como condiciones de contorno en las dos alternativas.
                    for (v, &k) in red.costes[t].iter_mut().zip(&opciones) {
                        if k != actual[j] {
                            *v += 2 * peso;
                        }
                    }
                } else if i < j {
                    let u = ids[j] as usize;
                    // Si ambos conservan etiquetas distintas, la tabla de
                    // Potts duplicada vale [2w,2w,2w,0]. Es la suma de w
                    // por cada extremo que conserva y w por desacuerdo.
                    let (fijo, enlace) = potts(opciones[0], puntos[u].1[0], peso);
                    red.costes[t][0] += fijo;
                    red.costes[u][0] += fijo;
                    red.enlaces.push((t as u32, u as u32, enlace));
                }
            }
        }
        let decision = corte::minimizar(&red.costes, &red.enlaces);
        // El criterio es entero y estricto. Ni los empates ni la deriva
        // numérica del modelo de color pueden causar oscilaciones.
        let aceptar = red.energia(&decision) < red.energia(&antes);
        for ((i, opciones), elegido) in puntos.into_iter().zip(decision) {
            ids[i] = SIN_NODO;
            if aceptar {
                actual[i] = opciones[usize::from(elegido)];
            }
        }
        aceptar
    }

    fn resolver(&self, c: &Campo, actual: &mut [u8], ids: &mut [u32], binario: bool) -> bool {
        if binario {
            return self.mover(c, actual, ids, None);
        }
        let mut cambios = false;
        // La energía global es entera, no negativa y estrictamente
        // decreciente al aceptar. Una vuelta sin descenso basta para parar.
        let mut inverso = false;
        loop {
            let mut pendientes = self.etiquetas;
            let mut cambio = false;
            while pendientes != 0 {
                let k = if !inverso {
                    pendientes.trailing_zeros()
                } else {
                    63 - pendientes.leading_zeros()
                };
                pendientes &= !(1u64 << k);
                cambio |= self.mover(c, actual, ids, Some(k as u8));
            }
            if !cambio {
                break;
            }
            cambios = true;
            inverso = !inverso;
        }
        cambios
    }
}

// Dos componentes de la banda que no se tocan tienen términos de energía
// independientes. Empaquetarlas enteras impide que el límite de memoria
// corte un contorno corto solo por el orden de sus filas en el lienzo.
fn optimizar(c: &Campo, banda: &[u32], actual: &mut [u8], binario: bool) {
    let mut ids = vec![SIN_NODO; actual.len()];
    let resolver = |indices: &[u32], actual: &mut [u8], ids: &mut [u32]| {
        Bloque::nuevo(c, indices).resolver(c, actual, ids, binario)
    };
    if banda.len() <= BLOQUE {
        resolver(banda, actual, &mut ids);
        return;
    }
    // Usar un mapa independiente del índice residual: vecinos todavía
    // pendientes nunca deben interpretarse como nodos del bloque actual.
    let mut pendiente = vec![false; actual.len()];
    for &i in banda {
        pendiente[i as usize] = true;
    }
    let mut lote = Vec::with_capacity(BLOQUE);
    let mut componente = Vec::new();
    for &semilla in banda {
        if !pendiente[semilla as usize] {
            continue;
        }
        componente.clear();
        pendiente[semilla as usize] = false;
        componente.push(semilla);
        let mut cursor = 0;
        while cursor < componente.len() {
            let i = componente[cursor] as usize;
            cursor += 1;
            for (j, _) in c.vecinos(i) {
                if pendiente[j] {
                    pendiente[j] = false;
                    componente.push(j as u32);
                }
            }
        }
        if lote.len() + componente.len() > BLOQUE && !lote.is_empty() {
            resolver(&lote, actual, &mut ids);
            lote.clear();
        }
        if componente.len() <= BLOQUE {
            lote.extend_from_slice(&componente);
            continue;
        }
        // Una componente muy extensa se divide en franjas por distancia
        // geodésica. Alternar los empalmes y exigir que ambas particiones
        // queden estables evita fijar una frontera artificial al terminar.
        loop {
            let mut cambio = false;
            for inicio in [0, BLOQUE / 2] {
                if inicio > 0 {
                    cambio |= resolver(&componente[..inicio], actual, &mut ids);
                }
                for tramo in componente[inicio..].chunks(BLOQUE) {
                    cambio |= resolver(tramo, actual, &mut ids);
                }
            }
            if !cambio {
                break;
            }
        }
    }
    if !lote.is_empty() {
        resolver(&lote, actual, &mut ids);
    }
}

pub(super) fn refinar(
    rgba: &[u8],
    w: usize,
    h: usize,
    k: usize,
    mapa: &mut [u32],
) -> Result<(), String> {
    let n = mapa.len();
    if n == 0
        || n > 24_000_000
        || w.checked_mul(h) != Some(n)
        || rgba.len() != 4 * n
        || !(2..=64).contains(&k)
        || mapa.iter().any(|&v| v as usize >= k)
    {
        return Err("Datos inválidos para el ajuste variacional.".into());
    }
    if mapa.iter().all(|&v| v == mapa[0]) {
        return Ok(());
    }
    let mut solucion: Vec<u8> = mapa.iter().map(|&k| k as u8).collect();
    resolver_mapa(rgba, w, h, &mut solucion, k == 2, None);
    for (dest, v) in mapa.iter_mut().zip(solucion) {
        *dest = u32::from(v);
    }
    Ok(())
}

// Las semillas actúan como condiciones de Dirichlet. Se excluyen de la
// red, pero participan en el coste de cada uno de sus vecinos libres.
pub(super) fn guiada(
    rgba: &[u8],
    w: usize,
    h: usize,
    marcas: &[u8],
    mascara: &mut [u8],
) -> Result<(), String> {
    let n = mascara.len();
    if !(1..=24_000_000).contains(&n)
        || w.checked_mul(h) != Some(n)
        || rgba.len() != 4 * n
        || marcas.len() != n
        || marcas
            .iter()
            .zip(&*mascara)
            .any(|(&m, &v)| m > 2 || v > 1 || (m != 0 && v != u8::from(m == 1)))
    {
        return Err("Las guías y la máscara inicial no coinciden.".into());
    }
    resolver_mapa(rgba, w, h, mascara, true, Some(marcas));
    Ok(())
}

fn resolver_mapa(
    rgba: &[u8],
    w: usize,
    h: usize,
    solucion: &mut [u8],
    binario: bool,
    marcas: Option<&[u8]>,
) {
    let mut campo = Campo {
        rgba,
        w,
        h,
        inicial: solucion.to_vec(),
        pesos: Vec::new(),
    };
    let banda = campo.banda(marcas);
    if banda.is_empty() {
        return;
    }
    campo.pesos = evidencia::calcular(rgba, w, h);
    optimizar(&campo, &banda, solucion, binario);
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn reduccion_potts_exacta() {
        for a in 0..3 {
            for b in 0..3 {
                for peso in [1, 32, 255, 256] {
                    let (f, e) = potts(a, b, peso);
                    for i in 0..2 {
                        for j in 0..2 {
                            let etiquetas = ([a, 3][i], [b, 3][j]);
                            let real = if etiquetas.0 != etiquetas.1 {
                                2 * peso
                            } else {
                                0
                            };
                            let red = f * ((i == 0) as u32 + (j == 0) as u32) + e * (i != j) as u32;
                            assert_eq!(red, real);
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn distribucion_constante() {
        let mut m = Momentos::default();
        for _ in 0..120 {
            m.agregar(&[255, 123, 0]);
        }
        assert_eq!(m.penalizacion(&[255, 123, 0]), 0);
        assert!(m.penalizacion(&[199, 110, 1]) < m.penalizacion(&[0, 0, 255]));
    }
    #[test]
    fn respeta_correlaciones_y_permutaciones() {
        let mut m = Momentos::default();
        let mut espejo = Momentos::default();
        for r in 70..=170u8 {
            m.agregar(&[r, 240 - r, 55]);
            espejo.agregar(&[55, r, 240 - r]);
        }
        assert!(m.penalizacion(&[150, 90, 55]) < m.penalizacion(&[150, 150, 55]));
        assert_eq!(
            m.penalizacion(&[103, 148, 58]),
            espejo.penalizacion(&[58, 103, 148])
        );
    }
}
