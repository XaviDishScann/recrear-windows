//! Formas de relleno para ilustración, estampados y carteles.
use std::f32::consts::TAU;
use std::fmt::Write;

use serde::{Deserialize, Serialize};

type Paleta = [[u8; 3]; 4];

const ARCILLA: Paleta = [
    [211, 84, 55],
    [112, 29, 54],
    [246, 166, 35],
    [255, 239, 202],
];
const POP: Paleta = [
    [239, 70, 105],
    [65, 44, 148],
    [255, 171, 27],
    [255, 237, 215],
];
const LAGUNA: Paleta = [
    [22, 147, 144],
    [17, 56, 84],
    [246, 132, 92],
    [249, 239, 200],
];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
enum Motivo {
    Dalia,
    Amapola,
    Abanico,
    Lazos,
    Teselas,
    Trama,
}

impl Motivo {
    fn nombre(self) -> &'static str {
        match self {
            Self::Dalia => "Dalia",
            Self::Amapola => "Amapola",
            Self::Abanico => "Abanico",
            Self::Lazos => "Lazos",
            Self::Teselas => "Teselas",
            Self::Trama => "Trama pop",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
enum Figura {
    Punto,
    Hoja,
    Cuadro,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
enum Variacion {
    Radio,
    Angulo,
    Color,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Adorno {
    motivo: Motivo,
    petalos: u8,
    ritmo: u8,
    desfase: u8,
    grosor: u8,
    divisiones: u8,
    separacion: u8,
    redondeo: u8,
    figura: Figura,
    variacion: Variacion,
    intensidad: u8,
    fase: u16,
    colores: Paleta,
}

impl Default for Adorno {
    fn default() -> Self {
        Self {
            motivo: Motivo::Dalia,
            petalos: 10,
            ritmo: 5,
            desfase: 50,
            grosor: 13,
            divisiones: 8,
            separacion: 12,
            redondeo: 78,
            figura: Figura::Punto,
            variacion: Variacion::Radio,
            intensidad: 72,
            fase: 30,
            colores: ARCILLA,
        }
    }
}

impl Adorno {
    pub fn trama() -> Self {
        Self {
            motivo: Motivo::Trama,
            colores: POP,
            ..Self::default()
        }
    }

    pub fn nombre(&self) -> &'static str {
        self.motivo.nombre()
    }

    pub fn validar(&self) -> bool {
        (4..=14).contains(&self.petalos)
            && (4..=8).contains(&self.ritmo)
            && (25..=75).contains(&self.desfase)
            && (9..=17).contains(&self.grosor)
            && (3..=12).contains(&self.divisiones)
            && (4..=55).contains(&self.separacion)
            && self.redondeo <= 100
            && self.intensidad <= 100
            && self.fase <= 360
    }

    pub fn controles(&mut self, ui: &mut egui::Ui) {
        use Motivo::*;
        use egui::{ComboBox, Slider};

        ui.scope(|ui| {
            ui.spacing_mut().slider_width = 93.0;
            ui.horizontal(|ui| {
                ui.label("Motivo");
                ComboBox::from_id_salt("motivo_adorno")
                    .selected_text(self.nombre())
                    .width(136.0)
                    .show_ui(ui, |ui| {
                        for m in [Dalia, Amapola, Abanico, Lazos, Teselas, Trama] {
                            ui.selectable_value(&mut self.motivo, m, m.nombre());
                        }
                    });
            });
            if self.motivo == Lazos {
                ui.add(Slider::new(&mut self.ritmo, 4..=8).text("Ritmo"))
                    .on_hover_text("Número de lóbulos por cinta");
                ui.add(
                    Slider::new(&mut self.desfase, 25..=75)
                        .suffix("%")
                        .text("Desfase"),
                )
                .on_hover_text("Giro de la segunda cinta en fracciones de un lóbulo");
                ui.add(Slider::new(&mut self.grosor, 9..=17).text("Grosor"));
            } else if matches!(self.motivo, Teselas | Trama) {
                ui.add(Slider::new(&mut self.divisiones, 3..=12).text("Repeticiones"))
                    .on_hover_text("Cantidad de figuras en el lado más largo");
            } else {
                let etiqueta = if self.motivo == Abanico {
                    "Palas"
                } else {
                    "Pétalos"
                };
                ui.add(Slider::new(&mut self.petalos, 4..=14).text(etiqueta));
            }
            ui.add(
                Slider::new(&mut self.separacion, 4..=55)
                    .suffix("%")
                    .text("Separación"),
            );
            if self.motivo != Trama || self.figura != Figura::Punto {
                ui.add(
                    Slider::new(&mut self.redondeo, 0..=100)
                        .suffix("%")
                        .text("Redondeo"),
                );
            }
            if self.motivo == Trama {
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut self.figura, Figura::Punto, "Puntos");
                    ui.selectable_value(&mut self.figura, Figura::Hoja, "Hojas");
                    ui.selectable_value(&mut self.figura, Figura::Cuadro, "Cuadros");
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("Variar");
                    ui.selectable_value(&mut self.variacion, Variacion::Radio, "Radio");
                    ui.selectable_value(&mut self.variacion, Variacion::Angulo, "Ángulo")
                        .on_hover_text("Los puntos se alargan para mostrar el giro");
                    ui.selectable_value(&mut self.variacion, Variacion::Color, "Color");
                });
                ui.add(
                    Slider::new(&mut self.intensidad, 0..=100)
                        .suffix("%")
                        .text("Intensidad"),
                );
                ui.add(
                    Slider::new(&mut self.fase, 0..=360)
                        .suffix("°")
                        .text("Fase"),
                );
            }
            ui.horizontal_wrapped(|ui| {
                let paletas = [(ARCILLA, "Arcilla"), (POP, "Pop"), (LAGUNA, "Laguna")];
                let nombre = paletas
                    .iter()
                    .find(|p| p.0 == self.colores)
                    .map_or("Propia", |p| p.1);
                ComboBox::from_id_salt("paleta_adorno")
                    .selected_text(nombre)
                    .width(81.0)
                    .show_ui(ui, |ui| {
                        for (colores, nombre) in paletas {
                            ui.selectable_value(&mut self.colores, colores, nombre);
                        }
                    });
                ui.spacing_mut().interact_size.x = 25.0;
                let cantidad = if self.motivo == Trama { 3 } else { 4 };
                for (color, nombre) in
                    self.colores[..cantidad]
                        .iter_mut()
                        .zip(["Base", "Contraste", "Acento", "Luz"])
                {
                    ui.color_edit_button_srgb(color).on_hover_text(nombre);
                }
            });
        });
    }

    /// Fragmento autónomo, en unidades del lienzo y con fondo transparente.
    pub fn svg(&self, w: f32, h: f32) -> String {
        if !self.validar() || !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0 {
            return String::new();
        }
        let tintas = self.colores.map(tinta);
        match self.motivo {
            Motivo::Dalia | Motivo::Amapola | Motivo::Abanico => self.flor(w, h, &tintas),
            Motivo::Lazos => self.lazos(w, h, &tintas),
            Motivo::Teselas | Motivo::Trama => self.cuadricula(w, h, &tintas),
        }
    }

    fn flor(&self, w: f32, h: f32, tintas: &[String; 4]) -> String {
        let [base, contraste, acento, luz] = tintas;
        let abanico = self.motivo == Motivo::Abanico;
        let n = self.petalos;
        // Cada pétalo se dibuja con la punta hacia arriba y una longitud de 100.
        // En el abanico la semilla queda 16 unidades por debajo del pivote.
        let escala = (w / 210.0).min(h / if abanico { 124.0 } else { 210.0 });
        let cy = h * 0.5 + if abanico { 42.0 * escala } else { 0.0 };
        let mut svg = format!(
            r#"<g transform="translate({} {cy}) scale({escala})">"#,
            w * 0.5
        );
        let paso = if abanico { 180.0 } else { 360.0 } / n as f32;
        let inicio = if abanico { -90.0 + paso * 0.5 } else { 0.0 };
        let ancho = 2.1 * (paso * 0.5).to_radians().sin() * (1.0 - self.separacion as f32 / 100.0);
        let curva = self.redondeo as f32 / 100.0;
        let petalo = if self.motivo == Motivo::Amapola {
            let muesca = 77.0 + 18.0 * curva;
            format!(
                "M0 -8 C-6 -32 -41 -51 -40 -76 C-40 -96 -18 -104 0 -{muesca} C18 -104 40 -96 40 -76 C41 -51 6 -32 0 -8Z"
            )
        } else {
            let hombro = 73.0 + 24.0 * curva;
            let punta = 2.0 + 34.0 * curva;
            format!(
                "M0 -8 C-4 -31 -40 -49 -40 -73 C-40 -{hombro} -{punta} -100 0 -100 C{punta} -100 40 -{hombro} 40 -73 C40 -49 4 -31 0 -8Z"
            )
        };
        for i in 0..n {
            let giro = inicio + paso * i as f32;
            let tinta = if abanico && i % 2 == 1 {
                contraste
            } else {
                base
            };
            let _ = write!(
                svg,
                r#"<g transform="rotate({giro}) scale({ancho} 1)"><path fill="{tinta}" d="{petalo}"/><path fill="{acento}" d="M0 -40 Q-31 -67 0 -83 Q31 -67 0 -40Z"/></g>"#
            );
        }
        // La segunda corona se abre en los huecos de la primera.
        for i in 0..if abanico { n - 1 } else { n } {
            let giro = inicio + paso * (i as f32 + 0.5);
            let tinta = if abanico { acento } else { contraste };
            let _ = write!(
                svg,
                r#"<g transform="rotate({giro}) scale(0.61) scale({ancho} 1)"><path fill="{tinta}" d="{petalo}"/><path fill="{luz}" d="M0 -45 C-16 -56 -18 -73 0 -80 C18 -73 16 -56 0 -45Z"/></g>"#
            );
        }
        let _ = write!(
            svg,
            r#"<circle r="16" fill="{luz}"/><circle r="12" fill="{acento}"/><circle r="6" fill="{contraste}"/></g>"#
        );
        svg
    }

    fn lazos(&self, w: f32, h: f32, tintas: &[String; 4]) -> String {
        let [base, contraste, acento, luz] = tintas;
        let escala = w.min(h) / 216.0;
        let mut svg = format!(
            r#"<g transform="translate({} {})" fill="none">"#,
            w * 0.5,
            h * 0.5
        );
        let paso = 360.0 / self.ritmo as f32;
        let desfase = paso * self.desfase as f32 / 100.0;
        let valle = (30.0 + self.separacion as f32 * 0.52) * escala;
        let cima = 89.0 * escala;
        let medio = (paso * 0.5).to_radians();
        let (s, c) = medio.sin_cos();
        // Los controles son tangentes a dos circunferencias concéntricas.
        // Al reflejar el tramo en cada valle se empalma con el siguiente lóbulo.
        let k = medio * (0.08 + 0.42 * self.redondeo as f32 / 100.0);
        let tramo = format!(
            "M0 -{valle} C{} -{valle} {} {} {} {}",
            valle * k,
            cima * (s - k * c),
            -cima * (c + k * s),
            cima * s,
            -cima * c
        );
        // Las dos bajadas pasan por detrás de las subidas. El borde termina
        // en la unión y los extremos redondos del color cierran cada cinta.
        for lado in [-1, 1] {
            for (grosor, borde) in [(self.grosor + 4, true), (self.grosor, false)] {
                let remate = if borde { "butt" } else { "round" };
                let grosor = grosor as f32 * escala;
                let _ = write!(
                    svg,
                    r#"<g stroke-width="{grosor}" stroke-linecap="{remate}">"#
                );
                for (inicio, color) in [(0.0, base), (desfase, contraste)] {
                    let tinta = if borde { luz } else { color };
                    for i in 0..self.ritmo {
                        let giro = inicio + paso * i as f32;
                        let _ = write!(
                            svg,
                            r#"<path transform="rotate({giro}) scale({lado} 1)" stroke="{tinta}" d="{tramo}"/>"#
                        );
                    }
                }
                svg.push_str("</g>");
            }
        }
        let _ = write!(
            svg,
            r#"<path transform="scale({escala})" fill="{acento}" d="M0 -20 Q4 -4 20 0 Q4 4 0 20 Q-4 4 -20 0 Q-4 -4 0 -20Z"/></g>"#
        );
        svg
    }

    fn cuadricula(&self, w: f32, h: f32, tintas: &[String; 4]) -> String {
        // El lado largo determina las repeticiones. El corto conserva al menos una
        // fila y cada figura cabe entera incluso en una franja muy estrecha.
        let repeticiones =
            |lado: f32| (lado / w.max(h) * self.divisiones as f32).round().max(1.0) as u8;
        let nx = repeticiones(w);
        let ny = repeticiones(h);
        let radio =
            (w / nx as f32).min(h / ny as f32) * (1.0 - self.separacion as f32 / 100.0) * 0.5;
        let mut svg = String::new();
        for j in 0..ny {
            for i in 0..nx {
                let u = (i as f32 + 0.5) / nx as f32;
                let v = (j as f32 + 0.5) / ny as f32;
                let x = u * w;
                let y = v * h;
                let _ = write!(svg, r#"<g transform="translate({x} {y}) scale({radio})">"#);
                if self.motivo == Motivo::Teselas {
                    let giro = 90 * ((i % 2) + 2 * (j % 2)) as u16;
                    let c = ((i + 2 * j) % 3) as usize;
                    let esquina = 1.0 - self.redondeo as f32 / 50.0;
                    let opuesta = -esquina;
                    let _ = write!(
                        svg,
                        r#"<g transform="rotate({giro})"><path fill="{}" d="M-1 -1 H{esquina} Q1 -1 1 {opuesta} V1 H{opuesta} Q-1 1 -1 {esquina}Z"/><path fill="{}" d="M-.74 -.74 Q.63 -.63 .74 .74 Q-.63 .63 -.74 -.74Z"/><circle r=".22" fill="{}"/></g>"#,
                        tintas[c],
                        tintas[(c + 1) % 3],
                        tintas[3]
                    );
                } else {
                    self.figura_pop(&mut svg, u, v);
                }
                svg.push_str("</g>");
            }
        }
        svg
    }

    fn figura_pop(&self, svg: &mut String, u: f32, v: f32) {
        let fase = (self.fase as f32).to_radians();
        let onda = (TAU * (u + v * 0.55) + (TAU * v).sin() + fase).cos();
        let amplitud = self.intensidad as f32 / 100.0;
        let (radio, giro, color) = match self.variacion {
            Variacion::Radio => (1.0 - 0.4 * amplitud * (1.0 - onda), 0.0, v),
            Variacion::Angulo => (1.0, 90.0 * amplitud * onda, u),
            Variacion::Color => (1.0, 0.0, 0.5 + 0.5 * amplitud * onda),
        };
        let [medio, frio, calido, _] = self.colores;
        let (extremo, t) = if color < 0.5 {
            (frio, 1.0 - 2.0 * color)
        } else {
            (calido, 2.0 * color - 1.0)
        };
        let relleno = tinta(std::array::from_fn(|i| {
            (medio[i] as f32 * (1.0 - t) + extremo[i] as f32 * t).round() as u8
        }));
        let curva = self.redondeo as f32 / 100.0;
        let _ = write!(
            svg,
            r#"<g fill="{relleno}" transform="scale({radio}) rotate({giro})">"#
        );
        match self.figura {
            Figura::Punto if self.variacion == Variacion::Angulo => {
                svg.push_str(r#"<ellipse rx="1" ry=".5"/>"#);
            }
            Figura::Punto => svg.push_str(r#"<circle r="1"/>"#),
            Figura::Hoja => {
                let lomo = 0.45 + 0.5 * curva;
                let _ = write!(
                    svg,
                    r#"<path d="M0 -1 Q{lomo} -.5 .48 .24 Q.32 .78 0 1 Q-{lomo} .5 -.48 -.24 Q-.32 -.78 0 -1Z"/>"#
                );
            }
            Figura::Cuadro => {
                // La diagonal del cuadro girado cabe en el diámetro de la celda.
                let _ = write!(
                    svg,
                    r#"<rect x="-.7" y="-.7" width="1.4" height="1.4" rx="{}"/>"#,
                    0.52 * curva
                );
            }
        }
        svg.push_str("</g>");
    }
}

fn tinta([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use resvg::usvg;

    #[test]
    fn valida_parametros_y_tamanos() {
        let a = Adorno::default();
        assert!(a.validar() && Adorno::trama().validar());
        let invalido = Adorno {
            petalos: 0,
            ..a.clone()
        };
        assert!(!invalido.validar());
        assert!(invalido.svg(100.0, 100.0).is_empty());
        for lado in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert!(a.svg(lado, 100.0).is_empty());
            assert!(a.svg(100.0, lado).is_empty());
        }
    }

    #[test]
    fn conserva_el_diseno_al_guardar() {
        let base = serde_json::from_str::<Adorno>("{}").unwrap();
        assert_eq!(base, Adorno::default());
        let a = Adorno::trama();
        let datos = serde_json::to_string(&a).unwrap();
        let b = serde_json::from_str::<Adorno>(&datos).unwrap();
        assert_eq!(a, b);
        let svg = a.svg(320.0, 180.0);
        assert_eq!(svg, b.svg(320.0, 180.0));
        assert_ne!(svg, base.svg(320.0, 180.0));
        assert_ne!(svg, a.svg(180.0, 320.0));
    }

    fn comprobar_limites(a: &Adorno, w: f32, h: f32) {
        let interior = a.svg(w, h);
        assert!(
            !interior.contains("<svg") && !interior.contains("<defs") && !interior.contains("id=")
        );
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}">{interior}</svg>"#
        );
        let arbol =
            usvg::Tree::from_str(&svg, &usvg::Options::default(), &usvg::Resolvers::default())
                .unwrap();
        let caja = arbol.root().abs_stroke_bounding_box().unwrap();
        assert!(caja.width() > 0.0 && caja.height() > 0.0);
        assert!(
            caja.left() >= -0.001 && caja.top() >= -0.001,
            "{a:?} {caja:?}"
        );
        assert!(
            caja.right() <= w + 0.001 && caja.bottom() <= h + 0.001,
            "{a:?} {caja:?}"
        );
    }

    #[test]
    fn motivos_caben_en_cajas_de_distintas_proporciones() {
        use Motivo::*;
        for motivo in [Dalia, Amapola, Abanico, Lazos, Teselas, Trama] {
            for (petalos, redondeo) in [(4, 0), (10, 78), (14, 100)] {
                let a = Adorno {
                    motivo,
                    petalos,
                    redondeo,
                    separacion: 4,
                    ..Adorno::default()
                };
                for (w, h) in [(240.0, 240.0), (340.0, 110.0), (6.0, 200.0)] {
                    comprobar_limites(&a, w, h);
                }
            }
        }
        for figura in [Figura::Punto, Figura::Hoja, Figura::Cuadro] {
            for variacion in [Variacion::Radio, Variacion::Angulo, Variacion::Color] {
                let a = Adorno {
                    figura,
                    variacion,
                    intensidad: 100,
                    separacion: 4,
                    ..Adorno::trama()
                };
                comprobar_limites(&a, 217.5, 130.0);
            }
        }
    }

    #[test]
    fn las_cintas_responden_al_ritmo_y_al_desfase() {
        let mut a = Adorno {
            motivo: Motivo::Lazos,
            grosor: 17,
            redondeo: 100,
            ..Adorno::default()
        };
        let original = a.svg(200.0, 200.0);
        a.desfase = 25;
        let desplazado = a.svg(200.0, 200.0);
        assert_ne!(original, desplazado);
        a.ritmo = 4;
        assert_ne!(desplazado, a.svg(200.0, 200.0));
        comprobar_limites(&a, 200.0, 200.0);
        a.ritmo = 8;
        a.desfase = 75;
        comprobar_limites(&a, 78.0, 130.0);
        a.ritmo = 0;
        assert!(!a.validar());
    }
}
