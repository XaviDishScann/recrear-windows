//! Reconstrucción de bordes planos. En una transición de dos tintas, el
//! color observado mide el área cubierta por cada tinta. Se estima una recta
//! local, se invierte su cobertura y se integra sobre los nuevos subpíxeles.
use crate::contornos;
type Color = [f64; 3];

fn resta(a: Color, b: Color) -> Color {
    std::array::from_fn(|i| a[i] - b[i])
}
fn dot(a: Color, b: Color) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn norma(a: Color) -> f64 {
    dot(a, a)
}

// Área del semiplano x + pendiente*y <= t en el cuadrado centrado, con
// componente mayor igual a uno. Invertible dentro del ancho de transición.
fn area(t: f64, s: f64) -> f64 {
    let d = 0.5 * (1. + s) - t.abs();
    let a = if d <= 0. {
        0.
    } else if d < s {
        d * d / (2. * s)
    } else {
        d - s * 0.5
    };
    if t < 0. { a } else { 1. - a }
}
fn inversa(f: f64, s: f64) -> f64 {
    let a = f.min(1. - f);
    let d = if a < 0.5 * s {
        (2. * s * a).sqrt()
    } else {
        a + 0.5 * s
    };
    (0.5 * (1. + s) - d).copysign(f - 0.5)
}
fn dividir(v: &[Color; 9], muestrear: bool) -> Option<[[u8; 3]; 4]> {
    let c = v[4];
    let mut mejor = 0.;
    let mut par = (0, 0);
    let mut desviacion = 0.;
    for i in 0..9 {
        if v[i] == c {
            continue;
        }
        for j in i + 1..9 {
            if v[j] == c {
                continue;
            }
            let d = resta(v[j], v[i]);
            let n = norma(d);
            if n < 64. {
                continue;
            }
            let a = resta(c, v[i]);
            let u = dot(a, d) / n;
            if u <= 0. || u >= 1. {
                continue;
            }
            let err = (norma(a) - u * u * n).max(0.);
            if err > 4. + n * 0.0005 {
                continue;
            }
            let score = n / (1. + err * 0.25);
            if score > mejor {
                mejor = score;
                par = (i, j);
                desviacion = err;
            }
        }
    }
    if mejor == 0. {
        return None;
    }
    let (i, j) = par;
    let bajo = v[i];
    let d = resta(v[j], bajo);
    let n = norma(d);
    let f = v.map(|p| (dot(resta(p, bajo), d) / n).clamp(0., 1.));
    let dx = f[2] + f[5] + f[8] - f[0] - f[3] - f[6];
    let dy = f[6] + f[7] + f[8] - f[0] - f[1] - f[2];
    let signo = dx.abs().max(dy.abs());
    if signo < 1.1 || (desviacion > 3. && signo < 2.4) {
        return None;
    }
    let (x, y) = if dx.abs() > dy.abs() {
        (dx.signum(), (dy / 2.).clamp(-1., 1.))
    } else {
        ((dx / 2.).clamp(-1., 1.), dy.signum())
    };
    let s = x.abs().min(y.abs());
    // Si el color coincide con uno de los 17 niveles de cobertura de
    // una malla 4×4, simular sus dieciséis muestras al ampliar al doble.
    let escalon = (f[4] * 16.).round() / 16.;
    let discreto = muestrear && (escalon - f[4]).abs() < 0.013 && desviacion < 2.5;
    let t = inversa(if discreto { escalon } else { f[4] }, s);
    Some(std::array::from_fn(|k| {
        let u = x * if k % 2 == 0 { -0.5 } else { 0.5 };
        let v = y * if k < 2 { -0.5 } else { 0.5 };
        let dist = t * 2. + u + v;
        let mut a = area(dist, s);
        if discreto && (0.0..1.0).contains(&a) {
            let mut cuenta = 0.;
            for paso in [-0.375, -0.125, 0.125, 0.375] {
                cuenta += ((dist - paso * s) * 4. + 2.).round().clamp(0., 4.);
            }
            a = cuenta / 16.;
        }
        std::array::from_fn(|l| (bajo[l] + d[l] * a).round().clamp(0., 255.) as u8)
    }))
}
pub fn ampliar(im: &[u8], w: usize, h: usize) -> Result<Vec<u8>, String> {
    ampliar_con(im, w, h, false)
}
fn ampliar_con(im: &[u8], w: usize, h: usize, muestrear: bool) -> Result<Vec<u8>, String> {
    let n = w.checked_mul(h).ok_or("Dimensiones no válidas")?;
    if n == 0 || n > 1_250_000 || im.len() != 4 * n {
        return Err("La estimación 2× admite hasta 1.250.000 píxeles de entrada.".into());
    }
    let mut r = vec![255; 16 * n];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let c = &im[4 * i..4 * i + 3];
            let mut partes = [<[u8; 3]>::try_from(c).unwrap(); 4];
            if y > 0 && y + 1 < h && x > 0 && x + 1 < w {
                let q = [
                    i - w - 1,
                    i - w,
                    i - w + 1,
                    i - 1,
                    i,
                    i + 1,
                    i + w - 1,
                    i + w,
                    i + w + 1,
                ];
                if q.iter()
                    .filter(|&&j| &im[4 * j..4 * j + 3] != c)
                    .take(2)
                    .count()
                    == 2
                {
                    let v = q.map(|j| std::array::from_fn(|k| im[4 * j + k] as f64));
                    if let Some(a) = dividir(&v, muestrear) {
                        partes = a;
                    }
                }
            }
            for (k, p) in partes.iter().enumerate() {
                let a = 4 * ((2 * y + k / 2) * 2 * w + 2 * x + k % 2);
                r[a..a + 3].copy_from_slice(p);
            }
        }
    }
    Ok(r)
}
pub fn svg_doble(im: &[u8], w: usize, h: usize) -> Result<Vec<u8>, String> {
    svg_escala(im, w, h, w.saturating_mul(2))
}
pub fn svg_muestreo(im: &[u8], w: usize, h: usize) -> Result<Vec<u8>, String> {
    let salida = ampliar_con(im, w, h, true)?;
    Ok(contornos::por_tinta(&salida, 2 * w, 2 * h)?.svg)
}
/// Promedio de área racional. Las franjas de los dos extremos tienen el
/// peso de su intersección, sin redondear las coordenadas intermedias.
fn reducir(im: &[u8], w: usize, h: usize, a: usize, b: usize) -> Vec<u8> {
    let mut r = vec![255; 4 * a * b];
    let area = (w * h) as u64;
    for y in 0..b {
        let arriba = y * h;
        let abajo = arriba + h;
        for x in 0..a {
            let izq = x * w;
            let der = izq + w;
            let mut canales = [0u64; 3];
            for j in arriba / b..abajo.div_ceil(b) {
                let alto = abajo.min((j + 1) * b) - arriba.max(j * b);
                for i in izq / a..der.div_ceil(a) {
                    let ancho = der.min((i + 1) * a) - izq.max(i * a);
                    for c in 0..3 {
                        canales[c] += im[4 * (j * w + i) + c] as u64 * (alto * ancho) as u64;
                    }
                }
            }
            for c in 0..3 {
                r[4 * (y * a + x) + c] = ((canales[c] + area / 2) / area) as u8;
            }
        }
    }
    r
}
pub fn svg_escala(im: &[u8], w: usize, h: usize, ancho: usize) -> Result<Vec<u8>, String> {
    if ancho == 0 || ancho > w.saturating_mul(2) {
        return Err("Indica un ancho de hasta el doble del original.".into());
    }
    if ancho == w.saturating_mul(2) {
        return svg_muestreo(im, w, h);
    }
    let mut salida = ampliar(im, w, h)?;
    let alto = ((h * ancho + w / 2) / w).max(1);
    if ancho != w * 2 {
        salida = if ancho == w {
            im.to_vec()
        } else {
            reducir(&salida, w * 2, h * 2, ancho, alto)
        };
    }
    Ok(contornos::por_tinta(&salida, ancho, alto)?.svg)
}
#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn integra_bordes_fraccionarios_y_conserva_planos() {
        let p = [0u8, 120, 240]
            .into_iter()
            .flat_map(|k| [k, k, k, 255])
            .collect::<Vec<_>>();
        assert_eq!(
            reducir(&p, 3, 1, 2, 1),
            vec![40, 40, 40, 255, 200, 200, 200, 255]
        );
        assert_eq!(
            reducir(&[70; 4 * 51 * 19], 51, 19, 17, 8),
            [70, 70, 70, 255].repeat(17 * 8)
        );
        assert!(svg_escala(&p, 3, 1, 7).is_err());
    }
    #[test]
    fn areas_y_masa() {
        for i in 0..101 {
            for k in 0..101 {
                let f = i as f64 / 100.;
                let s = k as f64 / 100.;
                let t = inversa(f, s);
                assert!((area(t, s) - f).abs() < 1e-9);
                let mut suma = 0.;
                for x in [-0.5, 0.5] {
                    for y in [-0.5, 0.5] {
                        suma += area(2. * t + x + y * s, s);
                    }
                }
                assert!((suma - 4. * f).abs() < 1e-8);
            }
        }
    }
    #[test]
    fn paso_vertical_recupera_dos_tintas() {
        let entrada: Vec<u8> = [0u8, 128, 255]
            .repeat(3)
            .into_iter()
            .flat_map(|c| [c, c, c, 255])
            .collect();
        let pix = ampliar_con(&entrada, 3, 3, true).unwrap();
        assert!(pix[4 * 14] <= 2 && pix[4 * 15] == 255);
        let svg = svg_doble(&entrada, 3, 3).unwrap();
        assert_eq!(crate::trabajo::pintar_con_resvg(&svg, 6, 6).unwrap(), pix);
    }
}
