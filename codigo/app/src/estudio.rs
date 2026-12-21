//! El Estudio en la ventana (fase 7): editar la recreación como en un editor de imágenes, con una interfaz nueva y mínima.
//!
//! - Arriba, una sola fila: Cancelar · Elegir (V) · Texto (T) · Deshacer · Rehacer · − 100 % + · lo que coincide con el Original · Listo.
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
//! - Con varias cosas elegidas, «Alinear»: a la izquierda, al centro, a la derecha, arriba, en medio, abajo, o repartir con
//!   el mismo hueco (con 3 o más); una zona borrada se mueve entera.
//! - Buscar y reemplazar (Ctrl+F) en todos los textos: ir de uno a otro (Intro), cambiar el elegido o todos de una vez
//!   (un solo deshacer); sin «Aa», sin distinguir mayúsculas y minúsculas.
//! - Capas (F7, botón «Capas»): a la izquierda, de delante a atrás, cada texto, el relleno de cada zona borrada, cada
//!   pieza pegada o duplicada y, abajo, «Recreación (N piezas)». Clic: elegir (Mayús: añadir); doble clic: ir a ella; lo
//!   que se elige en el lienzo se marca en la lista. El ojo oculta mientras se edita (se exporta igual) y el candado
//!   bloquea (se ve, no se elige); ninguno de los dos se deshace ni cuenta como cambio. Al frente, subir, bajar y al fondo
//!   (Ctrl+Mayús+], Ctrl+], Ctrl+[, Ctrl+Mayús+[) cambian el orden dentro de su capa y sí se deshacen.
//! - Borrar zona (E): arrastrar un rectángulo (un sello, una firma, una mancha) y se rellena con lo de alrededor, como el
//!   relleno según el contenido de Photoshop; el relleno se elige entero con un clic y se mueve, se borra o se deshace.
//!
//! Lo pinta y lo mide `recrear_estudio` por zonas; aquí solo se sube a la GPU la zona que cambió.
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, StrokeKind};
use recrear_estudio::{Capa, Estudio, Orden, Ref};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Herramienta { Elegir, Texto, Cuentagotas, Borrar }

pub enum Accion { Nada, Listo, Cancelar, UsarTexto }

enum Arrastre { Vista { desde: Pos2, vb: (f64, f64) }, Mover { desde: (f64, f64), ini: Vec<(Ref, f64, f64)>, movido: bool }, Zona { desde: (f64, f64), hasta: (f64, f64) }, Marco { desde: (f64, f64), hasta: (f64, f64), mayus: bool } }

pub struct Vista {
    pub herramienta: Herramienta,
    /// píxeles de pantalla por píxel de la escena, y el punto de la escena en la esquina de arriba a la izquierda del lienzo
    pub k: f64,
    pub vb: (f64, f64),
    lienzo: Rect,
    ajustado: bool,
    tex: Option<egui::TextureHandle>,
    arrastre: Option<Arrastre>,
    espacio: bool,
    escribiendo_pct: Option<String>,
    ultima_tecla: std::time::Instant,
    color_txt: String,
    /// cuánto tardó cada repintado tras un gesto (ms), para la prueba de rendimiento
    pub tiempos: Vec<(String, f64)>,
    /// el texto del documento leyéndose en segundo plano (rueda en la barra), leído con cambios ya hechos en el Estudio
    /// (botón para pasar a él) y una nota corta de cómo fue
    pub leyendo: bool,
    pub texto_listo: bool,
    pub nota: String,
    /// el inspector de texto: lo que se busca en la lista de fuentes y el texto de la caja elegida mientras se escribe
    buscar_fuente: String,
    texto_caja: Option<(usize, String)>,
    /// la nota que se enseña abajo y desde cuándo
    nota_vista: String,
    nota_desde: Option<std::time::Instant>,
    /// buscar y reemplazar (Ctrl+F): lo que se busca, por qué se cambia, si distingue mayúsculas y por cuál va
    pub buscar: Option<Busqueda>,
    /// el panel de capas (F7): si se ve, lo elegido la última vez que se miró (para llevar la lista a lo que se elige en
    /// el lienzo), las filas que se veían y el alto de la lista
    pub capas: bool,
    capas_sel: Vec<Ref>,
    capas_rango: std::ops::Range<usize>,
    capas_alto: f32,
}

#[derive(Default, Clone)]
pub struct Busqueda { pub q: String, pub por: String, pub exacto: bool, pub i: usize, foco: bool }

impl Default for Vista {
    fn default() -> Self {
        Vista { herramienta: Herramienta::Elegir, k: 1.0, vb: (0.0, 0.0), lienzo: Rect::NOTHING, ajustado: false, tex: None, arrastre: None, espacio: false,
            escribiendo_pct: None, ultima_tecla: std::time::Instant::now(), color_txt: String::new(), tiempos: vec![], leyendo: false, texto_listo: false, nota: String::new(), buscar_fuente: String::new(), texto_caja: None, buscar: None, nota_vista: String::new(), nota_desde: None,
            capas: false, capas_sel: vec![], capas_rango: 0..0, capas_alto: 0.0 }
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
    pub fn escena_nueva(&mut self) { self.tex = None; self.arrastre = None; }
    fn a_escena(&self, p: Pos2) -> (f64, f64) { (self.vb.0 + (p.x - self.lienzo.left()) as f64 / self.k, self.vb.1 + (p.y - self.lienzo.top()) as f64 / self.k) }
    pub fn a_pantalla(&self, x: f64, y: f64) -> Pos2 { Pos2::new(self.lienzo.left() + ((x - self.vb.0) * self.k) as f32, self.lienzo.top() + ((y - self.vb.1) * self.k) as f32) }
    /// Ajustar (edFit): la imagen entera con un 6 % de margen.
    pub fn ajustar(&mut self, w: f64, h: f64) {
        let m = 0.06; let (vw, vh) = (w * (1.0 + 2.0 * m), h * (1.0 + 2.0 * m));
        let (cw, ch) = (self.lienzo.width().max(1.0) as f64, self.lienzo.height().max(1.0) as f64);
        self.k = (cw / vw).min(ch / vh);
        self.vb = (w / 2.0 - cw / self.k / 2.0, h / 2.0 - ch / self.k / 2.0);
    }
    /// edZoom: multiplica el zoom por f alrededor de un punto de la escena (por defecto, el centro de la vista).
    pub fn zoom(&mut self, f: f64, en: Option<(f64, f64)>) {
        let f = f.clamp(0.01 / self.k, 64.0 / self.k);
        let (cw, ch) = (self.lienzo.width() as f64, self.lienzo.height() as f64);
        let (ax, ay) = en.unwrap_or((self.vb.0 + cw / self.k / 2.0, self.vb.1 + ch / self.k / 2.0));
        self.vb = (ax - (ax - self.vb.0) / f, ay - (ay - self.vb.1) / f); self.k *= f;
    }
    fn subir(&mut self, ctx: &egui::Context, est: &mut Estudio) {
        let l = &mut est.lienzo;
        match &mut self.tex {
            None => { self.tex = Some(ctx.load_texture("estudio", egui::ColorImage::from_rgba_unmultiplied([l.w, l.h], &l.px), egui::TextureOptions::NEAREST)); l.cambios.clear(); }
            Some(t) => {
                let zs = std::mem::take(&mut l.cambios);
                if zs.iter().any(|z| z[0] == 0 && z[1] == 0 && z[2] == l.w && z[3] == l.h) { t.set(egui::ColorImage::from_rgba_unmultiplied([l.w, l.h], &l.px), egui::TextureOptions::NEAREST); return; }
                for z in zs {
                    let (zw, zh) = (z[2] - z[0], z[3] - z[1]); let mut b = Vec::with_capacity(zw * zh * 4);
                    for y in z[1]..z[3] { b.extend_from_slice(&l.px[(y * l.w + z[0]) * 4..(y * l.w + z[2]) * 4]); }
                    t.set_partial([z[0], z[1]], egui::ColorImage::from_rgba_unmultiplied([zw, zh], &b), egui::TextureOptions::NEAREST);
                }
            }
        }
    }
    /// Repinta lo que cambió y anota cuánto tardó (para la prueba de rendimiento).
    fn repintar(&mut self, est: &mut Estudio, que: &str) {
        let t = std::time::Instant::now(); est.repintar();
        self.tiempos.push((que.into(), t.elapsed().as_secs_f64() * 1000.0)); if self.tiempos.len() > 4000 { self.tiempos.drain(..1000); }
    }

    /// La fila de arriba. Devuelve Listo o Cancelar si se pulsaron.
    fn barra(&mut self, ui: &mut egui::Ui, est: &mut Estudio, acento: Color32) -> Accion {
        let mut acc = Accion::Nada;
        ui.horizontal(|ui| {
            if ui.button("Cancelar").on_hover_text("Salir sin guardar los cambios").clicked() { acc = Accion::Cancelar; }
            ui.separator();
            ui.selectable_value(&mut self.herramienta, Herramienta::Elegir, "Elegir").on_hover_text("Elegir y mover piezas (V)");
            ui.selectable_value(&mut self.herramienta, Herramienta::Texto, "Texto").on_hover_text("Un texto nuevo: clic donde quieras (T)");
            ui.selectable_value(&mut self.herramienta, Herramienta::Cuentagotas, "Cuentagotas").on_hover_text("Clic en la imagen: lo elegido toma el color exacto del Original en ese punto (I)");
            ui.selectable_value(&mut self.herramienta, Herramienta::Borrar, "Borrar zona").on_hover_text("Arrastra un rectángulo sobre lo que quieras quitar (un sello, una firma, una mancha): se rellena con lo de alrededor (E)");
            ui.separator();
            ui.toggle_value(&mut self.capas, "Capas").on_hover_text("Panel de capas: elegir, ocultar, bloquear y ordenar lo que hay en la imagen (F7)");
            ui.separator();
            if ui.add_enabled(!est.hist.is_empty(), egui::Button::new("Deshacer")).on_hover_text("Ctrl+Z").clicked() { est.deshacer(); }
            if ui.add_enabled(!est.fut.is_empty(), egui::Button::new("Rehacer")).on_hover_text("Ctrl+Mayús+Z").clicked() { est.rehacer(); }
            ui.separator();
            if ui.button("−").on_hover_text("Alejar (−)").clicked() { self.zoom(1.0 / 1.25, None); }
            match self.escribiendo_pct.as_mut() {
                Some(txt) => {
                    let r = ui.add(egui::TextEdit::singleline(txt).desired_width(56.0).id_salt("zoom_escrito"));
                    r.request_focus();
                    if r.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        if let Ok(v) = txt.trim().trim_end_matches('%').trim().replace(',', ".").parse::<f64>() { if v > 0.0 { let f = v / 100.0 / self.k; self.zoom(f, None); } }
                        self.escribiendo_pct = None;
                    }
                }
                None => {
                    let r = ui.add(egui::Button::new(pct_zoom(self.k)).min_size(egui::vec2(64.0, 0.0))).on_hover_text("Clic: ajustar a la ventana. Doble clic: escribir el zoom");
                    if r.double_clicked() { self.escribiendo_pct = Some(format!("{}", (self.k * 100.0).round())); }
                    else if r.clicked() { self.ajustar(est.sc.w, est.sc.h); }
                }
            }
            if ui.button("+").on_hover_text("Acercar (+)").clicked() { self.zoom(1.25, None); }
            ui.separator();
            let n = est.lienzo.n_malo;
            let txt = if n == 0 { "Idéntica al original".to_string() } else { format!("Coincide {} %  ·  {} px distintos", crate::app::pct(est.lienzo.pct()), crate::app::miles(n)) };
            ui.label(RichText::new(txt).color(if n == 0 { Color32::from_rgb(0x16, 0xA3, 0x4A) } else { ui.visuals().text_color() }));
            ui.separator();
            if self.leyendo {
                ui.spinner();
                ui.label(RichText::new("Leyendo el texto…").weak()).on_hover_text("Cuando acabe, un clic en un texto lo elige entero (nombre, número, la línea) y un doble clic deja escribir en él. Mientras, las letras son formas.");
            } else if self.texto_listo {
                if ui.button("Usar el texto leído").on_hover_text("Pasa a texto editable: un clic elige el texto entero y un doble clic deja escribir. Se pierden los cambios hechos desde que abriste el Estudio.").clicked() { acc = Accion::UsarTexto; }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(egui::Button::new(RichText::new("Listo").color(Color32::WHITE)).fill(acento).min_size(egui::vec2(90.0, 30.0)).corner_radius(15)).on_hover_text("Guardar los cambios en la recreación").clicked() { acc = Accion::Listo; }
            });
        });
        acc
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
        ui.horizontal(|ui| {
            ui.label("Buscar");
            let r = ui.add(egui::TextEdit::singleline(&mut b.q).desired_width(170.0).id(egui::Id::unique("buscar_q")));
            if !b.foco { r.request_focus(); b.foco = true; }
            ui.label("cambiar por");
            ui.add(egui::TextEdit::singleline(&mut b.por).desired_width(170.0).id(egui::Id::unique("buscar_por")));
            ui.toggle_value(&mut b.exacto, "Aa").on_hover_text("Distinguir mayúsculas y minúsculas");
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
            if ui.button("✕").on_hover_text("Cerrar (Esc)").clicked() || (ui.input(|i| i.key_pressed(egui::Key::Escape)) && r.has_focus()) { cerrar = true; }
        });
        if !cerrar { self.buscar = Some(b); }
    }

    /// El panel de lo elegido: sitio, color y Borrar; con textos, su texto y su estilo.
    fn inspector(&mut self, ui: &mut egui::Ui, est: &mut Estudio) {
        let Some(c) = est.caja_sel() else { return };
        let cajas: Vec<usize> = est.sel.iter().filter_map(|r| if let Ref::C(i) = r { Some(*i) } else { None }).collect();
        let titulo = if est.sel.len() == 1 { match est.sel[0] { Ref::P(_) => "Pieza".to_string(), Ref::C(_) => "Texto".to_string() } }
            else if cajas.len() == est.sel.len() { format!("{} textos", cajas.len()) } else { format!("{} elementos", est.sel.len()) };
        ui.label(RichText::new(titulo).strong());
        if cajas.len() == est.sel.len() { self.inspector_texto(ui, est, &cajas); ui.separator(); }
        let (mut x, mut y) = ((c[0] * 100.0).round() / 100.0, (c[1] * 100.0).round() / 100.0);
        let (x0, y0) = (x, y);
        ui.horizontal(|ui| { ui.label("x"); ui.add(egui::DragValue::new(&mut x).speed(1.0)); ui.label("y"); ui.add(egui::DragValue::new(&mut y).speed(1.0)); });
        if x != x0 || y != y0 { est.poner_xy(if x != x0 { Some(x) } else { None }, if y != y0 { Some(y) } else { None }); }
        ui.label(format!("{} × {} px", (c[2] * 100.0).round() / 100.0, (c[3] * 100.0).round() / 100.0));
        let fill = match est.sel[0] { Ref::P(i) => est.sc.piezas[i].fill.clone(), Ref::C(i) => est.sc.cajas[i].fill.clone() };
        if self.color_txt.is_empty() || !self.color_txt.eq_ignore_ascii_case(&fill) && !ui.memory(|m| m.has_focus(egui::Id::unique("color_hex"))) { self.color_txt = fill.clone(); }
        ui.horizontal(|ui| {
            ui.label("Color");
            let v = u32::from_str_radix(fill.get(1..7).unwrap_or("000000"), 16).unwrap_or(0);
            let mut c32 = Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
            if ui.color_edit_button_srgba(&mut c32).changed() { est.color(&format!("#{:02X}{:02X}{:02X}", c32.r(), c32.g(), c32.b())); }
            let r = ui.add(egui::TextEdit::singleline(&mut self.color_txt).desired_width(84.0).id(egui::Id::unique("color_hex")));
            if r.lost_focus() { let t = self.color_txt.trim().to_uppercase(); if t.len() == 7 && t.starts_with('#') && t[1..].chars().all(|c| c.is_ascii_hexdigit()) && t != fill.to_uppercase() { est.color(&t); } }
        });
        ui.horizontal(|ui| {
            if ui.button("Duplicar").on_hover_text("Ctrl+D").clicked() { est.duplicar(); }
            if ui.button("Borrar").on_hover_text("Supr").clicked() { est.borrar(); }
            if est.sel.len() >= 2 {
                ui.menu_button("Alinear", |ui| {
                    use recrear_estudio::Alinear as A;
                    for (a, n) in [(A::Izquierda, "A la izquierda"), (A::CentroH, "Al centro"), (A::Derecha, "A la derecha"), (A::Arriba, "Arriba"), (A::CentroV, "En medio"), (A::Abajo, "Abajo"), (A::RepartirH, "Repartir en horizontal"), (A::RepartirV, "Repartir en vertical")] {
                        if matches!(a, A::Arriba | A::RepartirH) { ui.separator(); }
                        if ui.button(n).clicked() { est.alinear(a); ui.close(); }
                    }
                }).response.on_hover_text("Alinear lo elegido entre sí, o repartirlo con el mismo hueco (con 3 o más)");
            }
        });
    }

    /// Los textos elegidos: el texto entero (si es uno) y su estilo, que cambian al momento. Una línea del documento pasa
    /// a ser texto al primer cambio (sus letras se esconden y lo de detrás se reconstruye).
    fn inspector_texto(&mut self, ui: &mut egui::Ui, est: &mut Estudio, cajas: &[usize]) {
        let Some(fu) = est.cat.clone() else { return }; let cat = fu.cat();
        let i = cajas[0]; let e = est.sc.cajas[i].clone();
        if cajas.len() == 1 {
            if self.texto_caja.as_ref().map_or(true, |(k, t)| *k != i || (t != &e.plain() && !ui.memory(|m| m.has_focus(egui::Id::unique("texto_caja"))))) { self.texto_caja = Some((i, e.plain())); }
            let (_, buf) = self.texto_caja.as_mut().unwrap();
            let varias = buf.contains('\n');
            let te = if varias { egui::TextEdit::multiline(buf) } else { egui::TextEdit::singleline(buf) };
            let r = ui.add(te.desired_width(f32::INFINITY).id(egui::Id::unique("texto_caja")).hint_text("Texto"))
                .on_hover_text("El texto entero: escribe y pulsa Intro (o sal del campo). También con doble clic en el lienzo.");
            if r.lost_focus() && *buf != e.plain() { let t = buf.clone(); est.poner_texto(i, &t); }
        }
        let mut c = recrear_estudio::Estilo::default();
        ui.horizontal(|ui| {
            ui.label("Fuente");
            let r = egui::ComboBox::from_id_salt("fuente").selected_text(if cajas.iter().all(|&k| est.sc.cajas[k].font == e.font) { e.font.clone() } else { "(varias)".into() })
                .width(170.0).height(360.0).show_ui(ui, |ui| {
                    let b = ui.add(egui::TextEdit::singleline(&mut self.buscar_fuente).hint_text("Buscar").desired_width(160.0));
                    if !b.has_focus() && self.buscar_fuente.is_empty() { b.request_focus(); }
                    let q = self.buscar_fuente.to_lowercase();
                    for f in cat.familias.iter().filter(|f| q.is_empty() || f.nombre.to_lowercase().contains(&q)) {
                        if ui.selectable_label(f.nombre == e.font, &f.nombre).clicked() { c.font = Some(f.nombre.clone()); }
                    }
                });
            if r.response.clicked() { self.buscar_fuente.clear(); }
        });
        if let Some(fam) = cat.familia(&e.font) {
            let mut ws: Vec<u16> = fam.pesos.iter().chain(fam.pesos_it.iter()).copied().collect(); ws.sort(); ws.dedup();
            ui.horizontal(|ui| {
                ui.label("Grosor");
                egui::ComboBox::from_id_salt("grosor").selected_text(nombre_grosor(e.wt)).width(118.0).show_ui(ui, |ui| {
                    for w in ws { if ui.selectable_label(w == e.wt, nombre_grosor(w)).clicked() { c.wt = Some(w); } }
                });
                let mut it = e.it;
                if ui.add_enabled(!fam.pesos_it.is_empty() || e.it, egui::Checkbox::new(&mut it, "Cursiva")).changed() { c.it = Some(it); }
            });
        }
        egui::Grid::new("estilo_texto").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
            ui.label("Tamaño"); let mut s = e.size;
            if ui.add(egui::DragValue::new(&mut s).speed(0.25).range(1.0..=2000.0).suffix(" px").max_decimals(1)).changed() { c.size = Some(s); }
            ui.end_row();
            ui.label("Ancho"); let mut k = (if e.esc > 0.0 { e.esc } else { 1.0 }) * 100.0;
            if ui.add(egui::DragValue::new(&mut k).speed(0.5).range(20.0..=500.0).suffix(" %").max_decimals(1)).on_hover_text("Escala horizontal de la fuente (como en Photoshop)").changed() { c.esc = Some(k / 100.0); }
            ui.end_row();
            ui.label("Interletraje"); let mut t = e.tracking;
            if ui.add(egui::DragValue::new(&mut t).speed(0.05).range(-50.0..=200.0).suffix(" px").max_decimals(2)).on_hover_text("Espacio de más entre letras").changed() { c.tracking = Some(t); }
            ui.end_row();
        });
        if c != recrear_estudio::Estilo::default() { est.estilo(&c); }
    }

    /// El panel de capas (F7), de delante a atrás: cada texto, el relleno de cada zona borrada, cada pieza puesta a mano y,
    /// abajo, la recreación entera. Clic en una fila: elegirla (Mayús: añadirla); doble clic: ir a ella. El ojo la oculta
    /// mientras se edita (se exporta igual) y el candado la bloquea (se ve, pero no se elige). Arriba, al frente, subir,
    /// bajar y al fondo lo elegido (Ctrl+Mayús+], Ctrl+], Ctrl+[, Ctrl+Mayús+[), que sí se deshace.
    fn panel_capas(&mut self, ui: &mut egui::Ui, est: &mut Estudio, acento: Color32) {
        let flojo = ui.visuals().weak_text_color(); let texto = ui.visuals().text_color();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Capas").strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let hay = !est.sel.is_empty();
                // de derecha a izquierda: al fondo, bajar, subir, al frente
                for (o, ayuda) in [(Orden::AlFondo, "Al fondo (Ctrl+Mayús+[)"), (Orden::Bajar, "Bajar una capa (Ctrl+[)"), (Orden::Subir, "Subir una capa (Ctrl+])"), (Orden::AlFrente, "Al frente (Ctrl+Mayús+])")] {
                    if boton_orden(ui, o, ayuda, hay).clicked() { est.ordenar(o); }
                }
            });
        });
        ui.add_space(4.0);
        let filas = est.capas();
        let alto = 26.0;
        // lo elegido en el lienzo: la lista va a su fila si no se ve
        let mut ir: Option<f32> = None;
        if est.sel != self.capas_sel {
            if let Some(k) = est.sel.first().map(|&r| est.capa_de(r)).and_then(|c| filas.iter().position(|f| f.capa == c)) {
                if !self.capas_rango.contains(&k) || self.capas_rango.end.saturating_sub(self.capas_rango.start) == 0 { ir = Some((k as f32 * alto - self.capas_alto / 2.0 + alto / 2.0).max(0.0)); }
            }
            self.capas_sel = est.sel.clone();
        }
        let mut sa = egui::ScrollArea::vertical().auto_shrink([false, false]).id_salt("capas_lista");
        if let Some(o) = ir { sa = sa.vertical_scroll_offset(o); }
        let mayus = ui.input(|i| i.modifiers.shift);
        let mut accion: Option<(Capa, u8)> = None; // 0 elegir, 1 ocultar/enseñar, 2 bloquear/desbloquear, 3 ir a ella
        let out = sa.show_rows(ui, alto, filas.len(), |ui, rango| {
            ui.spacing_mut().item_spacing.y = 0.0;
            self.capas_rango = rango.clone();
            for k in rango {
                let f = &filas[k];
                let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), alto), Sense::CLICK);
                let (oculta, bloqueada) = (est.capa_oculta(&f.capa), est.capa_bloqueada(&f.capa));
                let elegida = est.miembros(&f.capa).iter().any(|q| est.sel.contains(q));
                let nombre = nombre_capa(est, f);
                let resp = resp.on_hover_text(match (&f.capa, bloqueada) { (Capa::Recreacion, _) => "La imagen recreada: no se elige desde aquí (clic en el lienzo)", (_, true) => "Bloqueada: se ve, pero no se elige", _ => "Clic: elegir (Mayús: añadir). Doble clic: ir a ella" });
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, elegida, format!("Capa {nombre}")));
                let p = ui.painter_at(r);
                if elegida { p.rect_filled(r.shrink2(egui::vec2(0.0, 1.0)), 6, acento.gamma_multiply(0.22)); } else if resp.hovered() { p.rect_filled(r.shrink2(egui::vec2(0.0, 1.0)), 6, ui.visuals().widgets.hovered.weak_bg_fill); }
                // el ojo y el candado
                let ojo = Rect::from_center_size(Pos2::new(r.left() + 12.0, r.center().y), egui::vec2(20.0, 20.0));
                let candado = Rect::from_center_size(Pos2::new(r.left() + 32.0, r.center().y), egui::vec2(18.0, 20.0));
                let ro = ui.interact(ojo, ui.scope_id().with(("capa_ojo", k)), Sense::CLICK).on_hover_text(if oculta { "Enseñar" } else { "Ocultar mientras editas (se exporta igual)" });
                ro.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{} {nombre}", if oculta { "Enseñar" } else { "Ocultar" })));
                let rc = ui.interact(candado, ui.scope_id().with(("capa_candado", k)), Sense::CLICK).on_hover_text(if bloqueada { "Desbloquear" } else { "Bloquear: se ve, pero no se elige" });
                rc.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{} {nombre}", if bloqueada { "Desbloquear" } else { "Bloquear" })));
                icono_ojo(&p, ojo, !oculta, if ro.hovered() { texto } else if oculta { flojo.gamma_multiply(0.6) } else { flojo });
                if bloqueada || rc.hovered() || resp.hovered() { icono_candado(&p, candado, bloqueada, if rc.hovered() { texto } else if bloqueada { texto } else { flojo.gamma_multiply(0.5) }); }
                // la muestra: «T» para un texto, el color para lo demás
                let m = Rect::from_center_size(Pos2::new(r.left() + 52.0, r.center().y), egui::vec2(14.0, 14.0));
                match &f.capa {
                    Capa::Texto(i) => { p.text(m.center(), egui::Align2::CENTER_CENTER, "T", egui::FontId::new(13.0, egui::FontFamily::Name("fuerte".into())), lienzo_color(&est.sc.cajas[*i].fill, texto)); }
                    Capa::Recreacion => { for (j, c) in [(0, Color32::from_rgb(0xE5, 0x24, 0x3B)), (1, Color32::from_rgb(0x16, 0xA3, 0x4A)), (2, Color32::from_rgb(0x25, 0x63, 0xEB))] { p.rect_filled(Rect::from_min_size(m.min + egui::vec2(j as f32 * 5.0, 0.0), egui::vec2(4.0, 14.0)), 1, c); } }
                    _ => { let fill = est.miembros(&f.capa).first().map(|&q| match q { Ref::P(i) => est.sc.piezas[i].fill.clone(), Ref::C(i) => est.sc.cajas[i].fill.clone() }).unwrap_or_default();
                        p.rect_filled(m, 3, lienzo_color(&fill, flojo)); p.rect_stroke(m, 3, Stroke::new(1.0, flojo.gamma_multiply(0.5)), StrokeKind::Inside); }
                }
                let col = if oculta { flojo.gamma_multiply(0.7) } else if matches!(f.capa, Capa::Recreacion) { flojo } else { texto };
                let mut job = egui::text::LayoutJob::simple_singleline(nombre.clone(), egui::FontId::proportional(13.0), col);
                job.wrap = egui::text::TextWrapping { max_width: r.right() - (r.left() + 64.0) - 4.0, max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
                let g = ui.painter().layout_job(job);
                p.galley(Pos2::new(r.left() + 64.0, r.center().y - g.size().y / 2.0), g, col);
                if ro.clicked() { accion = Some((f.capa.clone(), 1)); }
                else if rc.clicked() { accion = Some((f.capa.clone(), 2)); }
                else if resp.double_clicked() { accion = Some((f.capa.clone(), 3)); }
                else if resp.clicked() { accion = Some((f.capa.clone(), 0)); }
            }
        });
        self.capas_alto = out.inner_rect.height();
        if let Some((c, que)) = accion {
            match que {
                1 => { let o = est.capa_oculta(&c); est.ocultar(&c, !o); }
                2 => { let b = est.capa_bloqueada(&c); est.bloquear(&c, !b); }
                3 => { if est.elegir_capa(&c, false) { if let Some(b) = est.caja_sel() { self.ir_a(b); } } }
                _ => { est.elegir_capa(&c, mayus); }
            }
            self.capas_sel = est.sel.clone();
        }
        if est.hay_ocultas() {
            ui.add_space(4.0);
            ui.label(RichText::new("Lo oculto solo no se ve mientras editas: «Listo» y exportar lo llevan.").weak().size(11.5));
        }
    }

    /// El Estudio entero. Devuelve Listo o Cancelar cuando se pulsan.
    pub fn ui(&mut self, ui: &mut egui::Ui, est: &mut Estudio) -> Accion {
        let ctx = ui.ctx().clone();
        let acento = if ui.visuals().dark_mode { Color32::from_rgb(0x4F, 0x86, 0xF7) } else { Color32::from_rgb(0x25, 0x63, 0xEB) };
        let mut acc = Accion::Nada;
        egui::Panel::top("estudio_barra").frame(egui::Frame::new().fill(ui.visuals().panel_fill).inner_margin(egui::Margin::symmetric(12, 8))).show(ui, |ui| {
            acc = self.barra(ui, est, acento);
            if self.buscar.is_some() { ui.add_space(4.0); self.barra_buscar(ui, est); }
        });
        if self.capas {
            egui::Panel::left("estudio_capas").resizable(false).default_size(224.0).frame(egui::Frame::new().fill(ui.visuals().window_fill).inner_margin(egui::Margin::symmetric(8, 10))).show(ui, |ui| self.panel_capas(ui, est, acento));
        }
        if !est.sel.is_empty() && est.tx.is_none() {
            egui::Panel::right("estudio_inspector").resizable(false).default_size(264.0).frame(egui::Frame::new().fill(ui.visuals().window_fill).inner_margin(egui::Margin::symmetric(12, 10))).show(ui, |ui| self.inspector(ui, est));
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(ui.visuals().extreme_bg_color)).show(ui, |ui| {
            let zona = ui.available_rect_before_wrap();
            let cambio_tam = (zona.size() - self.lienzo.size()).length() > 0.5;
            self.lienzo = zona;
            if !self.ajustado || (cambio_tam && self.k <= 0.0) { self.ajustar(est.sc.w, est.sc.h); self.ajustado = true; }
            let resp = ui.interact(zona, ui.scope_id().with("estudio_lienzo"), Sense::click_and_drag());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Canvas, true, "Lienzo del Estudio"));
            self.gestos(ui, &resp, est);
            self.teclas(&ctx, est);
            // lo de detrás de un texto del documento, al parar de escribir
            if est.tx.as_ref().map_or(false, |t| t.fondo_pendiente) {
                if self.ultima_tecla.elapsed().as_millis() > 600 { est.fondo(); } else { ctx.request_repaint_after(std::time::Duration::from_millis(120)); }
            }
            self.repintar(est, "fotograma");
            self.subir(&ctx, est);
            let p = ui.painter_at(zona);
            let img = Rect::from_min_max(self.a_pantalla(0.0, 0.0), self.a_pantalla(est.lienzo.w as f64, est.lienzo.h as f64));
            p.rect_filled(img, 0, Color32::WHITE);
            if let Some(t) = &self.tex { p.image(t.id(), img, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE); }
            p.rect_stroke(img.expand(0.5), 0, Stroke::new(1.0, ui.visuals().weak_text_color().gamma_multiply(0.3)), StrokeKind::Outside);
            // marcas: la caja de lo elegido; el texto en el que se escribe, con su cursor al final
            if let Some(c) = est.caja_sel() {
                let r = Rect::from_min_max(self.a_pantalla(c[0], c[1]), self.a_pantalla(c[0] + c[2], c[1] + c[3])).expand(2.0);
                p.rect_stroke(r, 0, Stroke::new(3.0, Color32::WHITE), StrokeKind::Middle); p.rect_stroke(r, 0, Stroke::new(1.5, Color32::from_rgb(0x11, 0x11, 0x11)), StrokeKind::Middle);
                if est.tx.is_some() { let x = r.right() - 2.0; p.line_segment([Pos2::new(x, r.top() + 3.0), Pos2::new(x, r.bottom() - 3.0)], Stroke::new(1.5, acento)); }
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
            let cursor = if self.espacio || matches!(self.arrastre, Some(Arrastre::Vista { .. })) { egui::CursorIcon::Grab } else if self.herramienta == Herramienta::Texto { egui::CursorIcon::Text }
                else if matches!(self.herramienta, Herramienta::Cuentagotas | Herramienta::Borrar) { egui::CursorIcon::Crosshair } else { egui::CursorIcon::Default };
            if resp.hovered() { ctx.set_cursor_icon(cursor); }
        });
        acc
    }

    fn gestos(&mut self, ui: &egui::Ui, resp: &egui::Response, est: &mut Estudio) {
        let (rueda, ctrl, mayus, puntero, medio_pulsado, medio_suelto) = ui.input(|i| (i.smooth_scroll_delta.y, i.modifiers.command, i.modifiers.shift, i.pointer.hover_pos(),
            i.pointer.button_pressed(egui::PointerButton::Middle), i.pointer.button_released(egui::PointerButton::Middle)));
        // rueda: acercar o alejar alrededor del puntero (edZoom(exp(-deltaY·0,0015)))
        if resp.hovered() && rueda != 0.0 { if let Some(p) = puntero { let f = (rueda as f64 * if ctrl { 0.01 } else { 0.0015 }).exp(); let at = self.a_escena(p); self.zoom(f, Some(at)); } }
        if let Some(z) = ui.input(|i| i.multi_touch()).map(|t| t.zoom_delta) { if z != 1.0 && resp.hovered() { let at = puntero.map(|p| self.a_escena(p)); self.zoom(z as f64, at); } }
        // vista: botón central o barra espaciadora
        if medio_pulsado && resp.hovered() { if let Some(p) = puntero { self.arrastre = Some(Arrastre::Vista { desde: p, vb: self.vb }); } }
        if resp.drag_started_by(egui::PointerButton::Primary) {
            if let Some(p0) = resp.interact_pointer_pos() {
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
                    if *movido || (mx.abs() + my.abs()) * self.k >= 1.0 { *movido = true; let ini = ini.clone(); est.mover(&ini, mx, my); }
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
                        match est.elegir_en(pe) { Some(Ref::C(i)) => est.editar_texto(i, None), _ => { est.texto_nuevo(pe.0, pe.1); } }
                    }
                }
            }
        }
        if resp.double_clicked() {
            // doble clic en un texto: escribir en él, con el cursor donde se pinchó
            if let Some(p) = resp.interact_pointer_pos() { let pe = self.a_escena(p); if let Some(Ref::C(i)) = est.elegir_en(pe) { let k = est.letra_en(i, pe); est.editar_texto(i, k); } }
        }
    }

    fn teclas(&mut self, ctx: &egui::Context, est: &mut Estudio) {
        if ctx.memory(|m| m.focused().is_some()) && est.tx.is_none() { return; }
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
                egui::Event::Key { key, pressed: true, modifiers, .. } => {
                    let cmd = modifiers.command;
                    if est.tx.is_some() {
                        match key {
                            egui::Key::Escape => est.terminar_texto(),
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
                        egui::Key::Z if cmd => { if modifiers.shift { est.rehacer(); } else { est.deshacer(); } }
                        egui::Key::Y if cmd => { est.rehacer(); }
                        egui::Key::Escape => est.sel.clear(),
                        egui::Key::Delete | egui::Key::Backspace => est.borrar(),
                        egui::Key::V if !cmd => self.herramienta = Herramienta::Elegir,
                        egui::Key::T if !cmd => self.herramienta = Herramienta::Texto,
                        egui::Key::I if !cmd => self.herramienta = Herramienta::Cuentagotas,
                        egui::Key::E if !cmd => self.herramienta = Herramienta::Borrar,
                        egui::Key::D if cmd => { est.duplicar(); }
                        egui::Key::F7 => self.capas = !self.capas,
                        egui::Key::CloseBracket if cmd => { est.ordenar(if modifiers.shift { Orden::AlFrente } else { Orden::Subir }); }
                        egui::Key::OpenBracket if cmd => { est.ordenar(if modifiers.shift { Orden::AlFondo } else { Orden::Bajar }); }
                        egui::Key::F if cmd => { if self.buscar.is_none() { self.buscar = Some(Busqueda::default()); } else if let Some(b) = self.buscar.as_mut() { b.foco = false; } }
                        egui::Key::Num0 => self.ajustar(est.sc.w, est.sc.h),
                        egui::Key::Num1 => { let f = 1.0 / self.k; self.zoom(f, None); }
                        egui::Key::Plus | egui::Key::Equals => self.zoom(1.25, None),
                        egui::Key::Minus => self.zoom(1.0 / 1.25, None),
                        egui::Key::ArrowLeft | egui::Key::ArrowRight | egui::Key::ArrowUp | egui::Key::ArrowDown => {
                            let (dx, dy) = match key { egui::Key::ArrowLeft => (-1.0, 0.0), egui::Key::ArrowRight => (1.0, 0.0), egui::Key::ArrowUp => (0.0, -1.0), _ => (0.0, 1.0) };
                            let t0 = std::time::Instant::now(); est.flecha(dx, dy, modifiers.shift, self.k); est.repintar(); self.tiempos.push(("flecha".into(), t0.elapsed().as_secs_f64() * 1000.0));
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }
}

/// El nombre de una fila del panel de capas: el texto mismo, «Relleno N», «Forma» o la recreación con cuántas piezas tiene.
pub fn nombre_capa(est: &Estudio, f: &recrear_estudio::Fila) -> String {
    match &f.capa {
        Capa::Texto(i) => { let t: String = est.sc.cajas[*i].plain().split_whitespace().collect::<Vec<_>>().join(" "); if t.is_empty() { "(texto vacío)".into() } else { t.chars().take(80).collect() } }
        Capa::Zona(t) => format!("Relleno {}", t.trim_start_matches("zona:")),
        Capa::Pieza(i) => { let e = &est.sc.piezas[*i]; if e.runs.is_some() { "Forma (relleno)".into() } else { format!("Forma {} × {}", e.bb[2].round(), e.bb[3].round()) } }
        Capa::Recreacion => format!("Recreación ({} piezas)", crate::app::miles(f.n)),
    }
}

fn lienzo_color(hex: &str, si_no: Color32) -> Color32 {
    match u32::from_str_radix(hex.get(1..7).unwrap_or(""), 16) { Ok(v) => Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8), Err(_) => si_no }
}

/// Un ojo: abierto (la capa se ve) o cerrado (una raya con pestañas).
fn icono_ojo(p: &egui::Painter, r: Rect, abierto: bool, c: Color32) {
    let (cx, cy, w, h) = (r.center().x, r.center().y, 7.0f32, 4.2f32);
    let curva = |arriba: bool| -> Vec<Pos2> { (0..=12).map(|k| { let t = k as f32 / 12.0; let x = -w + 2.0 * w * t; let y = h * (1.0 - (x / w).powi(2)); Pos2::new(cx + x, cy + if arriba { -y } else { y }) }).collect() };
    let s = Stroke::new(1.3, c);
    if abierto {
        p.add(egui::Shape::line(curva(true), s)); p.add(egui::Shape::line(curva(false), s));
        p.circle_filled(Pos2::new(cx, cy), 2.0, c);
    } else {
        p.add(egui::Shape::line(curva(false), s));
        for x in [-4.0f32, 0.0, 4.0] { let y = h * (1.0 - (x / w).powi(2)); p.line_segment([Pos2::new(cx + x, cy + y), Pos2::new(cx + x * 1.25, cy + y + 2.5)], s); }
    }
}

/// Un candado: cerrado (bloqueada) o abierto.
fn icono_candado(p: &egui::Painter, r: Rect, cerrado: bool, c: Color32) {
    let (cx, cy) = (r.center().x, r.center().y + 2.0);
    let cuerpo = Rect::from_center_size(Pos2::new(cx, cy + 1.5), egui::vec2(10.0, 7.5));
    p.rect_filled(cuerpo, 1.5, c);
    let dx = if cerrado { 0.0 } else { 3.5 };
    let arco: Vec<Pos2> = (0..=10).map(|k| { let a = std::f32::consts::PI * (1.0 + k as f32 / 10.0); Pos2::new(cx + dx + 3.2 * a.cos(), cy - 2.5 + 3.6 * a.sin()) }).collect();
    let mut puntos = vec![Pos2::new(cx + dx - 3.2, cuerpo.top())]; puntos.extend(arco); puntos.push(Pos2::new(cx + dx + 3.2, if cerrado { cuerpo.top() } else { cy - 2.5 }));
    p.add(egui::Shape::line(puntos, Stroke::new(1.4, c)));
}

/// Un botón pequeño de orden (al frente, subir, bajar, al fondo) con su flecha dibujada.
fn boton_orden(ui: &mut egui::Ui, o: Orden, ayuda: &str, activo: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(egui::vec2(24.0, 22.0), if activo { Sense::CLICK } else { Sense::hover() });
    let resp = resp.on_hover_text(ayuda);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, activo, ayuda));
    let v = ui.visuals();
    if activo && resp.hovered() { ui.painter().rect_filled(r, 6, v.widgets.hovered.weak_bg_fill); }
    let c = if activo { v.text_color() } else { v.weak_text_color().gamma_multiply(0.5) };
    let (cx, cy) = (r.center().x, r.center().y); let s = Stroke::new(1.5, c);
    let arriba = matches!(o, Orden::AlFrente | Orden::Subir);
    let d = if arriba { -1.0 } else { 1.0 };
    p_flecha(ui.painter(), cx, cy, d, s);
    if matches!(o, Orden::AlFrente | Orden::AlFondo) { ui.painter().line_segment([Pos2::new(cx - 5.0, cy + d * 6.5), Pos2::new(cx + 5.0, cy + d * 6.5)], s); }
    resp
}
fn p_flecha(p: &egui::Painter, cx: f32, cy: f32, d: f32, s: Stroke) {
    p.line_segment([Pos2::new(cx, cy - d * 5.0), Pos2::new(cx, cy + d * 4.0)], s);
    p.line_segment([Pos2::new(cx - 4.0, cy + d * 0.5), Pos2::new(cx, cy + d * 4.5)], s);
    p.line_segment([Pos2::new(cx + 4.0, cy + d * 0.5), Pos2::new(cx, cy + d * 4.5)], s);
}
