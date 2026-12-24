//! Formato de las medidas. El orden de las candidatas usa los valores sin redondear.

pub(super) fn porcentaje(fraccion: f64) -> String {
    if !(0.0..=1.0).contains(&fraccion) {
        return "—".into();
    }
    let numero = format!("{:.2}", fraccion.abs() * 100.0);
    match numero.as_str() {
        "100.00" if fraccion < 1.0 => "> 99,99 %".into(),
        "0.00" if fraccion > 0.0 => "< 0,01 %".into(),
        _ => format!("{} %", numero.replace('.', ",")),
    }
}

/// En afinar::linea_lim, rel = Σ(I−A)² / Σ(I²+A²). Su complemento
/// es el Dice suave de la tinta estimada I y la opacidad renderizada A.
pub(super) fn ajuste(error: f64) -> String {
    if !(0.0..=1.0).contains(&error) {
        return "—".into();
    }
    // Un residuo positivo muy pequeño puede perderse incluso antes de formatear.
    if error > 0.0 && 1.0 - error == 1.0 {
        return "> 99,99 %".into();
    }
    porcentaje(1.0 - error)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn limites_sin_falsos_extremos() {
        assert_eq!(porcentaje(-0.0), "0,00 %");
        assert_eq!(porcentaje(1.0), "100,00 %");
        assert_eq!(porcentaje(0.000001), "< 0,01 %");
        assert_eq!(porcentaje(0.999999), "> 99,99 %");
        assert_eq!(ajuste(f64::MIN_POSITIVE), "> 99,99 %");
        assert_eq!(ajuste(0.0), "100,00 %");
        assert_eq!(ajuste(0.0201), "97,99 %");
        assert_eq!(ajuste(0.02), "98,00 %");
    }

    #[test]
    fn datos_invalidos_sin_puntuacion() {
        for x in [f64::NAN, f64::INFINITY, -f64::MIN_POSITIVE, 1.01] {
            assert_eq!(porcentaje(x), "—");
            assert_eq!(ajuste(x), "—");
        }
    }
}
