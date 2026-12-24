//! Una transformación compartida por ambos lados y un divisor relativo a la parte visible.
use egui::{self, CursorIcon, PointerButton, Rect, Sense, Vec2};

#[derive(serde::Serialize,serde::Deserialize)]
#[serde(default)]
pub(super) struct Comparacion {
    zoom: f32,
    #[serde(with="vector")]
    pan: Vec2,
    #[serde(skip)]
    desplazando: bool,
    pub corte: f32,
    pub pixeles: bool,
    inspeccion: bool,
    rejilla: bool,
    medir: bool,
    regla: Option<([f64; 2], [f64; 2])>,
    fijo: Option<[usize; 2]>,
    radio: usize,
    #[serde(skip)]
    pie: Option<Rect>,
}

impl Default for Comparacion {
    fn default() -> Self {
        Self {
            zoom: 1.,
            pan: Vec2::ZERO,
            desplazando: false,
            corte: 0.5,
            pixeles: false,
            inspeccion: true,
            rejilla: false,
            medir: false,
            regla: None,
            fijo: None,
            radio: 0,
            pie: None,
        }
    }
}

impl Comparacion {
    fn ampliar(&mut self, destino: f32, ancla: Vec2, tope: f32) {
        let nuevo = destino.clamp(1., tope);
        if nuevo != self.zoom {
            self.pan = ancla - (ancla - self.pan) * (nuevo / self.zoom);
            self.zoom = nuevo;
        }
    }

    pub fn midiendo(&self) -> bool {
        self.pie.is_some() && self.medir
    }
    fn ajustar(&mut self) {
        self.zoom = 1.;
        self.pan = Vec2::ZERO;
    }

    pub fn navegar(
        &mut self,
        ui: &mut egui::Ui,
        mut zona: Rect,
        tam: Vec2,
        comparar: bool,
        diferencias: &mut bool,
    ) -> Option<(Rect, Rect)> {
        let ppp = ui.ctx().pixels_per_point();
        let barra = zona.width() >= 290. && zona.height() > 156.;
        let franja = Rect::from_min_size(zona.min, egui::vec2(zona.width(), 34.));
        if barra {
            zona.min.y = franja.max.y + 4.;
        }
        self.pie = None;
        let activo =
            barra && comparar && self.inspeccion && zona.width() >= 400. && zona.height() >= 155.;
        if activo {
            let alto = if zona.width() < 710. { 61. } else { 34. };
            self.pie = Some(Rect::from_min_max(
                egui::pos2(zona.left(), zona.bottom() - alto),
                zona.max,
            ));
            zona.max.y -= alto + 3.;
        }
        if !zona.is_positive() {
            return None;
        }
        let encaje = (zona.width() / tam.x)
            .min(zona.height() / tam.y)
            .min(1. / ppp)
            .max(0.00001);
        let fisica = encaje * ppp;
        let tope = (64. / fisica).max(1.);
        self.ampliar(self.zoom, Vec2::ZERO, tope);
        let resp = ui.interact(zona, ui.scope_id().with("vista"), Sense::click_and_drag());
        resp.widget_info(|| {
            egui::WidgetInfo::labeled(
                if comparar {
                    egui::accesskit::Role::Slider
                } else {
                    egui::accesskit::Role::Image
                },
                true,
                if comparar { "Comparar" } else { "Imagen" },
            )
        });
        let espacio = ui.input(|i| i.key_down(egui::Key::Space));
        let primaria = PointerButton::Primary;
        let mover = espacio
            || !comparar
            || resp.dragged_by(PointerButton::Middle)
            || resp.dragged_by(PointerButton::Secondary);
        if resp.drag_started() {
            self.desplazando = mover;
        }
        if resp.hovered() || resp.dragged() {
            let (dz, ds, pos) =
                ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta, i.pointer.hover_pos()));
            if let Some(p) = pos.filter(|p| zona.contains(*p)) {
                // Ctrl+rueda y el pellizco llegan en zoom_delta. La rueda ordinaria
                // sigue funcionando durante el arrastre del divisor.
                let factor = if dz != 1. { dz } else { (ds.y * 0.005).exp() };
                self.ampliar(self.zoom * factor, p - zona.center(), tope);
                self.pan.x += ds.x;
            }
            let cursor = if self.desplazando && resp.dragged() {
                CursorIcon::Grabbing
            } else if mover {
                CursorIcon::Grab
            } else if activo && (self.medir || ui.input(|i| i.modifiers.shift)) {
                CursorIcon::Crosshair
            } else {
                CursorIcon::ResizeHorizontal
            };
            ui.ctx().set_cursor_icon(cursor);
        }
        if self.desplazando && resp.dragged() {
            self.pan += resp.drag_delta();
        }
        if resp.double_clicked_by(primaria) {
            self.ajustar();
        }
        if barra {
            let layout = egui::Layout::left_to_right(egui::Align::Center);
            ui.scope_builder(egui::UiBuilder::new().max_rect(franja).layout(layout), |ui| {
                ui.spacing_mut().item_spacing.x = 6.;
                if ui.button("Ajustar").on_hover_text("Ver la imagen completa · doble clic").clicked() { self.ajustar(); }
                if ui.button("1×").on_hover_text("Un píxel de la imagen por píxel de pantalla").clicked() {
                    self.ampliar(1./fisica, Vec2::ZERO, tope);
                }
                if ui.add_enabled(self.zoom > 1., egui::Button::new("−")).accessible_name("Alejar").clicked() {
                    self.ampliar(self.zoom/1.25, Vec2::ZERO, tope);
                }
                if ui.add_enabled(self.zoom < tope, egui::Button::new("+")).accessible_name("Acercar").clicked() {
                    self.ampliar(self.zoom*1.25, Vec2::ZERO, tope);
                }
                let mut porcentaje = (100.*fisica*self.zoom) as f64;
                if ui.add(egui::DragValue::new(&mut porcentaje).range((100.*fisica) as f64..=6400.)
                    .clamp_existing_to_range(false).suffix(" %").speed(1.).max_decimals(1).update_while_editing(false))
                    .accessible_name("Zoom del comparador").on_hover_text("Escribe el porcentaje o usa la rueda sobre la imagen.").changed() {
                    self.ampliar(porcentaje as f32 / (100.*fisica), Vec2::ZERO, tope);
                }
                if comparar && zona.width() >= 400. {
                    ui.separator();
                    if ui.selectable_label(self.inspeccion,"Inspección").on_hover_text("Comparar los valores de color, fijar una muestra o medir una distancia.").clicked() {
                        self.inspeccion = !self.inspeccion;
                    }
                }
                if ui.available_width() >= 95. {
                    ui.checkbox(&mut self.pixeles, "Píxeles").on_hover_text("Al ampliar, muestra los píxeles de ambos lados sin suavizar.");
                }
                if activo {
                    if ui.available_width() >= 104. {
                        ui.checkbox(&mut self.rejilla,"Cuadrícula").on_hover_text("Ver la cuadrícula de píxeles a partir del 800 %.");
                    }
                    if ui.available_width() >= 121. {
                        ui.checkbox(diferencias, "Diferencias").on_hover_text(crate::trabajo::AYUDA_DIFERENCIAS);
                    }
                    if ui.available_width() >= 70. && ui.selectable_label(self.medir,"Regla")
                        .on_hover_text("Arrastra entre dos puntos. El ángulo crece en sentido horario desde la horizontal. Desactiva la regla para recuperar el divisor.").clicked() {
                        self.medir = !self.medir;
                    }
                    if self.medir && ui.available_width() > 64. && ui.small_button("Borrar").clicked() { self.regla = None; }
                }
                if ui.available_width() >= 290. {
                    ui.weak("Rueda para ampliar · arrastre derecho para mover");
                }
            });
        }
        // Se conserva el margen de encaje en el eje corto para que una imagen
        // estrecha también se pueda ampliar justo bajo el puntero.
        let max_pan = tam * (encaje * (self.zoom - 1.) * 0.5);
        self.pan = self.pan.max(-max_pan).min(max_pan);
        let r = super::visor::alinear(
            Rect::from_center_size(zona.center() + self.pan, tam * (encaje * self.zoom)),
            ppp,
        );
        let visible = r.intersect(zona);
        if comparar
            && visible.is_positive()
            && !resp.double_clicked_by(primaria)
            && ((resp.dragged_by(primaria) && !self.desplazando)
                || (resp.clicked_by(primaria) && !espacio))
            && let Some(p) = resp.interact_pointer_pos()
        {
            if activo && ui.input(|i| i.modifiers.shift) && !self.medir {
                if resp.clicked_by(primaria) && visible.contains(p) {
                    let q = posicion(p, r, tam);
                    let punto = [
                        (q[0] as usize).min(tam.x as usize - 1),
                        (q[1] as usize).min(tam.y as usize - 1),
                    ];
                    self.fijo = (self.fijo != Some(punto)).then_some(punto);
                }
            } else if activo && self.medir {
                let fin = posicion(visible.clamp(p), r, tam);
                if resp.drag_started_by(primaria)
                    || self.regla.is_none()
                    || resp.clicked_by(primaria)
                {
                    let inicio = ui.input(|i| i.pointer.press_origin()).unwrap_or(p);
                    self.regla = Some((posicion(visible.clamp(inicio), r, tam), fin));
                }
                if let Some((_, b)) = &mut self.regla {
                    *b = fin;
                }
            } else {
                self.corte = ((p.x - visible.left()) / visible.width()).clamp(0., 1.);
            }
        }
        if resp.drag_stopped() || !resp.is_pointer_button_down_on() {
            self.desplazando = false;
        }
        Some((zona, r))
    }
}

fn posicion(p: egui::Pos2, r: Rect, tam: Vec2) -> [f64; 2] {
    let q = (p - r.min) / r.size() * tam;
    [q.x as f64, q.y as f64]
}

fn muestra(px: &[u8], [w, h]: [usize; 2], [x, y]: [usize; 2], radio: usize) -> Option<[u8; 4]> {
    if x >= w || y >= h || px.len() < w.checked_mul(h)?.checked_mul(4)? {
        return None;
    }
    let mut v = [0_u32; 4];
    let mut n = 0;
    for j in y.saturating_sub(radio)..=(y + radio).min(h - 1) {
        for i in x.saturating_sub(radio)..=(x + radio).min(w - 1) {
            for k in 0..4 {
                v[k] += u32::from(px[(j * w + i) * 4 + k]);
            }
            n += 1;
        }
    }
    Some(v.map(|u| ((u + n / 2) / n) as u8))
}
fn color(ui: &mut egui::Ui, nombre: &str, [r, g, b, a]: [u8; 4]) {
    let hex = if a == 255 {
        format!("#{r:02X}{g:02X}{b:02X}")
    } else {
        format!("#{r:02X}{g:02X}{b:02X}{a:02X}")
    };
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(15.), Sense::hover());
    ui.painter()
        .rect_filled(rect, 3, egui::Color32::from_rgba_unmultiplied(r, g, b, a));
    ui.painter().rect_stroke(
        rect,
        3,
        ui.visuals().widgets.noninteractive.bg_stroke,
        egui::StrokeKind::Inside,
    );
    if ui
        .add(
            egui::Label::new(
                egui::RichText::new(format!("{nombre} {hex}"))
                    .monospace()
                    .size(12.),
            )
            .sense(Sense::click()),
        )
        .on_hover_text(format!(
            "R {r}   G {g}   B {b}   A {a}\nClic para copiar {hex}"
        ))
        .clicked()
    {
        ui.ctx().copy_text(hex);
    }
}

impl Comparacion {
    pub fn inspeccionar(
        &mut self,
        ui: &mut egui::Ui,
        p: &egui::Painter,
        r: Rect,
        visible: Rect,
        dims: [usize; 2],
        original: &[u8],
        recreacion: Option<&[u8]>,
    ) {
        let Some(pie) = self.pie else { return };
        let tam = egui::vec2(dims[0] as f32, dims[1] as f32);
        let cursor = ui
            .input(|i| i.pointer.hover_pos())
            .filter(|q| visible.contains(*q));
        let libre = cursor.map(|q| {
            let v = posicion(q, r, tam);
            [
                (v[0] as usize).min(dims[0] - 1),
                (v[1] as usize).min(dims[1] - 1),
            ]
        });
        if self.rejilla {
            super::medidas::cuadricula(p, r, visible, dims);
        }
        if let Some((a, b)) = self.regla {
            super::medidas::regla(p, r, visible, dims, a, b);
        }
        if let Some([x, y]) = self.fijo {
            let pos = r.min + egui::vec2(x as f32 + 0.5, y as f32 + 0.5) / tam * r.size();
            if visible.contains(pos) {
                p.circle_stroke(pos, 7., egui::Stroke::new(3., egui::Color32::BLACK));
                p.circle_stroke(pos, 7., egui::Stroke::new(1.5, egui::Color32::YELLOW));
            }
        }
        let compacto = pie.width() < 710.;
        ui.painter()
            .rect_filled(pie, 6, ui.visuals().faint_bg_color);
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(pie.shrink2(egui::vec2(6., 2.)))
                .layout(egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true)),
            |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6., 3.);
                ui.spacing_mut().button_padding = egui::vec2(5., 3.);
                egui::ComboBox::from_id_salt("tam_muestra")
                    .width(57.)
                    .selected_text(format!("{}×{}", self.radio * 2 + 1, self.radio * 2 + 1))
                    .show_ui(ui, |ui| {
                        for i in 0..=2 {
                            ui.selectable_value(
                                &mut self.radio,
                                i,
                                format!("{}×{}", i * 2 + 1, i * 2 + 1),
                            );
                        }
                    })
                    .response
                    .on_hover_text("Un píxel o la media del área disponible en cada imagen.");
                if compacto {
                    ui.menu_button("Opciones", |ui| {
                        ui.checkbox(&mut self.medir, "Regla");
                        ui.checkbox(&mut self.rejilla, "Cuadrícula a partir del 800 %");
                        ui.checkbox(&mut self.pixeles, "Píxeles sin suavizar");
                        if ui.button("Quitar medida").clicked() {
                            self.regla = None;
                            ui.close();
                        }
                    });
                }
                if self.fijo.is_some() && ui.small_button("Soltar").clicked() {
                    self.fijo = None;
                }
                let Some(xy) = self.fijo.or(libre) else {
                    if let Some((a, b)) = self.regla {
                        ui.monospace(super::medidas::lectura(a, b));
                    } else if self.medir {
                        ui.weak("Arrastra para medir distancia y ángulo.");
                    } else {
                        ui.weak("Mueve el cursor sobre la imagen · Mayús + clic fija la muestra");
                    }
                    return;
                };
                ui.monospace(format!("X {}  Y {}", xy[0], xy[1]));
                let (Some(a), Some(b)) = (
                    muestra(original, dims, xy, self.radio),
                    recreacion.and_then(|v| muestra(v, dims, xy, self.radio)),
                ) else {
                    return;
                };
                color(ui, if compacto { "A" } else { "Original" }, a);
                color(ui, if compacto { "B" } else { "Recreación" }, b);
                let [ro, ve, az, al] = [0, 1, 2, 3].map(|i| i16::from(b[i]) - i16::from(a[i]));
                let dif = if al == 0 {
                    format!("Δ RGB  {ro:+}  {ve:+}  {az:+}")
                } else {
                    format!("Δ RGBA  {ro:+}  {ve:+}  {az:+}  {al:+}")
                };
                ui.label(egui::RichText::new(dif).monospace().size(12.))
                    .on_hover_text("Recreación menos original, canales de 8 bits.");
                if ui.available_width() > 180. && self.fijo.is_none() {
                    ui.weak("Mayús + clic para fijar");
                }
            },
        );
    }
}

mod vector {
    use super::Vec2;
    use serde::{Serialize,Deserialize};
    pub fn serialize<S:serde::Serializer>(p:&Vec2,s:S)->Result<S::Ok,S::Error>{[p.x,p.y].serialize(s)}
    pub fn deserialize<'de,D:serde::Deserializer<'de>>(d:D)->Result<Vec2,D::Error>{
        Ok(Vec2::from(<[f32;2]>::deserialize(d)?))
    }
}

impl Comparacion {
    pub(super) fn comprobar_proyecto(&self,w:usize,h:usize)->Result<(),String>{
        if !(0.001..=10000.).contains(&self.zoom) || !(0.0..=1.).contains(&self.corte) || self.radio>1024
            || !self.pan.is_finite() || self.fijo.is_some_and(|[x,y]|x>=w||y>=h){
            return Err("La vista de comparación del proyecto es inválida.".into());
        }
        Ok(())
    }
}
