use super::*;
use crate::capas::Metodo;
use egui::{Align, Frame, Key, Layout, Modifiers, vec2};
#[path = "iconos.rs"]
mod iconos;
pub(crate) use iconos::marca;

#[derive(Default)]
pub(super) struct Panel {
    buscar: bool,
    consulta: String,
    enfocar: bool,
    exportar: bool,
    efectos: bool,
    plegar: bool,
    lista: String,
    vista: bool,
    insertar: bool,
}
#[derive(Clone, Copy)]
pub(crate) enum Orden {
    Guardar,
    Copia,
    Recuperar,
    Abrir,
    Nuevo,
    Recrear,
    Analisis,
    Estudio,
    Directo,
    Capas,
    Leer,
    Fuente,
    Comprobar,
    Separar(Metodo, usize),
    Pagina(usize),
    Detener,
    Revision,
    Opciones,
}
#[derive(Default)]
pub(crate) struct Entorno {
    pub nombre: String,
    pub ocupado: Option<String>,
    pub resultado: bool,
    pub nativo: bool,
    pub paginas: usize,
    pub pagina: usize,
    pub afinando: bool,
    pub cargando: bool,
}
const COMANDOS: &[(&str, Orden)] = &[
    ("Abrir archivo o proyecto", Orden::Abrir),
    ("Guardar proyecto", Orden::Guardar),
    ("Guardar proyecto como…", Orden::Copia),
    ("Recuperar sesión", Orden::Recuperar),
    ("Nuevo lienzo", Orden::Nuevo),
    ("Recrear desde el original", Orden::Recrear),
    ("Leer texto · OCR", Orden::Leer),
    ("Identificar fuente", Orden::Fuente),
    ("Analizar objetos y tipografía", Orden::Estudio),
    (
        "Separar objetos en capas",
        Orden::Separar(Metodo::Solapes, 16),
    ),
    ("Revisar límites, máscaras y capas PSD", Orden::Capas),
    ("Editar PDF o SVG nativo", Orden::Directo),
    ("Comparar y medir píxeles", Orden::Revision),
    ("Motores, contornos, catálogos y lotes", Orden::Analisis),
    ("Preferencias y herramientas", Orden::Opciones),
    ("Comprobar este equipo", Orden::Comprobar),
];
fn encabezado(ui: &mut Ui, t: &str) {
    ui.label(RichText::new(t).strong().size(14.));
}
fn por_tipo(c: &Capa) -> (&'static str, &'static str) {
    match &c.arte {
        Contenido::Foto(_) => ("imagen", "Imagen"),
        Contenido::Texto(_) => ("texto", "Texto"),
        Contenido::Adorno(_) => ("forma", "Motivo"),
        Contenido::Pluma(_) => ("pluma", "Curva"),
        Contenido::Curva(_) => ("curva", "Guilloché"),
        Contenido::Vector(_) => ("pluma", "Vector"),
    }
}
impl Taller {
    pub(super) fn texto_nuevo(&mut self) {
        let (w, h) = (self.obra.w, self.obra.h);
        self.agregar(Capa::nueva(
            "Texto",
            Contenido::Texto(texto::Texto::nueva(w, h)),
            w as f32,
            (h as f32 * 0.25).max(1.),
            w,
            h,
        ))
    }
    pub(super) fn panel_curva(&mut self) {
        self.panel.efectos = false;
        self.panel.plegar = false;
    }
    fn pluma_nueva(&mut self) {
        let (w, h) = (self.obra.w, self.obra.h);
        self.agregar(Capa::nueva(
            "Trazado",
            Contenido::Pluma(Trazo::default()),
            w as f32,
            h as f32,
            w,
            h,
        ))
    }
    fn foto_nueva(&mut self) {
        if let Some(p) = rfd::FileDialog::new()
            .add_filter(
                "Imagen o SVG",
                &["png", "jpg", "jpeg", "webp", "bmp", "svg", "tif", "tiff"],
            )
            .pick_file()
        {
            self.insertar(&p)
        }
    }
    fn mover(&mut self) {
        self.mano = false;
        self.pluma = false;
        self.retocar = false;
        self.punto = None;
        self.agarre = None;
    }
    fn duplicar(&mut self) {
        if let Some(mut c) = self.obra.capas.get(self.indice).cloned() {
            c.nombre.push_str(" · copia");
            c.fija = false;
            c.es_base = false;
            self.agregar(c)
        }
    }
    fn quitar(&mut self) {
        if self.obra.capas.get(self.indice).is_some_and(|c| !c.fija) {
            self.obra.capas.remove(self.indice);
            self.seleccionar(self.indice)
        }
    }
    fn desplegar(&mut self) {
        self.panel.buscar = true;
        self.panel.consulta.clear();
        self.panel.enfocar = true
    }
    fn atajos(&mut self, ctx: &egui::Context, op: &mut Option<Orden>) {
        if self.panel.buscar || self.panel.exportar {
            return;
        }
        let cmd = |key| ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, key));
        if cmd(Key::K) {
            self.desplegar();
            return;
        }
        if cmd(Key::E) {
            self.panel.exportar = true;
            return;
        }
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let pulso = |key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key));
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z))
            || cmd(Key::Y)
        {
            self.volver(true)
        } else if cmd(Key::Z) {
            self.volver(false)
        }
        if pulso(Key::C) && self.original.is_some() {
            self.comparar = !self.comparar
        }
        if pulso(Key::F) {
            self.solo = !self.solo
        }
        if pulso(Key::Escape) {
            self.solo = false;
            self.mover()
        }
        if pulso(Key::Num0) {
            self.zoom = 1.;
            self.pan = Vec2::ZERO;
        }
        if pulso(Key::Num1) {
            self.zoom = (self.zoom / self.escala_fisica.max(0.00001)).clamp(0.00001, 128.);
        }
        if pulso(Key::Equals) || pulso(Key::Plus) {
            self.zoom = (self.zoom * 1.25).min(128.)
        }
        if pulso(Key::Minus) {
            self.zoom = (self.zoom / 1.25).max(0.08)
        }
        if pulso(Key::Enter) {
            *op = Some(Orden::Recrear)
        }
    }
    fn cabecera(&mut self, ui: &mut Ui, e: &Entorno, op: &mut Option<Orden>) {
        let dark = ui.visuals().dark_mode;
        let acento = if dark {
            Color32::from_rgb(171, 160, 255)
        } else {
            Color32::from_rgb(83, 69, 204)
        };
        egui::Panel::top("unica-cabecera")
            .frame(
                Frame::new()
                    .fill(ui.visuals().panel_fill)
                    .inner_margin(egui::Margin::symmetric(12, 10)),
            )
            .show(ui, |ui| {
                let ancho = ui.available_width();
                ui.spacing_mut().item_spacing = vec2(5., 4.);
                ui.horizontal(|ui| {
                    marca(ui);
                    if ancho > 700. {
                        ui.label(RichText::new("Recrear").size(17.).strong());
                        ui.add_space(4.);
                        ui.separator();
                    }
                    let largo = if ancho > 1100. {
                        32
                    } else if ancho > 880. {
                        21
                    } else if ancho > 660. {
                        12
                    } else {
                        6
                    };
                    let mut nombre = e.nombre.chars().take(largo).collect::<String>();
                    if e.nombre.chars().count() > largo {
                        nombre.push('…')
                    }
                    if nombre.is_empty() {
                        nombre = "Proyecto".into()
                    }
                    if self.cambio() {
                        nombre.push_str("  •")
                    }
                    ui.menu_button(RichText::new(format!("{nombre}  ▼")).size(13.), |ui| {
                        ui.set_min_width(251.);
                        for (n, k, a) in [
                            ("Nuevo lienzo…", "Ctrl+N", Orden::Nuevo),
                            ("Abrir…", "Ctrl+O", Orden::Abrir),
                            ("Guardar proyecto", "Ctrl+S", Orden::Guardar),
                            ("Guardar como…", "Ctrl+Mayús+S", Orden::Copia),
                            ("Recuperar sesión…", "", Orden::Recuperar),
                        ] {
                            if ui
                                .add_enabled(e.ocupado.is_none(), Button::new(n).shortcut_text(k))
                                .clicked()
                            {
                                *op = Some(a);
                                ui.close()
                            }
                        }
                        ui.separator();
                        if ui.button("Añadir imagen o SVG…").clicked() {
                            ui.close();
                            self.panel.insertar = true
                        }
                        if ui.button("Lienzo y fondo…").clicked() {
                            self.panel.vista = true;
                            ui.close()
                        }
                        ui.separator();
                        if ui.button("Preferencias y herramientas…").clicked() {
                            *op = Some(Orden::Opciones);
                            ui.close()
                        }
                        if ui.button("Todos los comandos…    Ctrl+K").clicked() {
                            self.desplegar();
                            ui.close()
                        }
                        ui.weak(format!(
                            "Recrear {} · Interfaz unificada",
                            env!("CARGO_PKG_VERSION")
                        ));
                    })
                    .response
                    .on_hover_text(&e.nombre);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let exportar = if ancho < 585. {
                            "Exportar"
                        } else {
                            "Exportar   ↗"
                        };
                        if ui
                            .add(
                                Button::new(
                                    RichText::new(exportar)
                                        .color(if dark {
                                            Color32::from_rgb(30, 21, 61)
                                        } else {
                                            Color32::WHITE
                                        })
                                        .size(13.5)
                                        .strong(),
                                )
                                .fill(acento)
                                .min_size(vec2(74., 33.)),
                            )
                            .on_hover_text("Exportar · Ctrl+E")
                            .clicked()
                        {
                            self.panel.exportar = true
                        }
                        if self.original.is_some()
                            && ui
                                .add(
                                    Button::selectable(
                                        self.comparar,
                                        if ancho > 580. { "Comparar" } else { "◧" },
                                    )
                                    .min_size(vec2(32., 32.)),
                                )
                                .on_hover_text("Original y edición · C")
                                .clicked()
                        {
                            self.comparar = !self.comparar
                        }
                        if ancho > 510. {
                            ui.separator();
                            if iconos::boton(
                                ui,
                                "rehacer",
                                "Rehacer · Ctrl+Y",
                                false,
                                !self.adelante.is_empty(),
                            ) {
                                self.volver(true)
                            }
                            if iconos::boton(
                                ui,
                                "deshacer",
                                "Deshacer · Ctrl+Z",
                                false,
                                !self.atras.is_empty(),
                            ) {
                                self.volver(false)
                            }
                        }
                        if ancho > 820.
                            && iconos::boton(
                                ui,
                                "guardar",
                                "Guardar proyecto · Ctrl+S",
                                false,
                                e.ocupado.is_none(),
                            )
                        {
                            *op = Some(Orden::Guardar)
                        }
                        if ancho > 740.
                            && iconos::boton(
                                ui,
                                "buscar",
                                "Todos los comandos · Ctrl+K",
                                false,
                                true,
                            )
                        {
                            self.desplegar()
                        }
                        if ancho > 650. {
                            ui.add_enabled_ui(e.ocupado.is_none(), |ui| {
                                if !e.resultado
                                    && ui
                                        .button(RichText::new("Recrear").color(acento).strong())
                                        .on_hover_text("Recrear desde el original · Intro")
                                        .clicked()
                                {
                                    *op = Some(Orden::Recrear)
                                }
                                ui.menu_button(
                                    if e.resultado {
                                        "Analizar  ▼"
                                    } else {
                                        "•••"
                                    },
                                    |ui| {
                                        ui.set_min_width(235.);
                                        for &(n, a) in &COMANDOS[5..13] {
                                            if ui
                                                .add_enabled(
                                                    !matches!(a, Orden::Directo) || e.nativo,
                                                    Button::new(n),
                                                )
                                                .clicked()
                                            {
                                                *op = Some(a);
                                                ui.close()
                                            }
                                        }
                                    },
                                );
                            });
                        }
                    });
                });
            });
    }
    fn herramientas(&mut self, ui: &mut Ui, op: &mut Option<Orden>) {
        egui::Panel::left("unica-herramientas")
            .resizable(false)
            .exact_size(54.)
            .frame(Frame::new().fill(ui.visuals().panel_fill).inner_margin(8))
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    let b = iconos::boton;
                    ui.spacing_mut().item_spacing.y = 5.;
                    if b(
                        ui,
                        "puntero",
                        "Seleccionar y mover · V",
                        !self.pluma && !self.retocar && !self.mano,
                        true,
                    ) {
                        self.mover()
                    }
                    ui.separator();
                    if b(ui, "texto", "Añadir texto · T", false, true) {
                        self.texto_nuevo()
                    }
                    if b(ui, "pluma", "Añadir curva Bézier · P", self.pluma, true) {
                        self.pluma_nueva()
                    }
                    if b(ui, "forma", "Rosetas y lazos · M", false, true) {
                        self.decoracion(false)
                    }
                    if b(ui, "curva", "Guilloché ornamental · G", false, true) {
                        self.curva_nueva()
                    }
                    if b(ui, "trama", "Tramas y teselas", false, true) {
                        self.decoracion(true)
                    }
                    if b(ui, "imagen", "Insertar imagen o SVG", false, true) {
                        self.foto_nueva()
                    }
                    if b(
                        ui,
                        "pincel",
                        "Pintar luz y color sobre la foto · B",
                        self.retocar,
                        self.foto_activa(),
                    ) {
                        let valor = !self.retocar;
                        self.mover();
                        self.retocar = valor;
                    }
                    if b(
                        ui,
                        "ajustes",
                        "Ajustes, fusión, sombras y textura",
                        self.panel.efectos,
                        !self.obra.capas.is_empty(),
                    ) {
                        self.panel.efectos = !self.panel.efectos;
                        self.panel.plegar = false;
                    }
                    ui.separator();
                    if b(ui, "mano", "Desplazar · H o espacio", self.mano, true) {
                        self.mover();
                        self.mano = true
                    }
                    if b(
                        ui,
                        "capas",
                        "Capas y separación de objetos",
                        self.panel.plegar,
                        true,
                    ) {
                        self.panel.plegar = !self.panel.plegar
                    }
                    if ui.available_height() > 42.
                        && ui.ctx().content_rect().width() <= 740.
                        && b(ui, "buscar", "Comandos · Ctrl+K", false, true)
                    {
                        self.desplegar()
                    }
                    if ui.available_height() > 52. {
                        ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                            if b(ui, "opciones", "Preferencias y herramientas", false, true) {
                                *op = Some(Orden::Opciones)
                            }
                        });
                    }
                });
            });
    }
    fn capas(&mut self, ui: &mut Ui) {
        let n = self.obra.capas.len();
        ui.horizontal(|ui| {
            encabezado(ui, "Capas");
            ui.weak(n.to_string());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if iconos::boton(ui, "mas", "Añadir imagen", false, true) {
                    self.foto_nueva()
                }
                if iconos::boton(
                    ui,
                    if self.panel.plegar { "abajo" } else { "arriba" },
                    "Ampliar o contraer la lista",
                    false,
                    true,
                ) {
                    self.panel.plegar = !self.panel.plegar;
                }
            });
        });
        if n > 6 {
            ui.add(
                egui::TextEdit::singleline(&mut self.panel.lista)
                    .hint_text("Filtrar capas")
                    .desired_width(f32::INFINITY),
            );
        } else {
            self.panel.lista.clear()
        }
        let i = self.indice;
        let limite = (ui.available_height() - 47.).max(65.);
        egui::ScrollArea::vertical()
            .id_salt("lista-unica")
            .auto_shrink(false)
            .max_height(limite)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 3.;
                for j in (0..n).rev() {
                    let c = &mut self.obra.capas[j];
                    let (icono, tipo) = por_tipo(c);
                    if !self.panel.lista.is_empty()
                        && !format!("{tipo} {}", c.nombre)
                            .to_lowercase()
                            .contains(&self.panel.lista.to_lowercase())
                    {
                        continue;
                    }
                    let mut elegido = false;
                    ui.push_id(j, |ui| {
                        ui.horizontal(|ui| {
                            let ancho = ui.available_width();
                            if iconos::boton(
                                ui,
                                if c.visible { "ojo" } else { "oculto" },
                                "Mostrar u ocultar",
                                false,
                                true,
                            ) {
                                c.visible = !c.visible
                            }
                            let (r, _) =
                                ui.allocate_exact_size(vec2(18., 23.), egui::Sense::hover());
                            iconos::dibujo(ui, icono, r.center(), ui.visuals().weak_text_color());
                            let nombre = if let Contenido::Texto(t) = &c.arte
                                && c.nombre == "Texto"
                                && !t.contenido().is_empty()
                            {
                                t.contenido().lines().next().unwrap_or(tipo)
                            } else if c.nombre.is_empty() {
                                tipo
                            } else {
                                &c.nombre
                            };
                            elegido = ui
                                .add_sized(
                                    [(ancho - 108.).max(54.), 30.],
                                    Button::selectable(j == i, nombre).truncate(),
                                )
                                .on_hover_text(nombre)
                                .clicked();
                            if iconos::boton(
                                ui,
                                if c.fija { "fijo" } else { "libre" },
                                "Bloquear o desbloquear",
                                c.fija,
                                true,
                            ) {
                                c.fija = !c.fija
                            }
                        });
                    });
                    if elegido {
                        self.seleccionar(j);
                        self.panel.efectos = false
                    }
                }
                if n == 0 {
                    ui.weak("Usa la barra izquierda para añadir una capa.");
                }
            });
        if i < n {
            let libre = !self.obra.capas[i].fija;
            ui.horizontal(|ui| {
                if iconos::boton(ui, "arriba", "Subir capa", false, i + 1 < n && libre) {
                    self.obra.capas.swap(i, i + 1);
                    self.seleccionar(i + 1)
                }
                if iconos::boton(ui, "abajo", "Bajar capa", false, i > 0 && libre) {
                    self.obra.capas.swap(i, i - 1);
                    self.seleccionar(i - 1)
                }
                if iconos::boton(ui, "copiar", "Duplicar · Ctrl+D", false, n < 64) {
                    self.duplicar()
                }
                if iconos::boton(ui, "quitar", "Eliminar · Supr", false, libre) {
                    self.quitar()
                }
            });
        }
    }
    fn inspector(&mut self, ui: &mut Ui, op: &mut Option<Orden>) {
        let ancho = if ui.available_width() > 1000. {
            310.
        } else {
            272.
        };
        let mut ajustar = false;
        egui::Panel::right("unica-propiedades")
            .default_size(ancho)
            .min_size(255.)
            .max_size(480.)
            .resizable(true)
            .frame(Frame::new().fill(ui.visuals().panel_fill).inner_margin(12))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = vec2(5., 6.);
                ui.spacing_mut().button_padding = vec2(7., 5.);
                if !self.panel.plegar {
                    ui.horizontal(|ui| {
                        encabezado(ui, "Propiedades");
                        if let Some(c) = self.obra.capas.get(self.indice) {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.weak(por_tipo(c).1);
                            });
                        }
                    });
                    let alto = (ui.available_height() * 0.55).max(100.);
                    egui::ScrollArea::vertical()
                        .id_salt(("props", self.indice, self.panel.efectos))
                        .max_height(alto)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.add_space(4.);
                            if let Some(c) = self.obra.capas.get_mut(self.indice) {
                                if !matches!(c.arte, Contenido::Texto(_)) {
                                    ui.add(
                                        egui::TextEdit::singleline(&mut c.nombre)
                                            .hint_text("Nombre de capa")
                                            .desired_width(f32::INFINITY),
                                    );
                                } else {
                                    ui.collapsing("Nombre de capa", |ui| {
                                        ui.text_edit_singleline(&mut c.nombre);
                                    });
                                }
                                ui.add_enabled_ui(!c.fija, |ui| {
                                    if !self.panel.efectos {
                                        match &mut c.arte {
                                            Contenido::Texto(t) => t.controles(ui),
                                            Contenido::Foto(f) => {
                                                ui.weak(format!("{} × {} px", f.w, f.h));
                                                if self.ajuste.is_some(){
                                                    ui.horizontal(|ui|{ui.spinner();ui.weak("Ajustando curva…");});
                                                }else if ui.button("Reconstruir guilloché").on_hover_text("Mayús+G · Obtén una ecuación editable a partir de un único motivo ornamental completo con simetría de rotación sobre fondo liso. Se usarán los píxeles de origen de esta capa.").clicked(){
                                                    ajustar=true;
                                                }
                                                c.pincel.controles(ui, &mut self.retocar);
                                                if !self.retocar {
                                                    ui.horizontal_wrapped(|ui| {
                                                        if ui.button("Leer texto").clicked() {
                                                            *op = Some(Orden::Leer)
                                                        }
                                                        ui.menu_button("Separar objetos", |ui| {
                                                            for (nom, m) in [
                                                                ("Solapes", Metodo::Solapes),
                                                                ("Óptico", Metodo::Optico),
                                                                ("Regiones", Metodo::Regiones),
                                                                ("Detalle", Metodo::Detalle),
                                                                ("Objetos", Metodo::Objetos),
                                                                ("Interiores", Metodo::Interiores),
                                                            ] {
                                                                if ui.button(nom).clicked() {
                                                                    *op =
                                                                        Some(Orden::Separar(m, 16));
                                                                    ui.close()
                                                                }
                                                            }
                                                            ui.separator();
                                                            if ui
                                                                .button("Revisión avanzada…")
                                                                .clicked()
                                                            {
                                                                *op = Some(Orden::Capas);
                                                                ui.close()
                                                            }
                                                        });
                                                    });
                                                }
                                            }
                                            Contenido::Pluma(t) => {
                                                t.controles(ui, &mut self.punto, &mut self.pluma)
                                            }
                                            Contenido::Adorno(a) => a.controles(ui),
                                            Contenido::Curva(p) => p.controles(ui,c.geo.ancho,c.geo.alto),
                                            Contenido::Vector(_) => {
                                                ui.weak("SVG incorporado");
                                            }
                                        }
                                        ui.separator();
                                        ui.collapsing("Transformar y dar perspectiva", |ui| {
                                            c.geo.controles(ui)
                                        });
                                    }
                                    ui.separator();
                                    if self.panel.efectos {
                                        if ui.button("‹  Volver a propiedades").clicked() {
                                            self.panel.efectos = false
                                        }
                                        c.fx.controles(ui);
                                        if ui.button("Restablecer efectos").clicked() {
                                            c.fx = Default::default()
                                        }
                                    } else {
                                        ui.collapsing("Apariencia y efectos", |ui| {
                                            c.fx.controles(ui)
                                        });
                                    }
                                });
                                if c.fija {
                                    ui.weak("Desbloquea la capa para editarla.");
                                }
                            } else {
                                ui.weak(format!("Lienzo de {} × {} px", self.obra.w, self.obra.h));
                                if ui.button("Configurar fondo").clicked() {
                                    self.panel.vista = true
                                }
                            }
                            ui.add_space(5.);
                        });
                    ui.separator();
                }
                self.capas(ui)
            });
        if ajustar {
            self.solicitar_ajuste(ui.ctx());
        }
    }

    fn pie(&mut self, ui: &mut Ui, e: &Entorno, op: &mut Option<Orden>) {
        egui::Panel::bottom("unica-estado")
            .frame(
                Frame::new()
                    .fill(ui.visuals().panel_fill)
                    .inner_margin(egui::Margin::symmetric(10, 3)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.;
                    if e.paginas > 1 {
                        if ui.add_enabled(e.pagina > 0, Button::new("‹")).clicked() {
                            *op = Some(Orden::Pagina(e.pagina - 1))
                        }
                        ui.label(format!("{} / {}", e.pagina + 1, e.paginas));
                        if ui
                            .add_enabled(e.pagina + 1 < e.paginas, Button::new("›"))
                            .clicked()
                        {
                            *op = Some(Orden::Pagina(e.pagina + 1))
                        }
                    }
                    if ui
                        .button(
                            RichText::new(format!("{} × {} px", self.obra.w, self.obra.h))
                                .size(12.),
                        )
                        .on_hover_text("Fondo del lienzo y guías")
                        .clicked()
                    {
                        self.panel.vista = true
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if iconos::boton(ui, "foco", "Solo lienzo · F", self.solo, true) {
                            self.solo = !self.solo
                        }
                        ui.separator();
                        if iconos::boton(ui, "acercar", "Acercar · +", false, true) {
                            self.zoom = (self.zoom * 1.25).min(128.)
                        }
                        if ui
                            .button(format!("{:.0} %", 100. * self.escala_fisica))
                            .on_hover_text("Ajustar · 0   /   Píxel real · 1")
                            .clicked()
                        {
                            self.zoom = 1.;
                            self.pan = Vec2::ZERO
                        }
                        if iconos::boton(ui, "alejar", "Alejar · −", false, true) {
                            self.zoom = (self.zoom / 1.25).max(0.08)
                        }
                        if let Some(q) = &e.ocupado {
                            if e.afinando && ui.button("Detener").clicked() {
                                *op = Some(Orden::Detener)
                            }
                            ui.spinner();
                            ui.add(egui::Label::new(q).truncate()).on_hover_text(q);
                        } else {
                            if self.proceso.is_some() || e.cargando {
                                ui.spinner();
                            }
                            let nota = if e.cargando {
                                "Leyendo texto…"
                            } else {
                                self.nota.as_str()
                            };
                            ui.add(
                                egui::Label::new(RichText::new(nota).size(12.).weak()).truncate(),
                            )
                            .on_hover_text(nota);
                        }
                    });
                });
            });
    }
    fn ventanas(&mut self, ctx: &egui::Context, op: &mut Option<Orden>) {
        if self.panel.vista {
            egui::Window::new("Lienzo y vista")
                .open(&mut self.panel.vista)
                .resizable(false)
                .collapsible(false)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Papel");
                        ui.color_edit_button_srgb(&mut self.obra.papel);
                        ui.checkbox(&mut self.obra.transparente, "Transparente");
                    });
                    ui.checkbox(&mut self.ver_guias, "Guías de selección");
                    if ui
                        .checkbox(
                            &mut self.sin_efectos,
                            "Vista previa sin efectos en esta capa",
                        )
                        .changed()
                    {
                        self.revision += 1
                    }
                    if ui.button("Centrar y ajustar").clicked() {
                        self.pan = Vec2::ZERO;
                        self.zoom = 1.
                    }
                });
        }
        if self.panel.buscar {
            let mut elegir = None;
            let mut ornamento = None;
            let m = egui::Modal::new(egui::Id::unique("comandos-unica")).show(ctx, |ui| {
                ui.set_width(370.);
                encabezado(ui, "Comandos");
                let b = ui.add(
                    egui::TextEdit::singleline(&mut self.panel.consulta)
                        .desired_width(f32::INFINITY)
                        .hint_text("Buscar por nombre…"),
                );
                if self.panel.enfocar {
                    b.request_focus();
                    self.panel.enfocar = false
                }
                let tr = |s: &str| {
                    s.to_lowercase()
                        .replace('á', "a")
                        .replace('í', "i")
                        .replace('é', "e")
                        .replace('ó', "o")
                        .replace('ú', "u")
                };
                let q = tr(self.panel.consulta.trim());
                egui::ScrollArea::vertical()
                    .max_height(280.)
                    .show(ui, |ui| {
                        let mut total = 0;
                        for &(n, a) in COMANDOS {
                            if tr(n).contains(&q) {
                                if ui
                                    .add_sized([ui.available_width(), 30.], Button::new(n))
                                    .clicked()
                                    || total == 0
                                        && b.lost_focus()
                                        && ui.input(|i| i.key_pressed(Key::Enter))
                                {
                                    elegir = Some(a)
                                }
                                total += 1;
                            }
                        }
                        for (n, ajuste) in [
                            ("Crear guilloché ornamental · G", false),
                            ("Reconstruir guilloché desde imagen · Mayús+G", true),
                        ] {
                            if tr(n).contains(&q) {
                                if ui
                                    .add_sized([ui.available_width(), 30.], Button::new(n))
                                    .clicked()
                                    || total == 0
                                        && b.lost_focus()
                                        && ui.input(|i| i.key_pressed(Key::Enter))
                                {
                                    ornamento = Some(ajuste);
                                }
                                total += 1;
                            }
                        }
                        if total == 0 {
                            ui.weak("Prueba con otra palabra.");
                        }
                    });
                if ui.button("Cerrar").clicked() {
                    self.panel.buscar = false
                }
            });
            if let Some(ajustar) = ornamento {
                self.panel.buscar = false;
                if ajustar {
                    self.solicitar_ajuste(ctx)
                } else {
                    self.curva_nueva()
                }
            }
            if m.should_close() || elegir.is_some() {
                self.panel.buscar = false
            }
            if elegir.is_some() {
                *op = elegir
            }
        }
        if self.panel.exportar {
            let mut ext = None;
            let m=egui::Modal::new(egui::Id::unique("exportar-unica")).show(ctx,|ui|{
     ui.set_width(369.);
     encabezado(ui,"Exportar composición");
     ui.weak("Guarda el proyecto .recrear para conservar la edición completa.");
     ui.separator();
     ui.horizontal(|ui|{ui.label("Escala PNG");for k in [1.,2.,3.,4.]{ui.selectable_value(&mut self.exportacion,k,format!("{k}×"));}});
     let (w,h)=((self.obra.w as f32*self.exportacion) as usize,(self.obra.h as f32*self.exportacion) as usize);
     if ui.add_enabled(escena::revisar(w,h).is_ok(),Button::new(format!("PNG  ·  {w} × {h} px"))).clicked(){ext=Some("png")}
     if escena::revisar(w,h).is_err(){ui.weak("Reduce la escala. Máximo de 24 Mpx.");}
     if ui.button("PSD  ·  Capas de píxeles").clicked(){ext=Some("psd")}
     let conservar = super::pdf_vectorial::revisar_fusiones(&self.obra);
     if ui.add_enabled(conservar.is_ok(), Button::new("PDF  ·  Conservar curvas")).clicked(){ext=Some("pdf")}
     if let Err(aviso) = conservar { ui.weak(aviso); }
     if ui.button("PDF  ·  Composición en píxeles (300 ppp)").clicked(){ext=Some("pdf-imagen")}
     if ui.button("SVG  ·  Solo vectores y letras en curvas").clicked(){ext=Some("svg")}
     ui.small("El SVG omite fotos, fondo y efectos. La perspectiva requiere una salida de imagen.");
     ui.separator();
     if ui.button("Cancelar").clicked(){self.panel.exportar=false}
    });
            if m.should_close() || ext.is_some() {
                self.panel.exportar = false
            }
            if let Some(x) = ext {
                self.exportar(x)
            }
        }
    }
    pub(crate) fn editor(&mut self, ui: &mut Ui, e: &Entorno) -> Option<Orden> {
        let ctx = ui.ctx().clone();
        let mut op = None;
        self.atajos(&ctx, &mut op);
        self.cabecera(ui, e, &mut op);
        self.pie(ui, e, &mut op);
        let anterior = self.obra.clone();
        let i = self.indice;
        self.recibir_ajuste();
        if std::mem::take(&mut self.panel.insertar) {
            self.foto_nueva()
        }
        if !ctx.egui_wants_keyboard_input() && !self.panel.buscar && !self.panel.exportar {
            let pulse = |key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key));
            if pulse(Key::V) {
                self.mover()
            }
            if pulse(Key::H) {
                self.mover();
                self.mano = true
            }
            if pulse(Key::T) {
                self.texto_nuevo()
            }
            if pulse(Key::P) {
                self.pluma_nueva()
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::G)) {
                self.solicitar_ajuste(&ctx);
            } else if pulse(Key::G) {
                self.curva_nueva()
            }
            if pulse(Key::M) {
                self.decoracion(false)
            }
            if pulse(Key::B) && self.foto_activa() {
                self.mover();
                self.retocar = true
            }
            if pulse(Key::Delete) {
                self.quitar()
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::D)) {
                self.duplicar()
            }
        }
        if !self.solo {
            self.herramientas(ui, &mut op);
            self.inspector(ui, &mut op);
        }
        let fondo = if ui.visuals().dark_mode {
            Color32::from_rgb(20, 21, 25)
        } else {
            Color32::from_rgb(233, 235, 239)
        };
        egui::CentralPanel::default()
            .frame(Frame::new().fill(fondo))
            .show(ui, |ui| self.lienzo(ui));
        self.ventanas(&ctx, &mut op);
        if self.sin_efectos && i != self.indice {
            self.revision += 1
        }
        self.registrar(
            anterior,
            i,
            ctx.input(|s| s.pointer.primary_down()) || ctx.egui_wants_keyboard_input(),
        );
        if self.dibujada != self.revision {
            ctx.request_repaint_after(std::time::Duration::from_millis(25))
        }
        op
    }
    #[cfg(test)]
    pub(super) fn ui(&mut self, ui: &mut Ui) -> bool {
        self.editor(ui, &Entorno::default());
        false
    }
}
