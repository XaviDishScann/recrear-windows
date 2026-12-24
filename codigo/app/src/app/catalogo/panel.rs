use super::*;

impl Catalogo {
    fn estilos(&mut self, ui: &mut egui::Ui, e: &mut Estudio) {
        ui.label("Elige un texto en Estudio y usa su tipografía como modelo.");
        let modelo = e
            .sel
            .iter()
            .find_map(|r| if let Ref::C(i) = r { Some(*i) } else { None });
        if ui
            .add_enabled(
                modelo.is_some(),
                egui::Button::new("Buscar estilos repetidos"),
            )
            .clicked()
        {
            let n = self.sugerir_estilo(e, modelo.unwrap());
            self.nota = format!("{n} destinos sugeridos. Puedes marcar otros textos.");
        }
        if let Some(c) = e.sc.cajas.iter().find(|c| !c.del && c.id == self.origen) {
            ui.strong(format!("{} · {} · {} px", c.font, c.peso(), c.size));
            ui.label(c.plain());
            for b in
                e.sc.cajas
                    .iter()
                    .filter(|b| !b.del && !b.edit.locked && b.id != self.origen)
            {
                let mut marcado = self.estilo.contains(&b.id);
                if ui.checkbox(&mut marcado, b.plain()).changed() {
                    if marcado {
                        self.estilo.insert(b.id.clone());
                    } else {
                        self.estilo.remove(&b.id);
                    }
                }
            }
            if ui
                .add_enabled(
                    !self.estilo.is_empty(),
                    egui::Button::new(format!("Aplicar tipografía a {} textos", self.estilo.len())),
                )
                .clicked()
            {
                self.nota = match self.aplicar_estilo(e) {
                    Ok(n) => format!("Tipografía aplicada a {n} textos. Ctrl+Z deshace el grupo."),
                    Err(m) => m,
                };
            }
        }
    }
    fn tabla_ui(&mut self, ui: &mut egui::Ui, e: &Estudio, png: &mut bool, svg: &mut bool) {
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Cargar tabla…")
                .on_hover_text("CSV, XLSX o JSON con encabezados")
                .clicked()
                && let Some(p) = rfd::FileDialog::new()
                    .add_filter("Datos del catálogo", &["csv", "xlsx", "json", "tsv"])
                    .pick_file()
                && let Err(m) = self.cargar(e, &p)
            {
                self.nota = m;
            }
            if self.tabla.is_some() && ui.small_button("Quitar tabla").clicked() {
                self.aprobados.clear();
                self.tabla = None;
                self.columnas.clear();
                self.fila = 0;
                self.invalidar();
            }
        });
        let Some(t) = &mut self.tabla else {
            ui.weak("Vincula textos a columnas o escribe {{columna}} dentro del texto.");
            return;
        };
        let mut cambio = false;
        ui.label(format!("{} · {} filas", t.archivo, t.filas.len()));
        ui.weak("Cada columna elegida sustituye el texto completo de la caja.");
        egui::Grid::new("enlaces-estudio")
            .num_columns(2)
            .striped(true)
            .show(ui, |ui| {
                for c in e.sc.cajas.iter().filter(|c| !c.del && !c.edit.locked) {
                    let s = c.plain();
                    let mut col = self.columnas.get(&c.id).copied();
                    egui::ComboBox::from_id_salt(("col", &c.id))
                        .width(155.)
                        .selected_text(col.map_or("Texto fijo / {{…}}", |j| t.cols[j].as_str()))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut col, None, "Texto fijo / {{…}}");
                            for (j, n) in t.cols.iter().enumerate() {
                                ui.selectable_value(&mut col, Some(j), n);
                            }
                        });
                    if self.columnas.get(&c.id).copied() != col {
                        if let Some(j) = col {
                            self.columnas.insert(c.id.clone(), j);
                        } else {
                            self.columnas.remove(&c.id);
                        }
                        cambio = true;
                    }
                    ui.add(egui::Label::new(s.chars().take(37).collect::<String>()).truncate())
                        .on_hover_text(s);
                    ui.end_row();
                }
            });
        if self
            .columnas
            .keys()
            .any(|id| !e.sc.cajas.iter().any(|c| !c.del && &c.id == id))
            && ui.button("Quitar vínculos sin texto").clicked()
        {
            self.columnas
                .retain(|id, _| e.sc.cajas.iter().any(|c| !c.del && &c.id == id));
            cambio = true;
        }
        ui.separator();
        let mut fila = self.fila + 1;
        ui.horizontal(|ui| {
            if ui.add_enabled(fila > 1, egui::Button::new("‹")).clicked() {
                fila -= 1;
            }
            ui.label("Fila");
            ui.add(egui::DragValue::new(&mut fila).range(1..=t.filas.len()));
            ui.label(format!("de {}", t.filas.len()));
            if ui
                .add_enabled(fila < t.filas.len(), egui::Button::new("›"))
                .clicked()
            {
                fila += 1;
            }
        });
        if self.fila != fila - 1 {
            self.fila = fila - 1;
            self.previa = None;
        }
        egui::Grid::new(("valores-estudio", self.fila))
            .num_columns(2)
            .show(ui, |ui| {
                for (nombre, v) in t.cols.iter().zip(t.filas[self.fila].iter_mut()) {
                    ui.label(nombre);
                    cambio |= ui.text_edit_singleline(v).changed();
                    ui.end_row();
                }
            });
        ui.weak("Las correcciones se guardan en el proyecto. La tabla de origen queda intacta.");
        if cambio {
            self.aprobados.clear();
            self.invalidar();
        }
        if self
            .cambios(e, self.fila)
            .is_err_and(|m| m.starts_with("Revisa la cifra"))
            && ui
                .button("He revisado las cifras de esta fila y son correctas")
                .clicked()
        {
            self.aprobados.insert(
                self.fila,
                self.tabla.as_ref().unwrap().filas[self.fila].clone(),
            );
            self.invalidar();
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Ver esta fila").clicked() {
                match self.variante(e, self.fila) {
                    Ok(a) => {
                        self.previa = Some(textura(
                            ui.ctx(),
                            "vista-catalogo",
                            a.sc.w as usize,
                            a.sc.h as usize,
                            &a.lienzo.px,
                        ));
                        self.nota = format!("Vista de la fila {}", self.fila + 1);
                    }
                    Err(m) => {
                        self.nota = m;
                        self.previa = None;
                    }
                }
            }
            if ui.button("Revisar todas").clicked() {
                self.revision = self.revisar(e);
                self.nota = format!(
                    "{} filas revisadas · {} con incidencias",
                    self.tabla.as_ref().unwrap().filas.len(),
                    self.revision.len()
                );
            }
        });
        if let Some(tex) = &self.previa {
            ui.add(
                egui::Image::new(tex)
                    .max_width(ui.available_width())
                    .max_height(230.),
            );
        }
        for (k, m) in self.revision.iter().take(24) {
            if ui.link(format!("Fila {} · {m}", k + 1)).clicked() {
                self.fila = *k;
                self.previa = None;
            }
        }
        if self.revision.len() > 24 {
            ui.weak("Se muestran las 24 primeras incidencias.");
        }
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(svg, "SVG editable");
            ui.checkbox(png, "PNG");
            if ui
                .add_enabled(*svg || *png, egui::Button::new("Exportar catálogo…"))
                .clicked()
                && let Some(dest) = rfd::FileDialog::new()
                    .set_title("Elige dónde crear la carpeta del catálogo")
                    .pick_folder()
            {
                let dir = dest.join(format!(
                    "Catalogo-{}",
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_millis()
                ));
                self.nota = match self.exportar(e, &dir, *svg, *png) {
                    Ok(n) => format!("{n} filas exportadas en {}", dir.display()),
                    Err(m) => m,
                };
            }
        });
    }
}
impl App {
    pub(in crate::app) fn panel_catalogo(&mut self, ctx: &egui::Context, est: &mut Estudio) {
        if !self.catalogo.abierto {
            return;
        }
        let mut abierto = true;
        egui::Window::new("Catálogo · Estudio")
            .id(egui::Id::unique("catalogo-estudio"))
            .open(&mut abierto)
            .default_width(510.)
            .default_height(510.)
            .resizable(true)
            .vscroll(true)
            .show(ctx, |ui| {
                if est.cat.is_none() {
                    ui.label("Aún no hay textos editables. Espera a que termine la lectura.");
                    return;
                }
                if est.tx.is_some() {
                    if ui
                        .button("Terminar de escribir y examinar el catálogo")
                        .clicked()
                    {
                        est.terminar_texto();
                    }
                    return;
                }
                ui.collapsing("Reutilizar una tipografía", |ui| {
                    self.catalogo.estilos(ui, est)
                });
                ui.separator();
                self.catalogo
                    .tabla_ui(ui, est, &mut self.lote_png, &mut self.lote_svg);
                if !self.catalogo.nota.is_empty() {
                    ui.separator();
                    ui.label(&self.catalogo.nota);
                }
            });
        self.catalogo.abierto = abierto;
    }
}
