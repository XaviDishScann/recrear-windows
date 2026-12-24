//! Coste de cortar cada pareja horizontal y vertical de muestras.
//! Se supone RGBA recto de ocho bits en sRGB con blanco D65. El cálculo
//! conserva la resolución y usa memoria auxiliar proporcional al ancho.

type Muestra = [f64; 4];

fn linealizar() -> [f64; 256] {
    std::array::from_fn(|i| {
        let v = i as f64 / 255.;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    })
}

// Cada fila de la matriz RGB lineal → XYZ se divide por su respuesta al
// blanco. Así se obtienen directamente X/Xn, Y/Yn y Z/Zn para CIELAB.
fn lab([r, g, b]: [f64; 3]) -> [f64; 3] {
    let f = |a: f64, c: f64, d: f64| {
        const DELTA: f64 = 6. / 29.;
        let t = (a * r + c * g + d * b) / (a + c + d);
        if t > DELTA * DELTA * DELTA {
            t.cbrt()
        } else {
            t / (3. * DELTA * DELTA) + 4. / 29.
        }
    };
    let x = f(0.4123907992659595, 0.357584339383878, 0.1804807884018343);
    let y = f(0.2126390058715104, 0.715168678767756, 0.0721923153607337);
    let z = f(0.0193308187155919, 0.119194779794626, 0.9505321522496606);
    [116. * y - 16., 500. * (x - y), 200. * (y - z)]
}

fn muestra(p: &[u8], tabla: &[f64; 256]) -> Muestra {
    if p[3] == 0 {
        return [0.; 4];
    }
    let [l, a, b] = lab(std::array::from_fn(|i| tabla[p[i] as usize]));
    let alfa = f64::from(p[3]) / 255.;
    // En opaco la distancia coincide con ΔE76. Centrar L* evita favorecer
    // el blanco o el negro junto a la transparencia. La opacidad tiene el
    // mismo rango que L* y los canales ocultos carecen de peso.
    [alfa * (l - 50.), alfa * a, alfa * b, alfa * 100.]
}

#[derive(Clone, Copy, Default)]
struct Tensor {
    xx: f64,
    xy: f64,
    yy: f64,
}

impl std::ops::Add for Tensor {
    type Output = Self;

    fn add(self, otro: Self) -> Self {
        Self {
            xx: self.xx + otro.xx,
            xy: self.xy + otro.xy,
            yy: self.yy + otro.yy,
        }
    }
}

impl Tensor {
    fn acumular(&mut self, dx: f64, dy: f64) {
        self.xx += dx * dx;
        self.xy += dx * dy;
        self.yy += dy * dy;
    }

    // Coherencia (λ₁−λ₂)/(λ₁+λ₂) por el coseno al cuadrado entre el
    // autovector principal y el eje que une los vecinos. La expresión
    // cerrada evita escoger arbitrariamente un ángulo en zonas isótropas.
    fn apoyo(self, horizontal: bool) -> f64 {
        let traza = self.xx + self.yy;
        if traza == 0. {
            return 0.;
        }
        let dif = self.xx - self.yy;
        let separacion = (dif * dif + 4. * self.xy * self.xy).sqrt();
        let proyeccion = if horizontal { dif } else { -dif };
        ((separacion + proyeccion) / (2. * traza)).clamp(0., 1.)
    }
}

// En cada celda se suman los productos exteriores de los gradientes de
// los cuatro canales. Hacerlo antes de promediar en el espacio evita que
// los lados opuestos de una línea fina se cancelen.
fn celdas(arriba: &[Muestra], abajo: &[Muestra], destino: &mut [Tensor]) {
    for (x, t) in destino.iter_mut().enumerate() {
        let i = x.saturating_sub(1);
        let j = x.min(arriba.len() - 1);
        let mut suma = Tensor::default();
        for k in 0..4 {
            let d1 = abajo[j][k] - arriba[i][k];
            let d2 = arriba[j][k] - abajo[i][k];
            suma.acumular((d1 + d2) * 0.5, (d1 - d2) * 0.5);
        }
        *t = suma;
    }
}

fn coste(a: Muestra, b: Muestra, tensor: Tensor, horizontal: bool) -> u16 {
    let mut d2 = 0.;
    for k in 0..4 {
        let d = a[k] - b[k];
        d2 += d * d;
    }
    // Semiamplitud del peso a 12 unidades con apoyo pleno y a 24 sin
    // orientación dominante. El contraste local sigue siendo necesario
    // aunque haya una arista intensa cerca.
    let q = d2 * (0.25 + 0.75 * tensor.apoyo(horizontal)) / (12. * 12.);
    ((1. + 255. / (1. + q * q)) * f64::from(super::ESCALA)).round() as u16
}

/// En cada posición, coste hacia la derecha y hacia abajo entre 1 y 256 en punto fijo.
/// Cero indica que el vecino correspondiente queda fuera del lienzo.
pub(super) fn calcular(rgba: &[u8], w: usize, h: usize) -> Vec<[u16; 2]> {
    if w == 0 || h == 0 || w.checked_mul(h).and_then(|n| n.checked_mul(4)) != Some(rgba.len()) {
        return Vec::new();
    }
    let tabla = linealizar();
    let leer = |y: usize, fila: &mut [Muestra]| {
        let inicio = 4 * y * w;
        for (v, p) in fila.iter_mut().zip(rgba[inicio..].chunks_exact(4)) {
            *v = muestra(p, &tabla);
        }
    };
    let mut salida = vec![[0; 2]; w * h];
    let mut anterior = vec![[0.; 4]; w];
    let mut actual = vec![[0.; 4]; w];
    let mut siguiente = vec![[0.; 4]; w];
    let mut superior = vec![Tensor::default(); w + 1];
    let mut inferior = vec![Tensor::default(); w + 1];
    let mut arriba = vec![Tensor::default(); w];
    leer(0, &mut actual);
    celdas(&actual, &actual, &mut superior);
    for y in 0..h {
        if y + 1 < h {
            leer(y + 1, &mut siguiente);
            celdas(&actual, &siguiente, &mut inferior);
        } else {
            celdas(&actual, &actual, &mut inferior);
        }
        let mut izquierda = Tensor::default();
        let mut columna = superior[0] + inferior[0];
        for x in 0..w {
            let i = y * w + x;
            // Sumar las cuatro celdas de cada extremo equivale a aplicar
            // pesos [1, 2, 1] × [1, 1] centrados en la pareja horizontal
            // o su traspuesta en la vertical. El factor común se cancela.
            let derecha = superior[x + 1] + inferior[x + 1];
            let centro = columna + derecha;
            if x > 0 {
                salida[i - 1][0] = coste(actual[x - 1], actual[x], izquierda + centro, true);
            }
            if y > 0 {
                salida[i - w][1] = coste(anterior[x], actual[x], arriba[x] + centro, false);
            }
            columna = derecha;
            izquierda = centro;
            arriba[x] = centro;
        }
        std::mem::swap(&mut superior, &mut inferior);
        std::mem::swap(&mut anterior, &mut actual);
        std::mem::swap(&mut actual, &mut siguiente);
    }
    salida
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primarios_y_neutros_d65() {
        for (rgb, esperado) in [
            ([0.; 3], [0., 0., 0.]),
            ([1.; 3], [100., 0., 0.]),
            ([1., 0., 0.], [53.237, 80.090, 67.203]),
            ([0., 1., 0.], [87.736, -86.183, 83.180]),
            ([0., 0., 1.], [32.301, 79.195, -107.856]),
        ] {
            for (v, e) in lab(rgb).into_iter().zip(esperado) {
                assert!((v - e).abs() < 0.01);
            }
        }
        let tabla = linealizar();
        assert!((lab([tabla[128]; 3])[0] - 53.585).abs() < 0.001);
        assert_eq!(muestra(&[12, 200, 70, 0], &tabla), [0.; 4]);
    }

    #[test]
    fn orientacion_y_coherencia() {
        let mut t = Tensor::default();
        assert_eq!(t.apoyo(true), 0.);
        t.acumular(3., 4.);
        assert!((t.apoyo(true) - 0.36).abs() < 1e-12);
        assert!((t.apoyo(false) - 0.64).abs() < 1e-12);
        t.acumular(-4., 3.);
        assert_eq!(t.apoyo(true), 0.);
        assert_eq!(t.apoyo(false), 0.);
    }

    #[test]
    fn coste_acotado_y_simetrico() {
        let mut t = Tensor::default();
        t.acumular(1., 0.);
        let a = [0.; 4];
        let b = [12., 0., 0., 0.];
        let escala = super::super::ESCALA as u16;
        assert_eq!(coste(a, a, t, true), 256 * escala);
        assert_eq!(coste(a, b, t, true), coste(b, a, t, true));
        assert!(coste(a, b, t, true) < coste(a, b, t, false));
        assert!((escala..2 * escala).contains(&coste(a, [100., 0., 0., 0.], t, true)));
    }
}
