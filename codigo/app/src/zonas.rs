//! Comparación a resolución nativa. Se barren los bordes de los rectángulos
//! por filas para clasificar cada cambio una sola vez, aun con solapamientos.
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cuenta {
    pub n: usize,
    pub maximo: u8,
    pub suma: u64,
    /// Primer cambio [x, y] en orden de lectura, desde cero.
    pub primero: Option<[usize; 2]>,
}

impl Cuenta {
    /// Promedio del mayor cambio absoluto por píxel RGB cambiado.
    pub fn media(&self) -> f64 {
        if self.n == 0 {
            0.0
        } else {
            self.suma as f64 / self.n as f64
        }
    }

    fn tramo(&mut self, original: &[u8], actual: &[u8], x: usize, y: usize) {
        for (i, (a, b)) in original
            .chunks_exact(4)
            .zip(actual.chunks_exact(4))
            .enumerate()
        {
            let d = a[0]
                .abs_diff(b[0])
                .max(a[1].abs_diff(b[1]))
                .max(a[2].abs_diff(b[2]));
            if d != 0 {
                self.primero.get_or_insert([x + i, y]);
                self.n += 1;
                self.maximo = self.maximo.max(d);
                self.suma += u64::from(d);
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Informe {
    pub total: Cuenta,
    pub previsto: Cuenta,
    pub fuera: Cuenta,
    pub protegido: Cuenta,
}

struct Evento {
    y: usize,
    izquierda: usize,
    derecha: usize,
    clase: usize,
    delta: isize,
}

/// Compara dos buffers RGBA de ocho bits por canal, ignorando el alfa.
/// Cada rectángulo [x0,y0,x1,y1] incluye los píxeles con intersección de área
/// positiva. Se admiten esquinas en cualquier orden. Una zona protegida tiene
/// prioridad incluso donde se superponen varias autorizaciones.
pub fn medir(
    original: &[u8],
    actual: &[u8],
    w: usize,
    h: usize,
    autorizadas: &[[f64; 4]],
    protegidas: &[[f64; 4]],
) -> Result<Informe, String> {
    let pixeles = w.checked_mul(h).ok_or("Dimensiones fuera de rango.")?;
    if pixeles == 0
        || pixeles as u128 * 255 > u64::MAX as u128
        || pixeles.checked_mul(4) != Some(original.len())
        || actual.len() != original.len()
    {
        return Err("Las dimensiones y los dos buffers RGBA deben coincidir.".into());
    }
    let mut eventos = Vec::new();
    for (clase, zonas) in [autorizadas, protegidas].into_iter().enumerate() {
        for &[a, b, c, d] in zonas {
            if ![a, b, c, d].into_iter().all(f64::is_finite) {
                return Err("Las coordenadas de las zonas deben ser finitas.".into());
            }
            if a == c || b == d {
                continue;
            }
            // La conversión a usize satura las coordenadas negativas en cero.
            let izquierda = a.min(c).floor() as usize;
            let derecha = (a.max(c).ceil() as usize).min(w);
            let arriba = b.min(d).floor() as usize;
            let abajo = (b.max(d).ceil() as usize).min(h);
            if izquierda >= derecha || arriba >= abajo {
                continue;
            }
            for (y, delta) in [(arriba, 1), (abajo, -1)] {
                eventos.push(Evento {
                    y,
                    izquierda,
                    derecha,
                    clase,
                    delta,
                });
            }
        }
    }
    eventos.sort_unstable_by_key(|e| e.y);
    let mut eventos = eventos.into_iter().peekable();
    // En cada extremo horizontal se suma o resta una cobertura de cada clase.
    // La memoria auxiliar depende de las zonas, incluso si la imagen es grande.
    let mut bordes = BTreeMap::<usize, [isize; 2]>::new();
    let mut informe = Informe::default();
    let filas = original.chunks_exact(4 * w).zip(actual.chunks_exact(4 * w));
    for (y, (a, b)) in filas.enumerate() {
        while let Some(e) = eventos.next_if(|e| e.y == y) {
            for (x, delta) in [(e.izquierda, e.delta), (e.derecha, -e.delta)] {
                let cambio = bordes.entry(x).or_default();
                cambio[e.clase] += delta;
                if *cambio == [0, 0] {
                    bordes.remove(&x);
                }
            }
        }
        if a == b {
            continue;
        }
        let mut inicio = 0;
        let mut activas = [0isize; 2];
        for (&fin, cambio) in bordes.iter().chain(std::iter::once((&w, &[0, 0]))) {
            if inicio < fin {
                let cuenta = if activas[1] > 0 {
                    &mut informe.protegido
                } else if activas[0] > 0 {
                    &mut informe.previsto
                } else {
                    &mut informe.fuera
                };
                cuenta.tramo(&a[4 * inicio..4 * fin], &b[4 * inicio..4 * fin], inicio, y);
            }
            activas[0] += cambio[0];
            activas[1] += cambio[1];
            inicio = fin;
        }
    }
    let total = &mut informe.total;
    for cuenta in [&informe.previsto, &informe.fuera, &informe.protegido] {
        total.n += cuenta.n;
        total.maximo = total.maximo.max(cuenta.maximo);
        total.suma += cuenta.suma;
        if let Some([x, y]) = cuenta.primero
            && total.primero.is_none_or(|[u, v]| (y, x) < (v, u))
        {
            total.primero = cuenta.primero;
        }
    }
    Ok(informe)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignora_alfa_y_mide_el_maximo_absoluto_por_pixel() {
        let a = [
            100, 20, 89, 99, 170, 230, 10, 190, 255, 4, 255, 0, 0, 0, 0, 0,
        ];
        let b = [100, 20, 89, 0, 170, 229, 10, 190, 244, 9, 0, 0, 2, 0, 1, 0];
        let r = medir(&a, &b, 2, 2, &[], &[]).unwrap();
        assert_eq!(r.total, r.fuera);
        assert_eq!(r.total.primero, Some([1, 0]));
        assert_eq!(r.total.n, 3);
        assert_eq!(r.total.maximo, 255);
        assert_eq!(r.total.media(), 86.);
        assert_eq!(r.protegido.media(), 0.);
        assert_eq!(medir(&a, &a, 2, 2, &[], &[]).unwrap(), Informe::default());
    }

    #[test]
    fn solapamiento_recorte_y_prioridad() {
        let a = [0; 48];
        let b = [
            1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0, 4, 0, 0, 0, 5, 0, 0, 0, 6, 0, 0, 0, 7, 0, 0, 0, 8,
            0, 0, 0, 9, 0, 0, 0, 10, 0, 0, 0, 11, 0, 0, 0, 12, 0, 0, 0,
        ];
        let permitidas = [[-2., 0., 2.2, 2.], [3.75, 2., 1., 0.]];
        let protegidas = [[1., 0., 2.01, 3.5], [2., 1., 3.01, 2.]];
        let r = medir(&a, &b, 4, 3, &permitidas, &protegidas).unwrap();
        let datos = |c: &Cuenta| (c.n, c.suma, c.maximo, c.primero.unwrap());
        assert_eq!(datos(&r.previsto), (3, 10, 5, [0, 0]));
        assert_eq!(datos(&r.protegido), (7, 47, 11, [1, 0]));
        assert_eq!(datos(&r.fuera), (2, 21, 12, [0, 2]));
        assert_eq!(datos(&r.total), (12, 78, 12, [0, 0]));
        assert_eq!(r.total.media(), 6.5);
        let duplicadas = [protegidas[1], protegidas[0], protegidas[0]];
        assert_eq!(r, medir(&b, &a, 4, 3, &permitidas, &duplicadas).unwrap());
    }

    #[test]
    fn los_bordes_cambian_incluso_en_filas_identicas() {
        let a = [0; 24];
        let b = [
            0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 9, 0, 0, 0, 3, 0, 0, 0,
        ];
        let autorizadas = [[0., 1.75, 1., 3.], [1.5, 0., 1.5, 3.]];
        let protegidas = [[1., 1., 2., 2.1], [0., 0., 1., 1.], [2., 0., 2.1, 2.]];
        let r = medir(&a, &b, 2, 3, &autorizadas, &protegidas).unwrap();
        assert_eq!(r.total.primero, Some([1, 0]));
        assert_eq!(r.fuera.suma, 1);
        assert_eq!(r.previsto.suma, 9);
        assert_eq!(r.protegido.suma, 3);
    }

    #[test]
    fn rechaza_dimensiones_y_coordenadas_invalidas() {
        assert!(medir(&[], &[], 0, 2, &[], &[]).is_err());
        assert!(medir(&[], &[], usize::MAX, 2, &[], &[]).is_err());
        assert!(medir(&[0; 4], &[0; 3], 1, 1, &[], &[]).is_err());
        for mal in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(medir(&[0; 4], &[0; 4], 1, 1, &[], &[[0., 0., mal, 2.]]).is_err());
        }
    }
}
