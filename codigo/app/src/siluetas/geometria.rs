//! Ajuste del contorno externo de componentes casi rectangulares.
//! Requiere cuatro tramos sostenidos, un perfil de contraste definido,
//! acuerdo entre esquinas y una variación pequeña sobre la frontera previa.
//! No se infiere la forma de elementos internos ni se cambian muestras RGBA.
use super::distancia;

struct Datos<'a> {
    rgba: &'a [u8],
    ancho: usize,
    alto: usize,
    fondo: [u8; 4],
}

fn mediana(v: &mut [usize]) -> usize {
    let centro = v.len() / 2;
    *v.select_nth_unstable(centro).1
}

impl Datos<'_> {
    // Cada proyección se orienta desde el exterior hacia el interior.
    // Se estima el escalón sobre el perfil medio, excluyendo las esquinas.
    fn lado(
        &self,
        tramos: &[[usize; 2]],
        inicio: usize,
        vertical: bool,
        inversa: bool,
    ) -> Option<usize> {
        let limite = if vertical { self.ancho } else { self.alto };
        let trans = if vertical { self.alto } else { self.ancho };
        let borde = |q: &[usize; 2]| if inversa { limite - q[1] } else { q[0] };
        let n = tramos.len();
        let mut puntos: Vec<_> = tramos.iter().map(borde).collect();
        let centro = mediana(&mut puntos);
        if centro < 9 || centro + 9 >= limite || inicio + n > trans {
            return None;
        }
        let lineales = puntos.iter().filter(|&&v| v.abs_diff(centro) <= 3).count();
        if 10 * lineales < 7 * n {
            return None;
        }
        let mut perfil = [0u64; 17];
        let mut cuenta = 0;
        for j in n / 6..n - n / 6 {
            if borde(&tramos[j]).abs_diff(centro) > 3 {
                continue;
            }
            cuenta += 1u64;
            for (k, s) in perfil.iter_mut().enumerate() {
                let u = centro + k - 8;
                let x = if inversa { limite - 1 - u } else { u };
                let y = inicio + j;
                let i = if vertical {
                    y * self.ancho + x
                } else {
                    x * self.ancho + y
                };
                *s += u64::from(distancia(&self.rgba[i * 4..], self.fondo));
            }
        }
        if cuenta == 0 {
            return None;
        }
        let exterior = perfil[..4].iter().sum::<u64>() / 4;
        // Primer cruce de media altura del escalón. La altura se estima
        // localmente para no confundir una línea delgada con su interior.
        for j in 5..=11 {
            let pico = perfil[j].max(perfil[j + 1]);
            // Compensar el sobreimpulso del filtro de captura en los
            // escalones sostenidos. Ante un trazo aislado usar su máximo.
            let altura = if 2 * perfil[j + 2] >= pico + exterior {
                (perfil[j + 1] + perfil[j + 2]) / 2
            } else {
                pico
            };
            if pico > exterior + 12 * cuenta
                && 2 * perfil[j] >= altura + exterior
                && perfil[j] > exterior + 8 * cuenta
                && perfil[j + 1] > exterior + 8 * cuenta
            {
                let x = centro + j - 8;
                return Some(if inversa { limite - x } else { x });
            }
        }
        None
    }
}

#[derive(Clone, Copy)]
struct Forma {
    caja: [usize; 4], // caja semiabierta
    radio: i64,       // unidades de 1/1024 de muestra
    dispersion: f64,  // recorrido de las cuatro estimaciones independientes
}
const ESCALA: i64 = 1024;
impl Forma {
    fn contiene(self, x: usize, y: usize) -> bool {
        let [a, b, c, d] = self.caja;
        if x < a || x >= c || y < b || y >= d {
            return false;
        }
        let u = (self.radio - ESCALA * (x - a).min(c - x - 1) as i64 - ESCALA / 2).max(0);
        let v = (self.radio - ESCALA * (y - b).min(d - y - 1) as i64 - ESCALA / 2).max(0);
        u * u + v * v <= self.radio * self.radio
    }
}

// El umbral utilizado para encontrar una componente puede desplazar
// sistemáticamente la curva. Localizar de nuevo la transición por el
// cruce de media altura del gradiente local, sobre la señal de entrada.
fn cruce(
    datos: &Datos,
    vertical: bool,
    y: usize,
    fin: usize,
    opuesto: bool,
    salto: usize,
) -> Option<f64> {
    let longitud = if vertical { datos.ancho } else { datos.alto };
    let valor = |i: usize| {
        let x = if opuesto { fin - 1 - i } else { fin + i };
        let j = if vertical {
            y * datos.ancho + x
        } else {
            x * datos.ancho + y
        };
        f64::from(distancia(&datos.rgba[4 * j..], datos.fondo))
    };
    let tope = if opuesto { fin } else { longitud - fin };
    let mut mejor = None;
    let mut fuerza = 0.;
    for i in salto.saturating_sub(2).max(1)..(salto + 4).min(tope - 1) {
        let (a, b, c, d) = (
            valor(i.saturating_sub(2)),
            valor(i - 1),
            valor(i),
            valor(i + 1),
        );
        let gradiente = c + d - a - b;
        if gradiente > fuerza && c > b {
            let mitad = (a + b + c + d) * 0.25;
            mejor = Some(i as f64 - 0.5 + ((mitad - b) / (c - b)).clamp(0., 1.));
            fuerza = gradiente;
        }
    }
    mejor
}

fn centro_robusto(v: &mut [f64]) -> f64 {
    v.sort_unstable_by(f64::total_cmp);
    (v[(v.len() - 1) / 2] + v[v.len() / 2]) * 0.5
}

// En coordenadas locales de cada esquina, el círculo tangente a los dos
// lados cumple (u-r)²+(v-r)²=r², con r=u+v+sqrt(2uv) en el arco exterior.
// Se usan medianas sobre ambos ejes para reducir el sesgo de discretización.
fn radio(
    datos: &Datos,
    filas: &[[usize; 2]],
    columnas: &[[usize; 2]],
    origen: [usize; 2],
    caja: [usize; 4],
) -> Option<(i64, f64)> {
    let [a, b, c, d] = caja;
    let maximo = (c - a).min(d - b) / 4;
    let mut radios = [0.; 4];
    for (k, r) in radios.iter_mut().enumerate() {
        let derecha = k & 1 != 0;
        let abajo = k & 2 != 0;
        let mut muestras = Vec::new();
        for (lineas, base, q0, q1, fin, retro, opuesto, vertical) in [
            (
                filas,
                origen[1],
                b,
                d,
                if derecha { c } else { a },
                abajo,
                derecha,
                true,
            ),
            (
                columnas,
                origen[0],
                a,
                c,
                if abajo { d } else { b },
                derecha,
                abajo,
                false,
            ),
        ] {
            for i in 0..maximo {
                let y = if retro { q1 - 1 - i } else { q0 + i };
                let Some(par) = y.checked_sub(base).and_then(|j| lineas.get(j)) else {
                    continue;
                };
                let salto = if opuesto {
                    fin.saturating_sub(par[1])
                } else {
                    par[0].saturating_sub(fin)
                };
                let u = i as f64 + 0.5;
                if salto < 2 || u > 2. * (salto + 3) as f64 {
                    continue;
                }
                if let Some(v) = cruce(datos, vertical, y, fin, opuesto, salto)
                    && u <= 2. * v
                {
                    muestras.push(u + v + (2. * u * v).sqrt());
                }
            }
        }
        if muestras.len() >= 3 {
            *r = centro_robusto(&mut muestras);
        }
    }
    let medio = centro_robusto(&mut radios);
    if medio > maximo as f64 || radios.iter().any(|&v| (v - medio).abs() > 5. + medio / 4.) {
        return None;
    }
    Some((
        (medio * ESCALA as f64).round() as i64,
        radios[3] - radios[0],
    ))
}

// Para superficies repetidas de tamaño y curvatura compatibles, usar
// una mediana conjunta. Conservar la fracción en mediciones consistentes.
// Si la dispersión es mayor que una muestra, regularizar el parámetro
// común en la cuadrícula de entrada. La caja de cada pieza sigue siendo
// independiente y el comparador sigue exigiendo la arista exacta.
fn consenso(f: Forma, formas: &[Option<Forma>]) -> i64 {
    // Las esquinas que ya concuerdan dentro de una muestra son
    // informativas por sí mismas. No desplazarlas hacia la media.
    if f.radio == 0 || f.dispersion < 1. {
        return f.radio;
    }
    let dimensiones = |q: Forma| {
        let [a, b, c, d] = q.caja;
        let mut tam = [c - a, d - b];
        tam.sort_unstable();
        tam
    };
    let tam = dimensiones(f);
    let mut grupo = Vec::new();
    for &otra in formas.iter().flatten() {
        let similar = tam
            .into_iter()
            .zip(dimensiones(otra))
            .all(|(a, b)| a.abs_diff(b) * 50 <= a.min(b));
        if similar && otra.radio > 0 && (f.radio - otra.radio).abs() * 10 <= f.radio.min(otra.radio)
        {
            grupo.push(otra.radio);
        }
    }
    if grupo.len() < 3 {
        return f.radio;
    }
    grupo.sort_unstable();
    let total = grupo.len();
    let central = (grupo[(total - 1) / 2] + grupo[total / 2] + 1) / 2;
    let amplitud = grupo[total - 1] - grupo[0];
    if amplitud > ESCALA {
        (central + ESCALA / 2) / ESCALA * ESCALA
    } else {
        central
    }
}

pub(super) fn ajustar(
    rgba: &[u8],
    w: usize,
    h: usize,
    fondo: [u8; 4],
    mapa: &mut [u8],
    areas: &mut [(usize, u8)],
) {
    let datos = Datos {
        rgba,
        ancho: w,
        alto: h,
        fondo,
    };
    let mut cajas = vec![[w, h, 0, 0]; areas.len() + 2];
    for (i, &id) in mapa.iter().enumerate() {
        if id < 2 {
            continue;
        }
        let b = &mut cajas[id as usize];
        let (x, y) = (i % w, i / w);
        b[0] = b[0].min(x);
        b[1] = b[1].min(y);
        b[2] = b[2].max(x + 1);
        b[3] = b[3].max(y + 1);
    }
    let mut formas = vec![None; cajas.len()];
    for (area, id) in areas.iter() {
        let [x0, y0, x1, y1] = cajas[*id as usize];
        let (an, al) = (x1 - x0, y1 - y0);
        if an.min(al) < 32 || *area * 10 < an * al * 9 {
            continue;
        }
        let mut filas = vec![[w, 0]; al];
        let mut columnas = vec![[h, 0]; an];
        for (v, f) in filas.iter_mut().enumerate() {
            for (u, g) in columnas.iter_mut().enumerate() {
                let (x, y) = (u + x0, v + y0);
                if mapa[y * w + x] != *id {
                    continue;
                }
                f[0] = f[0].min(x);
                f[1] = x + 1;
                g[0] = g[0].min(y);
                g[1] = y + 1;
            }
        }
        let [Some(a), Some(b), Some(c), Some(d)] = [
            datos.lado(&filas, y0, true, false),
            datos.lado(&columnas, x0, false, false),
            datos.lado(&filas, y0, true, true),
            datos.lado(&columnas, x0, false, true),
        ] else {
            continue;
        };
        if c <= a + 16 || d <= b + 16 {
            continue;
        }
        let caja = [a, b, c, d];
        let Some((radio, dispersion)) = radio(&datos, &filas, &columnas, [x0, y0], caja) else {
            continue;
        };
        formas[*id as usize] = Some(Forma {
            caja,
            radio,
            dispersion,
        });
    }
    for (area, id) in areas.iter_mut() {
        let Some(mut forma) = formas[*id as usize] else {
            continue;
        };
        let [x0, y0, x1, y1] = cajas[*id as usize];
        let [a, b, c, d] = forma.caja;
        forma.radio = consenso(forma, &formas);
        let mut cambios = Vec::new();
        let mut valida = true;
        let limite = 4 * (c - a + d - b);
        'filas: for y in y0.min(b)..y1.max(d) {
            for x in x0.min(a)..x1.max(c) {
                let i = y * w + x;
                let dentro = forma.contiene(x, y);
                if dentro == (mapa[i] == *id) {
                    continue;
                }
                // Preservar las separaciones, las muescas y los apéndices
                // reales. Solo se admite una franja estrecha de corrección.
                let vecino = [i.wrapping_sub(w), i + w, i.wrapping_sub(1), i + 1];
                if (dentro
                    && (mapa[i] != 0 || vecino.iter().any(|&j| mapa[j] != 0 && mapa[j] != *id)))
                    || cambios.len() >= limite
                    || x + 5 < a
                    || x >= c + 5
                    || y + 5 < b
                    || y >= d + 5
                    || (dentro
                        && x >= a + 5
                        && x + 5 < c
                        && y >= b + 5
                        && y + 5 < d
                        && forma.contiene(x - 5, y - 5)
                        && forma.contiene(x + 5, y - 5)
                        && forma.contiene(x - 5, y + 5)
                        && forma.contiene(x + 5, y + 5))
                {
                    valida = false;
                    break 'filas;
                }
                cambios.push((i, dentro));
            }
        }
        if valida {
            for (i, dentro) in cambios {
                if dentro {
                    mapa[i] = *id;
                    *area += 1;
                } else {
                    mapa[i] = 0;
                    *area -= 1;
                }
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn consenso_independiente_del_orden_y_conserva_las_formas_distintas() {
        let f = |r| Forma {
            caja: [0, 0, 500, 300],
            radio: r,
            dispersion: 2.,
        };
        let mut v = [
            Some(f(18 * ESCALA)),
            Some(f(17 * ESCALA)),
            Some(f(18 * ESCALA + 250)),
            Some(f(0)),
            Some(f(6 * ESCALA)),
            None,
        ];
        assert_eq!(consenso(f(17 * ESCALA), &v), 18 * ESCALA);
        v.reverse();
        assert_eq!(consenso(f(17 * ESCALA), &v), 18 * ESCALA);
        assert_eq!(consenso(f(0), &v), 0);
        assert_eq!(consenso(f(6 * ESCALA), &v), 6 * ESCALA);
        let precisa = Forma {
            dispersion: 0.2,
            ..f(17 * ESCALA)
        };
        assert_eq!(consenso(precisa, &v), precisa.radio);
    }
    #[test]
    fn caja_semiabierta_y_arco() {
        let mut f = Forma {
            caja: [100, 80, 300, 190],
            radio: 0,
            dispersion: 0.,
        };
        assert!(f.contiene(100, 80) && f.contiene(299, 189));
        assert!(!f.contiene(300, 100) && !f.contiene(99, 100));
        f.radio = 20 * ESCALA;
        assert!(!f.contiene(100, 80) && f.contiene(120, 80));
        assert!(f.contiene(299, 169) && !f.contiene(299, 189));
    }
}
