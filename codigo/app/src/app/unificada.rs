//! Una ventana y un proyecto. Los análisis producen propuestas o sustituyen
//! una base explícita. Las demás capas pertenecen al documento, no al análisis.
use super::*;
use crate::creativo::{Entorno, Orden, Taller};
use egui::{Align, Button, Frame, Key, Layout, Modifiers, vec2};
use proyecto::Accion;

#[derive(Default)]
pub(super) struct Unidad {
    pub(super) prueba_anterior: bool,
    pub(super) cambio_pagina: bool,
    pub(super) paginas: std::collections::BTreeMap<usize, Vec<u8>>,
    pub(super) archivo_capas: Option<Vec<u8>>,
    pub(super) archivo_directo: Option<Vec<u8>>,
    avanzado: bool,
    pub(super) pendiente: Option<Orden>,
    ajustes: bool,
    texto_local: Option<crate::creativo::edicion_local::Editor>,
    lectura: bool,
    lienzo: Option<[usize; 2]>,
    aviso_grande: bool,
    revision: Option<(usize, usize)>,
    anterior_texto: usize,
}
impl Unidad {
    pub(super) fn reiniciar(&mut self) {
        *self = Self {
            prueba_anterior: self.prueba_anterior,
            ..Default::default()
        };
    }
}
impl App {
    pub(super) fn es_especial(&self) -> bool {
        self.en_estudio
            || self.capas.is_some()
            || self.directo.is_some()
            || self.unidad.avanzado
            || self.unidad.prueba_anterior
    }
    fn notificar(&mut self, s: impl Into<String>) {
        let s = s.into();
        if let Some(t) = &mut self.edicion {
            t.aviso(s)
        } else {
            self.aviso = s
        }
    }
    fn inicio_limpio(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let libre = self.ocupado.is_none();
        egui::Panel::top("inicio-cabecera")
            .frame(Frame::new().fill(ui.visuals().panel_fill).inner_margin(14))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    crate::creativo::marca(ui);
                    ui.label(fuerte("Recrear", 18.));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.menu_button("•••", |ui| {
                            if ui
                                .add_enabled(libre, Button::new("Recuperar una sesión…"))
                                .clicked()
                            {
                                self.proyecto.peticion = Some(Accion::Recuperar);
                                ui.close()
                            }
                            if ui.button("Preferencias y herramientas…").clicked() {
                                self.unidad.ajustes = true;
                                ui.close()
                            }
                            self.piloto.boton(ui)
                        });
                    });
                });
            });
        let bg = if ui.visuals().dark_mode {
            Color32::from_rgb(22, 23, 28)
        } else {
            Color32::from_rgb(242, 243, 247)
        };
        egui::CentralPanel::default().frame(Frame::new().fill(bg).inner_margin(20)).show(ui,|ui|{
    let rect=ui.available_rect_before_wrap();
    let a=egui::Rect::from_center_size(rect.center(),vec2(546f32.min(rect.width()),284f32.min(rect.height())));
    ui.scope_builder(egui::UiBuilder::new().max_rect(a),|ui|{
     let fill=ui.visuals().panel_fill;
     Frame::new().fill(fill).corner_radius(17).stroke(Stroke::new(1.,ui.visuals().widgets.noninteractive.bg_stroke.color)).inner_margin(24).show(ui,|ui|{
      ui.set_min_size((a.size()-vec2(50.,50.)).max(vec2(1.,1.)));
      ui.vertical_centered(|ui|{
       ui.add_space(13.);
       if let Some((q,_))=&self.ocupado{ui.spinner();ui.label(fuerte(q,20.));}
       else{
        ui.label(fuerte("Abre un proyecto o empieza desde cero",21.));
        ui.weak("Arrastra aquí una imagen, un documento o un archivo .recrear");
        ui.add_space(17.);
        if ui.add_sized([225.,42.],Button::new(fuerte("Abrir archivo…",15.).color(Color32::WHITE)).fill(ACENTO)).on_hover_text("Ctrl+O").clicked(){self.elegir(ctx)}
        if ui.add_sized([225.,35.],Button::new("Nuevo lienzo")).on_hover_text("Ctrl+N").clicked(){self.unidad.lienzo=Some([1200,1500]);}
        if ui.link("Recuperar una sesión").clicked(){self.proyecto.peticion=Some(Accion::Recuperar)}
       }
       if !self.aviso.is_empty(){ui.add(egui::Label::new(RichText::new(&self.aviso).color(ui.visuals().error_fg_color)).wrap());}
      });
     });
    });
   });
    }
    fn nuevo_vacio(&mut self, ctx: &egui::Context, w: usize, h: usize) -> Result<(), String> {
        let t = Taller::nuevo(w, h)?;
        let mut a = App::default();
        let data = trabajo::png_rgba(w, h, &t.render()?)?;
        let d = trabajo::abrir_bytes("Sin título.png", &data, 0)?;
        a.tex_orig = Some(textura(ctx, "papel", w, h, &d.im.rgba));
        a.doc = Some(std::sync::Arc::new(d));
        a.edicion = Some(t);
        self.antes_de_sustituir()?;
        a.preparado = self.preparado;
        a.ctx = Some(ctx.clone());
        a.piloto = std::mem::take(&mut self.piloto);
        a.muestreo = self.muestreo;
        a.motor = self.motor;
        a.modo = self.modo;
        *self = a;
        ctx.request_repaint();
        Ok(())
    }
    fn revisar_resultado(&mut self) -> Result<(), String> {
        let t = self.edicion.as_ref().ok_or("No hay composición")?;
        let d = self.doc.as_ref().ok_or("Sin original")?;
        let p = t.render()?;
        let (_, dif) = trabajo::diferencias(&d.im.rgba, &p);
        self.unidad.revision = Some((dif, d.im.w * d.im.h));
        Ok(())
    }
    fn ejecutar_orden(&mut self, ctx: &egui::Context, op: Orden) -> Result<(), String> {
        if self.ocupado.is_some() && !matches!(op, Orden::Detener | Orden::Revision) {
            return Err("Hay un análisis en curso. Puedes seguir editando las capas.".into());
        }
        match op {
            Orden::Guardar => self.proyecto.peticion = Some(Accion::Guardar),
            Orden::Copia => self.proyecto.peticion = Some(Accion::Copia),
            Orden::Recuperar => self.proyecto.peticion = Some(Accion::Recuperar),
            Orden::Abrir => self.elegir(ctx),
            Orden::Nuevo => self.unidad.lienzo = Some([1200, 1500]),
            Orden::Opciones => self.unidad.ajustes = true,
            Orden::Recrear => self.recrear(ctx),
            Orden::Pagina(n) => self.abrir_pagina(ctx, n),
            Orden::Detener => {
                if let Some(c) = &self.afinado {
                    c.cancelar.store(true, std::sync::atomic::Ordering::Relaxed)
                }
            }
            Orden::Comprobar => self.comprobar_equipo(ctx),
            Orden::Analisis => {
                self.unidad.avanzado = true;
                self.unidad.anterior_texto = self.cambios
            }
            Orden::Revision => self.revisar_resultado()?,
            Orden::TextoLocal => {
                let d = self
                    .doc
                    .as_ref()
                    .ok_or("Abre un archivo PNG, JPG o JPEG del disco.")?;
                self.unidad.texto_local =
                    Some(crate::creativo::edicion_local::Editor::abrir(ctx, &d.ruta)?);
            }
            Orden::Directo => {
                let d = self
                    .doc
                    .as_ref()
                    .filter(|d| d.nativa.is_some())
                    .ok_or("Esta opción requiere un PDF o un SVG con objetos nativos.")?;
                self.directo = Some(if let Some(b) = &self.unidad.archivo_directo {
                    directo::Editor::abrir_estado(b, d.clone())?
                } else {
                    directo::Editor::abrir(d.clone())
                });
            }
            Orden::Capas => {
                if let Some(d) = &self.doc {
                    self.capas = Some(if let Some(b) = &self.unidad.archivo_capas {
                        capas_ui::Editor::abrir_estado(b, d.clone())?
                    } else {
                        capas_ui::Editor::abrir(d.clone())
                    })
                }
            }
            Orden::Separar(m, n) => {
                let tarea = self
                    .edicion
                    .as_ref()
                    .ok_or("No hay capa activa")?
                    .preparar_division(m, n)?;
                self.en_segundo_plano(ctx, "Separando objetos…", move || Msg::Dividida(tarea()));
            }
            Orden::Leer | Orden::Estudio | Orden::Fuente => {
                if self.rec.is_none() {
                    self.unidad.pendiente = Some(op);
                    self.recrear(ctx);
                    return Ok(());
                }
                if !matches!(
                    self.rec.as_ref().and_then(|r| r.escena.as_ref()),
                    Some(trabajo::Escena::Fiel(_))
                ) {
                    return Err("Esta función requiere una recreación con el motor Fiel. Puedes elegirlo en Preferencias.".into());
                }
                if matches!(op, Orden::Leer) {
                    if self.texto_estudio.is_none()
                        && self.texto.is_none()
                        && self.lectura_estudio.is_none()
                        && !self
                            .estudio
                            .as_ref()
                            .is_some_and(|est| est.sc.cajas.iter().any(|c| c.is_doc && !c.del))
                    {
                        self.leer_para_estudio()
                    }
                    self.unidad.lectura = true;
                } else {
                    self.abrir_estudio();
                    if self.en_estudio
                        && matches!(op, Orden::Fuente)
                        && let Some(est) = self.estudio.as_mut()
                    {
                        self.vista_estudio.identificar_seleccion(ctx, est);
                    }
                }
            }
        }
        ctx.request_repaint();
        Ok(())
    }
    fn ventanas_comunes(&mut self, ctx: &egui::Context) {
        if let Some(editor) = &mut self.unidad.texto_local
            && editor.interfaz(ctx)
        {
            self.unidad.texto_local = None;
        }
        if let Some(mut tam) = self.unidad.lienzo {
            let mut crear = false;
            let mut cerrar = false;
            let r = egui::Modal::new(egui::Id::unique("unico-nuevo")).show(ctx, |ui| {
                ui.set_width(345.);
                ui.label(fuerte("Nuevo lienzo", 19.));
                ui.horizontal(|ui| {
                    for (s, d) in [
                        ("Vertical", [1200, 1500]),
                        ("Cuadrado", [1600, 1600]),
                        ("Horizontal", [1920, 1080]),
                    ] {
                        if ui.selectable_label(tam == d, s).clicked() {
                            tam = d
                        }
                    }
                });
                ui.add(
                    egui::DragValue::new(&mut tam[0])
                        .prefix("Ancho   ")
                        .range(1..=24000)
                        .suffix(" px"),
                );
                ui.add(
                    egui::DragValue::new(&mut tam[1])
                        .prefix("Alto   ")
                        .range(1..=24000)
                        .suffix(" px"),
                );
                let ok = tam[0] * tam[1] <= 24_000_000;
                if !ok {
                    ui.colored_label(
                        ui.visuals().error_fg_color,
                        "Reduce el tamaño a 24 megapíxeles o menos.",
                    );
                }
                ui.separator();
                ui.horizontal(|ui| {
                    crear = ui
                        .add_enabled(
                            ok,
                            Button::new(fuerte("Crear", 14.).color(Color32::WHITE)).fill(ACENTO),
                        )
                        .clicked();
                    cerrar = ui.button("Cancelar").clicked();
                });
            });
            self.unidad.lienzo = if r.should_close() || cerrar || crear {
                None
            } else {
                Some(tam)
            };
            if crear && let Err(e) = self.nuevo_vacio(ctx, tam[0], tam[1]) {
                self.notificar(e)
            }
        }
        if self.unidad.ajustes {
            let mut abierta = true;
            egui::Window::new("Preferencias y herramientas")
                .open(&mut abierta)
                .collapsible(false)
                .default_width(427.)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical()
                        .max_height((ctx.content_rect().height() - 130.).max(150.))
                        .show(ui, |ui| {
                            self.menu(ui, ctx);
                            ui.separator();
                            self.piloto.boton(ui);
                        });
                });
            self.unidad.ajustes = abierta;
        }
        if let Some((dif, total)) = self.unidad.revision {
            let mut abierta = true;
            egui::Window::new("Medición de la composición")
                .open(&mut abierta)
                .collapsible(false)
                .show(ctx, |ui| {
                    ui.label(fuerte(
                        &format!(
                            "{} % de píxeles idénticos",
                            pct((total - dif) as f64 * 100. / total as f64)
                        ),
                        17.,
                    ));
                    ui.label(format!(
                        "{} distintos de {} · Resolución original",
                        miles(dif),
                        miles(total)
                    ));
                    ui.weak("Medición puntual de color. Incluye tus ediciones.");
                    if ui.button("Actualizar").clicked()
                        && let Err(e) = self.revisar_resultado()
                    {
                        self.notificar(e)
                    }
                });
            if !abierta {
                self.unidad.revision = None
            }
        }
        if self.unidad.lectura {
            let mut abierta = true;
            let mut elegido = None;
            egui::Window::new("Texto reconocido").open(&mut abierta).default_width(390.).collapsible(false).show(ctx,|ui|{
    if self.lectura_estudio.is_some(){ui.spinner();ui.label("Leyendo el original…");return}
    let lineas=if let Some((rs,ses))=&self.texto_estudio{ses.lineas(rs)}else if let Some(est)=self.estudio.as_ref(){
         est.sc.cajas.iter().filter(|c|c.is_doc&&!c.del).map(|c|{
          let mut b=[f64::INFINITY,f64::INFINITY,f64::NEG_INFINITY,f64::NEG_INFINITY];
          for g in &c.doc_geo {let [x,y,w,h,_]=g.p;b=[b[0].min(x-w/2.),b[1].min(y-h/2.),b[2].max(x+w/2.),b[3].max(y+h/2.)];}
          if !b[0].is_finite(){b=[c.x,c.y-c.size,c.x+c.size,c.y]}
          trabajo::LineaTexto{uid:c.uid.clone(),texto:c.plain(),fuente:c.font.clone(),grosor:c.wt,cursiva:c.it,instalada:false,caja:b}
         }).collect()
    }else{self.lineas.clone()};
    if lineas.is_empty(){ui.label("No se encontraron líneas disponibles en la base.");}
    else{
     ui.label("Selecciona una línea para añadirla como texto editable. Conserva los píxeles de la imagen de origen.");
     egui::ScrollArea::vertical().max_height(320.).show(ui,|ui|{
      for l in lineas{if ui.add(Button::new(&l.texto).truncate()).on_hover_text(format!("{} · {}",l.fuente,l.grosor)).clicked(){elegido=Some(l)}}
     });
    }
   });
            if let Some(l) = elegido
                && let Some(t) = self.edicion.as_mut()
            {
                let cajas = self
                    .texto_estudio
                    .as_ref()
                    .map(|(_, s)| &s.sc.cajas)
                    .or_else(|| self.texto.as_ref().map(|s| &s.sc.cajas))
                    .or_else(|| self.estudio.as_ref().map(|s| &s.sc.cajas));
                let color = cajas
                    .and_then(|cs| cs.iter().find(|c| c.uid == l.uid))
                    .and_then(|c| u32::from_str_radix(c.fill.trim_start_matches('#'), 16).ok())
                    .map_or([28, 31, 38], |n| [(n >> 16) as u8, (n >> 8) as u8, n as u8]);
                match t.linea(&l, color) {
                    Ok(()) => {
                        abierta = false;
                        self.proyecto.modificado = true
                    }
                    Err(e) => t.aviso(e),
                }
            }
            self.unidad.lectura = abierta;
        }
    }
    pub(super) fn unificar_base(&mut self) {
        if let (Some(t), Some(p)) = (&mut self.edicion, &self.pintado_texto) {
            match t.poner_base(p, "Edición de la base") {
                Ok(()) => {
                    self.proyecto.modificado = true;
                    t.aviso("Cambios de la base incorporados a la composición.".into())
                }
                Err(e) => t.aviso(e),
            }
        }
    }
    pub(super) fn intercambiar_pagina(
        &mut self,
        d: &trabajo::Documento,
    ) -> Result<Option<Taller>, String> {
        let pagina = self.doc.as_ref().ok_or("Documento no disponible")?.pagina;
        let siguiente = if let Some(b) = self.unidad.paginas.get(&d.pagina) {
            let t = Taller::cargar_estado(b)?;
            if t.dimensiones() != (d.im.w, d.im.h) {
                return Err("Cambió el tamaño de la página. Se conserva la edición activa.".into());
            }
            Some(t)
        } else {
            None
        };
        if let Some(t) = &self.edicion {
            self.unidad.paginas.insert(pagina, t.estado()?);
        }
        self.unidad.paginas.remove(&d.pagina);
        Ok(siguiente)
    }
    fn especialistas(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) -> bool {
        if self.edicion.is_none() || self.unidad.prueba_anterior {
            return false;
        }
        let mut aplicar = false;
        if self.capas.is_some() || self.directo.is_some() {
            let hay = self.capas.as_ref().and_then(|c| c.plano_actual()).is_some()
                || self
                    .directo
                    .as_ref()
                    .and_then(|c| c.resultado_actual())
                    .is_some();
            egui::Panel::top("unir-resultado").show(ui, |ui| {
                ui.horizontal(|ui| {
                    crate::creativo::marca(ui);
                    ui.label(fuerte("Recrear", 15.));
                    ui.separator();
                    let titulo = if self.capas.is_some() {
                        "Incorporar capas al lienzo"
                    } else {
                        "Aplicar vista previa al lienzo"
                    };
                    aplicar = ui
                        .add_enabled(
                            hay,
                            Button::new(fuerte(titulo, 13.).color(Color32::WHITE)).fill(ACENTO),
                        )
                        .on_hover_text(
                            "Mantiene los cambios como una operación que puedes deshacer.",
                        )
                        .clicked();
                    ui.weak("Análisis del documento de origen");
                });
            });
            if aplicar && let Some(t) = self.edicion.as_mut() {
                let res = if let Some(p) = self.capas.as_ref().and_then(|c| c.plano_actual()) {
                    t.incorporar(p)
                } else if let Some(b) = self.directo.as_ref().and_then(|c| c.resultado_actual()) {
                    t.poner_base(b, "Edición nativa")
                } else {
                    Ok(())
                };
                match res {
                    Ok(()) => {
                        if let Some(c) = self.capas.as_ref() {
                            self.unidad.archivo_capas = c.guardar_estado().ok()
                        }
                        if let Some(c) = self.directo.as_ref().filter(|c| !c.es_zonas()) {
                            self.unidad.archivo_directo = c.guardar_estado().ok()
                        }
                        self.capas = None;
                        self.directo = None;
                        self.unidad.avanzado = false;
                        self.proyecto.modificado = true;
                        ctx.request_repaint();
                        return true;
                    }
                    Err(e) => {
                        self.proyecto.estado = e.clone();
                        t.aviso(e)
                    }
                }
            }
        } else if self.en_estudio {
            return false;
        } else if self.unidad.avanzado {
            let mut atras = false;
            egui::Panel::top("unir-revision").show(ui, |ui| {
                ui.horizontal(|ui| {
                    atras = ui
                        .add_enabled(self.ocupado.is_none(), Button::new("‹  Volver al lienzo"))
                        .clicked();
                    ui.weak(
                        "Herramientas de la base · Las otras capas se conservan en el proyecto.",
                    );
                });
            });
            if atras {
                self.unidad.avanzado = false;
                if self.cambios != self.unidad.anterior_texto {
                    self.unificar_base()
                }
                ctx.request_repaint();
                return true;
            }
        }
        false
    }
    pub(super) fn interfaz_unica(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) -> bool {
        if cfg!(feature = "solo-capas") || self.unidad.prueba_anterior {
            return false;
        }
        if self.edicion.is_none()
            && !self.unidad.aviso_grande
            && let Some(d) = &self.doc
        {
            match Taller::iniciar(d) {
                Ok(mut t) => {
                    if let Some(px) = self.pintado_actual() {
                        let _ = t.poner_base(px, "Recreación");
                        t.guardada();
                    }
                    self.edicion = Some(t);
                }
                Err(e) => {
                    self.unidad.aviso_grande = true;
                    self.unidad.avanzado = true;
                    self.aviso = e;
                }
            }
        }
        if self.es_especial() {
            return self.especialistas(ui, ctx);
        }
        if self.ocupado.is_none()
            && let Some(a) = self.unidad.pendiente.take()
            && self.rec.is_some()
        {
            if let Err(e) = self.ejecutar_orden(ctx, a) {
                self.notificar(e)
            }
            if self.es_especial() {
                return false;
            }
        }
        if self.ocupado.is_none() {
            if let Some(p) =
                ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()))
            {
                let capa = p.extension().is_some_and(|ext| {
                    ["png", "jpg", "jpeg", "tif", "tiff", "svg", "webp", "bmp"]
                        .iter()
                        .any(|x| ext.eq_ignore_ascii_case(x))
                });
                if capa && let Some(t) = &mut self.edicion {
                    t.importar_en_capa(&p);
                    self.proyecto.modificado = true
                } else {
                    self.abrir_ruta(ctx, p);
                    ctx.request_repaint();
                    return true;
                }
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::O)) {
                self.elegir(ctx);
                return true;
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::N)) {
                self.unidad.lienzo = Some([1200, 1500])
            }
        }
        if let (Some(t), Some(d)) = (&mut self.edicion, &self.doc) {
            if !self.aviso.is_empty() {
                t.aviso(std::mem::take(&mut self.aviso))
            }
            let nombre = self
                .proyecto
                .ruta
                .as_ref()
                .and_then(|p| p.file_name())
                .map(|x| x.to_string_lossy().to_string())
                .unwrap_or_else(|| d.nombre.clone());
            let entorno = Entorno {
                nombre,
                resultado: self.rec.is_some(),
                paginas: d.paginas,
                pagina: d.pagina,
                nativo: d.nativa.is_some(),
                ocupado: self
                    .ocupado
                    .as_ref()
                    .map(|(q, t)| format!("{q}  {} s", t.elapsed().as_secs())),
                afinando: self.afinado.is_some(),
                cargando: self.lectura_estudio.is_some(),
            };
            let antes = t.generacion();
            let orden = t.editor(ui, &entorno);
            self.rect_img = t.marco;
            self.visor.corte = t.divisor_actual();
            if t.generacion() != antes {
                self.proyecto.modificado = true
            }
            if let Some(op) = orden
                && let Err(e) = self.ejecutar_orden(ctx, op)
            {
                self.notificar(e)
            }
        } else {
            self.inicio_limpio(ui, ctx)
        }
        self.ventanas_comunes(ctx);
        self.ventana_informe(ctx);
        self.panel_revision(ctx);
        if self.ocupado.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(200))
        }
        true
    }
}
