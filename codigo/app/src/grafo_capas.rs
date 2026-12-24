//! Agrupación jerárquica de regiones conexas. Cada unión cruza una frontera
//! compartida por dos regiones. Las medias sirven exclusivamente para elegir
//! esa frontera. El valor de cada píxel se conserva en la imagen de origen.

const VACIO: u32 = u32::MAX;
const MAX_PIXELES: usize = 4_000_000;

#[derive(Default, Clone, Copy)]
struct Nodo {
    area: u32,
    perimetro: u32,
    suma: [u32; 4],
}

#[derive(Clone, Copy)]
struct Borde {
    a: u32,
    b: u32,
    longitud: u32,
    contraste: u32,
    // Normal acumulada desde a hacia b. Los vaivenes se cancelan.
    normal: [i32; 2],
}

impl Borde {
    // Incremento de varianza de Ward, ajustado por el salto de color en la
    // frontera y la fracción del perímetro menor que comparten. El término 8²
    // reduce la tendencia a conservar únicamente manchas minúsculas de alto
    // contraste al final de la jerarquía. Son criterios de agrupación.
    fn coste(&self, nodos: &[Nodo], objetos: bool, detalle: bool) -> u64 {
        let a = nodos[self.a as usize];
        let b = nodos[self.b as usize];
        let d2 = |i: usize| {
            let x = (a.suma[i] + a.area / 2) / a.area;
            let y = (b.suma[i] + b.area / 2) / b.area;
            x.abs_diff(y).pow(2)
        };
        let color = (2 * d2(0) + 3 * d2(1) + d2(2) + 2 * d2(3)) / 8;
        let salto = (self.contraste + self.longitud / 2) / self.longitud;
        let perdida = 2 * color + salto * salto + 3 * 8 * 8;
        let area = 16 * u64::from(a.area) * u64::from(b.area) / u64::from(a.area + b.area);
        let perimetro = u64::from(a.perimetro.min(b.perimetro));
        if detalle {
            // En un filamento la longitud crece mucho más rápido que
            // el área. Ponderar el área por su raíz permite conservar
            // fronteras cortas con contraste sostenido.
            let contacto = self.longitud as f32 / perimetro as f32;
            let energia = (salto * salto) as f32 + 0.15 * color as f32 + 16.;
            return ((area as f32).sqrt() * energia * 128. / (0.02 + contacto)) as u64;
        }
        if objetos {
            // El color medio de una superficie con dibujos puede variar mucho.
            // En Objetos pesa más la barrera local y cuánto se mantiene su
            // dirección. Una frontera cerrada conserva el término de contraste.
            let longitud = u64::from(self.longitud);
            let avance = self
                .normal
                .iter()
                .map(|v| u64::from(v.unsigned_abs()))
                .sum::<u64>();
            let continuidad = 64 + 192 * avance * avance / (longitud * longitud);
            let contacto = 256 * perimetro / (perimetro + 4 * longitud);
            let evidencia = u64::from(64 + color / 4 + 4 * salto * salto);
            // 16M * 276421 * 256 * 256 cabe en u64.
            return area * evidencia * continuidad * contacto;
        }
        let forma = 512 - 256 * u64::from(self.longitud) / perimetro;
        // Para 4 Mpx los tres factores están acotados por 16 M, 195267 y 512.
        area * u64::from(perdida) * forma
    }
}

fn raiz(padres: &mut [u32], mut i: u32) -> u32 {
    while padres[i as usize] != i {
        let padre = padres[i as usize];
        padres[i as usize] = padres[padre as usize];
        i = padres[i as usize];
    }
    i
}

fn unir(padres: &mut [u32], nodos: &mut [Nodo], borde: Borde) -> bool {
    let mut a = raiz(padres, borde.a) as usize;
    let mut b = raiz(padres, borde.b) as usize;
    if a == b {
        return false;
    }
    if nodos[a].area < nodos[b].area {
        std::mem::swap(&mut a, &mut b);
    }
    padres[b] = a as u32;
    let otro = std::mem::take(&mut nodos[b]);
    let nodo = &mut nodos[a];
    nodo.area += otro.area;
    nodo.perimetro += otro.perimetro;
    for (s, t) in nodo.suma.iter_mut().zip(otro.suma) {
        *s += t;
    }
    true
}

// Coalescer por pareja de extremos conserva tanto la longitud total del
// contacto como la suma de los contrastes. El orden de sumas no interviene.
fn consolidar(bordes: &mut Vec<Borde>) {
    bordes.sort_unstable_by_key(|b| (b.a, b.b));
    bordes.dedup_by(|nuevo, acumulado| {
        if (nuevo.a, nuevo.b) != (acumulado.a, acumulado.b) {
            return false;
        }
        acumulado.longitud += nuevo.longitud;
        acumulado.contraste += nuevo.contraste;
        for i in 0..2 {
            acumulado.normal[i] += nuevo.normal[i];
        }
        true
    });
}

/// Recibe las etiquetas dispersas de `regiones::etiquetas`. Devuelve una
/// etiqueta densa por píxel. La capa 0 es la mayor, con desempate por primer
/// píxel en orden de lectura. Nunca fragmenta una región para alcanzar la cuota.
pub fn agrupar(
    rgba: &[u8],
    w: usize,
    h: usize,
    regiones: &[u32],
    objetivo: usize,
) -> Result<Vec<u32>, String> {
    agrupar_con_bordes(rgba, w, h, regiones, objetivo, None)
}

pub(super) fn agrupar_con_bordes(
    rgba: &[u8],
    w: usize,
    h: usize,
    regiones: &[u32],
    objetivo: usize,
    barreras: Option<&[[u8; 2]]>,
) -> Result<Vec<u32>, String> {
    agrupar_impl(rgba, w, h, regiones, objetivo, barreras, false)
}

pub(super) fn agrupar_detalle(
    rgba: &[u8],
    w: usize,
    h: usize,
    regiones: &[u32],
    objetivo: usize,
    barreras: &[[u8; 2]],
) -> Result<Vec<u32>, String> {
    agrupar_impl(rgba, w, h, regiones, objetivo, Some(barreras), true)
}

fn agrupar_impl(
    rgba: &[u8],
    w: usize,
    h: usize,
    regiones: &[u32],
    objetivo: usize,
    barreras: Option<&[[u8; 2]]>,
    detalle: bool,
) -> Result<Vec<u32>, String> {
    let n = w.checked_mul(h).ok_or("Dimensiones fuera de intervalo")?;
    if !(1..=MAX_PIXELES).contains(&n)
        || regiones.len() != n
        || rgba.len() != n * 4
        || barreras.is_some_and(|b| b.len() != n)
    {
        return Err(
            "Las capas requieren una imagen y un mapa de hasta 4 millones de píxeles.".into(),
        );
    }
    if !(1..=64).contains(&objetivo) {
        return Err("Elige de 1 a 64 capas.".into());
    }

    // Densificar por primera aparición evita que la numeración interna de la
    // segmentación, o el orden de una tabla hash, decida empates.
    let mut indice = vec![VACIO; n];
    let mut mapa = Vec::with_capacity(n);
    let mut nodos = Vec::<Nodo>::new();
    for (i, &id) in regiones.iter().enumerate() {
        let k = indice
            .get_mut(id as usize)
            .ok_or("Etiqueta de región fuera del mapa.")?;
        if *k == VACIO {
            *k = nodos.len() as u32;
            nodos.push(Nodo::default());
        }
        let r = &mut nodos[*k as usize];
        r.area += 1;
        r.perimetro += 4;
        if i % w != 0 && mapa[i - 1] == *k {
            r.perimetro -= 2;
        }
        if i >= w && mapa[i - w] == *k {
            r.perimetro -= 2;
        }
        for (s, &v) in r.suma.iter_mut().zip(&rgba[4 * i..4 * i + 4]) {
            *s += u32::from(v);
        }
        mapa.push(*k);
    }
    drop(indice);
    if objetivo == 1 || nodos.len() == 1 {
        mapa.fill(0);
        return Ok(mapa);
    }

    let mut activos = nodos.len();
    let mut padres: Vec<u32> = (0..activos as u32).collect();
    if activos > objetivo {
        // El perímetro exterior se cuenta una vez. Cada frontera interior se
        // contabiliza dos veces, una por cada extremo del grafo.
        let total = nodos.iter().map(|r| r.perimetro as usize).sum::<usize>() / 2 - w - h;
        let mut bordes = Vec::with_capacity(total);
        let mut lado = |i: usize, j: usize, eje: usize| {
            let (a, b) = (mapa[i], mapa[j]);
            if a != b {
                let contraste = if let Some(p) = barreras {
                    p[j][eje]
                } else {
                    (0..4)
                        .map(|c| rgba[4 * i + c].abs_diff(rgba[4 * j + c]))
                        .max()
                        .unwrap()
                };
                let mut normal = [0; 2];
                normal[eje] = if a < b { -1 } else { 1 };
                bordes.push(Borde {
                    a: a.min(b),
                    b: a.max(b),
                    longitud: 1,
                    contraste: contraste.into(),
                    normal,
                });
            }
        };
        for i in 0..n {
            if i % w != 0 {
                lado(i, i - 1, 0);
            }
            if i >= w {
                lado(i, i - w, 1);
            }
        }
        consolidar(&mut bordes);
        let mut candidatos = vec![(u64::MAX, VACIO); activos];
        while activos > objetivo {
            candidatos.fill((u64::MAX, VACIO));
            for (i, borde) in bordes.iter().enumerate() {
                let clave = (borde.coste(&nodos, barreras.is_some(), detalle), i as u32);
                for k in [borde.a, borde.b] {
                    let mejor = &mut candidatos[k as usize];
                    *mejor = (*mejor).min(clave);
                }
            }
            // Variante de Borůvka. El mejor borde de cada nodo forma un bosque
            // por el orden total (coste, extremos). Se limita cada ronda a un
            // cuarto de los nodos para recalcular color y área tras las uniones.
            // Hay O(log R) rondas, incluso con una zona tocando a todas las demás.
            let cuota = (activos / 4).max(1).min(activos - objetivo);
            let antes = activos;
            candidatos.sort_unstable();
            for &(_, i) in &candidatos {
                if i == VACIO || antes - activos == cuota {
                    break;
                }
                if unir(&mut padres, &mut nodos, bordes[i as usize]) {
                    activos -= 1;
                }
            }
            if activos == antes {
                return Err("El mapa no tiene fronteras entre sus regiones.".into());
            }
            if activos == objetivo {
                break;
            }
            // Descontar todas las costuras internas, incluidas las que no
            // figuraban entre los bordes mínimos pero ahora son interiores.
            bordes.retain_mut(|borde| {
                let a = raiz(&mut padres, borde.a);
                let b = raiz(&mut padres, borde.b);
                if a == b {
                    nodos[a as usize].perimetro -= 2 * borde.longitud;
                    false
                } else {
                    if a > b {
                        borde.normal = borde.normal.map(|v| -v);
                    }
                    borde.a = a.min(b);
                    borde.b = a.max(b);
                    true
                }
            });
            consolidar(&mut bordes);
        }
    }

    let mut orden = Vec::with_capacity(activos);
    for id in &mut mapa {
        *id = raiz(&mut padres, *id);
        let r = &mut nodos[*id as usize];
        if r.area != 0 {
            orden.push((std::cmp::Reverse(r.area), *id));
            r.area = 0;
        }
    }
    orden.sort_by_key(|p| p.0);
    for (numero, &(_, id)) in orden.iter().enumerate() {
        padres[id as usize] = numero as u32;
    }
    for id in &mut mapa {
        *id = padres[*id as usize];
    }
    Ok(mapa)
}

// Cola de Dial. Si el último coste extraído es d, todo elemento pendiente
// está entre d y d + 3563. En esa ventana los residuos módulo 4096 distinguen
// los costes sin que importe cuánto mida el camino completo.
const RANURAS: usize = 4096;
const NUEVO: u16 = u16::MAX;
const FIJO: u16 = u16::MAX - 1;

struct Frontera {
    cabeza: Vec<u32>,
    enlaces: Vec<[u32; 2]>,
    ocupadas: [u64; 64],
    bloques: u64,
}

impl Frontera {
    fn nueva(n: usize) -> Self {
        Self {
            cabeza: vec![VACIO; RANURAS],
            enlaces: vec![[VACIO; 2]; n],
            ocupadas: [0; 64],
            bloques: 0,
        }
    }

    fn poner(&mut self, i: usize, k: usize) {
        let viejo = std::mem::replace(&mut self.cabeza[k], i as u32);
        self.enlaces[i] = [VACIO, viejo];
        if viejo == VACIO {
            self.ocupadas[k / 64] |= 1 << (k % 64);
            self.bloques |= 1 << (k / 64);
        } else {
            self.enlaces[viejo as usize][0] = i as u32;
        }
    }

    fn quitar(&mut self, i: usize, k: usize) {
        let [ant, sig] = self.enlaces[i];
        if ant == VACIO {
            self.cabeza[k] = sig;
            if sig == VACIO {
                self.ocupadas[k / 64] &= !(1 << (k % 64));
                if self.ocupadas[k / 64] == 0 {
                    self.bloques &= !(1 << (k / 64));
                }
            }
        } else {
            self.enlaces[ant as usize][1] = sig;
        }
        if sig != VACIO {
            self.enlaces[sig as usize][0] = ant;
        }
    }

    // Dos niveles de bits permiten saltar intervalos vacíos en tiempo constante.
    fn extraer(&mut self, desde: usize) -> Option<(usize, usize)> {
        if self.bloques == 0 {
            return None;
        }
        let mut b = desde / 64;
        let mut bits = self.ocupadas[b] & (u64::MAX << (desde % 64));
        if bits == 0 {
            let inicio = (b + 1) % 64;
            let salto = self.bloques.rotate_right(inicio as u32).trailing_zeros() as usize;
            b = (inicio + salto) % 64;
            bits = self.ocupadas[b];
        }
        let k = b * 64 + bits.trailing_zeros() as usize;
        let i = self.cabeza[k] as usize;
        self.quitar(i, k);
        Some((i, k))
    }
}

// Longitud del paso multiplicada por una penalización cuadrática de color.
// El alfa menor atenúa el color al acercarse a la transparencia. El propio
// salto de alfa también constituye un borde. Máximo 7 + round(7·8·255²/1024).
fn coste_paso(a: &[u8], b: &[u8], diagonal: bool) -> usize {
    let d2 = |c: usize| u32::from(a[c].abs_diff(b[c])).pow(2);
    let rgb = 2 * d2(0) + 3 * d2(1) + d2(2);
    let energia = rgb * u32::from(a[3].min(b[3])) + 2 * d2(3) * 255;
    let paso = if diagonal { 7 } else { 5 };
    let escala = 1024 * 255;
    (paso + (paso * energia + escala / 2) / escala) as usize
}

/// Segmenta mediante caminos geodésicos desde las pinceladas. Marcas 1 para
/// incluir, 2 para excluir y 0 sin decidir. La máscara devuelve 1 o 0. En
/// caso de empate gana la exclusión. Los componentes aislados sin semillas
/// quedan fuera. Coste lineal con 11 bytes por píxel incluida la salida.
pub fn guiada(rgba: &[u8], w: usize, h: usize, marcas: &[u8]) -> Result<Vec<u8>, String> {
    let n = w.checked_mul(h).ok_or("Dimensiones fuera de intervalo")?;
    if !(1..=24_000_000).contains(&n) || marcas.len() != n || rgba.len() != 4 * n {
        return Err("La capa y las marcas deben coincidir y ocupar hasta 24 megapíxeles.".into());
    }
    let mut presentes = 0;
    for (i, &m) in marcas.iter().enumerate() {
        if m > 2 {
            return Err("Hay una marca de selección desconocida.".into());
        }
        if m != 0 {
            if rgba[4 * i + 3] == 0 {
                return Err(
                    "Las pinceladas deben quedar dentro de la zona visible de la capa.".into(),
                );
            }
            presentes |= m;
        }
    }
    if presentes != 3 {
        return Err(
            "Marca tanto el objeto que quieres separar como la parte que queda fuera.".into(),
        );
    }
    let mut resultado = propagar(rgba, w, h, marcas, None);
    for v in &mut resultado {
        *v = u8::from(*v == 1);
    }
    Ok(resultado)
}

/// Conserva 0 donde ninguna guía llega, 1 para incluir y 2 para excluir.
/// El coste mínimo de un paso axial es 5. Con radio <= 768 la cola acotada
/// termina antes de dar la primera vuelta, incluso con varias semillas.
pub(crate) fn correccion(
    rgba: &[u8],
    w: usize,
    h: usize,
    marcas: &[u8],
    radio: usize,
) -> Result<Vec<u8>, String> {
    let n = marcas.len();
    if w.checked_mul(h) != Some(n)
        || !(1..=24_000_000).contains(&n)
        || rgba.len() != 4 * n
        || radio > 768
        || !marcas.iter().any(|&m| m != 0)
        || marcas
            .iter()
            .enumerate()
            .any(|(i, &m)| m > 2 || (m != 0 && rgba[i * 4 + 3] == 0))
    {
        return Err("Revisa las guías y el alcance de la corrección.".into());
    }
    Ok(propagar(rgba, w, h, marcas, Some(5 * radio)))
}

fn propagar(rgba: &[u8], w: usize, h: usize, marcas: &[u8], tope: Option<usize>) -> Vec<u8> {
    let n = marcas.len();
    let mut frontera = Frontera::nueva(n);
    let mut nivel = vec![NUEVO; n];
    let mut mascara = vec![0; n];
    for (i, &m) in marcas.iter().enumerate() {
        if m != 0 {
            nivel[i] = 0;
            mascara[i] = m;
            frontera.poner(i, 0);
        }
    }

    let mut desde = 0;
    while let Some((i, k)) = frontera.extraer(desde) {
        desde = k;
        nivel[i] = FIJO;
        let (x, y) = (i % w, i / w);
        let a = &rgba[4 * i..4 * i + 4];
        for v in y.saturating_sub(1)..=(y + 1).min(h - 1) {
            for u in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                let j = v * w + u;
                if nivel[j] == FIJO || rgba[4 * j + 3] == 0 {
                    continue;
                }
                let diagonal = x != u && y != v;
                if diagonal && (rgba[4 * (v * w + x) + 3] == 0 || rgba[4 * (y * w + u) + 3] == 0) {
                    continue;
                }
                let paso = coste_paso(a, &rgba[4 * j..4 * j + 4], diagonal);
                if tope.is_some_and(|maximo| k + paso > maximo) {
                    continue;
                }
                if nivel[j] != NUEVO {
                    let previo = (nivel[j] as usize + RANURAS - k) % RANURAS;
                    // Todos los pasos son positivos. Cualquier camino del mismo
                    // coste llega antes de extraer j, incluso entre listas LIFO.
                    if paso == previo {
                        mascara[j] = mascara[j].max(mascara[i]);
                    }
                    if paso >= previo {
                        continue;
                    }
                    frontera.quitar(j, nivel[j] as usize);
                }
                let siguiente = (k + paso) % RANURAS;
                mascara[j] = mascara[i];
                nivel[j] = siguiente as u16;
                frontera.poner(j, siguiente);
            }
        }
    }
    mascara
}
