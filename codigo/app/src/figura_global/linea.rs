// Optimización por líneas. Cada cadena se resuelve exactamente manteniendo
// fijos sus vecinos perpendiculares. Energía inicial y final en enteros.
fn enlaces(img: &[u8], w: usize, h: usize) -> Vec<[i32; 2]> {
    let mut v = vec![[0; 2]; w * h];
    for (i, par) in v.iter_mut().enumerate() {
        for (axis, len, x, paso) in [(0, w, i % w, 1), (1, h, i / w, w)] {
            if x + 1 == len {
                continue;
            }
            let costo = super::aristas::<true>(img, i, paso, x, len);
            par[axis] = ((costo * 0.20) * 512.).round() as i32;
        }
    }
    v
}
pub(super) fn cadenas(img: &[u8], w: usize, h: usize, orig: &[f32], mask: &mut [u32]) {
    let borde = enlaces(img, w, h);

    let prior = 30;
    let unary = orig
        .iter()
        .zip(mask.iter())
        .map(|(&u, &e)| (512. * u.clamp(-10., 10.)).round() as i32 + (2 * e as i32 - 1) * prior)
        .collect::<Vec<_>>();
    resolver(w, h, &unary, &borde, mask);
}
// Con costes en unidades de 1/512 se puede verificar el óptimo de cada
// cadena por enumeración. Tres pasadas no garantizan un óptimo global.
fn resolver(w: usize, h: usize, unary: &[i32], borde: &[[i32; 2]], mask: &mut [u32]) {
    let mut mensajes = vec![0i32; w.max(h)];
    let mut ruta = vec![0; mensajes.len()];
    for turno in 0..3 {
        let mut cambios = 0;
        for (e, n, filas, paso, inc) in [(0, w, h, 1, w), (1, h, w, w, 1)] {
            for f in 0..filas {
                let y = if turno % 2 == 0 { f } else { filas - 1 - f };
                let mut suma = 0i32;
                for x in 0..n {
                    let i = y * inc + x * paso;
                    let mut s = unary[i];
                    if y > 0 {
                        s += (2 * mask[i - inc] as i32 - 1) * borde[i - inc][1 - e];
                    }
                    if y + 1 < filas {
                        s += (2 * mask[i + inc] as i32 - 1) * borde[i][1 - e];
                    }
                    mensajes[x] = s + suma;
                    suma = mensajes[x].clamp(-borde[i][e], borde[i][e]);
                }
                let mut posterior = 0;
                for x in (0..n).rev() {
                    let i = y * inc + x * paso;
                    let val = mensajes[x] + posterior;
                    ruta[x] = if val == 0 {
                        mask[i]
                    } else {
                        u32::from(val > 0)
                    };
                    if x > 0 {
                        posterior = (2 * ruta[x] as i32 - 1) * borde[i - paso][e];
                    }
                }
                for x in 0..n {
                    let i = y * inc + x * paso;
                    cambios += usize::from(mask[i] != ruta[x]);
                    mask[i] = ruta[x];
                }
            }
        }
        if cambios == 0 {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::resolver;
    #[test]
    fn minimo_exacto_cadena() {
        // Costes abstractos, incluida una arista libre y un empate.
        let saltos = [7, 0, 3, 12, 2, 0];
        let coste = [-5, 3, 0, 7, -9, 4];
        let energia = |asig: &[u32]| -> i32 {
            let nodos: i32 = asig.iter().zip(coste).map(|(&k, c)| -(k as i32) * c).sum();
            nodos
                + asig
                    .windows(2)
                    .zip(saltos)
                    .map(|(p, s)| if p[0] != p[1] { s } else { 0 })
                    .sum::<i32>()
        };
        let bits = |n: u32| std::array::from_fn::<_, 6, _>(|i| (n >> i) & 1);
        let optimo = (0..64).map(|n| energia(&bits(n))).min().unwrap();
        for n in 0..64 {
            let mut asignacion = bits(n);
            resolver(6, 1, &coste, &saltos.map(|x| [x, 0]), &mut asignacion);
            assert_eq!(energia(&asignacion), optimo);
            asignacion = bits(n);
            resolver(1, 6, &coste, &saltos.map(|x| [0, x]), &mut asignacion);
            assert_eq!(energia(&asignacion), optimo);
        }
    }
}
