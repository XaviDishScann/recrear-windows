//! Registro local del piloto. Persiste aparte de los archivos del cliente.
mod datos;
use super::{RevisionArchivo, egui};
use datos::{Datos, MAX_MS, TOTAL};
use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) struct Piloto {
    visible: bool,
    listo: bool,
    datos: Datos,
    guardado: Option<Datos>,
    reloj: Option<(bool, Instant)>,
    ultimo: Option<Instant>,
    error: String,
    nota: String,
    confirmar_recarga: bool,
    fallo_cierre: bool,
    salir: bool,
}
fn segundos(ms: u64) -> String {
    format!("{:.2} s", ms as f64 / 1000.)
}
impl Piloto {
    fn cargar(&mut self) {
        match datos::directorio().and_then(|d| datos::leer(&d)) {
            Ok(guardado) => {
                self.datos = guardado.clone().unwrap_or_default();
                self.guardado = guardado;
                self.listo = true;
                self.error.clear();
                self.nota.clear();
                self.confirmar_recarga = false;
                self.reloj = None;
            }
            Err(m) => {
                self.error = m;
            }
        }
    }
    fn guardar(&mut self) -> bool {
        if !self.listo {
            return false;
        }
        self.ultimo = Some(Instant::now());
        if self.guardado.as_ref() == Some(&self.datos) && self.error.is_empty() {
            return true;
        }
        match datos::directorio()
            .and_then(|d| datos::guardar(&d, self.guardado.as_ref(), &self.datos))
        {
            Ok(()) => {
                self.guardado = Some(self.datos.clone());
                self.nota = "Registro local guardado".into();
                self.error.clear();
                self.fallo_cierre = false;
                true
            }
            Err(m) => {
                self.error = m;
                false
            }
        }
    }
    fn actualizar(&mut self) {
        if let Some((recrear, instante)) = self.reloj {
            let transcurrido = instante.elapsed().as_millis() as u64;
            let caso = &mut self.datos.casos[self.datos.seleccion];
            let ms = if recrear {
                &mut caso.recrear_ms
            } else {
                &mut caso.habitual_ms
            };
            *ms = ms.saturating_add(transcurrido).min(MAX_MS);
            self.reloj = Some((recrear, instante + Duration::from_millis(transcurrido)));
        }
    }
    fn pausar(&mut self) {
        self.actualizar();
        self.reloj = None;
    }
    pub(super) fn boton(&mut self, ui: &mut egui::Ui) {
        if ui
            .selectable_label(self.visible, "Piloto")
            .on_hover_text("Tiempos y revisión por trabajo · registro local")
            .clicked()
        {
            self.visible = !self.visible;
            if self.visible && !self.listo {
                self.cargar();
            } else if !self.visible && self.listo {
                self.guardar();
            }
        }
        if let Some((r, _)) = self.reloj {
            let c = &self.datos.casos[self.datos.seleccion];
            let (etiqueta, t) = if r {
                ("Recrear", c.recrear_ms)
            } else {
                ("Habitual", c.habitual_ms)
            };
            if ui
                .small_button(format!("Pausar · {etiqueta} {}", segundos(t)))
                .clicked()
            {
                self.pausar();
                self.guardar();
            }
        }
    }
    fn exportar(&mut self) {
        if let Some(ruta) = rfd::FileDialog::new()
            .set_file_name("Piloto-Recrear.csv")
            .add_filter("Tabla CSV", &["csv"])
            .save_file()
        {
            self.nota = match crate::nativa::guardar_copia(&ruta, &self.datos.csv()) {
                Ok(()) => "CSV guardado con los 30 trabajos".into(),
                Err(e) => format!("La copia no se guardó. Elige un nombre nuevo. {e}"),
            };
        }
    }
    fn seleccionar(&mut self, i: usize) {
        if i == self.datos.seleccion || i >= TOTAL {
            return;
        }
        self.pausar();
        self.datos.seleccion = i;
        self.guardar();
    }
    fn encabezado(&mut self, ui: &mut egui::Ui) {
        let i = self.datos.seleccion;
        let (mut taller, mut trabajo) = (i / 6, i % 6);
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("taller")
                .width(112.)
                .selected_text(format!("Taller {}", taller + 1))
                .show_ui(ui, |ui| {
                    for t in 0..5 {
                        ui.selectable_value(&mut taller, t, format!("Taller {}", t + 1));
                    }
                });
            egui::ComboBox::from_id_salt("trabajo")
                .width(120.)
                .selected_text(format!("Trabajo {}", trabajo + 1))
                .show_ui(ui, |ui| {
                    for n in 0..6 {
                        ui.selectable_value(&mut trabajo, n, format!("Trabajo {}", n + 1));
                    }
                });
            if ui
                .add_enabled(i > 0, egui::Button::new("Anterior"))
                .clicked()
            {
                self.seleccionar(i - 1);
            }
            if ui
                .add_enabled(i < TOTAL - 1, egui::Button::new("Siguiente"))
                .clicked()
            {
                self.seleccionar(i + 1);
            }
            if (taller, trabajo) != (i / 6, i % 6) {
                self.seleccionar(6 * taller + trabajo);
            }
        });
        let i = self.datos.seleccion;
        ui.label(format!(
            "Primero {} · Cronometra hasta la aprobación.",
            datos::primero(i)
        ));
        ui.horizontal_wrapped(|ui| {
            for (r, t) in [(true, "Iniciar Recrear"), (false, "Iniciar habitual")] {
                if ui
                    .add_enabled(self.reloj.is_none(), egui::Button::new(t))
                    .clicked()
                {
                    self.datos.casos[i].aprobado = false;
                    self.reloj = Some((r, Instant::now()));
                    self.ultimo = Some(Instant::now());
                }
            }
            if ui
                .add_enabled(self.reloj.is_some(), egui::Button::new("Pausar"))
                .clicked()
            {
                self.pausar();
                self.guardar();
            }
        });
        if self.reloj.is_some() {
            ui.weak("Sigue contando al ocultar este panel y al usar otra aplicación.");
        }
    }
    fn trabajo(&mut self, ui: &mut egui::Ui, revision: Option<&RevisionArchivo>) {
        let idx = self.datos.seleccion;
        let c = &mut self.datos.casos[idx];
        let antes = c.clone();
        egui::Grid::new(("tiempos", idx))
            .striped(true)
            .min_col_width(125.)
            .show(ui, |ui| {
                ui.strong("Método");
                ui.strong("Tiempo");
                ui.strong("Correcciones");
                ui.end_row();
                for (r, t, ms, ajustes) in [
                    (true, "Recrear", &mut c.recrear_ms, &mut c.ajustes_recrear),
                    (
                        false,
                        "Habitual",
                        &mut c.habitual_ms,
                        &mut c.ajustes_habitual,
                    ),
                ] {
                    let activo = self.reloj.is_some_and(|(m, _)| m == r);
                    ui.label(t);
                    if activo {
                        ui.strong(segundos(*ms));
                    } else {
                        let mut valor = *ms as f64 / 1000.;
                        if ui
                            .add(
                                egui::DragValue::new(&mut valor)
                                    .range(0.0..=MAX_MS as f64 / 1000.)
                                    .speed(0.1)
                                    .fixed_decimals(3)
                                    .suffix(" s"),
                            )
                            .changed()
                        {
                            *ms = (valor * 1000.).round() as u64;
                        }
                    }
                    ui.add(egui::DragValue::new(ajustes));
                    ui.end_row();
                }
            });
        ui.checkbox(&mut c.retorno,"Necesité volver al método habitual")
            .on_hover_text("Incluye el tiempo de recuperación en el total de Recrear. El trabajo cuenta en la comparación.");
        ui.separator();
        ui.strong("Revisión de la entrega");
        if let Some(r) = revision.filter(|r| r.permitidas + r.protegidas > 0) {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Usar última revisión").clicked() {
                    c.fuera = r.archivo.fuera.n as u64;
                    c.protegidos = r.archivo.protegido.n as u64;
                    c.verificado = true;
                    c.fuente_archivo = true;
                }
                ui.label(&r.nombre).on_hover_text(
                    "Se copian los recuentos del archivo exportado frente a la imagen original.",
                );
            });
        } else {
            ui.weak("Puedes registrar la revisión manualmente o verificar primero un PNG o SVG con zonas definidas.");
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .checkbox(&mut c.verificado, "Zonas comprobadas")
                .changed()
            {
                c.fuente_archivo = false;
            }
            if c.verificado {
                ui.label("Fuera");
                if ui
                    .add(egui::DragValue::new(&mut c.fuera).suffix(" px"))
                    .changed()
                {
                    c.fuente_archivo = false;
                }
                ui.label("Protegidos");
                if ui
                    .add(egui::DragValue::new(&mut c.protegidos).suffix(" px"))
                    .changed()
                {
                    c.fuente_archivo = false;
                }
                ui.weak(if c.fuente_archivo {
                    "Archivo"
                } else {
                    "Manual"
                });
            }
        });
        if *c != antes {
            c.aprobado = false;
        }
        let listo = c.habitual_ms > 0 && c.recrear_ms > 0 && c.verificado && self.reloj.is_none();
        ui.add_enabled(
            listo,
            egui::Checkbox::new(&mut c.aprobado, "Trabajo aprobado y tiempos completos"),
        );
        ui.horizontal_wrapped(|ui| {
            ui.label("¿Este taller pagaría US$19 por puesto al mes?");
            let valor = &mut self.datos.pago[idx / 6];
            for (v, s) in [(None, "Pendiente"), (Some(true), "Sí"), (Some(false), "No")] {
                ui.selectable_value(valor, v, s);
            }
        });
    }
    fn resumen(&self, ui: &mut egui::Ui) {
        let r = self.datos.resumen();
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("{} de 30 trabajos completos", r.pares));
            ui.label(format!(
                "{} aceptarían pagar · {} pendientes · {} retornos",
                r.aceptan,
                self.datos.pago.iter().filter(|s| s.is_none()).count(),
                r.retornos
            ));
        });
        if let Some(ahorro) = r.ahorro {
            ui.label(format!(
                "Medianas · habitual {:.2} s · Recrear {:.2} s · ahorro {:.2} %",
                r.habitual, r.recrear, ahorro
            ));
        }
        if r.incidencias != 0 {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                format!(
                    "{} entregas con cambios fuera de zona o protegidos",
                    r.incidencias
                ),
            );
        }
        match r.cumple {
            Some(true) => {
                ui.colored_label(super::BIEN, "Se cumplen los tres criterios del piloto.");
            }
            Some(false) => {
                ui.label("El piloto no cumple todos los criterios.");
            }
            None => {
                ui.weak("Pendiente de completar los 30 trabajos y las cinco respuestas.");
            }
        }
        ui.weak("Objetivos · 30 % menos de tiempo mediano, zonas respetadas y tres talleres dispuestos a pagar.");
    }
    pub(super) fn ventana(&mut self, ctx: &egui::Context, r: Option<&RevisionArchivo>) {
        if self.salir {
            return;
        }
        if self.reloj.is_some() {
            self.actualizar();
            ctx.request_repaint_after(Duration::from_millis(150));
            if self
                .ultimo
                .is_none_or(|t| t.elapsed() >= Duration::from_secs(5))
            {
                self.guardar();
            }
        }
        if self.visible {
            let mut sigue = true;
            egui::Window::new("Piloto · Comparación de trabajos")
                .open(&mut sigue)
                .default_width(552.)
                .resizable(true)
                .vscroll(true)
                .show(ctx, |ui| {
                    if self.listo {
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Guardar registro").clicked() {
                                self.guardar();
                            }
                            if ui.button("Exportar CSV…").clicked() {
                                self.exportar();
                            }
                            ui.weak("4 semanas · registro local");
                        });
                        ui.separator();
                        self.encabezado(ui);
                        ui.push_id(self.datos.seleccion, |ui| self.trabajo(ui, r));
                        self.resumen(ui);
                        if self.guardado.as_ref() != Some(&self.datos)
                            && self.reloj.is_none()
                            && self.datos != Datos::default()
                        {
                            ui.weak("Cambios pendientes de guardar en el equipo");
                        } else if !self.nota.is_empty() {
                            ui.weak(&self.nota);
                        }
                    }
                    if !self.error.is_empty() {
                        ui.colored_label(ui.visuals().error_fg_color, &self.error);
                        if ui.button("Volver a cargar").clicked() {
                            if self.listo {
                                self.confirmar_recarga = true;
                            } else {
                                self.cargar();
                            }
                        }
                        if self.confirmar_recarga
                            && ui
                                .button("Descartar cambios locales y leer del disco")
                                .clicked()
                        {
                            self.cargar();
                        }
                    }
                    if self.fallo_cierre && ui.button("Cerrar sin guardar el piloto").clicked() {
                        self.salir = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
            if !sigue {
                self.visible = false;
                if self.listo {
                    self.guardar();
                }
            }
        }
        if !self.salir && self.listo && ctx.input(|i| i.viewport().close_requested()) {
            self.pausar();
            if !self.guardar() {
                self.fallo_cierre = true;
                self.visible = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                ctx.request_repaint();
            }
        }
    }
}
