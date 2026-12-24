//! Coordenadas absolutas y pasos relativos en píxeles del documento.
use super::{Estudio, Vista, egui};

fn numero(v: f64) -> String {
    format!("{v:.2}").replace('.', ",")
}

fn coordenada(ui: &mut egui::Ui, eje: &str, origen: f64, paso: f64) -> Option<f64> {
    // No redondear la posición guardada al limitar la precisión de la pantalla.
    let mut valor = (origen * 100.).round() / 100.;
    ui.label(eje);
    let respuesta = ui
        .add(
            egui::DragValue::new(&mut valor)
                .speed(paso)
                .fixed_decimals(2)
                .update_while_editing(false)
                .custom_formatter(|v, _| numero(v))
                .custom_parser(|s| {
                    s.trim()
                        .trim_end_matches("px")
                        .trim()
                        .replace([',', '٫'], ".")
                        .replace('−', "-")
                        .parse::<f64>()
                        .ok()
                        .filter(|n| n.is_finite() && n.abs() <= 1e9)
                }),
        )
        .accessible_name(format!("Posición {eje} en píxeles"))
        .on_hover_text("Coordenada de la selección en el documento. Arrastra o escribe con coma o punto y pulsa Intro.");
    respuesta.changed().then(|| (valor * 100.).round() / 100.)
}

impl Vista {
    /// Cada pulsación usa las mismas unidades en el inspector y el teclado.
    /// El factor 1 conserva la medida del documento con cualquier zoom.
    pub(super) fn desplazar_paso(&mut self, est: &mut Estudio, dx: f64, dy: f64, mayus: bool) {
        if est.sel.is_empty() || est.tx.is_some() {
            return;
        }
        let inicio = std::time::Instant::now();
        est.flecha(dx * self.paso_px, dy * self.paso_px, mayus, 1.);
        est.repintar();
        self.tiempos
            .push(("flecha".into(), inicio.elapsed().as_secs_f64() * 1000.));
    }

    pub(super) fn posicion_precisa(
        &mut self,
        ui: &mut egui::Ui,
        est: &mut Estudio,
        caja: [f64; 4],
    ) {
        ui.horizontal(|ui| {
            ui.strong("Posición");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.weak(format!("{} × {} px", numero(caja[2]), numero(caja[3])))
                    .on_hover_text("Ancho y alto de la selección");
            });
        });
        ui.horizontal(|ui| {
            ui.spacing_mut().interact_size.x = (ui.available_width() - 44.) / 2.;
            let x = coordenada(ui, "X", caja[0], self.paso_px);
            let y = coordenada(ui, "Y", caja[1], self.paso_px);
            if x.is_some() || y.is_some() {
                est.poner_xy(x, y);
            }
        });
        ui.horizontal(|ui| {
            ui.label("Paso");
            for (paso, nombre) in [(1., "1"), (0.1, "0,1"), (0.01, "0,01")] {
                ui.selectable_value(&mut self.paso_px, paso, nombre)
                    .accessible_name(format!("Paso de {nombre} píxeles"))
                    .on_hover_text("Distancia por pulsación en el documento. Mayús multiplica el paso por diez.");
            }
            ui.weak("px");
        });
        ui.horizontal(|ui| {
            let ancho = (ui.available_width() - 3. * ui.spacing().item_spacing.x) / 4.;
            for (flecha, nombre, x, y) in [
                ("←", "izquierda", -1., 0.),
                ("→", "derecha", 1., 0.),
                ("↑", "arriba", 0., -1.),
                ("↓", "abajo", 0., 1.),
            ] {
                if ui
                    .add_sized([ancho, 25.], egui::Button::new(flecha))
                    .accessible_name(format!("Mover selección hacia {nombre}"))
                    .on_hover_text(format!("Mover hacia {nombre} con la flecha {flecha}. Mayús multiplica el paso por diez."))
                    .clicked()
                {
                    self.desplazar_paso(est, x, y, ui.input(|i| i.modifiers.shift));
                }
            }
        });
        ui.separator();
    }
}
