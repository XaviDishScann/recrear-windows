//! Comparación no destructiva dentro del Estudio.
use super::{Vista, superficie::Superficie};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke, pos2, vec2};

#[derive(serde::Serialize,serde::Deserialize)]
#[serde(default)]
pub(super) struct Divisor {
    pub activo: bool,
    #[serde(skip)]
    pub original: Option<Superficie>,
    parte: f32,
    // Posición al pulsar y distancia del puntero al centro del asa.
    #[serde(skip)]
    agarre: Option<(f32, f32)>,
}

impl Default for Divisor {
    fn default() -> Self {
        Self {
            activo: false,
            original: None,
            parte: 0.5,
            agarre: None,
        }
    }
}

impl Vista {
    pub fn corte_comparacion(&self) -> Option<f32> {
        self.divisor.activo.then_some(self.divisor.parte)
    }

    pub fn comparar(&mut self, activo: bool) {
        self.divisor.activo = activo;
        self.divisor.agarre = None;
        if !activo {
            self.divisor.original = None;
        }
    }
}

impl Divisor {
    pub fn nueva_escena(&mut self) {
        self.original = None;
        self.agarre = None;
    }
    pub fn arrastrando(&self) -> bool {
        self.agarre.is_some()
    }
    fn centro(&self, visible: Rect) -> Pos2 {
        pos2(
            visible.left() + visible.width() * self.parte,
            visible.center().y,
        )
    }
    pub fn sobre(&self, visible: Rect, p: Pos2) -> bool {
        if !self.activo || !visible.is_positive() {
            return false;
        }
        let centro = self.centro(visible);
        p.distance(centro) <= 18.
            || ((p.x - centro.x).abs() <= 5. && visible.y_range().contains(p.y))
    }

    /// Capturar la pulsación antes del umbral de arrastre evita que se inicie
    /// el movimiento de un objeto que quede justo debajo de la línea.
    pub fn gesto(
        &mut self,
        ui: &egui::Ui,
        resp: &egui::Response,
        visible: Rect,
        espacio: bool,
    ) -> bool {
        if !self.activo {
            return false;
        }
        let boton = egui::PointerButton::Primary;
        let (pulso, abajo, origen, puntero) = ui.input(|i| {
            (
                i.pointer.button_pressed(boton),
                i.pointer.button_down(boton),
                i.pointer.press_origin(),
                i.pointer.interact_pos(),
            )
        });
        if self.agarre.is_none() {
            if espacio
                || !(resp.hovered() || resp.is_pointer_button_down_on() || resp.clicked_by(boton))
            {
                return false;
            }
            let Some(p) = origen.or(puntero) else {
                return false;
            };
            if !(pulso || resp.clicked_by(boton) || resp.drag_started_by(boton))
                || !self.sobre(visible, p)
            {
                return false;
            }
            self.agarre = Some((self.parte, p.x - self.centro(visible).x));
        }
        if let Some((previo, desfase)) = self.agarre {
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                self.parte = previo;
                self.agarre = None;
            } else if resp.double_clicked_by(boton) {
                self.parte = 0.5;
            } else if visible.is_positive()
                && let Some(p) = puntero
            {
                self.parte = ((p.x - desfase - visible.left()) / visible.width()).clamp(0., 1.);
            }
            if !abajo {
                self.agarre = None;
            }
        }
        true
    }

    pub fn pintar(&self, p: &egui::Painter, visible: Rect) {
        if !self.activo || !visible.is_positive() {
            return;
        }
        let c = self.centro(visible);
        let linea = [pos2(c.x, visible.top()), pos2(c.x, visible.bottom())];
        let oscuro = Color32::from_black_alpha(160);
        p.line_segment(linea, Stroke::new(3., Color32::from_black_alpha(90)));
        p.line_segment(linea, Stroke::new(1.5, Color32::WHITE));
        let fondo = if self.arrastrando() {
            Color32::from_rgb(211, 231, 255)
        } else {
            Color32::WHITE
        };
        p.circle_filled(c, 15., fondo);
        p.circle_stroke(c, 15., Stroke::new(1., oscuro));
        for signo in [-1., 1.] {
            p.add(egui::Shape::convex_polygon(
                vec![
                    c + vec2(10. * signo, 0.),
                    c + vec2(4. * signo, -5.),
                    c + vec2(4. * signo, 5.),
                ],
                Color32::from_rgb(36, 40, 48),
                Stroke::NONE,
            ));
        }
        let arriba = visible.top() - p.clip_rect().top() > 35.;
        if !arriba && visible.height() < 80. {
            return;
        }
        for (texto, izq) in [("Original", true), ("Edición", false)] {
            let g = p.layout_no_wrap(
                texto.into(),
                egui::FontId::proportional(12.5),
                Color32::WHITE,
            );
            let tam = g.size() + vec2(16., 8.);
            let hueco = if izq {
                c.x - visible.left()
            } else {
                visible.right() - c.x
            };
            if hueco < tam.x + 20. {
                continue;
            }
            let x = if izq {
                visible.left() + 9.
            } else {
                visible.right() - tam.x - 9.
            };
            let y = if arriba {
                visible.top() - tam.y - 6.
            } else {
                visible.top() + 9.
            };
            let r = Rect::from_min_size(pos2(x, y), tam);
            p.rect_filled(r, 10, oscuro);
            p.galley(r.min + vec2(8., 4.), g, Color32::WHITE);
        }
    }
}

impl Vista {
    /// El trazo del divisor y ambos recortes usan exactamente el mismo origen,
    /// incluso después de hacer zoom, desplazar o abrir el inspector.
    pub(super) fn pintar_planos(&self, p: &egui::Painter, visible: Rect) -> egui::Painter {
        if self.divisor.activo
            && visible.is_positive()
            && let Some(original) = &self.divisor.original
        {
            let x = self.divisor.centro(visible).x;
            let mut izq = p.clip_rect();
            let mut der = izq;
            izq.max.x = x;
            der.min.x = x;
            original.dibujar(&p.with_clip_rect(izq), self);
            let edicion = p.with_clip_rect(der);
            if let Some(t) = &self.tex {
                t.dibujar(&edicion, self);
            }
            edicion
        } else {
            if let Some(t) = &self.tex {
                t.dibujar(p, self);
            }
            p.clone()
        }
    }
}
