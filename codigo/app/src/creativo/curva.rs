//! Espirógrafo artístico. El modelo se guarda en coordenadas locales de la capa.
use serde::{Deserialize, Serialize};
use std::{f64::consts::TAU, fmt::Write};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Curva {
    pub cx: f64,
    pub cy: f64,
    pub radio: f64,
    pub mezcla: f64,
    /// Radianes en el plano de pantalla, con Y creciente hacia abajo.
    pub giro: f64,
    pub k: i32,
    pub m: i32,
    pub grosor: f64,
    pub color: [u8; 3],
    /// F1 en centésimas de porcentaje al reconstruir, antes de cualquier edición.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ajuste_inicial: Option<[u16; 2]>,
    /// Banda vinculada al trazo exterior. Los proyectos antiguos no la tienen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub banda: Option<Banda>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Banda {
    trazos: u8,
    reduccion: f64,
    desfase: f64,
}

impl Default for Banda {
    fn default() -> Self {
        Self {
            trazos: 12,
            reduccion: 0.24,
            desfase: TAU / 36.,
        }
    }
}

impl Banda {
    fn validar(&self) -> bool {
        (2..=32).contains(&self.trazos)
            && (0.01..=0.85).contains(&self.reduccion)
            && (-TAU / 4.0..=TAU / 4.0).contains(&self.desfase)
    }

    /// El primer trazo coincide con la curva original; el último es la guía interior.
    fn guia(&self, exterior: &Curva, i: u8) -> Curva {
        let f = f64::from(i) / f64::from(self.trazos - 1);
        Curva {
            radio: exterior.radio * (1.0 - self.reduccion * f),
            giro: exterior.giro + self.desfase * f,
            banda: None,
            ..exterior.clone()
        }
    }
}

const MOTIVOS: [(&str, i32, i32, f64); 5] = [
    ("Loto", 5, -8, 0.58),
    ("Margarita", 3, -4, 1.0),
    ("Órbita", 3, 11, 0.47),
    ("Estrella", 2, -3, 0.35),
    ("Corona", 5, 17, 0.28),
];

const ERROR: f64 = 0.002;
const TOPE: usize = 4096;

impl Curva {
    pub fn nueva(w: f32, h: f32) -> Self {
        let lado = f64::from(w.min(h));
        let (_, k, m, mezcla) = MOTIVOS[0];
        Self {
            cx: f64::from(w) / 2.0,
            cy: f64::from(h) / 2.0,
            radio: (lado * 0.46).max(1.0),
            mezcla,
            giro: -TAU / 4.0,
            k,
            m,
            grosor: (lado * 0.006).max(0.5),
            color: [37, 101, 178],
            ajuste_inicial: None,
            banda: None,
        }
    }

    pub fn validar(&self, w: f32, h: f32) -> Result<(), String> {
        let maximo = f64::from(w.max(h)).max(1.0);
        if self
            .ajuste_inicial
            .is_some_and(|p| p.iter().any(|&m| m > 10000))
            || self.banda.as_ref().is_some_and(|b| !b.validar())
            || !w.is_finite()
            || !h.is_finite()
            || w <= 0.0
            || h <= 0.0
            || !(0.0..=f64::from(w)).contains(&self.cx)
            || !(0.0..=f64::from(h)).contains(&self.cy)
            || !(1.0..=maximo).contains(&self.radio)
            || !(0.01..=1.0).contains(&self.mezcla)
            || !(-10.0 * TAU..=10.0 * TAU).contains(&self.giro)
            || !(1..=24).contains(&self.k)
            || !(-32..=32).contains(&self.m)
            || self.m == 0
            || self.m == self.k
            || !(0.05..=maximo).contains(&self.grosor)
        {
            return Err("Revisa los parámetros de la curva ornamental.".into());
        }
        Ok(())
    }

    // Una parametrización con frecuencias no coprimas recorre el dibujo varias veces.
    fn divisor(&self) -> i32 {
        let (mut a, mut b) = (self.k, self.m.abs());
        while b != 0 {
            (a, b) = (b, a % b);
        }
        a
    }

    /// Posición y primera derivada analítica de los dos vectores giratorios.
    fn evaluar(&self, t: f64) -> ([f64; 2], [f64; 2]) {
        let (k, m) = (f64::from(self.k), f64::from(self.m));
        let (s, c) = (self.giro + k * t).sin_cos();
        let (v, u) = (self.giro + m * t).sin_cos();
        let a = self.radio / (1.0 + self.mezcla);
        let b = a * self.mezcla;
        (
            [self.cx + a * c + b * u, self.cy + a * s + b * v],
            [-k * a * s - m * b * v, k * a * c + m * b * u],
        )
    }

    fn particion(&self) -> (usize, f64) {
        let (k, m) = (f64::from(self.k), f64::from(self.m));
        let periodo = TAU / f64::from(self.divisor());
        // Resto de Hermite en cada intervalo de longitud h, acotado por
        // sup ||z''''|| h⁴ / 384. Se usa la cota de ambas componentes juntas.
        let d4 = self.radio * (k.powi(4) + self.mezcla * m.powi(4)) / (1.0 + self.mezcla);
        let n = (periodo * (d4 / (384.0 * ERROR)).sqrt().sqrt()).ceil() as usize;
        let n = n.clamp(8, TOPE);
        (n, periodo / n as f64)
    }

    pub fn svg(&self, w: f32, h: f32) -> String {
        if self.validar(w, h).is_err() {
            return String::new();
        }
        if let Some(b) = &self.banda {
            let mut s = String::from("<g>");
            for i in 0..b.trazos {
                b.guia(self, i).escribir_trazo(&mut s);
            }
            s.push_str("</g>");
            s
        } else {
            let mut s = String::new();
            self.escribir_trazo(&mut s);
            s
        }
    }

    fn escribir_trazo(&self, s: &mut String) {
        let (n, paso) = self.particion();
        let inicio = self.evaluar(0.0);
        let (mut p, mut v) = inicio;
        let [r, g, b] = self.color;
        s.reserve(128 + 84 * n);
        let _ = write!(
            s,
            r##"<path fill="none" stroke="#{r:02X}{g:02X}{b:02X}" stroke-width="{}" stroke-linejoin="round" d="M{:.6} {:.6}"##,
            self.grosor, p[0], p[1]
        );
        for i in 1..=n {
            let (q, u) = if i == n {
                inicio
            } else {
                self.evaluar(i as f64 * paso)
            };
            let d = paso / 3.0;
            let _ = write!(
                s,
                "C{:.6} {:.6} {:.6} {:.6} {:.6} {:.6}",
                p[0] + d * v[0],
                p[1] + d * v[1],
                q[0] - d * u[0],
                q[1] - d * u[1],
                q[0],
                q[1]
            );
            (p, v) = (q, u);
        }
        s.push_str("Z\"/>");
    }

    pub fn ecuacion(&self) -> String {
        let a = self.radio / (1.0 + self.mezcla);
        let b = a * self.mezcla;
        let (x, y, g, k, m) = (self.cx, self.cy, self.giro, self.k, self.m);
        let base = format!(
            "x(t) = {x} + {a}*cos({k}*t{g:+}) + {b}*cos({m}*t{g:+})\ny(t) = {y} + {a}*sin({k}*t{g:+}) + {b}*sin({m}*t{g:+})\n0 ≤ t ≤ 2π/{} rad",
            self.divisor()
        );
        if let Some(b) = &self.banda {
            format!(
                "{base}\nBanda: i = 0…{}, f = i/{}. Multiplica a y b por (1 − {}*f) y suma {}*f a la fase de ambos giros.",
                b.trazos - 1,
                b.trazos - 1,
                b.reduccion,
                b.desfase
            )
        } else {
            base
        }
    }

    pub fn controles(&mut self, ui: &mut egui::Ui, w: f32, h: f32) {
        use egui::{ComboBox, DragValue, Slider};
        let maximo = f64::from(w.max(h)).max(1.0);
        ui.scope(|ui| {
            ui.spacing_mut().slider_width = 86.0;
            ui.horizontal(|ui| {
                let actual = MOTIVOS
                    .iter()
                    .find(|&&(_, k, m, b)| (k, m, b) == (self.k, self.m, self.mezcla))
                    .map_or("Personalizado", |p| p.0);
                ComboBox::from_id_salt("modelo_curva")
                    .selected_text(actual)
                    .width(135.0)
                    .show_ui(ui, |ui| {
                        for (nombre, k, m, b) in MOTIVOS {
                            if ui.selectable_label(actual == nombre, nombre).clicked() {
                                (self.k, self.m, self.mezcla) = (k, m, b);
                            }
                        }
                    });
                ui.color_edit_button_srgb(&mut self.color)
                    .on_hover_text("Color del trazo");
            });
            ui.horizontal_wrapped(|ui| {
                let id = ui.label("Vueltas").id;
                let anterior = self.k;
                if ui
                    .add(DragValue::new(&mut self.k).range(1..=24).speed(0.1))
                    .labelled_by(id)
                    .on_hover_text("Primer giro")
                    .changed()
                    && self.k == self.m
                {
                    self.k = evitar_coincidencia(anterior, self.k, 24);
                }
                ui.label("y");
                let mut vueltas = self.m.abs();
                if ui
                    .add(DragValue::new(&mut vueltas).range(1..=32).speed(0.1))
                    .on_hover_text("Segundo giro")
                    .changed()
                {
                    if self.m > 0 && vueltas == self.k {
                        vueltas = evitar_coincidencia(self.m, vueltas, 32);
                    }
                    self.m = vueltas * self.m.signum();
                }
                if ui
                    .selectable_label(self.m < 0, "Invertir")
                    .on_hover_text("Girar el segundo brazo en sentido opuesto")
                    .clicked()
                {
                    self.m = -self.m;
                    if self.m == self.k {
                        self.m += 1;
                    }
                }
            });
            // Abrir el panel no debe redondear el ajuste guardado a los decimales visibles.
            ui.add(
                Slider::new(&mut self.mezcla, 0.01..=1.0)
                    .clamping(egui::SliderClamping::Edits)
                    .max_decimals(5)
                    .text("Mezcla"),
            )
            .on_hover_text("Longitud del segundo brazo relativa al primero");
            let mut grados = self.giro.to_degrees().rem_euclid(360.0);
            if ui
                .add(
                    Slider::new(&mut grados, 0.0..=360.0)
                        .clamping(egui::SliderClamping::Edits)
                        .max_decimals(4)
                        .suffix("°")
                        .text("Giro"),
                )
                .changed()
            {
                self.giro = grados.to_radians();
            }
            ui.horizontal_wrapped(|ui| {
                let id = ui.label("Radio").id;
                ui.add(
                    DragValue::new(&mut self.radio)
                        .range(1.0..=maximo)
                        .speed(0.25)
                        .max_decimals(3),
                )
                .labelled_by(id);
                let id = ui.label("Grosor").id;
                ui.add(
                    DragValue::new(&mut self.grosor)
                        .range(0.05..=maximo)
                        .speed(0.05)
                        .max_decimals(3),
                )
                .labelled_by(id);
            });
            if let Some([t,b]) = self.ajuste_inicial {
                ui.weak(format!("Ajuste inicial · {:.2} % del trazo",f64::from(t)/100.))
                    .on_hover_text("F1 de la máscara original y la curva en píxeles coincidentes, sin margen de desplazamiento. No cambia al editar.");
                ui.weak(format!("Borde exacto · {:.2} %",f64::from(b)/100.))
                    .on_hover_text("F1 de los contornos interiores del trazo a resolución original. Se cuentan los píxeles de tinta con algún vecino horizontal o vertical fuera de la tinta.");
            }
            ui.collapsing("Banda ornamental", |ui| {
                let mut activa = self.banda.is_some();
                if ui.checkbox(&mut activa, "Generar banda").changed() {
                    self.banda = activa.then(Banda::default);
                }
                if let Some(b) = &mut self.banda {
                    ui.add(Slider::new(&mut b.trazos, 2..=32).text("Trazos"));
                    let mut amplitud = b.reduccion * 100.;
                    if ui.add(Slider::new(&mut amplitud, 1.0..=85.0)
                        .clamping(egui::SliderClamping::Edits)
                        .suffix("%")
                        .text("Amplitud radial")).changed() {
                        b.reduccion = amplitud / 100.;
                    }
                    let mut fase = b.desfase.to_degrees();
                    if ui.add(Slider::new(&mut fase, -90.0..=90.0)
                        .clamping(egui::SliderClamping::Edits)
                        .suffix("°")
                        .text("Desfase interior")).changed() {
                        b.desfase = fase.to_radians();
                    }
                    ui.weak("El radio y giro de la curva principal controlan toda la banda.");
                }
            });
            ui.collapsing("Centro y ecuación", |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (e, v, tope) in [("X", &mut self.cx, w), ("Y", &mut self.cy, h)] {
                        let id = ui.label(e).id;
                        ui.add(
                            DragValue::new(v)
                                .range(0.0..=f64::from(tope))
                                .speed(0.1)
                                .max_decimals(4),
                        )
                        .labelled_by(id);
                    }
                    if ui.button("Centrar").clicked() {
                        self.cx = f64::from(w) * 0.5;
                        self.cy = f64::from(h) * 0.5;
                    }
                });
                ui.weak("Coordenadas de capa en píxeles. El eje Y apunta abajo.");
                let ecuacion = self.ecuacion();
                ui.add(egui::Label::new(egui::RichText::new(&ecuacion).monospace().small()).wrap());
                if ui.button("Copiar ecuación").clicked() {
                    ui.ctx().copy_text(ecuacion);
                }
            });
        });
    }
}

fn evitar_coincidencia(anterior: i32, actual: i32, tope: i32) -> i32 {
    let siguiente = actual + (actual - anterior).signum();
    if (1..=tope).contains(&siguiente) {
        siguiente
    } else {
        anterior
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rechaza_valores_invalidos_sin_dibujar() {
        let base = Curva::nueva(300., 300.);
        for c in [
            Curva {
                giro: f64::NAN,
                ..base.clone()
            },
            Curva {
                cx: f64::INFINITY,
                ..base.clone()
            },
            Curva {
                grosor: -1.0,
                ..base.clone()
            },
            Curva {
                m: 0,
                ..base.clone()
            },
            Curva {
                m: base.k,
                ..base.clone()
            },
            Curva {
                m: i32::MIN,
                ..base.clone()
            },
            Curva {
                k: 0,
                ..base.clone()
            },
        ] {
            assert!(c.validar(300., 300.).is_err());
            assert!(c.svg(300., 300.).is_empty());
        }
    }

    #[test]
    fn curvas_equivalentes_no_retrazan_vueltas() {
        let a = Curva::nueva(450., 340.);
        let b = Curva {
            k: 2 * a.k,
            m: 2 * a.m,
            ..a.clone()
        };
        assert_eq!(a.svg(450., 340.), b.svg(450., 340.));
        assert!(b.ecuacion().ends_with("2π/2 rad"));
    }

    #[test]
    fn las_cubicas_exportadas_siguen_la_curva() {
        for (_, k, m, mezcla) in MOTIVOS.into_iter().chain([
            ("Máximo", 23, -32, 1.0),
            ("Mínimo", 1, 32, 0.01),
            ("Óvalo", 1, -1, 0.4),
        ]) {
            let c = Curva {
                k,
                m,
                mezcla,
                ..Curva::nueva(24000., 24000.)
            };
            let (n, h) = c.particion();
            assert!(n < TOPE);
            let svg = c.svg(24000., 24000.);
            let xml = roxmltree::Document::parse(&svg).unwrap();
            let d = xml.root_element().attribute("d").unwrap();
            let mut partes = d
                .strip_prefix('M')
                .unwrap()
                .strip_suffix('Z')
                .unwrap()
                .split('C');
            let numeros = |s: &str| {
                s.split_whitespace()
                    .map(|t| t.parse::<f64>().unwrap())
                    .collect::<Vec<_>>()
            };
            let inicio = numeros(partes.next().unwrap());
            let mut p = inicio.clone();
            for i in 0..n {
                let q = numeros(partes.next().unwrap());
                assert_eq!(q.len(), 6);
                for t in [0.0_f64, 0.25, 0.5, 0.75] {
                    let u = 1.0 - t;
                    let exacta = c.evaluar((i as f64 + t) * h).0;
                    let error = |j: usize| {
                        u.powi(3) * p[j]
                            + 3.0 * u * u * t * q[j]
                            + 3.0 * u * t * t * q[j + 2]
                            + t.powi(3) * q[j + 4]
                            - exacta[j]
                    };
                    assert!(error(0).hypot(error(1)) <= ERROR + 1e-6);
                }
                p.copy_from_slice(&q[4..]);
            }
            assert_eq!(p, inicio);
            assert!(partes.next().is_none());
        }
    }

    #[test]
    fn una_curva_antigua_conserva_exactamente_su_serializacion_y_trazo() {
        let json = r#"{"cx":150.0,"cy":150.0,"radio":138.0,"mezcla":0.58,"giro":-1.5707963267948966,"k":5,"m":-8,"grosor":1.8,"color":[37,101,178]}"#;
        let curva: Curva = serde_json::from_str(json).unwrap();
        assert!(curva.banda.is_none());
        assert_eq!(serde_json::to_string(&curva).unwrap(), json);
        assert!(curva.svg(300., 300.).starts_with("<path "));
    }

    #[test]
    fn banda_conserva_guia_exterior_y_muestrea_guias_interiores() {
        let original = Curva::nueva(300., 300.);
        let c = Curva {
            banda: Some(Banda::default()),
            ..original.clone()
        };
        let svg = c.svg(300., 300.);
        let xml = roxmltree::Document::parse(&svg).unwrap();
        let trazos: Vec<_> = xml
            .root_element()
            .children()
            .filter(|n| n.is_element())
            .collect();
        let exterior = original.svg(300., 300.);
        let b = c.banda.as_ref().unwrap();
        assert_eq!(trazos.len(), usize::from(b.trazos));
        assert_eq!(&svg[trazos[0].range()], exterior.as_str());
        let [x, y] = b.guia(&c, b.trazos - 1).evaluar(0.).0;
        let interior = trazos.last().unwrap().attribute("d").unwrap();
        assert!(interior.starts_with(&format!("M{x:.6} {y:.6}C")));
        assert!(
            trazos
                .iter()
                .all(|n| n.attribute("d").unwrap().ends_with('Z'))
        );
        let v: Curva = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(v.svg(300., 300.), svg);
        assert!(c.ecuacion().contains("Banda:"));
        for b in [
            Banda {
                trazos: 0,
                ..Banda::default()
            },
            Banda {
                reduccion: 1.,
                ..Banda::default()
            },
            Banda {
                desfase: f64::NAN,
                ..Banda::default()
            },
        ] {
            assert!(
                Curva {
                    banda: Some(b),
                    ..c.clone()
                }
                .svg(300., 300.)
                .is_empty()
            );
        }
    }

    #[test]
    fn abrir_el_panel_preserva_el_ajuste() {
        let a = Curva {
            cx: 151.414213562,
            giro: -0.482718281,
            mezcla: 0.682718281,
            grosor: 3.147123456789,
            ..Curva::nueva(310., 310.)
        };
        let mut b: Curva = serde_json::from_str(&serde_json::to_string(&a).unwrap()).unwrap();
        let ctx = egui::Context::default();
        let mut salida = ctx.run_ui(Default::default(), |ui| {
            ui.set_max_width(230.);
            b.controles(ui, 310., 310.);
        });
        // No hay backend gráfico en esta prueba del panel.
        salida.textures_delta.clear();
        assert_eq!(a, b);
    }
}
