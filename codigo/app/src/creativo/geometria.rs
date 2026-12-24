//! Geometría compartida por el lienzo, la selección y la salida SVG del taller.
use rayon::prelude::*;

// En las cuatro esquinas el denominador vale 1 ± perspectiva_x ± perspectiva_y.
// Los dos controles al máximo dejan un margen de 0,10 frente al horizonte.
const LIMITE: f32 = 0.45;

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Geometria {
    /// Centro en la escena, sin aplicar el zoom de visualización.
    pub x: f32,
    pub y: f32,
    /// Dimensiones locales sin transformar.
    pub ancho: f32,
    pub alto: f32,
    pub escala: f32,
    /// Grados en sentido horario en una escena con el eje Y hacia abajo.
    pub giro: f32,
    pub perspectiva_x: f32,
    pub perspectiva_y: f32,
}

impl Geometria {
    pub fn nueva(x: f32, y: f32, ancho: f32, alto: f32) -> Self {
        Self {
            x,
            y,
            ancho,
            alto,
            escala: 1.0,
            giro: 0.0,
            perspectiva_x: 0.0,
            perspectiva_y: 0.0,
        }
    }

    pub fn controles(&mut self, ui: &mut egui::Ui) {
        use egui::DragValue;
        ui.scope(|ui| {
            ui.set_max_width(260.0);
            ui.spacing_mut().item_spacing.x = 5.0;
            ui.horizontal(|ui| {
                for (etiqueta, v) in [("Centro X", &mut self.x), ("Y", &mut self.y)] {
                    let id = ui.label(etiqueta).id;
                    ui.add(DragValue::new(v).speed(0.25).max_decimals(2))
                        .labelled_by(id);
                }
            });
            ui.horizontal(|ui| {
                let id = ui.label("Escala").id;
                let mut porcentaje = self.escala * 100.0;
                if ui
                    .add(
                        DragValue::new(&mut porcentaje)
                            .range(0.1..=10000.0)
                            .clamp_existing_to_range(false)
                            .speed(0.5)
                            .max_decimals(2)
                            .suffix(" %"),
                    )
                    .labelled_by(id)
                    .changed()
                {
                    self.escala = porcentaje / 100.0;
                }
                let id = ui.label("Giro").id;
                ui.add(
                    DragValue::new(&mut self.giro)
                        .speed(0.25)
                        .max_decimals(2)
                        .suffix("°"),
                )
                .labelled_by(id);
            });
            ui.label("Perspectiva");
            ui.horizontal(|ui| {
                for (etiqueta, v) in [
                    ("Horiz.", &mut self.perspectiva_x),
                    ("Vert.", &mut self.perspectiva_y),
                ] {
                    let id = ui.label(etiqueta).id;
                    let mut porcentaje = *v * 100.0;
                    let max = 100.0 * LIMITE;
                    if ui
                        .add(
                            DragValue::new(&mut porcentaje)
                                .range(-max..=max)
                                .speed(0.25)
                                .max_decimals(2)
                                .suffix(" %"),
                        )
                        .labelled_by(id)
                        .changed()
                    {
                        *v = porcentaje / 100.0;
                    }
                }
            });
            if ui
                .button("Restablecer transformación")
                .on_hover_text("Conserva el centro y las dimensiones originales.")
                .clicked()
            {
                *self = Self::nueva(self.x, self.y, self.ancho, self.alto);
            }
        });
    }

    pub fn validar(&self) -> bool {
        [
            self.x,
            self.y,
            self.ancho,
            self.alto,
            self.escala,
            self.giro,
        ]
        .into_iter()
        .all(f32::is_finite)
            && self.ancho > 0.0
            && self.alto > 0.0
            && self.escala > 0.0
            && self.perspectiva_x.abs() <= LIMITE
            && self.perspectiva_y.abs() <= LIMITE
            && Homografia::de(self, 1.0)
                .esquinas()
                .into_iter()
                .flatten()
                .all(|v| (v as f32).is_finite())
    }

    /// La esquina superior izquierda local es [0, 0].
    pub fn proyectar(&self, punto: [f32; 2]) -> [f32; 2] {
        let m = Homografia::de(self, 1.0);
        m.proyectar(punto[0] as f64 - m.hx, punto[1] as f64 - m.hy)
            .map(|v| v as f32)
    }

    /// Admite puntos fuera del rectángulo, por ejemplo durante un arrastre.
    pub fn inversa(&self, punto: [f32; 2]) -> Option<[f32; 2]> {
        if !self.validar() {
            return None;
        }
        let m = Homografia::de(self, 1.0);
        let [u, v, d] = m.invertir(punto[0] as f64, punto[1] as f64);
        if d.abs() <= 1e-12 {
            return None;
        }
        let local = [(m.hx + u / d) as f32, (m.hy + v / d) as f32];
        local.into_iter().all(f32::is_finite).then_some(local)
    }

    pub fn matriz_svg(&self) -> Option<String> {
        if !self.validar() || self.perspectiva_x != 0.0 || self.perspectiva_y != 0.0 {
            return None;
        }
        let m = Homografia::de(self, 1.0);
        let [e, f] = m.proyectar(-m.hx, -m.hy);
        let c = if m.b == 0.0 { 0.0 } else { -m.b };
        Some(format!("matrix({} {} {c} {} {e} {f})", m.a, m.b, m.a))
    }

    /// Reemplaza el lienzo con una sola capa RGBA8 de alfa recto.
    /// Las muestras se interpolan con alfa premultiplicada para evitar halos.
    #[allow(clippy::too_many_arguments)]
    pub fn pintar(
        &self,
        src: &[u8],
        sw: usize,
        sh: usize,
        dst: &mut [u8],
        w: usize,
        h: usize,
        zoom: f32,
    ) {
        let bytes = |x: usize, y: usize| x.checked_mul(y)?.checked_mul(4);
        if sw == 0
            || sh == 0
            || w == 0
            || h == 0
            || bytes(sw, sh) != Some(src.len())
            || bytes(w, h) != Some(dst.len())
            || !zoom.is_finite()
            || zoom <= 0.0
            || !self.validar()
        {
            dst.fill(0);
            return;
        }
        let m = Homografia::de(self, zoom);
        let esquinas = m.esquinas();
        let limites = |eje: usize, max: usize| {
            let valores = esquinas.map(|p| p[eje]);
            let min = valores.into_iter().fold(f64::INFINITY, f64::min);
            let fin = valores.into_iter().fold(f64::NEG_INFINITY, f64::max);
            (min.floor() as usize).min(max)..(fin.ceil() as usize).min(max)
        };
        let xs = limites(0, w);
        let ys = limites(1, h);
        // Las traslaciones enteras preservan incluso el RGB bajo alfa cero.
        let [x0, y0] = esquinas[0];
        let copia = m.p == 0.0
            && m.q == 0.0
            && m.b == 0.0
            && m.a > 0.0
            && m.a * self.ancho as f64 == sw as f64
            && m.a * self.alto as f64 == sh as f64
            && x0.fract() == 0.0
            && y0.fract() == 0.0;
        if copia && x0 == 0.0 && y0 == 0.0 && w == sw && h == sh {
            dst.copy_from_slice(src);
            return;
        }
        dst.fill(0);
        if xs.is_empty() || ys.is_empty() {
            return;
        }
        let sx = sw as f64 / self.ancho as f64;
        let sy = sh as f64 / self.alto as f64;
        let margenes = m.margenes();
        dst[ys.start * w * 4..ys.end * w * 4]
            .par_chunks_exact_mut(w * 4)
            .enumerate()
            .for_each(|(fila, datos)| {
                let y = fila + ys.start;
                let tramo = &mut datos[xs.start * 4..xs.end * 4];
                if copia {
                    let i = ((y as f64 - y0) as usize * sw + (xs.start as f64 - x0) as usize) * 4;
                    tramo.copy_from_slice(&src[i..i + tramo.len()]);
                    return;
                }
                for (col, pixel) in tramo.chunks_exact_mut(4).enumerate() {
                    let x = col + xs.start;
                    let [u, v, d] = m.invertir(x as f64 + 0.5, y as f64 + 0.5);
                    if d <= 0.0 {
                        continue;
                    }
                    let cobertura = m.cobertura([u, v, d], margenes);
                    if cobertura > 0.0 {
                        let lx = m.hx + u / d;
                        let ly = m.hy + v / d;
                        pixel.copy_from_slice(&bilineal(
                            src,
                            sw,
                            sh,
                            lx * sx - 0.5,
                            ly * sy - 0.5,
                            cobertura,
                        ));
                    }
                }
            });
    }
}

/// Homografía en coordenadas locales centradas. Tras dividir por la tercera
/// coordenada se suma el centro (x, y) en el destino.
/// [ a -b 0 ]
/// [ b  a 0 ]
/// [ p  q 1 ]
pub(super) struct Homografia {
    pub(super) hx: f64,
    pub(super) hy: f64,
    x: f64,
    y: f64,
    a: f64,
    b: f64,
    p: f64,
    q: f64,
    ia: f64,
    ib: f64,
}

impl Homografia {
    pub(super) fn de(g: &Geometria, zoom: f32) -> Self {
        let hx = g.ancho as f64 * 0.5;
        let hy = g.alto as f64 * 0.5;
        let z = zoom as f64;
        let escala = z * g.escala as f64;
        let (sen, cos) = match (g.giro as f64).rem_euclid(360.0) {
            0.0 => (0.0, 1.0),
            90.0 => (1.0, 0.0),
            180.0 => (0.0, -1.0),
            270.0 => (-1.0, 0.0),
            angulo => angulo.to_radians().sin_cos(),
        };
        Self {
            hx,
            hy,
            x: g.x as f64 * z,
            y: g.y as f64 * z,
            a: cos * escala,
            b: sen * escala,
            p: g.perspectiva_x as f64 / hx,
            q: g.perspectiva_y as f64 / hy,
            ia: cos / escala,
            ib: sen / escala,
        }
    }

    fn proyectar(&self, u: f64, v: f64) -> [f64; 2] {
        let d = 1.0 + self.p * u + self.q * v;
        [
            self.x + (self.a * u - self.b * v) / d,
            self.y + (self.b * u + self.a * v) / d,
        ]
    }

    fn esquinas(&self) -> [[f64; 2]; 4] {
        [
            self.proyectar(-self.hx, -self.hy),
            self.proyectar(self.hx, -self.hy),
            self.proyectar(self.hx, self.hy),
            self.proyectar(-self.hx, self.hy),
        ]
    }

    #[inline]
    pub(super) fn invertir(&self, x: f64, y: f64) -> [f64; 3] {
        let dx = x - self.x;
        let dy = y - self.y;
        let u = self.ia * dx + self.ib * dy;
        let v = self.ia * dy - self.ib * dx;
        [u, v, 1.0 - self.p * u - self.q * v]
    }

    // Cada borde corresponde a una función lineal (hx*d ± u, hy*d ± v).
    // Estas son sus variaciones máximas del centro a la esquina de un píxel.
    fn margenes(&self) -> [f64; 4] {
        let dx = -self.p * self.ia + self.q * self.ib;
        let dy = -self.p * self.ib - self.q * self.ia;
        let margen = |h: f64, x: f64, y: f64| ((h * dx + x).abs() + (h * dy + y).abs()) * 0.5;
        [
            margen(self.hx, self.ia, self.ib),
            margen(self.hx, -self.ia, -self.ib),
            margen(self.hy, -self.ib, self.ia),
            margen(self.hy, self.ib, -self.ia),
        ]
    }

    // Rampa de cobertura solo en los píxeles que cruza el contorno. Es
    // exacta en traslaciones y aproxima la cobertura de los bordes oblicuos.
    #[inline]
    fn cobertura(&self, [u, v, d]: [f64; 3], m: [f64; 4]) -> f32 {
        let hx = self.hx * d;
        let hy = self.hy * d;
        let f = [hx + u, hx - u, hy + v, hy - v];
        if (0..4).all(|i| f[i] >= m[i]) {
            return 1.0;
        }
        if (0..4).any(|i| f[i] <= -m[i]) {
            return 0.0;
        }
        let borde = |i: usize| (0.5 + 0.5 * f[i] / m[i]).min(1.0);
        let ancho = (borde(0) + borde(1) - 1.0).max(0.0);
        let alto = (borde(2) + borde(3) - 1.0).max(0.0);
        (ancho * alto) as f32
    }
}

#[inline]
fn bilineal(src: &[u8], sw: usize, sh: usize, x: f64, y: f64, cobertura: f32) -> [u8; 4] {
    let x = x.clamp(0.0, (sw - 1) as f64);
    let y = y.clamp(0.0, (sh - 1) as f64);
    let (ix, iy) = (x as usize, y as usize);
    let (fx, fy) = ((x - ix as f64) as f32, (y - iy as f64) as f32);
    let i = (iy * sw + ix) * 4;
    let j = if ix + 1 < sw { i + 4 } else { i };
    let salto = if iy + 1 < sh { sw * 4 } else { 0 };
    let mut a = 0.0;
    let mut rgb = [0.0; 3];
    for (k, peso) in [
        (i, (1.0 - fx) * (1.0 - fy)),
        (j, fx * (1.0 - fy)),
        (i + salto, (1.0 - fx) * fy),
        (j + salto, fx * fy),
    ] {
        let p = &src[k..k + 4];
        let alfa = peso * p[3] as f32;
        a += alfa;
        for c in 0..3 {
            rgb[c] += alfa * p[c] as f32;
        }
    }
    let alfa_final = a * cobertura;
    if alfa_final < 0.5 {
        return [0; 4];
    }
    let [r, g, b] = rgb.map(|v| (v / a).round() as u8);
    [r, g, b, alfa_final.round() as u8]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cobertura_con_desplazamiento_fraccionario() {
        let g = Geometria::nueva(24.5, 15.0, 40.0, 10.0);
        let m = Homografia::de(&g, 1.0);
        let cobertura = |x, y| m.cobertura(m.invertir(x, y), m.margenes());
        assert_eq!(cobertura(3.5, 12.5), 0.0);
        assert_eq!(cobertura(4.5, 12.5), 0.5);
        assert_eq!(cobertura(5.5, 12.5), 1.0);
        assert_eq!(cobertura(44.5, 10.0), 0.25);
    }

    #[test]
    fn centro_y_matriz_svg_comparten_la_rotacion() {
        let mut g = Geometria::nueva(20.0, 10.0, 40.0, 20.0);
        assert_eq!(g.matriz_svg().as_deref(), Some("matrix(1 0 0 1 0 0)"));
        assert_eq!(g.inversa([-8.0, 35.0]), Some([-8.0, 35.0]));
        g.escala = 2.0;
        g.giro = 90.0;
        assert_eq!(g.matriz_svg().as_deref(), Some("matrix(0 2 -2 0 40 -30)"));
        assert_eq!(g.proyectar([0.0, 0.0]), [40.0, -30.0]);
        assert_eq!(g.proyectar([20.0, 10.0]), [20.0, 10.0]);
    }

    #[test]
    fn perspectiva_extrema_conserva_las_cuatro_esquinas() {
        let mut g = Geometria::nueva(-8.5, 37.25, 320.0, 200.0);
        g.giro = -31.25;
        g.escala = 0.75;
        for px in [-LIMITE, LIMITE] {
            for py in [-LIMITE, LIMITE] {
                g.perspectiva_x = px;
                g.perspectiva_y = py;
                assert!(g.validar());
                assert!(g.matriz_svg().is_none());
                for local in [
                    [0.0, 0.0],
                    [320.0, 0.0],
                    [0.0, 200.0],
                    [320.0, 200.0],
                    [67.5, 22.0],
                ] {
                    let vuelta = g.inversa(g.proyectar(local)).unwrap();
                    for i in 0..2 {
                        assert!((vuelta[i] - local[i]).abs() < 0.0001);
                    }
                }
            }
        }
    }

    #[test]
    fn rechaza_horizonte_y_datos_invalidos() {
        let mut g = Geometria::nueva(0.0, 0.0, 100.0, 80.0);
        g.perspectiva_x = 0.25;
        assert_eq!(g.inversa([200.0, 0.0]), None);
        g.perspectiva_x = 1.0;
        assert!(!g.validar());
        g.perspectiva_x = 0.0;
        g.escala = 0.0;
        assert!(!g.validar());
        g.escala = 1.0;
        g.giro = f32::NAN;
        assert!(!g.validar());
    }
}
