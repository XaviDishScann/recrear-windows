//! Distancias euclídeas entre puntos medios de aristas interiores.
//!
//! La malla doble sitúa los centros de píxel en coordenadas pares. Una
//! arista horizontal o vertical tiene una coordenada impar y otra par.
//! Se conserva el cuadrado entero de la distancia hasta calcular la raíz.
//!
//! Transformada separable por envolvente inferior de parábolas, según
//! P. F. Felzenszwalb y D. P. Huttenlocher, «Distance Transforms of Sampled
//! Functions», Theory of Computing 8 (2012), 415–428.
//! <https://theoryofcomputing.org/articles/v008a019/>
//!
//! La primera dimensión se recorre con dos cursores por columna. No se
//! materializa la malla doble. Tiempo O(w·h), memoria O(w + 2^16).

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub(super) struct Distancias {
    pub(super) media_px: f64,
    pub(super) hausdorff_px: f64,
    pub(super) hd95_px: f64,
}

#[derive(Clone, Copy)]
struct Etiquetas<'a> {
    datos: &'a [u8],
    paso: usize,
    ancho: usize,
}

impl Etiquetas<'_> {
    // Solo se consultan posiciones de paridad mixta. No se incluye el marco.
    #[inline]
    fn borde(self, x: usize, y: usize) -> bool {
        let i = y / 2 * self.ancho + x / 2;
        let j = i + if x % 2 == 1 { 1 } else { self.ancho };
        let p = self.paso;
        self.datos[i * p..(i + 1) * p] != self.datos[j * p..(j + 1) * p]
    }

    fn siguiente(self, x: usize, mut y: usize, alto: usize) -> usize {
        while y < alto {
            if self.borde(x, y) {
                return y;
            }
            y += 2;
        }
        alto
    }
}

#[derive(Clone, Copy)]
struct Parabola {
    centro: i64,
    base: i64,
    desde: i64,
}

impl Parabola {
    fn valor(self, x: i64) -> i64 {
        self.base + (x - self.centro).pow(2)
    }
}

// Los centros se insertan en orden creciente. Para hallar el primer entero
// donde la nueva parábola gana se cancela x² y se redondea hacia arriba
// la intersección, también cuando el numerador es negativo.
fn insertar(pila: &mut Vec<Parabola>, centro: i64, base: i64) {
    let mut nueva = Parabola {
        centro,
        base,
        desde: 0,
    };
    while let Some(&ultima) = pila.last() {
        let dx = centro - ultima.centro;
        let cruce = -(ultima.valor(0) - nueva.valor(0)).div_euclid(2 * dx);
        if cruce > ultima.desde {
            nueva.desde = cruce;
            break;
        }
        pila.pop();
    }
    pila.push(nueva);
}

// Una pasada produce un único valor por borde de origen, incluso si hay
// varios bordes de destino a la misma distancia. Cada cursor solo avanza.
fn recorrer(
    origen: Etiquetas<'_>,
    destino: Etiquetas<'_>,
    ancho: usize,
    alto: usize,
    mut recibir: impl FnMut(u32),
) -> Option<()> {
    let mut previo = vec![alto; ancho];
    let mut proximo: Vec<_> = (0..ancho)
        .map(|x| destino.siguiente(x, 1 - x % 2, alto))
        .collect();
    if proximo.iter().all(|&t| t == alto) {
        return None;
    }
    let mut pila = Vec::with_capacity(ancho);
    for y in 0..alto {
        let mut puntos = (1 - y % 2..ancho)
            .step_by(2)
            .filter(|&x| origen.borde(x, y))
            .peekable();
        if puntos.peek().is_none() {
            continue;
        }
        pila.clear();
        for x in 0..ancho {
            while proximo[x] < y {
                previo[x] = proximo[x];
                proximo[x] = destino.siguiente(x, proximo[x] + 2, alto);
            }
            let mut dy = alto;
            if previo[x] != alto {
                dy = y - previo[x];
            }
            if proximo[x] != alto {
                dy = dy.min(proximo[x] - y);
            }
            if dy != alto {
                insertar(&mut pila, x as i64, (dy as i64).pow(2));
            }
        }
        let mut k = 0;
        for x in puntos {
            while k + 1 < pila.len() && pila[k + 1].desde <= x as i64 {
                k += 1;
            }
            recibir(pila[k].valor(x as i64) as u32);
        }
    }
    Some(())
}

#[derive(Clone, Copy)]
struct Sentido {
    cantidad: u32,
    suma: f64,
    maximo: u32,
    p95: u32,
}

fn posicion(hist: &[u32], mut rango: u32) -> Option<(usize, u32)> {
    for (i, &n) in hist.iter().enumerate() {
        if rango <= n {
            return Some((i, rango));
        }
        rango -= n;
    }
    None
}

fn dirigido(
    origen: Etiquetas<'_>,
    destino: Etiquetas<'_>,
    ancho: usize,
    alto: usize,
) -> Option<Sentido> {
    // Selección exacta por dígitos. Conservar los bits bajos del bloque
    // cero evita otra pasada cuando el percentil queda por debajo de 128 px.
    let mut altos = vec![0u32; 1 << 16];
    let mut bajos = vec![0u32; 1 << 16];
    let (mut cantidad, mut maximo) = (0u32, 0u32);
    let (mut suma, mut error) = (0.0, 0.0);
    recorrer(origen, destino, ancho, alto, |d| {
        cantidad += 1;
        maximo = maximo.max(d);
        altos[(d >> 16) as usize] += 1;
        if d < 1 << 16 {
            bajos[d as usize] += 1;
        }
        // Suma compensada en unidades de media muestra.
        let termino = f64::from(d).sqrt() - error;
        let nueva = suma + termino;
        error = (nueva - suma) - termino;
        suma = nueva;
    })?;
    if cantidad == 0 {
        return None;
    }
    let rango = cantidad - cantidad / 20; // ceil(0,95·n)
    let (grupo, resto) = posicion(&altos, rango)?;
    if grupo != 0 {
        bajos.fill(0);
        recorrer(origen, destino, ancho, alto, |d| {
            if (d >> 16) as usize == grupo {
                bajos[(d & 0xffff) as usize] += 1;
            }
        })?;
    }
    let (dentro, _) = posicion(&bajos, resto)?;
    Some(Sentido {
        cantidad,
        suma,
        maximo,
        p95: ((grupo << 16) | dentro) as u32,
    })
}

fn combinar(a: Sentido, b: Sentido) -> Distancias {
    Distancias {
        media_px: 0.5 * (a.suma + b.suma) / f64::from(a.cantidad + b.cantidad),
        hausdorff_px: 0.5 * f64::from(a.maximo.max(b.maximo)).sqrt(),
        hd95_px: 0.5 * f64::from(a.p95.max(b.p95)).sqrt(),
    }
}

pub(super) fn medir(
    w: usize,
    h: usize,
    pred: &[u8],
    referencia: &[u8],
    paso: usize,
) -> Option<Distancias> {
    let n = w.checked_mul(h)?;
    if n == 0
        || n > 24_000_000
        || paso == 0
        || pred.len() != n
        || referencia.len() != n.checked_mul(paso)?
    {
        return None;
    }
    let (ancho, alto) = (2 * w - 1, 2 * h - 1);
    // El límite del lienzo de Capas (30 000 por eje y 24 Mpx) garantiza
    // este intervalo. Se comprueba también para llamadas independientes.
    if (ancho as u64 - 1).pow(2) + (alto as u64 - 1).pow(2) > u64::from(u32::MAX) {
        return None;
    }
    let a = Etiquetas {
        datos: pred,
        paso: 1,
        ancho: w,
    };
    let b = Etiquetas {
        datos: referencia,
        paso,
        ancho: w,
    };
    Some(combinar(
        dirigido(a, b, ancho, alto)?,
        dirigido(b, a, ancho, alto)?,
    ))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn envolvente_equivale_al_minimo_exhaustivo() {
        for a in [0, 1, 17, 900_000] {
            for b in [0, 2, 8, 64] {
                let datos = [(0, a), (2, b), (3, 5), (9, 1), (12, 6)];
                let mut pila = Vec::new();
                for (x, base) in datos {
                    insertar(&mut pila, x, base);
                }
                for t in 0..24i64 {
                    let i = pila.partition_point(|p| p.desde <= t) - 1;
                    let exacto = datos.iter().map(|&(x, c)| (t - x).pow(2) + c).min();
                    assert_eq!(Some(pila[i].valor(t)), exacto);
                }
            }
        }
    }

    #[test]
    fn percentil_discreto_con_empates() {
        assert_eq!(posicion(&[0, 18, 1, 1], 19), Some((2, 1)));
        assert_eq!(posicion(&[0, 18, 0, 3], 20), Some((3, 2)));
        assert_eq!(posicion(&[0, 1], 2), None);
    }

    #[test]
    fn media_ponderada_y_maximos_por_sentido() {
        let a = Sentido {
            cantidad: 20,
            suma: 44.,
            maximo: 36,
            p95: 4,
        };
        let b = Sentido {
            cantidad: 1,
            suma: 4.,
            maximo: 16,
            p95: 16,
        };
        let d = combinar(a, b);
        assert_eq!(d.media_px, 24. / 21.);
        assert_eq!(d.hausdorff_px, 3.);
        assert_eq!(d.hd95_px, 2.);
    }
}
