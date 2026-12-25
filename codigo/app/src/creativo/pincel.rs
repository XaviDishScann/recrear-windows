//! Retoque por pasadas editables. Una pasada es la unión de discos a lo
//! largo de una polilínea local, incluso si el cursor cruza su propio trazo.
use super::geometria::{Geometria, Homografia};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};

const RADIO: std::ops::RangeInclusive<f32> = 0.5..=2048.0;
const MAX_PASADAS: usize = 128;
const MAX_CENTROS: usize = 16_384;
type Punto = [f32; 2];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
enum Tipo {
    Aclarar,
    Oscurecer,
    Saturar,
    Desaturar,
}

impl Tipo {
    fn nombre(self) -> &'static str {
        match self {
            Self::Aclarar => "Aclarar",
            Self::Oscurecer => "Oscurecer",
            Self::Saturar => "Saturar",
            Self::Desaturar => "Desaturar",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Brocha {
    tipo: Tipo,
    radio: f32,
    suavidad: f32,
    fuerza: f32,
}

impl Default for Brocha {
    fn default() -> Self {
        Self {
            tipo: Tipo::Aclarar,
            radio: 48.0,
            suavidad: 0.8,
            fuerza: 0.35,
        }
    }
}

impl Brocha {
    fn validar(&self) -> bool {
        RADIO.contains(&self.radio)
            && (0.0..=1.0).contains(&self.suavidad)
            && (0.0..=1.0).contains(&self.fuerza)
    }

    fn pintar(&self, pixel: &mut [u8], distancia2: f32) {
        let t = ((1.0 - distancia2.sqrt() / self.radio) / self.suavidad.max(1e-6)).clamp(0.0, 1.0);
        let cantidad = self.fuerza * t * t * (3.0 - 2.0 * t);
        let luma = 0.2126 * pixel[0] as f32 + 0.7152 * pixel[1] as f32 + 0.0722 * pixel[2] as f32;
        for canal in &mut pixel[..3] {
            let v = *canal as f32;
            let cambio = match self.tipo {
                Tipo::Aclarar => (255.0 - v) * 0.6,
                Tipo::Oscurecer => -v * 0.6,
                Tipo::Saturar => v - luma,
                Tipo::Desaturar => luma - v,
            };
            *canal = (v + cambio * cantidad + 0.5) as u8;
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Pasada {
    brocha: Brocha,
    centros: Vec<Punto>,
}

#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Pincel {
    brocha: Brocha,
    pasadas: Vec<Pasada>,
}

fn punto_valido(p: Punto) -> bool {
    p.into_iter().all(|x| x.abs() <= 1_000_000.0)
}

impl Pincel {
    pub(super) fn tiene_pasadas(&self) -> bool {
        !self.pasadas.is_empty()
    }

    pub fn radio(&self) -> f32 {
        self.brocha.radio
    }

    fn total(&self) -> usize {
        self.pasadas.iter().map(|p| p.centros.len()).sum()
    }

    pub fn validar(&self) -> bool {
        self.brocha.validar()
            && self.pasadas.len() <= MAX_PASADAS
            && self.total() <= MAX_CENTROS
            && self.pasadas.iter().all(|p| {
                p.brocha.validar()
                    && !p.centros.is_empty()
                    && p.centros.iter().copied().all(punto_valido)
            })
    }

    pub fn comenzar(&mut self, p: Punto) {
        if punto_valido(p) && self.pasadas.len() < MAX_PASADAS && self.total() < MAX_CENTROS {
            self.pasadas.push(Pasada {
                brocha: self.brocha,
                centros: vec![p],
            });
        }
    }

    pub fn continuar(&mut self, p: Punto) {
        if !punto_valido(p) || self.total() >= MAX_CENTROS {
            return;
        }
        let Some(pasada) = self.pasadas.last_mut() else {
            return;
        };
        let Some(&[x, y]) = pasada.centros.last() else {
            return;
        };
        // Reduce el ruido del puntero. Los segmentos cubren también los saltos rápidos.
        let paso = (pasada.brocha.radio * 0.05).min(2.0);
        if (p[0] - x).powi(2) + (p[1] - y).powi(2) >= paso * paso {
            pasada.centros.push(p);
        }
    }

    pub fn controles(&mut self, ui: &mut egui::Ui, activo: &mut bool) {
        ui.scope(|ui| {
            ui.spacing_mut().slider_width = (ui.available_width() - 150.0).clamp(64.0, 110.0);
            let lleno = self.pasadas.len() >= MAX_PASADAS || self.total() >= MAX_CENTROS;
            if lleno {
                *activo = false;
            }
            ui.add_enabled(!lleno, egui::Checkbox::new(activo, "Pintar luz y color"));
            if lleno {
                ui.small("Límite de pinceladas alcanzado. Quita una para seguir pintando.");
            }
            if *activo {
                let b = &mut self.brocha;
                egui::ComboBox::from_id_salt("tipo_pincel")
                    .width(ui.available_width())
                    .selected_text(b.tipo.nombre())
                    .show_ui(ui, |ui| {
                        for tipo in [
                            Tipo::Aclarar,
                            Tipo::Oscurecer,
                            Tipo::Saturar,
                            Tipo::Desaturar,
                        ] {
                            ui.selectable_value(&mut b.tipo, tipo, tipo.nombre());
                        }
                    })
                    .response
                    .accessible_name("Ajuste local del pincel");
                ui.add(
                    egui::Slider::new(&mut b.radio, RADIO)
                        .logarithmic(true)
                        .max_decimals(1)
                        .suffix(" px")
                        .text("Radio"),
                );
                for (nombre, valor) in [("Suavidad", &mut b.suavidad), ("Fuerza", &mut b.fuerza)] {
                    let mut porcentaje = *valor * 100.0;
                    if ui
                        .add(
                            egui::Slider::new(&mut porcentaje, 0.0..=100.0)
                                .integer()
                                .suffix(" %")
                                .text(nombre),
                        )
                        .changed()
                    {
                        *valor = porcentaje / 100.0;
                    }
                }
            }
            if !self.pasadas.is_empty() {
                ui.horizontal(|ui| {
                    if ui.small_button("Quitar última").clicked() {
                        self.pasadas.pop();
                    }
                    if ui
                        .small_button("Limpiar")
                        .on_hover_text("Quitar todas las pinceladas de esta capa")
                        .clicked()
                    {
                        self.pasadas.clear();
                    }
                    ui.small(self.pasadas.len().to_string());
                });
            }
        });
    }

    pub fn aplicar(&self, rgba: &mut [u8], w: usize, h: usize, geo: &Geometria, zoom: f32) {
        if self.pasadas.is_empty()
            || rgba.is_empty()
            || w.checked_mul(h).and_then(|n| n.checked_mul(4)) != Some(rgba.len())
            || !zoom.is_finite()
            || zoom <= 0.0
            || !geo.validar()
            || !self.validar()
        {
            return;
        }
        let m = Homografia::de(geo, zoom);
        for pasada in &self.pasadas {
            let b = pasada.brocha;
            if b.fuerza == 0.0 {
                continue;
            }
            let ruta = Tramo::nuevo(&pasada.centros);
            let x0 = (ruta.min[0] - b.radio).max(0.0);
            let y0 = (ruta.min[1] - b.radio).max(0.0);
            let x1 = (ruta.max[0] + b.radio).min(geo.ancho);
            let y1 = (ruta.max[1] + b.radio).min(geo.alto);
            if x0 >= x1 || y0 >= y1 {
                continue;
            }
            let esquinas = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
                .map(|p| geo.proyectar(p).map(|v| v * zoom));
            let limites = |eje: usize, tope: usize| {
                let v = esquinas.map(|p| p[eje]);
                let a = v.into_iter().fold(f32::INFINITY, f32::min).floor() as usize;
                let z = v.into_iter().fold(f32::NEG_INFINITY, f32::max).ceil() as usize;
                a.min(tope)..z.min(tope)
            };
            let xs = limites(0, w);
            let ys = limites(1, h);
            if xs.is_empty() || ys.is_empty() {
                continue;
            }
            let radio2 = b.radio * b.radio;
            let nucleo2 = ((1.0 - b.suavidad.max(1e-6)) * b.radio).powi(2);
            rgba[ys.start * w * 4..ys.end * w * 4]
                .par_chunks_exact_mut(w * 4)
                .enumerate()
                .for_each(|(fila, datos)| {
                    let y = (ys.start + fila) as f64 + 0.5;
                    for (i, pixel) in datos[xs.start * 4..xs.end * 4]
                        .chunks_exact_mut(4)
                        .enumerate()
                    {
                        if pixel[3] == 0 {
                            continue;
                        }
                        let [u, v, d] = m.invertir((xs.start + i) as f64 + 0.5, y);
                        if d <= 0.0 {
                            continue;
                        }
                        let p = [(m.hx + u / d) as f32, (m.hy + v / d) as f32];
                        if !(0.0..=geo.ancho).contains(&p[0]) || !(0.0..=geo.alto).contains(&p[1]) {
                            continue;
                        }
                        let cerca = ruta.distancia2(p, radio2, nucleo2);
                        if cerca < radio2 {
                            b.pintar(pixel, cerca);
                        }
                    }
                });
        }
    }
}

/// Las ramas comparten el extremo de unión. Se descartan tramos lejanos
/// antes de calcular la distancia y se evita crear una máscara de lienzo.
struct Tramo<'a> {
    min: Punto,
    max: Punto,
    centros: &'a [Punto],
    ramas: Option<Box<[Self; 2]>>,
}

impl<'a> Tramo<'a> {
    fn nuevo(centros: &'a [Punto]) -> Self {
        let mut min = centros[0];
        let mut max = min;
        for &p in centros {
            for k in 0..2 {
                min[k] = min[k].min(p[k]);
                max[k] = max[k].max(p[k]);
            }
        }
        let ramas = (centros.len() > 8).then(|| {
            let mitad = centros.len() / 2;
            Box::new([
                Self::nuevo(&centros[..=mitad]),
                Self::nuevo(&centros[mitad..]),
            ])
        });
        Self {
            min,
            max,
            centros,
            ramas,
        }
    }

    fn distancia2(&self, [x, y]: Punto, mut mejor: f32, nucleo2: f32) -> f32 {
        let dx = x - x.clamp(self.min[0], self.max[0]);
        let dy = y - y.clamp(self.min[1], self.max[1]);
        let limite = dx * dx + dy * dy;
        if limite >= mejor {
            return mejor;
        }
        if self.centros.len() == 1 {
            return limite;
        }
        if let Some(ramas) = &self.ramas {
            mejor = ramas[0].distancia2([x, y], mejor, nucleo2);
            if mejor > nucleo2 {
                mejor = ramas[1].distancia2([x, y], mejor, nucleo2);
            }
            return mejor;
        }
        for s in self.centros.windows(2) {
            let [a, b] = s[0];
            let (u, v) = (s[1][0] - a, s[1][1] - b);
            let t = (((x - a) * u + (y - b) * v) / (u * u + v * v).max(f32::MIN_POSITIVE))
                .clamp(0.0, 1.0);
            mejor = mejor.min((x - a - t * u).powi(2) + (y - b - t * v).powi(2));
            if mejor <= nucleo2 {
                break;
            }
        }
        mejor
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn en_una_pasada_la_fuerza_no_depende_del_muestreo() {
        let g = Geometria::nueva(12.0, 1.5, 24.0, 3.0);
        let mut p = Pincel::default();
        p.brocha.radio = 0.75;
        p.brocha.suavidad = 0.0;
        p.comenzar([1.5, 1.5]);
        let mut continua = p.clone();
        continua.continuar([22.5, 1.5]);
        for x in 1..=22 {
            p.continuar([x as f32 + 0.5, 1.5]);
            p.continuar([x as f32 + 0.5, 1.5]);
        }
        p.continuar([2.5, 1.5]);
        assert_eq!(p.pasadas[0].centros.len(), 23);
        let mut a = [70, 90, 120, 73].repeat(24 * 3);
        let mut b = a.clone();
        p.aplicar(&mut a, 24, 3, &g, 1.0);
        continua.aplicar(&mut b, 24, 3, &g, 1.0);
        assert_eq!(a, b);
        for (i, pixel) in a.chunks_exact(4).enumerate() {
            assert_eq!(pixel[3], 73);
            assert_eq!(pixel[0] > 70, (25..=46).contains(&i));
        }
    }

    #[test]
    fn brocha_local_sigue_a_la_capa_y_conserva_las_pasadas() {
        let mut g = Geometria::nueva(2.75, 2.75, 5.0, 5.0);
        g.giro = 90.0;
        g.perspectiva_x = 0.2;
        g.escala = 1.2;
        // Al girar y proyectar, el centro [3.5,2.5] se desplaza en vertical.
        let mut p = Pincel::default();
        p.brocha.radio = 0.5;
        p.brocha.tipo = Tipo::Desaturar;
        p.brocha.fuerza = 1.0;
        p.comenzar([3.5, 2.5]);
        p.brocha.tipo = Tipo::Oscurecer;
        let copia: Pincel = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
        assert_eq!(copia, p);
        let mut imagen = [222, 120, 40, 140].repeat(11 * 11);
        copia.aplicar(&mut imagen, 11, 11, &g, 2.0);
        let i = (7 * 11 + 5) * 4;
        assert!(imagen[i] < 222 && imagen[i + 2] > 40);
        assert_eq!(imagen[i + 3], 140);
        assert_eq!(imagen[..4], [222, 120, 40, 140]);
        p.pasadas.pop();
        let mut original = [222, 120, 40, 140].repeat(11 * 11);
        p.aplicar(&mut original, 11, 11, &g, 2.0);
        assert_eq!(original[i..i + 4], [222, 120, 40, 140]);
    }

    #[test]
    fn suavidad_tipos_y_alfa_cero() {
        let g = Geometria::nueva(2.5, 0.5, 5.0, 1.0);
        let mut p = Pincel::default();
        p.brocha.radio = 2.0;
        p.brocha.suavidad = 1.0;
        p.brocha.fuerza = 1.0;
        for tipo in [
            Tipo::Aclarar,
            Tipo::Oscurecer,
            Tipo::Saturar,
            Tipo::Desaturar,
        ] {
            p.brocha.tipo = tipo;
            p.comenzar([2.5, 0.5]);
            let mut pixels = [150, 90, 40, 255].repeat(5);
            pixels[15] = 0;
            p.aplicar(&mut pixels, 5, 1, &g, 1.0);
            assert_eq!(&pixels[12..16], &[150, 90, 40, 0]);
            assert_eq!(pixels[0], 150);
            assert!(pixels[4].abs_diff(150) < pixels[8].abs_diff(150));
            match tipo {
                Tipo::Aclarar => assert!(pixels[10] > 40),
                Tipo::Oscurecer => assert!(pixels[8] < 150),
                Tipo::Saturar => assert!(pixels[8] > 150 && pixels[10] < 40),
                Tipo::Desaturar => assert_eq!(pixels[8], pixels[10]),
            }
            p.pasadas.clear();
        }
    }

    #[test]
    fn rechaza_parametros_y_centros_invalidos() {
        let mut p = Pincel::default();
        p.comenzar([f32::NAN, 0.0]);
        assert!(p.pasadas.is_empty());
        p.comenzar([1.0, 1.0]);
        assert!(p.validar());
        p.pasadas[0].brocha.radio = f32::INFINITY;
        assert!(!p.validar());
        p.pasadas[0].brocha = Brocha::default();
        p.pasadas[0].centros.clear();
        assert!(!p.validar());
    }
}
