use super::*;
use std::time::Duration;
fn carpeta() -> Result<PathBuf, String> {
    let p = std::env::var_os("RECREAR_RECUPERACION")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("LOCALAPPDATA")
                .map(|d| PathBuf::from(d).join("Recrear").join("Recuperacion"))
        })
        .ok_or("No se encuentra la carpeta de recuperación.")?;
    std::fs::create_dir_all(&p).map_err(|e| e.to_string())?;
    Ok(p)
}
impl App {
    fn avisar_proyecto(&mut self, m: String, ok: bool) {
        self.proyecto.estado = m.clone();
        if let Some(t) = &mut self.edicion {
            t.aviso(m.clone());
            if !self.es_especial() {
                return;
            }
        }
        if let Some(c) = self.capas.as_mut() {
            c.aviso_proyecto(m, ok);
        } else if let Some(c) = self.directo.as_mut() {
            c.aviso_proyecto(m, ok);
        } else if self.en_estudio {
            self.vista_estudio.nota = m;
        } else {
            self.aviso = m;
        }
    }
    pub(crate) fn recuperar_ahora(&mut self) -> Result<PathBuf, String> {
        let p = match &self.proyecto.respaldo {
            Some(r) => r.clone(),
            None => carpeta()?.join(format!(
                "Sesion-{}-{}.recrear",
                archivo::fecha(),
                std::process::id()
            )),
        };
        recrear_nucleo::entrada::atrapar(|| self.escribir_proyecto(&p))
            .map_err(|_| "No se pudo actualizar la copia de recuperación.")??;
        self.proyecto.respaldo = Some(p.clone());
        self.proyecto.estado = "Copia de recuperación al día".into();
        self.proyecto.modificado = false;
        self.proyecto.ultima = Some(Instant::now());
        Ok(p)
    }
    pub(in crate::app) fn antes_de_sustituir(&mut self) -> Result<(), String> {
        if self.doc.is_some() && self.proyecto.modificado {
            self.recuperar_ahora()?;
        }
        Ok(())
    }
    fn accion_archivo(&mut self, ctx: &egui::Context, op: Accion) -> Result<(), String> {
        let dialogo = || rfd::FileDialog::new().add_filter("Proyecto Recrear", &["recrear"]);
        match op {
            Accion::Abrir | Accion::Recuperar => {
                let recuperar = matches!(op, Accion::Recuperar);
                let dialogo = if recuperar {
                    dialogo()
                        .set_directory(carpeta()?)
                        .set_title("Recuperar una sesión")
                } else {
                    dialogo().set_title("Abrir proyecto")
                };
                if let Some(p) = dialogo.pick_file() {
                    self.abrir_proyecto_en(ctx, &p)?;
                    if recuperar {
                        self.proyecto.ruta = None;
                        self.proyecto.estado = "Sesión recuperada · Guarda tu proyecto".into();
                    }
                }
            }
            Accion::Guardar | Accion::Copia => {
                let d = self.doc.as_ref().ok_or("Abre primero un documento.")?;
                let p = if matches!(op, Accion::Guardar)
                    && !self.proyecto.migracion
                    && let Some(p) = &self.proyecto.ruta
                {
                    p.clone()
                } else {
                    let nombre = Path::new(&d.nombre)
                        .file_stem()
                        .unwrap_or_default()
                        .to_string_lossy();
                    let sugerido = if self.proyecto.migracion {
                        format!("{nombre} - actualizado.recrear")
                    } else {
                        format!("{nombre}.recrear")
                    };
                    let Some(p) = dialogo()
                        .set_title(if self.proyecto.migracion {
                            "Guardar una copia compatible con la nueva versión"
                        } else {
                            "Guardar proyecto editable"
                        })
                        .set_file_name(sugerido)
                        .save_file()
                    else {
                        return Ok(());
                    };
                    p
                };
                let mut p = p;
                if p.extension().is_none() {
                    p.set_extension("recrear");
                }
                if self.proyecto.migracion
                    && self.proyecto.ruta.as_ref().is_some_and(|r| {
                        r.to_string_lossy()
                            .eq_ignore_ascii_case(&p.to_string_lossy())
                    })
                {
                    return Err(
                        "Conserva el archivo anterior. Elige otro nombre para la primera copia."
                            .into(),
                    );
                }
                self.guardar_proyecto_en(&p)?;
                self.avisar_proyecto(
                    format!(
                        "Guardado · {}",
                        p.file_name().unwrap_or_default().to_string_lossy()
                    ),
                    true,
                );
            }
        }
        Ok(())
    }
    pub(in crate::app) fn inicio_proyecto(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let libre = self.ocupado.is_none();
        let doc = self.doc.is_some();
        if doc
            && (self.edicion.is_none() || self.es_especial())
            && ctx.input(|i| {
                i.events.iter().any(|ev| {
                    matches!(
                        ev,
                        egui::Event::PointerButton { .. }
                            | egui::Event::Text(_)
                            | egui::Event::Paste(_)
                            | egui::Event::Cut
                            | egui::Event::Key { pressed: true, .. }
                    )
                })
            })
        {
            self.proyecto.modificado = true;
        }
        if libre {
            let modif = egui::Modifiers::COMMAND | egui::Modifiers::SHIFT;
            if doc && ctx.input_mut(|i| i.consume_key(modif, egui::Key::S)) {
                self.proyecto.peticion = Some(Accion::Copia);
            } else if doc
                && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S))
            {
                self.proyecto.peticion = Some(Accion::Guardar);
            }
            if ctx.input_mut(|i| i.consume_key(modif, egui::Key::O)) {
                self.proyecto.peticion = Some(Accion::Abrir);
            }
        }
        if self.en_estudio
            && matches!(
                self.proyecto.peticion,
                Some(Accion::Guardar | Accion::Copia)
            )
        {
            ctx.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id)
                }
            });
        }
        if !self.es_especial() && !cfg!(feature = "solo-capas") {
            return;
        }
        if self.capas.is_some() || self.directo.is_some() {
            egui::Panel::top("registro-editor").show(ui, |ui| {
                ui.horizontal(|ui| {
                    self.piloto.boton(ui);
                });
            });
            return;
        }
        egui::Panel::top("archivo-proyecto").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add_enabled_ui(libre, |ui| {
                    ui.menu_button("Proyecto", |ui| {
                        ui.set_min_width(219.);
                        for (op, t, on) in [
                            (Accion::Abrir, "Abrir proyecto…     Ctrl+Mayús+O", true),
                            (Accion::Guardar, "Guardar proyecto     Ctrl+S", doc),
                            (
                                Accion::Copia,
                                "Guardar proyecto como…     Ctrl+Mayús+S",
                                doc,
                            ),
                            (Accion::Recuperar, "Recuperar una sesión…", true),
                        ] {
                            if ui.add_enabled(on, egui::Button::new(t)).clicked() {
                                self.proyecto.peticion = Some(op);
                                ui.close();
                            }
                        }
                    });
                    if doc
                        && ui
                            .button("Guardar proyecto")
                            .on_hover_text("Ctrl+S · Mantiene las ediciones y el historial")
                            .clicked()
                    {
                        self.proyecto.peticion = Some(Accion::Guardar);
                    }
                    if self.en_estudio
                        && ui
                            .selectable_label(self.catalogo.abierto, "Catálogo")
                            .on_hover_text("Repetir estilos y preparar variantes desde una tabla")
                            .clicked()
                    {
                        self.catalogo.abierto = !self.catalogo.abierto;
                    }
                    if !doc && ui.button("Abrir proyecto…").clicked() {
                        self.proyecto.peticion = Some(Accion::Abrir);
                    }
                });
                self.piloto.boton(ui);
                if let Some(p) = &self.proyecto.ruta {
                    ui.label(p.file_name().unwrap_or_default().to_string_lossy())
                        .on_hover_text(p.display().to_string());
                }
                let estado = if self.proyecto.modificado {
                    "Recuperación automática activa"
                } else {
                    &self.proyecto.estado
                };
                ui.add(egui::Label::new(egui::RichText::new(estado).weak().small()).truncate())
                    .on_hover_text(estado);
            });
        });
    }
    pub(in crate::app) fn fin_proyecto(&mut self, ctx: &egui::Context) {
        let pedido = self
            .capas
            .as_mut()
            .and_then(|e| e.tomar_peticion_proyecto())
            .or_else(|| {
                self.directo
                    .as_mut()
                    .and_then(|e| e.tomar_peticion_proyecto())
            });
        if let Some(g) = pedido {
            self.proyecto.peticion = Some(if g { Accion::Guardar } else { Accion::Abrir });
        }
        if let Some(op) = self.proyecto.peticion.take() {
            if let Err(e) = self.accion_archivo(ctx, op) {
                self.avisar_proyecto(e, false);
            }
            ctx.request_repaint();
        }
        if self.proyecto.descartar {
            return;
        }
        if let Some(m) = self.proyecto.fallo_cierre.clone() {
            egui::Window::new("Trabajo pendiente de guardar")
                .resizable(false)
                .collapsible(false)
                .show(ctx, |ui| {
                    ui.set_max_width(430.);
                    ui.label(&m);
                    ui.horizontal(|ui| {
                        if ui.button("Volver a la edición").clicked() {
                            self.proyecto.fallo_cierre = None;
                        }
                        if ui.button("Cerrar sin guardar").clicked() {
                            self.proyecto.descartar = true;
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                    });
                });
            if !self.proyecto.descartar && ctx.input(|i| i.viewport().close_requested()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
            return;
        }
        if self.doc.is_none() {
            return;
        }
        if self.ocupado.is_some() {
            if self.proyecto.modificado && ctx.input(|i| i.viewport().close_requested()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.proyecto.fallo_cierre = Some(
                    "Hay una operación en curso. Espera a que termine para conservar los cambios."
                        .into(),
                );
                ctx.request_repaint();
            }
            return;
        }
        let periodo = Duration::from_secs(45);
        let tiempo = self
            .proyecto
            .ultima
            .get_or_insert_with(Instant::now)
            .elapsed();
        if self.proyecto.modificado {
            let cierre = ctx.input(|i| i.viewport().close_requested());
            if cierre || (tiempo >= periodo && !ctx.input(|i| i.pointer.any_down())) {
                if let Err(e) = self.recuperar_ahora() {
                    self.proyecto.ultima = Some(Instant::now());
                    if cierre {
                        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                        self.proyecto.fallo_cierre =
                            Some(format!("No se pudo guardar la recuperación. {e}"));
                        ctx.request_repaint();
                    }
                    self.avisar_proyecto(format!("Error de recuperación. {e}"), false);
                }
            } else {
                ctx.request_repaint_after(
                    periodo
                        .saturating_sub(tiempo)
                        .max(Duration::from_millis(500)),
                );
            }
        }
    }
}
