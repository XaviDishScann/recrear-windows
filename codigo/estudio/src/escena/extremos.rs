//! Límites geométricos de los trazados cúbicos cerrados para seleccionar
//! y alinear. El repintado sigue usando su rectángulo conservador.
use super::T;
use recrear_nucleo::nucleo::Node;

fn rango([p, a, b, q]: [f64; 4]) -> (f64, f64) {
    let (mut minimo, mut maximo) = (p.min(q), p.max(q));
    if a.min(b) >= minimo && a.max(b) <= maximo {
        return (minimo, maximo);
    }

    // B'(t)/3 en base de Bernstein tiene por controles las tres diferencias.
    // Normalizar antes de calcular el discriminante evita un umbral absoluto
    // y conserva el mismo criterio para piezas grandes y pequeñas.
    let d = [a - p, b - a, q - b];
    let escala = d[0].abs().max(d[1].abs()).max(d[2].abs());
    let [u, v, w] = d.map(|z| z / escala);
    let lineal = v - u;
    let cuadratico = (w - v) - lineal;
    let mut incluir = |t: f64| {
        if t > 0. && t < 1. {
            // De Casteljau con los controles de la curva original.
            let mezclar = |x: f64, y: f64| (1. - t) * x + t * y;
            let medio = mezclar(a, b);
            let z = mezclar(mezclar(mezclar(p, a), medio), mezclar(medio, mezclar(b, q)));
            minimo = minimo.min(z);
            maximo = maximo.max(z);
        }
    };
    if cuadratico == 0. {
        if lineal != 0. {
            incluir(-u / (2. * lineal));
        }
    } else {
        // Para A t² + 2 B t + u, B² − A u = v² − u w. Compensar el
        // redondeo de u w y usar el producto de las raíces para la pequeña.
        let producto = u * w;
        let delta = v.mul_add(v, -producto) + (-u).mul_add(w, producto);
        if delta > 0. {
            let s = -lineal - delta.sqrt().copysign(lineal);
            incluir(s / cuadratico);
            incluir(u / s);
        } else if delta == 0. {
            incluir(-lineal / cuadratico);
        }
    }
    (minimo, maximo)
}

pub(super) fn rotada(paths: &[Vec<Node>], piv: (f64, f64), t: &T) -> Option<[f64; 4]> {
    let (s, c) = t.rot.to_radians().sin_cos();
    let proyectar = |x: f64, y: f64| {
        let u = (x - piv.0) * t.sx;
        let v = (y - piv.1) * t.sy;
        [u * c - v * s, u * s + v * c]
    };
    let mut limites = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for sp in paths {
        let Some(mut a) = sp.last() else { continue };
        let mut inicio = proyectar(a.x, a.y);
        // Empezar por el tramo de cierre, desde el último nodo al primero.
        for b in sp {
            let salida = proyectar(a.ox, a.oy);
            let entrada = proyectar(b.ix, b.iy);
            let fin = proyectar(b.x, b.y);
            for eje in 0..2 {
                let puntos = [inicio[eje], salida[eje], entrada[eje], fin[eje]];
                if !puntos.into_iter().all(f64::is_finite) {
                    return None;
                }
                let (min, max) = rango(puntos);
                limites[eje] = limites[eje].min(min);
                limites[eje + 2] = limites[eje + 2].max(max);
            }
            inicio = fin;
            a = b;
        }
    }
    // Posponer la traslación mantiene pequeñas diferencias entre controles
    // aun cuando se sitúa la pieza lejos del origen.
    for i in [0, 2] {
        limites[i] += piv.0 + t.dx;
        limites[i + 1] += piv.1 + t.dy;
    }
    limites.into_iter().all(f64::is_finite).then_some(limites)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constante_y_derivada_lineal() {
        assert_eq!(rango([7.; 4]), (7., 7.));
        assert_eq!(rango([0., 4., 4., 0.]), (0., 3.));
    }

    #[test]
    fn extremos_interiores_a_distintas_escalas() {
        for k in [1e-120, 1., 1e120] {
            let (min, max) = rango([0., k, -k, 0.]);
            let esperado = 1. / (2. * 3f64.sqrt());
            assert!((min / k + esperado).abs() < 1e-14);
            assert!((max / k - esperado).abs() < 1e-14);
        }
    }

    #[test]
    fn raiz_cercana_al_origen() {
        let (min, max) = rango([0., 1., -1e18, -1e18]);
        assert_eq!(min, -1e18);
        assert!((max / 7.5e-19 - 1.).abs() < 1e-14);
    }

    #[test]
    fn extremo_interior_del_cierre_tras_girar() {
        let a = Node {
            x: 0.,
            y: 0.,
            ix: 4.,
            iy: 4.,
            ox: 0.,
            oy: 0.,
        };
        let b = Node {
            x: 1.,
            y: -1.,
            ix: 1.,
            iy: -1.,
            ox: 4.,
            oy: 4.,
        };
        let t = T {
            rot: 45.,
            ..T::default()
        };
        let [_, _, x, y] = rotada(&[vec![a, b]], (0., 0.), &t).unwrap();
        assert!((x - 2f64.sqrt()).abs() < 1e-14);
        assert!((y - 3. * 2f64.sqrt()).abs() < 1e-14);
    }

    #[test]
    fn giro_y_escala_sobre_el_trazado() {
        let nodo = |x, y| Node {
            x,
            y,
            ix: x,
            iy: y,
            ox: x,
            oy: y,
        };
        let puntos = vec![nodo(-1., -2.), nodo(0., 0.), nodo(1., 2.)];
        let t = T {
            dx: 7.,
            dy: -4.,
            sx: 2.,
            sy: 1.,
            rot: 45.,
        };
        let [x0, y0, x1, y1] = rotada(&[puntos], (0., 0.), &t).unwrap();
        assert!((x0 - 7.).abs() < 1e-14 && (x1 - 7.).abs() < 1e-14);
        assert!((y0 + 4. + 8f64.sqrt()).abs() < 1e-14);
        assert!((y1 + 4. - 8f64.sqrt()).abs() < 1e-14);
    }
}
