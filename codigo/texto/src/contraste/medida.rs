//! Propiedades tipográficas en unidades de la imagen original, antes del zoom.
use crate::{
    afinar::{self, Afinado},
    fuentes::{Cara, Corrida},
    lienzo::{self, Img, Tinta},
    ocr::Fuente,
};
use skia_safe::Matrix;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Medida {
    /// Tamaño de la fuente en píxeles.
    pub cuerpo: f64,
    /// Avance adicional por carácter en píxeles.
    pub espaciado: f64,
    /// Interletraje del editor en milésimas del cuerpo.
    pub tracking: f64,
    /// Separación suplementaria de palabras en píxeles.
    pub espacios: f64,
}

impl Medida {
    fn nueva(cuerpo: f64, espaciado: f64, espacios: f64) -> Self {
        Self {
            cuerpo,
            espaciado,
            tracking: 1000.0 * espaciado / cuerpo,
            espacios,
        }
    }
    fn valida(&self) -> bool {
        [self.cuerpo, self.espaciado, self.espacios]
            .into_iter()
            .all(f64::is_finite)
            && self.cuerpo >= 6.0
            && self.espaciado.abs() <= 0.35 * self.cuerpo
            && self.espacios.abs() <= self.cuerpo
    }
}

/// Avance visual, centro aproximado en em y espacios a la izquierda de cada grupo.
/// Marcas y ligaduras no son observaciones independientes del espaciado.
fn posiciones(c: &Corrida, texto: &str) -> Vec<[f64; 3]> {
    let letras: Vec<_> = texto.chars().collect();
    let mut puntos = vec![];
    let mut espacios = 0;
    let mut anterior = None;
    for (i, g) in c.glifos.iter().enumerate() {
        if anterior == Some(g.visual) {
            continue;
        }
        anterior = Some(g.visual);
        let ch = letras[g.ch as usize];
        if ch == ' ' {
            espacios += 1;
        }
        if ch.is_whitespace() || ch.is_control() {
            continue;
        }
        let fin = c.glifos[i + 1..]
            .iter()
            .find(|h| h.visual != g.visual)
            .map_or(c.avance, |h| h.origen);
        puntos.push([
            g.visual as f64,
            (g.origen + fin) as f64 * 0.5,
            espacios as f64,
        ]);
    }
    puntos
}

/// Al cambiar el tamaño o la separación de palabras, descontar la pendiente que
/// ya explica el interletraje. Así el centro y la longitud pueden variar aparte.
struct Ejes {
    media: [f64; 3],
    pendiente: [f64; 2],
    ancho: f64,
}
impl Ejes {
    fn de(puntos: &[[f64; 3]]) -> Option<Self> {
        if puntos.len() < 3 {
            return None;
        }
        let media: [f64; 3] =
            std::array::from_fn(|i| puntos.iter().map(|p| p[i]).sum::<f64>() / puntos.len() as f64);
        let var = puntos
            .iter()
            .map(|p| (p[0] - media[0]).powi(2))
            .sum::<f64>();
        if var <= 0.0 {
            return None;
        }
        let pendiente = std::array::from_fn(|i| {
            puntos
                .iter()
                .map(|p| (p[0] - media[0]) * (p[i + 1] - media[i + 1]))
                .sum::<f64>()
                / var
        });
        let ancho = puntos.last()?[0] - puntos.first()?[0];
        // «A B C» no permite distinguir los dos espaciados.
        if media[2] > 0.0
            && puntos
                .iter()
                .all(|p| (p[2] - media[2] - pendiente[1] * (p[0] - media[0])).abs() < 1e-6)
        {
            return None;
        }
        (ancho > 0.).then_some(Self {
            media,
            pendiente,
            ancho,
        })
    }

    fn proyectar(&self, a: &Afinado, [dx, dy, ds, dw, dws]: [f64; 5]) -> (f64, f64, Medida) {
        let dsp = dw / self.ancho - ds * self.pendiente[0] - dws * self.pendiente[1];
        let u = dx - dsp * self.media[0] - ds * self.media[1] - dws * self.media[2];
        let v = dy + 0.35 * ds;
        let (s, c) = a.ang.sin_cos();
        (
            a.x + c * u - s * v,
            a.y + s * u + c * v,
            Medida::nueva(a.size + ds, a.sp + dsp, a.ws + dws),
        )
    }
}

pub(super) fn obtener(
    a: &Afinado,
    texto: &str,
    img: &Img,
    f: &Fuente,
    cara: &Cara,
) -> Option<Medida> {
    let previo = Medida::nueva(a.size, a.sp, a.ws);
    if !previo.valida()
        || !(0.0..=0.24).contains(&a.rel)
        || texto != f.text
        || texto
            .chars()
            .filter(|c| c.is_alphanumeric())
            .take(3)
            .count()
            < 3
    {
        return None;
    }
    // Referencia reproducible del ajuste original, solo en el banco de pruebas.
    #[cfg(test)]
    if std::env::var_os("RECREAR_BASE_ESPACIADO").is_some() {
        return (a.rel <= 0.12).then_some(previo);
    }
    let c = cara.componer(texto, a.sp.abs() > 1e-9);
    let ejes = Ejes::de(&posiciones(&c, texto))?;
    let inicial = (a.rel <= 0.12).then_some(previo);
    // La búsqueda general ya separa dos o más espacios. Aquí comprobamos si
    // el único hueco de dos palabras contiene separación adicional medible.
    if texto.matches(' ').count() != 1
        || img.w * img.h > 500_000
        || std::env::var_os("RECREAR_SIN_WS").is_some()
    {
        return inicial;
    }
    let mut tinta = vec![0.0; img.w * img.h];
    afinar::tinta_local(
        img,
        0,
        0,
        img.w,
        img.h,
        afinar::rgb(&f.fill),
        afinar::rgb(&f.bg),
        a.size,
        &mut tinta,
    );
    let mut mascara = Tinta::nueva(img.w, img.h);
    let sigma = lienzo::desenfoque(img);
    let mut borr = vec![];
    let masa = tinta.iter().map(|&x| (x as f64).powi(2)).sum::<f64>();
    if masa < 4.0 {
        return inicial;
    }
    let mut error = |p: [f64; 5]| {
        let (x, y, m) = ejes.proyectar(a, p);
        if !m.valida() || p[2].abs() > a.size * 0.08 || p[4].abs() > a.size * 0.45 {
            return f64::INFINITY;
        }
        let trazo = cara.trazo_ws(texto, m.cuerpo, m.espaciado, m.espacios, 0.0, 0.0);
        let mut mat = Matrix::new_identity();
        mat.pre_translate((x as f32, y as f32));
        mat.pre_rotate(a.ang.to_degrees() as f32, None);
        let alfa = mascara.pintar(&trazo.with_transform(&mat));
        if sigma > 0.0 {
            lienzo::desenfocar(alfa, img.w, img.h, sigma, &mut borr);
            tinta
                .iter()
                .zip(&borr)
                .map(|(&u, &v)| ((u - v) as f64).powi(2))
                .sum::<f64>()
        } else {
            tinta
                .iter()
                .zip(alfa)
                .map(|(&u, &v)| (u as f64 - v as f64 / 255.0).powi(2))
                .sum::<f64>()
        }
    };
    let mut punto = [0.0; 5];
    let base = error(punto);
    let mut mejor = base;
    // Barrido grueso del hueco antes de afinar los cinco ejes a la centésima.
    for i in -5..=8 {
        let mut q = [0.0; 5];
        q[4] = i as f64 * (a.size * 0.032).clamp(0.35, 1.5);
        let e = error(q);
        if e < mejor {
            mejor = e;
            punto = q;
        }
    }
    for nivel in 0..7 {
        let paso = 0.5_f64.powi(nivel);
        for (k, escala) in [(4, 0.625), (3, 0.5), (0, 0.25), (1, 0.25), (2, 0.3)] {
            let p = punto;
            for s in [-1., 1.] {
                let mut q = p;
                q[k] += s * paso * escala;
                let e = error(q);
                if e < mejor {
                    mejor = e;
                    punto = q;
                }
            }
        }
    }
    if mejor < 0.9 * base && mejor < 0.18 * masa {
        Some(ejes.proyectar(a, punto).2)
    } else {
        inicial
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::fuentes::Glifo;

    #[test]
    fn no_inventa_geometria_si_las_separaciones_son_indistinguibles() {
        assert!(Ejes::de(&[[0., 0., 0.], [1., 1., 0.]]).is_none());
        assert!(Ejes::de(&[[0., 0., 0.], [2., 1., 1.], [4., 2., 2.]]).is_none());
        assert!(Ejes::de(&[[0., 0., 0.], [1., 1., 0.], [3., 2., 1.]]).is_some());
        assert!(!Medida::nueva(f64::NAN, 0., 0.).valida());
        assert!(!Medida::nueva(20., f64::INFINITY, 0.).valida());
        assert!(!Medida::nueva(20., 0., f64::NAN).valida());
        assert_eq!(Medida::nueva(20., -0.25, 1.5).tracking, -12.5);
    }

    #[test]
    fn marca_rtl_comparte_posicion_y_el_hueco_sigue_el_orden_visual() {
        let glifo = |ch, visual, origen| Glifo {
            ch,
            visual,
            origen,
            x: origen,
            y: 0.,
            rtl: true,
            trozo: 0,
            gid: 1,
        };
        let c = Corrida {
            avance: 4.,
            nch: 5,
            glifos: vec![
                glifo(4, 0, 0.),
                glifo(3, 1, 1.),
                glifo(2, 2, 2.),
                glifo(0, 3, 3.),
                glifo(0, 3, 3.),
            ],
        };
        let p = posiciones(&c, "אְב ג");
        assert_eq!(p, vec![[0., 0.5, 0.], [2., 2.5, 1.], [3., 3.5, 1.]]);
        assert!(Ejes::de(&p).is_some());
    }
}
