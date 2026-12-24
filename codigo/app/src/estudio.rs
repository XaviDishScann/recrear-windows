//! El Estudio en la ventana (fase 7): editar la recreación como en un editor de imágenes, con una interfaz nueva y mínima.
//!
//! - Arriba, herramientas y acciones. Abajo, zoom y la comparación exacta con el original.
//! - El lienzo ocupa el resto. Rueda: acercar o alejar alrededor del puntero. Arrastrar con el botón central o con la barra
//!   espaciadora: mover la vista (sin barras de desplazamiento). Teclas 0 (ajustar), 1 (100 %), + y −. Clic en el porcentaje:
//!   ajustar; doble clic: escribirlo.
//! - Elegir: clic en una pieza (Mayús: añade), arrastrarla, flechas (Mayús: 10), Supr para borrar, Esc para soltar; arrastrar
//!   desde un sitio vacío elige lo que quede entero dentro del recuadro (Mayús: lo añade). Doble clic en
//!   un texto del documento: escribir en él (lo de detrás de las letras viejas se reconstruye al parar de escribir).
//! - Texto: clic en un sitio vacío para un texto nuevo; Esc para terminar (si se queda vacío, se descarta).
//! - Cuando hay algo elegido, a la derecha: su sitio (x, y), su color y Borrar; si es un texto, además su texto entero, la
//!   fuente (con buscador), el grosor, la cursiva, el tamaño, el ancho y el interletraje, que cambian al momento.
//! - Ctrl+C, Ctrl+X y Ctrl+V: copiar, cortar y pegar lo elegido (un texto copiado de otro programa se pega como texto nuevo
//!   con el estilo del texto elegido). Ctrl+D: duplicar. Cuentagotas (I): el color exacto del Original para lo elegido.
//! - Alinear entre sí o con el lienzo. Desde tres elementos se pueden igualar los huecos o las distancias entre
//!   centros. Una zona borrada se mueve entera.
//! - Buscar y reemplazar (Ctrl+F) en todos los textos: ir de uno a otro (Intro), cambiar el elegido o todos de una vez
//!   (un solo deshacer); sin «Aa», sin distinguir mayúsculas y minúsculas.
//! - Borrar zona (E): arrastrar un rectángulo (un sello, una firma, una mancha) y se rellena con lo de alrededor, como el
//!   relleno según el contenido de Photoshop; el relleno se elige entero con un clic y se mueve, se borra o se deshace.
//!
//! Lo pinta y lo mide `recrear_estudio` por zonas; aquí solo se sube a la GPU la zona que cambió.
mod divisor;
mod identificador;
mod inspector_fino;
mod revision;
mod lupa;
mod superficie;

use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, StrokeKind};
use recrear_estudio::{Estudio, Ref};

#[derive(Clone, Copy, PartialEq, Debug)]
#[derive(serde::Serialize,serde::Deserialize)]
pub enum Herramienta { Elegir, Texto, Cuentagotas, Borrar }

pub enum Accion { Nada, Listo, Cancelar, UsarTexto }

enum Arrastre { Vista { desde: Pos2, vb: (f64, f64) }, Mover { desde: (f64, f64), ini: Vec<(Ref, f64, f64)>, movido: bool }, Zona { desde: (f64, f64), hasta: (f64, f64) }, Marco { desde: (f64, f64), hasta: (f64, f64), mayus: bool } }

#[derive(serde::Serialize,serde::Deserialize)]
#[serde(default)]
pub struct Vista {
    pub herramienta: Herramienta,
    /// Puntos lógicos por píxel de escena. La escala física es k × densidad.
    pub k: f64,
    densidad: f64,
    pub vb: (f64, f64),
    #[serde(skip)]
    lienzo: Rect,
    ajustado: bool,
    #[serde(skip)]
    tex: Option<superficie::Superficie>,
    divisor: divisor::Divisor,
    revision: revision::Revision,
    #[serde(skip)]
    arrastre: Option<Arrastre>,
    #[serde(skip)]
    espacio: bool,
    #[serde(skip)]
    escribiendo_pct: Option<String>,
    #[serde(skip)]
    ultima_tecla: std::time::Instant,
    color_txt: String,
    /// cuánto tardó cada repintado tras un gesto (ms), para la prueba de rendimiento
    #[serde(skip)]
    pub tiempos: Vec<(String, f64)>,
    /// el texto del documento leyéndose en segundo plano (rueda en la barra), leído con cambios ya hechos en el Estudio
    /// (botón para pasar a él) y una nota corta de cómo fue
    #[serde(skip)]
    pub leyendo: bool,
    #[serde(skip)]
    pub texto_listo: bool,
    #[serde(skip)]
    pub nota: String,
    /// el inspector de texto: lo que se busca en la lista de fuentes y el texto de la caja elegida mientras se escribe
    buscar_fuente: String,
    solo_instaladas: bool,
    paso_px: f64,
    texto_caja: Option<(usize, String)>,
    // Solo hay selección guardada si el inspector estaba editando un borrador.
    cursor_caja: Option<(usize, usize)>,
    #[serde(skip)]
    campo_caja_activo: bool,
    /// la nota que se enseña abajo y desde cuándo
    #[serde(skip)]
    nota_vista: String,
    #[serde(skip)]
    nota_desde: Option<std::time::Instant>,
    /// buscar y reemplazar (Ctrl+F): lo que se busca, por qué se cambia, si distingue mayúsculas y por cuál va
    pub buscar: Option<Busqueda>,
    #[serde(skip)]
    al_lienzo: bool,
    #[serde(skip)]
    identificador: Option<identificador::Identificador>,
    lupa: lupa::Lupa,
    pub(crate) fuentes_pdf: Vec<String>,
}

#[derive(Default, Clone)]
#[derive(serde::Serialize,serde::Deserialize)]
pub struct Busqueda { pub q: String, pub por: String, pub exacto: bool, pub i: usize, foco: bool }

impl Default for Vista {
    fn default() -> Self {
        Vista { herramienta: Herramienta::Elegir, k: 1.0, densidad: 1.0, vb: (0.0, 0.0), lienzo: Rect::NOTHING, ajustado: false, tex: None, divisor: Default::default(), revision: Default::default(), arrastre: None, espacio: false,
            paso_px: 1.0,
            escribiendo_pct: None, ultima_tecla: std::time::Instant::now(), color_txt: String::new(), tiempos: vec![], leyendo: false, texto_listo: false, nota: String::new(), buscar_fuente: String::new(), solo_instaladas: false, texto_caja: None, cursor_caja: None, campo_caja_activo: false, buscar: None, al_lienzo: false, identificador: None, lupa: lupa::Lupa::default(), fuentes_pdf: Vec::new(), nota_vista: String::new(), nota_desde: None }
    }
}

/// El nombre de un grosor como lo dicen los programas de diseño, con su número.
pub fn nombre_grosor(w: u16) -> String {
    let n = match w { 0..=149 => "Fina", 150..=249 => "Extraligera", 250..=349 => "Ligera", 350..=449 => "Normal", 450..=549 => "Media", 550..=649 => "Seminegrita", 650..=749 => "Negrita", 750..=849 => "Extranegrita", _ => "Negra" };
    format!("{n} ({w})")
}

/// «250 %» como lo escribe la app web: entero desde el 10 %, con un decimal por debajo.
pub fn pct_zoom(k: f64) -> String { let z = k * 100.0; if z >= 10.0 { format!("{} %", z.round() as i64) } else { format!("{} %", ((z * 10.0).round() / 10.0).to_string().replace('.', ",")) } }

impl Vista {
    pub fn lienzo(&self) -> Rect { self.lienzo }
    /// La escena del Estudio se cambió por otra del mismo tamaño (la del texto leído): se sube entera y se suelta lo que se
    /// arrastraba; el zoom y el sitio de la vista se quedan.
    pub fn escena_nueva(&mut self) {
        self.tex = None; self.divisor.nueva_escena(); self.arrastre = None; self.revision.pendiente = true; self.revision.cancelar_trazo();
        self.texto_caja = None; self.cursor_caja = None; self.campo_caja_activo = false; self.color_txt.clear(); self.buscar = None;
    }
    fn a_escena(&self, p: Pos2) -> (f64, f64) { (self.vb.0 + (p.x - self.lienzo.left()) as f64 / self.k, self.vb.1 + (p.y - self.lienzo.top()) as f64 / self.k) }
    pub fn a_pantalla(&self, x: f64, y: f64) -> Pos2 { Pos2::new(self.lienzo.left() + ((x - self.vb.0) * self.k) as f32, self.lienzo.top() + ((y - self.vb.1) * self.k) as f32) }
    /// Ajustar (edFit): la imagen entera con un 6 % de margen.
    pub fn ajustar(&mut self, w: f64, h: f64) {
        (self.k, self.vb) = self.encaje(w, h);
    }
    fn encaje(&self, w: f64, h: f64) -> (f64, (f64, f64)) {
        let m = 0.06; let (vw, vh) = (w * (1.0 + 2.0 * m), h * (1.0 + 2.0 * m));
        let (cw, ch) = (self.lienzo.width().max(1.0) as f64, self.lienzo.height().max(1.0) as f64);
        let k = (cw / vw).min(ch / vh);
        (k, (w / 2.0 - cw / k / 2.0, h / 2.0 - ch / k / 2.0))
    }
    /// edZoom: multiplica el zoom por f alrededor de un punto de la escena (por defecto, el centro de la vista).
    pub fn zoom(&mut self, f: f64, en: Option<(f64, f64)>) {
        let fisico = self.k * self.densidad;
        let f = f.clamp(0.01 / fisico, 64.0 / fisico);
        let (cw, ch) = (self.lienzo.width() as f64, self.lienzo.height() as f64);
        let (ax, ay) = en.unwrap_or((self.vb.0 + cw / self.k / 2.0, self.vb.1 + ch / self.k / 2.0));
        self.vb = (ax - (ax - self.vb.0) / f, ay - (ay - self.vb.1) / f); self.k *= f;
    }
    // A 1× las fronteras de los texeles deben coincidir con las de la pantalla.
    // El ajuste también se aplica a la transformación de puntero y selección.
    fn alinear_uno_a_uno(&mut self) {
        let d = self.densidad;
        if (self.k * d - 1.0).abs() > 1e-9 { return; }
        let x = f64::from(self.lienzo.left()) * d;
        let y = f64::from(self.lienzo.top()) * d;
        self.vb = (x - (x - self.vb.0).round(), y - (y - self.vb.1).round());
    }
    /// Repinta lo que cambió y anota cuánto tardó (para la prueba de rendimiento).
    fn repintar(&mut self, est: &mut Estudio, que: &str) {
        let t = std::time::Instant::now(); est.repintar();
        self.tiempos.push((que.into(), t.elapsed().as_secs_f64() * 1000.0)); if self.tiempos.len() > 4000 { self.tiempos.drain(..1000); }
    }

    /// Las acciones de edición siguen a la vista aunque cambie la cifra de píxeles.
    fn barra(&mut self, ui: &mut egui::Ui, est: &mut Estudio, acento: Color32) -> Accion {
        let mut acc = Accion::Nada;
        let compacta = ui.available_width() < 1060.0;
        ui.spacing_mut().button_padding = egui::vec2(8.0, 5.0);
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 5.0);
        ui.horizontal_wrapped(|ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            if ui.button("Cancelar").on_hover_text("Descartar los cambios desde la última vez que pulsaste Listo").clicked() {
                acc = Accion::Cancelar;
            }
            let herramientas = [
                (Herramienta::Elegir, "Elegir", "Elegir y mover (V). Mayús añade o quita elementos."),
                (Herramienta::Texto, "Texto", "Escribir donde pulses (T)"),
                (Herramienta::Cuentagotas, "Cuentagotas", "Tomar el color del original y aplicarlo a la selección (I)"),
                (Herramienta::Borrar, "Borrar zona", "Arrastrar para borrar y rellenar con el fondo (E)"),
            ];
            let previa = self.herramienta;
            let mut botones = |ui: &mut egui::Ui| {
                for (h, nombre, ayuda) in herramientas {
                    ui.selectable_value(&mut self.herramienta, h, nombre).on_hover_text(ayuda);
                }
            };
            if compacta {
                let nombre = herramientas.iter().find(|v| v.0 == previa).unwrap().1;
                egui::ComboBox::from_id_salt("herramienta").width(128.0).selected_text(nombre).show_ui(ui, botones).response.accessible_name("Herramienta");
            } else {
                ui.separator();
                botones(ui);
            }
            if previa != self.herramienta { est.terminar_texto(); self.revision.cancelar_trazo(); }
            ui.separator();
            if ui.add_enabled(!est.hist.is_empty(), egui::Button::new("Deshacer")).on_hover_text("Ctrl+Z").clicked() { est.deshacer(); }
            if ui.add_enabled(!est.fut.is_empty(), egui::Button::new("Rehacer")).on_hover_text("Ctrl+Y o Ctrl+Mayús+Z").clicked() { est.rehacer(); }
            if ui.selectable_label(self.buscar.is_some(), "Buscar").on_hover_text("Buscar y reemplazar (Ctrl+F)").clicked() {
                if self.buscar.is_some() { self.buscar = None; } else { self.abrir_busqueda(est); }
            }
            if ui.selectable_label(self.divisor.activo, "Comparar")
                .on_hover_text("Original a la izquierda y edición a la derecha (C). Arrastra la línea y usa la rueda para ampliar. Doble clic en la línea para centrarla.")
                .clicked() {
                self.comparar(!self.divisor.activo);
            }
            self.boton_zonas(ui);
            if est.sel.is_empty() || est.tx.is_some() { self.boton_fuente(ui, est); }
            let listo = egui::Button::new(RichText::new("Listo").color(Color32::WHITE))
                .fill(acento).min_size(egui::vec2(84.0, 30.0)).corner_radius(15);
            let r = if ui.available_size_before_wrap().x >= 88.0 {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.add(listo)).inner
            } else { ui.add(listo) };
            if r.on_hover_text("Aplicar los cambios y volver a la recreación. Ctrl+S también exporta el SVG.").clicked() {
                acc = Accion::Listo;
            }
        });
        acc
    }

    /// Zoom y comparación en una franja independiente. La cuenta corresponde al lienzo que se está viendo.
    fn estado(&mut self, ui: &mut egui::Ui, est: &mut Estudio) -> Accion {
        let mut acc = Accion::Nada;
        ui.spacing_mut().button_padding = egui::vec2(7.0, 4.0);
        ui.horizontal_wrapped(|ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            if ui.button("−").on_hover_text("Alejar (−)").clicked() { self.zoom(1.0 / 1.25, None); }
            let fisico = self.k * self.densidad;
            match self.escribiendo_pct.as_mut() {
                Some(txt) => {
                    let r = ui.add(egui::TextEdit::singleline(txt).desired_width(56.0).id_salt("zoom_escrito")).accessible_name("Zoom en porcentaje");
                    if r.lost_focus() {
                        if !ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                            if let Ok(v) = txt.trim().trim_end_matches('%').trim().replace(',', ".").parse::<f64>() {
                                if v.is_finite() && v > 0.0 { self.zoom(v / 100.0 / fisico, None); }
                            }
                        }
                        self.escribiendo_pct = None;
                    } else if !r.has_focus() { r.request_focus(); }
                }
                None => {
                    let r = ui.add(egui::Button::new(pct_zoom(fisico)).min_size(egui::vec2(64.0, 0.0))).on_hover_text("Clic para ajustar (0). Doble clic para escribir el zoom. Pulsa 1 para ver un píxel de pantalla por cada píxel del lienzo.");
                    if r.double_clicked() { self.escribiendo_pct = Some(format!("{}", (fisico * 100.0).round())); }
                    else if r.clicked() { self.ajustar(est.sc.w, est.sc.h); }
                }
            }
            if ui.button("+").on_hover_text("Acercar (+)").clicked() { self.zoom(1.25, None); }
            ui.separator();
            ui.toggle_value(&mut self.lupa.activa, "Lupa").on_hover_text("Comparar píxeles del original y la edición (L). F fija el punto.");
            let n = est.lienzo.n_malo;
            let txt = if n == 0 { format!("0 diferencias a {} × {} px", est.lienzo.w, est.lienzo.h) } else { format!("Coincide {} %  ·  {} px distintos", crate::app::pct(est.lienzo.pct()), crate::app::miles(n)) };
            ui.label(RichText::new(txt).size(13.0).color(if n == 0 { Color32::from_rgb(0x16, 0xA3, 0x4A) } else { ui.visuals().text_color() }))
                .on_hover_text("Comparación píxel a píxel del lienzo con el original. Las ediciones también cuentan.");
            if self.leyendo {
                ui.spinner();
                ui.label(RichText::new("Leyendo el texto…").weak()).on_hover_text("Cuando termine, un clic elegirá toda la línea y un doble clic permitirá editarla.");
            } else if self.texto_listo {
                ui.menu_button("Usar el texto leído", |ui| {
                    ui.set_max_width(238.0);
                    ui.label("Se perderán los cambios hechos en el Estudio, incluidos los ya aplicados.").on_hover_text("El texto se leyó en el original.");
                    if ui.button("Descartar cambios y usar el texto").clicked() { acc = Accion::UsarTexto; ui.close(); }
                });
            }
        });
        self.lupa(ui, est);
        acc
    }

    fn abrir_busqueda(&mut self, est: &mut Estudio) {
        est.terminar_texto();
        self.buscar.get_or_insert_with(Busqueda::default).foco = false;
    }

    /// Lleva la vista a una caja de la escena (centrada, con el zoom que haya).
    fn ir_a(&mut self, c: [f64; 4]) {
        let (cw, ch) = (self.lienzo.width() as f64, self.lienzo.height() as f64);
        self.vb = (c[0] + c[2] / 2.0 - cw / self.k / 2.0, c[1] + c[3] / 2.0 - ch / self.k / 2.0);
    }

    /// La fila de buscar y reemplazar: en todos los textos, de arriba abajo.
    fn barra_buscar(&mut self, ui: &mut egui::Ui, est: &mut Estudio) {
        let mut b = self.buscar.take().unwrap_or_default();
        let mut cerrar = false;
        ui.horizontal_wrapped(|ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            ui.label("Texto");
            let r = ui.add(egui::TextEdit::singleline(&mut b.q).desired_width(170.0).id(egui::Id::unique("buscar_q"))).accessible_name("Texto que buscar");
            if !b.foco { r.request_focus(); b.foco = true; }
            ui.label("cambiar por");
            let por = ui.add(egui::TextEdit::singleline(&mut b.por).desired_width(170.0).id(egui::Id::unique("buscar_por"))).accessible_name("Texto de reemplazo");
            let aa = ui.toggle_value(&mut b.exacto, "Aa").on_hover_text("Distinguir mayúsculas y minúsculas");
            if r.changed() || aa.changed() { b.i = 0; }
            let hay = est.buscar(&b.q, b.exacto);
            if b.i >= hay.len() { b.i = 0; }
            let ir = |v: &mut Vista, est: &mut Estudio, k: usize| { if let Some(&i) = hay.get(k) { est.sel = vec![Ref::C(i)]; if let Some(c) = est.caja_sel() { v.ir_a(c); } } };
            let intro = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.add_enabled(!hay.is_empty(), egui::Button::new("◀")).on_hover_text("Anterior").clicked() { b.i = (b.i + hay.len() - 1) % hay.len(); ir(self, est, b.i); }
            if ui.add_enabled(!hay.is_empty(), egui::Button::new("▶")).on_hover_text("Siguiente (Intro)").clicked() || (intro && !hay.is_empty()) {
                if est.sel.first().map_or(false, |r| *r == Ref::C(hay[b.i])) { b.i = (b.i + 1) % hay.len(); }
                ir(self, est, b.i); if intro { r.request_focus(); }
            }
            ui.label(RichText::new(if b.q.is_empty() { String::new() } else if hay.is_empty() { "ninguno".into() } else { format!("{} de {}", b.i + 1, hay.len()) }).weak());
            let actual = hay.get(b.i).copied().filter(|&i| est.sel.first() == Some(&Ref::C(i)));
            if ui.add_enabled(actual.is_some(), egui::Button::new("Cambiar")).on_hover_text("Solo en el texto elegido").clicked() {
                let n = est.reemplazar(&b.q, &b.por, b.exacto, actual); self.nota = format!("Cambiado {n} vez(es) en el texto elegido.");
            }
            if ui.add_enabled(!hay.is_empty(), egui::Button::new("Cambiar todos")).on_hover_text("En todos los textos, de una vez (Ctrl+Z lo deshace entero)").clicked() {
                let n = est.reemplazar(&b.q, &b.por, b.exacto, None); self.nota = format!("Cambiado {n} vez(es) en {} textos.", hay.len());
            }
            if ui.button("×").on_hover_text("Cerrar (Esc)").clicked() || ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                r.surrender_focus(); por.surrender_focus(); cerrar = true;
            }
        });
        if !cerrar { self.buscar = Some(b); }
    }

    /// El panel de lo elegido: sitio, color y Borrar; con textos, su texto y su estilo.
    fn inspector(&mut self, ui: &mut egui::Ui, est: &mut Estudio) {
        let Some(c) = est.caja_sel() else { return };
        let cajas: Vec<usize> = est.sel.iter().filter_map(|r| if let Ref::C(i) = r { Some(*i) } else { None }).collect();
        let unidades = est.unidades_seleccionadas();
        let titulo = if est.sel.len() == 1 { match est.sel[0] { Ref::P(_) => "Pieza".to_string(), Ref::C(_) => "Texto".to_string() } }
            else if cajas.len() == est.sel.len() { format!("{} textos", cajas.len()) } else if unidades == 1 { "Zona de relleno".into() } else { format!("{unidades} elementos") };
        ui.label(RichText::new(titulo).strong().size(16.0));
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 5.0);
        ui.spacing_mut().button_padding = egui::vec2(7.0, 5.0);
        self.boton_fuente(ui, est);
        if cajas.len() == est.sel.len() { self.inspector_texto(ui, est, &cajas); ui.separator(); }
        self.posicion_precisa(ui, est, c);
        let fill = match est.sel[0] { Ref::P(i) => est.sc.piezas[i].fill.clone(), Ref::C(i) => est.sc.cajas[i].fill.clone() };
        if self.color_txt.is_empty() && !ui.memory(|m| m.has_focus(egui::Id::unique("color_hex"))) { self.color_txt = fill.clone(); }
        ui.horizontal(|ui| {
            ui.label("Color");
            let v = u32::from_str_radix(fill.get(1..7).unwrap_or("000000"), 16).unwrap_or(0);
            let mut rgb = [(v >> 16) as u8, (v >> 8) as u8, v as u8];
            if ui.color_edit_button_srgb(&mut rgb).accessible_name("Elegir color").changed() { est.color(&format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])); }
            let r = ui.add(egui::TextEdit::singleline(&mut self.color_txt).desired_width(84.0).id(egui::Id::unique("color_hex"))).accessible_name("Color hexadecimal");
            if r.lost_focus() && !ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                let t = self.color_txt.trim().to_uppercase();
                if t.len() == 7 && t.starts_with('#') && t[1..].chars().all(|c| c.is_ascii_hexdigit()) {
                    if t != fill.to_uppercase() { est.color(&t); }
                } else { self.nota = "Usa un color hexadecimal como #3478BD.".into(); self.color_txt = fill; }
            } else if !r.has_focus() && self.color_txt != fill { self.color_txt = fill; ui.ctx().request_repaint(); }
        });
        ui.horizontal(|ui| {
            if ui.button("Duplicar").on_hover_text("Ctrl+D").clicked() { est.duplicar(); }
            if ui.button("Borrar").on_hover_text("Supr").clicked() { est.borrar(); }
        });
        if !est.sel.is_empty() { self.alineacion(ui, est, unidades); }
    }

    /// Las zonas de relleno cuentan como una unidad. Alinear con el lienzo conserva la composición del conjunto.
    fn alineacion(&mut self, ui: &mut egui::Ui, est: &mut Estudio, n: usize) {
        use recrear_estudio::Alinear as A;
        ui.separator();
        ui.spacing_mut().item_spacing.x = 4.0;
        ui.spacing_mut().button_padding = egui::vec2(6.0, 4.0);
        ui.horizontal(|ui| {
            ui.strong("Alinear");
            if n > 1 {
                ui.selectable_value(&mut self.al_lienzo, false, "Selección").on_hover_text("Alinear los elementos entre sí");
                ui.selectable_value(&mut self.al_lienzo, true, "Lienzo").on_hover_text("Mover todo el conjunto sin alterar sus distancias");
            } else { ui.weak("al lienzo"); }
        });
        let lienzo = n == 1 || self.al_lienzo;
        ui.horizontal(|ui| {
            // Seis pictogramas en dos grupos de tres, sin depender de caracteres de la fuente instalada.
            let ancho = ((ui.available_width() - 26.0) / 6.0).floor().max(24.0);
            ui.spacing_mut().interact_size.x = ancho;
            for (k, (accion, nombre)) in [
                (A::Izquierda, "Alinear a la izquierda"), (A::CentroH, "Centrar horizontalmente"), (A::Derecha, "Alinear a la derecha"),
                (A::Arriba, "Alinear arriba"), (A::CentroV, "Centrar verticalmente"), (A::Abajo, "Alinear abajo"),
            ].into_iter().enumerate() {
                if k == 3 { ui.add_space(6.0); }
                let r = ui.add(egui::Button::new("").min_size(egui::vec2(ancho, 30.0)));
                let r = r.accessible_name(nombre);
                let color = ui.style().interact(&r).fg_stroke.color;
                let punto = |x: f32, y: f32| r.rect.center() + if k < 3 { egui::vec2(x, y) } else { egui::vec2(y, x) };
                let lado = (k % 3) as f32 - 1.0;
                let eje = lado * 8.0;
                ui.painter().line_segment([punto(eje, -9.0), punto(eje, 9.0)], Stroke::new(1.3, color));
                for (largo, y) in [(13.0, -5.0), (8.0, 2.0)] {
                    let x = lado * (6.0 - largo / 2.0) - largo / 2.0;
                    ui.painter().rect_filled(Rect::from_two_pos(punto(x, y), punto(x + largo, y + 4.0)), 1, color);
                }
                let referencia = if lienzo { "Lienzo" } else { "Selección" };
                if r.on_hover_text(format!("{nombre} · {referencia}")).clicked() {
                    if lienzo { est.alinear_lienzo(accion); } else { est.alinear(accion); }
                }
            }
        });
        if n >= 2 {
            ui.horizontal(|ui| {
                ui.strong("Repartir");
                if n < 3 { ui.weak("Desde 3 elementos"); }
            });
            for (nombre, h, v) in [("Huecos", A::RepartirH, A::RepartirV), ("Centros", A::CentrosH, A::CentrosV)] {
                ui.horizontal(|ui| {
                    ui.add_sized([57.0, 24.0], egui::Label::new(RichText::new(nombre).size(13.0)));
                    for (direccion, accion) in [("Horizontal", h), ("Vertical", v)] {
                        let r = ui.add_enabled(n >= 3, egui::Button::new(RichText::new(direccion).size(12.5)).min_size(egui::vec2(78.0, 26.0)));
                        let ayuda = format!("{nombre} iguales en {}", direccion.to_lowercase());
                        let r = r.accessible_name(&ayuda);
                        if r.on_hover_text(format!("{ayuda}. Los extremos quedan fijos."))
                            .on_disabled_hover_text("Selecciona al menos tres elementos con Mayús y clic.").clicked() {
                            est.alinear(accion);
                        }
                    }
                });
            }
        }
    }

    /// Los textos elegidos: el texto entero (si es uno) y su estilo, que cambian al momento. Una línea del documento pasa
    /// a ser texto al primer cambio (sus letras se esconden y lo de detrás se reconstruye).
    fn inspector_texto(&mut self, ui: &mut egui::Ui, est: &mut Estudio, cajas: &[usize]) {
        let Some(fu) = est.cat.clone() else { return }; let cat = fu.cat();
        let i = cajas[0]; let e = est.sc.cajas[i].clone();
        if cajas.len() == 1 {
            if self.texto_caja.as_ref().is_none_or(|(k, _)| *k != i) {
                self.texto_caja = Some((i, e.plain()));
                self.cursor_caja = None;
                self.campo_caja_activo = false;
            }
            let (_, buf) = self.texto_caja.as_mut().unwrap();
            let id = egui::Id::unique("texto_caja");
            // En una sesión nueva egui aún no sabe a qué campo dar el foco. Restituir
            // la selección antes del primer fotograma evita sobrescribir el borrador.
            let restaurar = !self.campo_caja_activo && self.cursor_caja.is_some() && est.tx.is_none();
            if restaurar && let Some((a, b)) = self.cursor_caja {
                use egui::text::{CCursor, CCursorRange};
                let n = buf.chars().count();
                let mut estado = egui::text_edit::TextEditState::default();
                estado.cursor.set_char_range(Some(CCursorRange {
                    primary: CCursor::new(a.min(n)), secondary: CCursor::new(b.min(n)), h_pos: None,
                }));
                estado.store(ui.ctx(), id);
                ui.memory_mut(|m| m.request_focus(id));
            }
            let varias = buf.contains('\n');
            let te = if varias { egui::TextEdit::multiline(buf) } else { egui::TextEdit::singleline(buf) };
            let r = ui.add(te.desired_width(f32::INFINITY).id(id).hint_text("Texto")).accessible_name("Contenido del texto")
                .on_hover_text("El texto entero: escribe y pulsa Intro (o sal del campo). También con doble clic en el lienzo.");
            self.campo_caja_activo = r.has_focus();
            if self.campo_caja_activo {
                self.cursor_caja = egui::TextEdit::load_state(ui.ctx(), id)
                    .and_then(|s| s.cursor.char_range())
                    .map(|c| (c.primary.index.0, c.secondary.index.0))
                    .or_else(|| { let n = buf.chars().count(); Some((n,n)) });
            } else if !restaurar {
                self.cursor_caja = None;
            }
            if !r.has_focus() && !restaurar && *buf != e.plain() {
                if r.lost_focus() && !ui.input(|i| i.key_pressed(egui::Key::Escape)) { est.poner_texto(i, buf); }
                *buf = est.sc.cajas[i].plain();
                ui.ctx().request_repaint();
            }
        }
        let mut c = recrear_estudio::Estilo::default();
        ui.horizontal(|ui| {
            ui.label("Fuente");
            let r = egui::ComboBox::from_id_salt("fuente").selected_text(if cajas.iter().all(|&k| est.sc.cajas[k].font == e.font) { e.font.clone() } else { "(varias)".into() })
                .width(ui.available_width()).truncate().height(360.0)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show_ui(ui, |ui| {
                    let b = ui.add(egui::TextEdit::singleline(&mut self.buscar_fuente).hint_text("Buscar").desired_width(160.0));
                    if !b.has_focus() && self.buscar_fuente.is_empty() { b.request_focus(); }
                    let instaladas = cat.familias.iter().filter(|f| f.instalada()).count();
                    ui.checkbox(&mut self.solo_instaladas, format!("Solo instaladas ({instaladas})"));
                    ui.separator();
                    let q = self.buscar_fuente.trim().to_lowercase();
                    let mut opciones = Vec::new();
                    for f in cat.familias.iter().filter(|f| !self.solo_instaladas || f.instalada()) {
                        if q.is_empty() || f.nombre.to_lowercase().contains(&q) {
                            opciones.push((f.nombre.as_str(), f, None));
                        }
                        // Las familias de Windows pueden tener nombres de estilo reconocibles
                        // como Arial Black o Segoe UI Semibold.
                        if !q.is_empty() {
                            for (alias, w, it) in &f.nombres_estilo {
                                if alias.to_lowercase().contains(&q) {
                                    opciones.push((alias.as_str(), f, Some((*w, *it))));
                                }
                            }
                        }
                    }
                    opciones.sort_by_cached_key(|(n, _, _)| n.to_lowercase());
                    if opciones.is_empty() { ui.weak("Sin coincidencias"); }
                    for (nombre, f, estilo) in opciones {
                        let activo = f.nombre == e.font && estilo.is_none_or(|(w, it)| e.wt == w && e.it == it);
                        let etiqueta = match estilo {
                            Some((_, true)) => format!("{nombre} · cursiva"),
                            _ => nombre.to_owned(),
                        };
                        if ui.selectable_label(activo, etiqueta).clicked() {
                            c.font = Some(f.nombre.clone());
                            if let Some((w, it)) = estilo { c.wt = Some(w); c.it = Some(it); }
                            else if f.pesos.is_empty() || f.pesos_it.is_empty() { c.it = Some(f.pesos.is_empty()); }
                            ui.close();
                        }
                    }
                });
            if r.response.accessible_name("Familia tipográfica").clicked() { self.buscar_fuente.clear(); }
        });
        if cajas.iter().any(|&k| est.sc.cajas[k].is_doc) {
            // El ajuste local mide cuánto se parece el dibujo. No mide la probabilidad de identificar la familia.
            let revisar = cajas.iter().any(|&k| {
                let c = &est.sc.cajas[k];
                c.is_doc && c.sem.source != "pdf" && c.sem.font_match < 0.25
            });
            if revisar {
                ui.colored_label(ui.visuals().warn_fg_color, "Revisar fuente · ajuste visual bajo")
                    .on_hover_text("El ajuste inicial fue bajo. Compara el recorte original antes de elegir una familia.");
            } else {
                ui.weak("Fuente de edición · puede ser una sustituta.")
                    .on_hover_text("Distintas familias pueden producir las mismas formas. Usa Identificar fuente para comparar.");
            }
        }
        if let Some(fam) = cat.familia(&e.font) {
            let mut ws: Vec<u16> = fam.pesos.iter().chain(fam.pesos_it.iter()).copied().collect(); ws.sort(); ws.dedup();
            let rango = fam.rango_variable(e.it);
            let (min, max) = (1.0, 1000.0);
            let mut peso = e.peso();
            ui.horizontal(|ui| {
                ui.label("Estilo");
                let titulo = if e.peso_fino.is_some() { "Personalizado".into() } else { nombre_grosor(e.wt) };
                egui::ComboBox::from_id_salt("grosor").selected_text(titulo).width(ui.available_width()).truncate().show_ui(ui, |ui| {
                    for w in ws {
                        if ui.selectable_label(e.peso_fino.is_none() && w == e.wt, nombre_grosor(w)).clicked() { c.wt = Some(w); }
                    }
                }).response.accessible_name("Estilos de grosor");
            });
            ui.push_id(("peso_preciso", i), |ui| {
                ui.horizontal(|ui| {
                    ui.label("Grosor");
                    let menos = ui.add_enabled(peso > min, egui::Button::new("−")).accessible_name("Reducir una unidad").clicked();
                    let campo = ui.add(egui::DragValue::new(&mut peso).speed(0.25).range(min..=max)
                        .clamp_existing_to_range(false).fixed_decimals(2).update_while_editing(false)
                        .custom_formatter(|v, _| format!("{v:.2}").replace('.', ","))
                        .custom_parser(|s| s.trim().replace(',', ".").parse::<f64>().ok().filter(|p| p.is_finite())))
                        .accessible_name("Grosor personalizado")
                        .on_hover_text("Escribe 402, 405,35 o 701 y pulsa Intro. También puedes arrastrar el número.");
                    let mas = ui.add_enabled(peso < max, egui::Button::new("+")).accessible_name("Aumentar una unidad").clicked();
                    if menos || mas { peso = (peso + if mas { 1.0 } else { -1.0 }).clamp(min, max); }
                    if campo.changed() || menos || mas { c.peso = Some(peso); }
                });
                ui.spacing_mut().slider_width = ui.available_width();
                if ui.add(egui::Slider::new(&mut peso, min..=max).show_value(false).smart_aim(false)
                    .clamping(egui::SliderClamping::Edits).max_decimals(2)).accessible_name("Deslizar grosor").changed() {
                    c.peso = Some(peso);
                }
            });
            let origen = if fam.instalada() { "Instalada" } else if fam.licencia == "carpeta local" { "Carpeta local" } else if fam.src == 'g' { "Incluida" } else { "Documento" };
            if let Some((lo, hi)) = rango {
                ui.weak(format!("{origen} · eje {lo}–{hi}"));
            } else {
                ui.weak(format!("{origen} · fuente estática"));
            }
            if e.peso_fino.is_some() && let Some(cara) = fam.cara_precisa(e.peso(), e.it) && cara.ajuste_em() != 0.0 {
                ui.weak(format!("Aproximación geométrica · base {}", cara.wt))
                    .on_hover_text("Se adapta el contorno del estilo disponible más cercano. En una fuente variable se usa el extremo del eje como base si se supera su intervalo.");
            }
            if ui.add_enabled(cajas.len() == 1, egui::Button::new("Ajustar al original"))
                .on_hover_text("Estima el grosor comparando una línea con la imagen. Comprueba primero la familia, el tamaño y la posición.")
                .clicked() {
                match est.sugerir_peso(i) {
                    Ok(p) => { c.peso = Some(p); self.nota = format!("Grosor estimado {p:.2} · Ctrl+Z para deshacer").replace('.', ","); }
                    Err(m) => self.nota = m,
                }
            }
            let mut it = e.it;
            if ui.add_enabled(!fam.pesos_it.is_empty() && !fam.pesos.is_empty(), egui::Checkbox::new(&mut it, "Cursiva")).changed() { c.it = Some(it); }
        }
        egui::Grid::new("estilo_texto").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
            ui.label("Tamaño"); let mut s = e.size;
            if ui.add(egui::DragValue::new(&mut s).speed(0.25).range(1.0..=2000.0).clamp_existing_to_range(false).suffix(" px").max_decimals(3)).accessible_name("Tamaño de fuente").changed() { c.size = Some(s); }
            ui.end_row();
            ui.label("Ancho"); let mut k = (if e.esc > 0.0 { e.esc } else { 1.0 }) * 100.0;
            if ui.add(egui::DragValue::new(&mut k).speed(0.5).range(20.0..=500.0).clamp_existing_to_range(false).suffix(" %").max_decimals(1)).accessible_name("Escala horizontal").on_hover_text("Escala horizontal de la fuente").changed() { c.esc = Some(k / 100.0); }
            ui.end_row();
            ui.label("Interletraje"); let mut t = e.tracking;
            if ui.add(egui::DragValue::new(&mut t).speed(0.5).range(-500.0..=2000.0).clamp_existing_to_range(false).suffix(" ‰").max_decimals(2)).accessible_name("Interletraje en milésimas").on_hover_text("Espacio adicional en milésimas del tamaño de la fuente. A 20 px, 50 ‰ añade 1 px entre letras.").changed() { c.tracking = Some(t); }
            ui.end_row();
            ui.label("Palabras");
            let mut extra = e.ws;
            if ui.add(egui::DragValue::new(&mut extra).speed(0.025).range(-e.size..=3.0 * e.size)
                .clamp_existing_to_range(false).suffix(" px").max_decimals(3))
                .accessible_name("Separación adicional de palabras")
                .on_hover_text("Ajuste adicional por espacio. Al cambiarlo se desactiva la justificación automática de la caja.").changed() {
                c.ws = Some(extra);
            }
            ui.end_row();
        });
        if c != recrear_estudio::Estilo::default() { est.estilo(&c); }
    }

    /// El Estudio entero. Devuelve Listo o Cancelar cuando se pulsan.
    pub fn ui(&mut self, ui: &mut egui::Ui, est: &mut Estudio) -> Accion {
        let ctx = ui.ctx().clone();
        let densidad = f64::from(ctx.pixels_per_point());
        if densidad != self.densidad {
            let anterior = std::mem::replace(&mut self.densidad, densidad);
            if self.ajustado && (self.k, self.vb) != self.encaje(est.sc.w, est.sc.h) {
                self.zoom(anterior / densidad, None);
            }
        }
        let identificando = self.identificando();
        if identificando { self.ventana_fuente(&ctx, est); ui.disable(); }
        // En campos de entrada y menús, Esc cierra el control sin deshacer además la selección del lienzo.
        let en_campo = self.escribiendo_pct.is_some() || egui::Popup::is_any_open(&ctx)
            || ctx.memory(|m| m.focused().is_some());
        let acento = if ui.visuals().dark_mode { Color32::from_rgb(0x4F, 0x86, 0xF7) } else { Color32::from_rgb(0x25, 0x63, 0xEB) };
        let mut acc = Accion::Nada;
        egui::Panel::top("estudio_barra").frame(egui::Frame::new().fill(ui.visuals().panel_fill).inner_margin(egui::Margin::symmetric(12, 8))).show(ui, |ui| {
            acc = self.barra(ui, est, acento);
            self.panel_zonas(ui, est);
            if self.buscar.is_some() { ui.add_space(4.0); self.barra_buscar(ui, est); }
        });
        egui::Panel::bottom("estudio_estado").frame(egui::Frame::new().fill(ui.visuals().panel_fill).inner_margin(egui::Margin::symmetric(12, 6))).show(ui, |ui| {
            if let Accion::UsarTexto = self.estado(ui, est) { acc = Accion::UsarTexto; }
        });
        if !est.sel.is_empty() && est.tx.is_none() {
            egui::Panel::right("estudio_inspector").resizable(false).default_size(264.0).frame(egui::Frame::new().fill(ui.visuals().window_fill).inner_margin(egui::Margin::symmetric(12, 10))).show(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.inspector(ui, est));
            });
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(ui.visuals().extreme_bg_color)).show(ui, |ui| {
            let zona = ui.available_rect_before_wrap();
            // Conservar el ajuste al redimensionar la ventana o abrir paneles. Un zoom manual se mantiene.
            let conservar_ajuste = zona.size() != self.lienzo.size()
                && (self.k, self.vb) == self.encaje(est.sc.w, est.sc.h);
            self.lienzo = zona;
            if !self.ajustado || conservar_ajuste || self.k <= 0.0 { self.ajustar(est.sc.w, est.sc.h); self.ajustado = true; }
            let resp = ui.interact(zona, ui.scope_id().with("estudio_lienzo"), Sense::click_and_drag());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Canvas, true, "Lienzo del Estudio"));
            if !identificando && !self.identificando() {
                self.gestos(ui, &resp, est);
                if !en_campo && self.arrastre.is_none() && !self.divisor.arrastrando() { self.teclas(&ctx, est); } else if en_campo { self.espacio = false; }
            }
            // lo de detrás de un texto del documento, al parar de escribir
            if est.tx.as_ref().map_or(false, |t| t.fondo_pendiente) {
                if self.ultima_tecla.elapsed().as_millis() > 600 { est.fondo(); } else { ctx.request_repaint_after(std::time::Duration::from_millis(120)); }
            }
            self.repintar(est, "fotograma");
            self.medir_revision(&ctx, est);
            // El panel inferior se dibuja antes del lienzo. Refrescar las lecturas tras un cambio.
            if !est.lienzo.cambios.is_empty() { ctx.request_repaint(); }
            self.alinear_uno_a_uno();
            self.subir(&ctx, est);
            let p = ui.painter_at(zona);
            let img = Rect::from_min_max(self.a_pantalla(0.0, 0.0), self.a_pantalla(est.lienzo.w as f64, est.lienzo.h as f64));
            p.rect_filled(img, 0, Color32::WHITE);
            let visible = img.intersect(zona);
            let lado_editado = self.pintar_planos(&p, visible);
            p.rect_stroke(img.expand(0.5), 0, Stroke::new(1.0, ui.visuals().weak_text_color().gamma_multiply(0.3)), StrokeKind::Outside);
            // marcas: la caja de lo elegido; el cursor de inserción en la letra y línea actuales
            if !self.divisor.arrastrando() && let Some(c) = est.caja_sel() {
                let p = &lado_editado;
                let r = Rect::from_min_max(self.a_pantalla(c[0], c[1]), self.a_pantalla(c[0] + c[2], c[1] + c[3])).expand(2.0);
                p.rect_stroke(r, 0, Stroke::new(3.0, Color32::WHITE), StrokeKind::Middle); p.rect_stroke(r, 0, Stroke::new(1.5, Color32::from_rgb(0x11, 0x11, 0x11)), StrokeKind::Middle);
                if let Some([x0, y0, x1, y1]) = est.cursor_texto() {
                    let segmento = [self.a_pantalla(x0, y0), self.a_pantalla(x1, y1)];
                    p.line_segment(segmento, Stroke::new(3.0, Color32::WHITE));
                    p.line_segment(segmento, Stroke::new(1.5, acento));
                }
            }
            if let Some(Arrastre::Zona { desde, hasta }) = &self.arrastre {
                let r = Rect::from_two_pos(self.a_pantalla(desde.0, desde.1), self.a_pantalla(hasta.0, hasta.1));
                p.rect_filled(r, 0, Color32::from_rgba_unmultiplied(229, 36, 59, 40));
                p.rect_stroke(r, 0, Stroke::new(1.5, Color32::from_rgb(229, 36, 59)), StrokeKind::Middle);
            }
            if let Some(Arrastre::Marco { desde, hasta, .. }) = &self.arrastre {
                let r = Rect::from_two_pos(self.a_pantalla(desde.0, desde.1), self.a_pantalla(hasta.0, hasta.1));
                p.rect_filled(r, 0, acento.gamma_multiply(0.12));
                p.rect_stroke(r, 0, Stroke::new(1.0, acento), StrokeKind::Middle);
            }
            if let Some([x, y]) = self.punto_fijo() {
                let centro = self.a_pantalla(x as f64 + 0.5, y as f64 + 0.5);
                let radio = (self.k as f32 * 0.71 + 2.0).max(6.0);
                p.circle_stroke(centro, radio, Stroke::new(3.0, Color32::WHITE));
                p.circle_stroke(centro, radio, Stroke::new(1.5, Color32::BLACK));
            }
            // la nota (cómo fue leer el texto, borrar una zona, reemplazar), abajo a la izquierda durante 12 s
            if self.nota != self.nota_vista { self.nota_vista = self.nota.clone(); self.nota_desde = Some(std::time::Instant::now()); }
            if let (false, Some(t)) = (self.nota_vista.is_empty(), self.nota_desde) {
                if t.elapsed().as_secs_f32() < 12.0 {
                    let g = p.layout(self.nota_vista.clone(), egui::FontId::proportional(13.0), ui.visuals().text_color(), zona.width() - 40.0);
                    let r = Rect::from_min_size(Pos2::new(zona.left() + 12.0, zona.bottom() - 12.0 - g.size().y - 12.0), g.size() + egui::vec2(20.0, 12.0));
                    p.rect_filled(r, 8, ui.visuals().window_fill.gamma_multiply(0.95)); p.galley(r.min + egui::vec2(10.0, 6.0), g, ui.visuals().text_color());
                    ctx.request_repaint_after(std::time::Duration::from_millis(500));
                }
            }
            self.pintar_revision(&p, visible);
            self.divisor.pintar(&p, visible);
            let sobre_divisor = self.divisor.arrastrando() || (!self.espacio && self.arrastre.is_none()
                && resp.hover_pos().is_some_and(|p| self.divisor.sobre(visible, p)));
            let cursor = if self.revision.marcando() { egui::CursorIcon::Crosshair } else if sobre_divisor { egui::CursorIcon::ResizeHorizontal }
                else if self.espacio || matches!(self.arrastre, Some(Arrastre::Vista { .. })) { egui::CursorIcon::Grab } else if self.herramienta == Herramienta::Texto { egui::CursorIcon::Text }
                else if matches!(self.herramienta, Herramienta::Cuentagotas | Herramienta::Borrar) { egui::CursorIcon::Crosshair } else { egui::CursorIcon::Default };
            if resp.hovered() || self.divisor.arrastrando() { ctx.set_cursor_icon(cursor); }
        });
        acc
    }

    fn gestos(&mut self, ui: &egui::Ui, resp: &egui::Response, est: &mut Estudio) {
        let (rueda, ctrl, mayus, puntero, medio_pulsado, medio_suelto) = ui.input(|i| (i.smooth_scroll_delta.y, i.modifiers.command, i.modifiers.shift, i.pointer.hover_pos(),
            i.pointer.button_pressed(egui::PointerButton::Middle), i.pointer.button_released(egui::PointerButton::Middle)));
        // rueda: acercar o alejar alrededor del puntero (edZoom(exp(-deltaY·0,0015)))
        let sobre_lienzo = resp.hovered() || self.divisor.arrastrando();
        if sobre_lienzo && rueda != 0.0 { if let Some(p) = puntero { let f = (rueda as f64 * if ctrl { 0.01 } else { 0.0015 }).exp(); let at = self.a_escena(p); self.zoom(f, Some(at)); } }
        let z=ui.input(|i|i.zoom_delta());
        if z != 1.0 && sobre_lienzo { let at = puntero.map(|p| self.a_escena(p)); self.zoom(z as f64, at); }
        if !medio_pulsado && self.gesto_zona(ui, resp, est) { return; }
        if self.divisor.activo && self.arrastre.is_none() {
            let visible = Rect::from_min_max(self.a_pantalla(0., 0.),
                self.a_pantalla(est.lienzo.w as f64, est.lienzo.h as f64)).intersect(self.lienzo);
            if self.divisor.gesto(ui, resp, visible, self.espacio) { return; }
        }
        // vista: botón central o barra espaciadora
        if medio_pulsado && resp.hovered() { if let Some(p) = puntero { self.arrastre = Some(Arrastre::Vista { desde: p, vb: self.vb }); } }
        if self.arrastre.is_some() && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            match self.arrastre.take() {
                Some(Arrastre::Mover { .. }) => est.soltar(false),
                Some(Arrastre::Vista { vb, .. }) => self.vb = vb,
                _ => {}
            }
            return;
        }
        if resp.drag_started_by(egui::PointerButton::Primary) {
            // Al superar el umbral de arrastre el puntero puede haber salido ya de una pieza pequeña.
            if let Some(p0) = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos()) {
                if self.espacio { self.arrastre = Some(Arrastre::Vista { desde: p0, vb: self.vb }); }
                else if self.herramienta == Herramienta::Borrar { let pe = self.a_escena(p0); if est.tx.is_some() { est.terminar_texto(); } self.arrastre = Some(Arrastre::Zona { desde: pe, hasta: pe }); }
                else if self.herramienta == Herramienta::Elegir {
                    let pe = self.a_escena(p0);
                    // escribiendo: un clic fuera del texto termina
                    if est.tx.is_some() { est.terminar_texto(); }
                    let e = est.elegir_en(pe);
                    if let Some(r) = e { if !est.sel.contains(&r) { let g = est.grupo(r); if mayus { est.sel.extend(g); } else { est.sel = g; } } let ini = est.empezar_mover(); self.arrastre = Some(Arrastre::Mover { desde: pe, ini, movido: false }); }
                    else { if !mayus { est.sel.clear(); } self.arrastre = Some(Arrastre::Marco { desde: pe, hasta: pe, mayus }); }
                }
            }
        }
        if let (Some(p), Some(a)) = (puntero.or(resp.interact_pointer_pos()), self.arrastre.as_mut()) {
            match a {
                Arrastre::Vista { desde, vb } => { let d = p - *desde; self.vb = (vb.0 - d.x as f64 / self.k, vb.1 - d.y as f64 / self.k); }
                Arrastre::Mover { desde, ini, movido } => {
                    let pe = (self.vb.0 + (p.x - self.lienzo.left()) as f64 / self.k, self.vb.1 + (p.y - self.lienzo.top()) as f64 / self.k);
                    let (mx, my) = (pe.0 - desde.0, pe.1 - desde.1);
                    if *movido || (mx.abs() + my.abs()) * self.k >= 1.0 { *movido = true; est.mover(ini, mx, my); }
                }
                Arrastre::Zona { hasta, .. } | Arrastre::Marco { hasta, .. } => { *hasta = (self.vb.0 + (p.x - self.lienzo.left()) as f64 / self.k, self.vb.1 + (p.y - self.lienzo.top()) as f64 / self.k); }
            }
        }
        let suelto = resp.drag_stopped() || medio_suelto || (self.arrastre.is_some() && !ui.input(|i| i.pointer.any_down()));
        if suelto {
            match self.arrastre.take() {
                Some(Arrastre::Mover { movido, .. }) => { est.soltar(movido); self.repintar(est, "soltar"); }
                Some(Arrastre::Marco { desde, hasta, mayus }) => {
                    if ((hasta.0 - desde.0).abs() + (hasta.1 - desde.1).abs()) * self.k >= 4.0 {
                        let nuevos = est.elegir_zona([desde.0, desde.1, hasta.0, hasta.1]);
                        if mayus { for r in nuevos { if !est.sel.contains(&r) { est.sel.push(r); } } } else { est.sel = nuevos; }
                    }
                }
                Some(Arrastre::Zona { desde, hasta }) => {
                    let t0 = std::time::Instant::now(); let n = est.borrar_zona([desde.0, desde.1, hasta.0, hasta.1]);
                    self.tiempos.push(("borrar_zona".into(), t0.elapsed().as_secs_f64() * 1000.0)); self.repintar(est, "borrar_zona");
                    if n > 0 { self.nota = format!("Zona borrada y rellenada en {:.1} s: un clic la elige entera; Ctrl+Z la deshace.", t0.elapsed().as_secs_f64()); }
                }
                _ => {}
            }
        }
        // clic: elegir, o con la herramienta de texto, un texto nuevo
        if resp.clicked() {
            if let Some(p) = resp.interact_pointer_pos() {
                let pe = self.a_escena(p);
                match self.herramienta {
                    Herramienta::Elegir => { est.clic(pe, mayus); self.repintar(est, "clic"); }
                    Herramienta::Cuentagotas => { if let Some(hex) = est.lienzo.color_original(pe.0, pe.1) { self.color_txt = hex.clone(); if !est.sel.is_empty() { est.color(&hex); } } }
                    Herramienta::Borrar => {}
                    Herramienta::Texto => {
                        match est.elegir_en(pe) {
                            Some(Ref::C(i)) => {
                                let k = est.letra_en(i, pe);
                                est.editar_texto(i, k);
                            }
                            _ => { est.texto_nuevo(pe.0, pe.1); }
                        }
                    }
                }
            }
        }
        if self.herramienta == Herramienta::Elegir && resp.double_clicked() {
            // doble clic en un texto: escribir en él, con el cursor donde se pinchó
            if let Some(p) = resp.interact_pointer_pos() { let pe = self.a_escena(p); if let Some(Ref::C(i)) = est.elegir_en(pe) { let k = est.letra_en(i, pe); est.editar_texto(i, k); } }
        }
    }

    fn teclas(&mut self, ctx: &egui::Context, est: &mut Estudio) {
        if ctx.memory(|m| m.focused().is_some()) { self.espacio = false; return; }
        let ev: Vec<egui::Event> = ctx.input(|i| i.events.clone());
        self.espacio = ctx.input(|i| i.key_down(egui::Key::Space)) && est.tx.is_none();
        for e in ev {
            match e {
                egui::Event::Copy if est.tx.is_none() && !est.sel.is_empty() => { let t = est.copiar(); if !t.is_empty() { ctx.copy_text(t); } }
                egui::Event::Cut if est.tx.is_none() && !est.sel.is_empty() => { let t = est.copiar(); if !t.is_empty() { ctx.copy_text(t); } est.borrar(); }
                egui::Event::Paste(t) if est.tx.is_none() => {
                    // lo copiado aquí (su texto es lo que se puso en el portapapeles) o un texto de otro programa
                    let propio = !est.copiado.is_empty() && est.copiado.iter().filter_map(|c| c.1.as_ref().map(|e| e.plain())).collect::<Vec<_>>().join("\n") == t;
                    if propio || (t.trim().is_empty() && !est.copiado.is_empty()) { est.pegar(); }
                    else { let (cw, ch) = (self.lienzo.width() as f64, self.lienzo.height() as f64); let (x, y) = (self.vb.0 + cw / self.k / 3.0, self.vb.1 + ch / self.k / 3.0); est.pegar_texto(&t, x, y); }
                }
                egui::Event::Paste(t) if est.tx.is_some() => { est.escribir(&t.replace(['\n', '\r'], " ")); est.repintar(); self.ultima_tecla = std::time::Instant::now(); }
                egui::Event::Text(t) if est.tx.is_some() => { let t0 = std::time::Instant::now(); est.escribir(&t); est.repintar(); self.tiempos.push(("tecla".into(), t0.elapsed().as_secs_f64() * 1000.0)); self.ultima_tecla = std::time::Instant::now(); }
                egui::Event::Key { key, pressed: true, modifiers, repeat, .. } => {
                    let cmd = modifiers.command;
                    if cmd && key == egui::Key::F { self.abrir_busqueda(est); continue; }
                    if est.tx.is_some() {
                        match key {
                            egui::Key::Escape | egui::Key::Enter => est.terminar_texto(),
                            egui::Key::Backspace => { est.borrar_letra(true); self.ultima_tecla = std::time::Instant::now(); }
                            egui::Key::Delete => { est.borrar_letra(false); self.ultima_tecla = std::time::Instant::now(); }
                            egui::Key::ArrowLeft => est.cursor(-1, None), egui::Key::ArrowRight => est.cursor(1, None),
                            egui::Key::Home => est.cursor(0, Some(false)), egui::Key::End => est.cursor(0, Some(true)),
                            egui::Key::Z if cmd => { if modifiers.shift { est.rehacer(); } else { est.deshacer(); } }
                            _ => {}
                        }
                        continue;
                    }
                    match key {
                        egui::Key::C if modifiers.is_none() && !repeat => self.comparar(!self.divisor.activo),
                        egui::Key::L if !cmd && !repeat => self.lupa.activa = !self.lupa.activa,
                        egui::Key::F if !cmd && !repeat && self.lupa.activa => self.fijar_lupa(),
                        egui::Key::Z if cmd => { if modifiers.shift { est.rehacer(); } else { est.deshacer(); } }
                        egui::Key::Y if cmd => { est.rehacer(); }
                        egui::Key::Escape => est.sel.clear(),
                        egui::Key::Delete | egui::Key::Backspace => est.borrar(),
                        egui::Key::V if !cmd => self.herramienta = Herramienta::Elegir,
                        egui::Key::T if !cmd => self.herramienta = Herramienta::Texto,
                        egui::Key::I if !cmd => self.herramienta = Herramienta::Cuentagotas,
                        egui::Key::E if !cmd => self.herramienta = Herramienta::Borrar,
                        egui::Key::D if cmd => { est.duplicar(); }
                        egui::Key::Num0 => self.ajustar(est.sc.w, est.sc.h),
                        egui::Key::Num1 => { let f = 1.0 / (self.k * self.densidad); self.zoom(f, None); }
                        egui::Key::Plus | egui::Key::Equals => self.zoom(1.25, None),
                        egui::Key::Minus => self.zoom(1.0 / 1.25, None),
                        egui::Key::ArrowLeft | egui::Key::ArrowRight | egui::Key::ArrowUp | egui::Key::ArrowDown => {
                            let (dx, dy) = match key { egui::Key::ArrowLeft => (-1.0, 0.0), egui::Key::ArrowRight => (1.0, 0.0), egui::Key::ArrowUp => (0.0, -1.0), _ => (0.0, 1.0) };
                            self.desplazar_paso(est, dx, dy, modifiers.shift);
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
#[test]
fn reabrir_borrador_del_inspector() {
    use std::sync::Arc;
    use recrear_texto::{editable::EscenaDoc, fuentes::{Catalogo, Familia}};
    let d = crate::trabajo::abrir_bytes("texto.png", include_bytes!("../comprobar/texto.png"), 0).unwrap();
    let sc = EscenaDoc {
        w: d.im.w as f64, h: d.im.h as f64, background: "#FFFFFF".into(), piezas: vec![], cajas: vec![],
        doc: None, orig: None, masc: Default::default(), pend: vec![], n_fondo: 0, prob_texto: None,
    };
    let inter = Familia::de_bytes("Inter",400,false,include_bytes!("../variables/Inter.ttf")).unwrap();
    let fuentes = Catalogo { familias: vec![Arc::new(inter)] };
    let mut e = Estudio::nuevo(sc, Arc::new(d.im.rgba), Some(Arc::new(fuentes)));
    let i = e.texto_nuevo(17., 12.).unwrap();
    e.escribir("Inicial");
    e.terminar_texto();
    let id = egui::Id::unique("texto_caja");
    let mut v = Vista::default();
    let ctx = egui::Context::default();
    let mostrar = |ctx:&egui::Context, v:&mut Vista, e:&mut Estudio, eventos:Vec<egui::Event>| {
        let entrada = egui::RawInput { events:eventos, ..Default::default() };
        let _ = ctx.run_ui(entrada, |ui| v.inspector_texto(ui, e, &[i]));
    };
    mostrar(&ctx, &mut v, &mut e, vec![]);
    ctx.memory_mut(|m|m.request_focus(id));
    mostrar(&ctx, &mut v, &mut e, vec![egui::Event::Text(" Éñ".into())]);
    let borrador = v.texto_caja.clone();
    assert_ne!(borrador.as_ref().unwrap().1, "Inicial");
    let cursor = v.cursor_caja.unwrap();
    let datos = serde_json::to_vec(&v).unwrap();
    drop(ctx);
    let ctx = egui::Context::default();
    let mut v:Vista = serde_json::from_slice(&datos).unwrap();
    mostrar(&ctx, &mut v, &mut e, vec![]);
    assert_eq!(v.texto_caja, borrador);
    assert_eq!(v.cursor_caja, Some(cursor));
    assert_eq!(e.sc.cajas[i].plain(), "Inicial");
    assert!(ctx.memory(|m|m.has_focus(id)));
    ctx.memory_mut(|m|m.surrender_focus(id));
    mostrar(&ctx, &mut v, &mut e, vec![]);
    assert_eq!(e.sc.cajas[i].plain(), borrador.unwrap().1);
}
