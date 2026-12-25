//! Decide entre color uniforme y plano RGB. Un borde incompatible provoca
//! abstención, nunca un salto automático a un relleno generativo.

#[derive(Clone, Copy, Debug)]
pub(super) struct Fondo {
    c: [[f64; 3]; 3],
    max: u16,
    degradado: bool,
    origen: [f64; 2],
    escala: [f64; 2],
}

impl Fondo {
    pub fn nombre(self) -> &'static str {
        if self.degradado {
            "degradado lineal"
        } else {
            "fondo uniforme"
        }
    }
    pub fn color(self, x: usize, y: usize) -> [u16; 4] {
        let [u, v] = self.normalizar(x, y);
        let [r, g, b] = self
            .c
            .map(|[a, c, d]| (a + c * u + d * v).round().clamp(0., f64::from(self.max)) as u16);
        [r, g, b, self.max]
    }
    fn normalizar(self, x: usize, y: usize) -> [f64; 2] {
        [
            (x as f64 - self.origen[0]) / self.escala[0],
            (y as f64 - self.origen[1]) / self.escala[1],
        ]
    }
}

/// El anillo rectangular completo tiene simetría; las columnas normalizadas
/// de la regresión (1, x, y) son ortogonales por construcción.
pub(super) fn ajustar(
    p: &[(usize, usize, [u16; 3])],
    origen: [f64; 2],
    escala: [f64; 2],
    max: u16,
) -> Option<Fondo> {
    if p.is_empty() || escala.iter().any(|v| *v <= 0.) {
        return None;
    }
    let k = if max == 65535 { 257. } else { 1. };
    let mut f = Fondo {
        c: [[0.; 3]; 3],
        max,
        degradado: false,
        origen,
        escala,
    };
    let mut rango = [(max, 0); 3];
    let mut pesos = [0.; 2];
    let mut sumas = [[0.; 3]; 3];
    for &(x, y, rgb) in p {
        let [u, v] = f.normalizar(x, y);
        pesos[0] += u * u;
        pesos[1] += v * v;
        for i in 0..3 {
            let m = f64::from(rgb[i]);
            rango[i] = (rango[i].0.min(rgb[i]), rango[i].1.max(rgb[i]));
            sumas[i][0] += m;
            sumas[i][1] += m * u;
            sumas[i][2] += m * v;
        }
    }
    for i in 0..3 {
        f.c[i][0] = sumas[i][0] / p.len() as f64;
    }
    let plano_constante = f;
    let casi_uniforme = rango.iter().all(|(a, b)| f64::from(b - a) <= 6. * k);
    if rango.iter().all(|(a, b)| a == b) {
        return Some(f);
    }
    if pesos.iter().any(|v| *v <= 0.) || p.len() < 20 {
        return casi_uniforme.then_some(plano_constante);
    }

    for i in 0..3 {
        f.c[i][1] = sumas[i][1] / pesos[0];
        f.c[i][2] = sumas[i][2] / pesos[1];
    }
    // Un degradado tenue solo desplaza al fondo casi uniforme si reproduce
    // cada muestra del borde a la profundidad original.
    if casi_uniforme && !p.iter().all(|&(x, y, rgb)| f.color(x, y)[..3] == rgb) {
        return Some(plano_constante);
    }
    // No basta el error promedio: una línea oscura solitaria puede cruzar
    // la zona. Cualquier residuo grande invalida este modelo.
    let mut s = 0.;
    for &(x, y, rgb) in p {
        let pred = f.color(x, y);
        let e = (0..3).map(|i| pred[i].abs_diff(rgb[i])).max().unwrap_or(0);
        let e = f64::from(e) / k;
        if e > 5. {
            return None;
        }
        s += e * e;
    }
    if (s / p.len() as f64).sqrt() > 2.5 {
        return None;
    }
    f.degradado = true;
    Some(f)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_borde_casi_uniforme_no_lineal_conserva_el_modelo_constante() {
        let mut borde = Vec::new();
        for y in 2..=8 {
            for x in 2..=6 {
                if x == 2 || x == 6 || y == 2 || y == 8 {
                    borde.push((x, y, [224; 3]));
                }
            }
        }
        let f = ajustar(&borde, [4., 5.], [2., 3.], 255).unwrap();
        assert_eq!(f.nombre(), "fondo uniforme");
        borde[0].2 = [220; 3];
        let f = ajustar(&borde, [4., 5.], [2., 3.], 255).unwrap();
        assert_eq!(f.nombre(), "fondo uniforme");
        assert_eq!(f.color(5, 5), [224, 224, 224, 255]);
    }
}
