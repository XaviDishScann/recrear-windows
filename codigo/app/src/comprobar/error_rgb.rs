//! Diferencias entre dos lienzos RGBA opacos de igual tamaño. La igualdad
//! exige que los tres canales RGB coincidan en el mismo píxel, sin tolerancia.
//! El alfa queda fuera de la medición, igual que en la vista de diferencias.

pub(super) struct ErrorRgb {
    pub(super) distintos: usize,
    total: usize,
    mae: f64,
    rmse: f64,
    p95: u8,
    p99: u8,
    maximo: u8,
}

impl ErrorRgb {
    pub(super) fn resumen(&self) -> String {
        // Truncar con enteros impide mostrar 100 % si queda un solo fallo.
        let exactos = self.total - self.distintos;
        let partes = (exactos as u128 * 100_000_000) / self.total as u128;
        let porcentaje = partes as f64 / 1_000_000.0;
        format!(
            "RGB exacto {porcentaje:.6} % ({exactos}/{}) · MAE {:.6} · RMSE {:.6} · P95/P99/máx. por píxel {}/{}/{}",
            self.total, self.mae, self.rmse, self.p95, self.p99, self.maximo
        )
    }
}

/// Rango más próximo por exceso, con el primer elemento en la posición 1.
fn percentil(histograma: &[usize; 256], n: usize, p: u8) -> u8 {
    let rango = (n as u128 * p as u128).div_ceil(100) as usize;
    let mut acumulado = 0;
    for (error, &cuenta) in histograma.iter().enumerate() {
        acumulado += cuenta;
        if acumulado >= rango {
            return error as u8;
        }
    }
    unreachable!("El histograma debe contener todos los píxeles")
}

/// MAE y RMSE agregan las 3 × ancho × alto muestras de canal en la escala
/// 0–255. Cada píxel aporta al histograma el mayor error absoluto de sus
/// tres canales, incluidos los ceros. Memoria constante y una sola pasada.
pub(super) fn medir(
    (w, h, original): (usize, usize, &[u8]),
    (ancho, alto, salida): (usize, usize, &[u8]),
) -> Result<ErrorRgb, String> {
    if w == 0 || h == 0 || (w, h) != (ancho, alto) {
        return Err(format!(
            "Dimensiones incompatibles para medir RGB ({w} × {h} y {ancho} × {alto})."
        ));
    }
    let bytes = w
        .checked_mul(h)
        .and_then(|n| n.checked_mul(4))
        .ok_or("Las dimensiones exceden el tamaño de un lienzo RGBA.")?;
    if original.len() != bytes || salida.len() != bytes {
        return Err(format!(
            "Se esperaban {bytes} bytes RGBA por lienzo. Original de {} bytes y salida de {} bytes.",
            original.len(),
            salida.len()
        ));
    }

    let total = bytes / 4;
    let mut histograma = [0_usize; 256];
    let (mut suma, mut cuadrados) = (0_u128, 0_u128);
    for (a, b) in original.chunks_exact(4).zip(salida.chunks_exact(4)) {
        let mut error = 0;
        for c in 0..3 {
            let d = a[c].abs_diff(b[c]);
            error = error.max(d);
            suma += u128::from(d);
            cuadrados += u128::from(d) * u128::from(d);
        }
        histograma[error as usize] += 1;
    }

    let canales = (total * 3) as f64;
    Ok(ErrorRgb {
        distintos: total - histograma[0],
        total,
        mae: suma as f64 / canales,
        rmse: (cuadrados as f64 / canales).sqrt(),
        p95: percentil(&histograma, total, 95),
        p99: percentil(&histograma, total, 99),
        maximo: percentil(&histograma, total, 100),
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn separa_canales_y_pixeles() {
        let a = [0, 0, 0, 255, 10, 20, 30, 255];
        let b = [3, 4, 0, 255, 10, 20, 30, 0];
        let e = medir((2, 1, &a), (2, 1, &b)).unwrap();
        assert_eq!(e.distintos, 1);
        assert_eq!(e.mae, 7.0 / 6.0);
        assert_eq!(e.rmse, (25.0_f64 / 6.0).sqrt());
        assert_eq!((e.p95, e.p99, e.maximo), (4, 4, 4));
    }

    #[test]
    fn percentiles_incluyen_ceros_y_redondean_hacia_arriba() {
        let mut histograma = [0; 256];
        histograma[0] = 95;
        histograma[1] = 4;
        histograma[7] = 1;
        assert_eq!(percentil(&histograma, 100, 95), 0);
        assert_eq!(percentil(&histograma, 100, 99), 1);
        histograma[255] = 1;
        assert_eq!(percentil(&histograma, 101, 95), 1);
        assert_eq!(percentil(&histograma, 101, 99), 7);
        assert_eq!(percentil(&histograma, 101, 100), 255);
    }

    #[test]
    fn rechaza_formas_distintas_y_longitudes_inexactas() {
        let a = [0; 8];
        assert!(medir((2, 1, &a), (1, 2, &a)).is_err());
        assert!(medir((2, 1, &a), (2, 1, &a[..7])).is_err());
        assert!(medir((1, 1, &a), (1, 1, &a)).is_err());
        assert!(medir((0, 0, &[]), (0, 0, &[])).is_err());
        assert!(medir((usize::MAX, 1, &[]), (usize::MAX, 1, &[])).is_err());
    }
}
