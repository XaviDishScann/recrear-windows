//! El Estudio en la ventana (fase 7): editar la recreación como en un editor de imágenes, con una interfaz nueva y mínima.
//!
//! - Arriba, una sola fila: Cancelar · Elegir (V) · Texto (T) · Deshacer · Rehacer · − 100 % + · lo que coincide con el Original · Listo.
//! - El lienzo ocupa el resto. Rueda: acercar o alejar alrededor del puntero. Arrastrar con el botón central o con la barra
//!   espaciadora: mover la vista (sin barras de desplazamiento). Teclas 0 (ajustar), 1 (100 %), + y −. Clic en el porcentaje:
//!   ajustar; doble clic: escribirlo.
//! - Elegir: clic en una pieza (Mayús: añade), arrastrarla, flechas (Mayús: 10), Supr para borrar, Esc para soltar. Doble clic en
//!   un texto del documento: escribir en él (lo de detrás de las letras viejas se reconstruye al parar de escribir).
//! - Texto: clic en un sitio vacío para un texto nuevo; Esc para terminar (si se queda vacío, se descarta).
//! - Cuando hay algo elegido, a la derecha: su sitio (x, y), su color y Borrar.
//!
//! Lo pinta y lo mide `recrear_estudio` por zonas; aquí solo se sube a la GPU la zona que cambió.
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, StrokeKind};
use recrear_estudio::{Estudio, Ref};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Herramienta { Elegir, Texto }

pub enum Accion { Nada, Listo, Cancelar, UsarTexto }

enum Arrastre { Vista { desde: Pos2, vb: (f64, f64) }, Mover { desde: (f64, f64), ini: Vec<(Ref, f64, f64)>, movido: bool } }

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
}

impl Default for Vista {
    fn default() -> Self {
        Vista { herramienta: Herramienta::Elegir, k: 1.0, vb: (0.0, 0.0), lienzo: Rect::NOTHING, ajustado: false, tex: None, arrastre: None, espacio: false,
            escribiendo_pct: None, ultima_tecla: std::time::Instant::now(), color_txt: String::new(), tiempos: vec![], leyendo: false, texto_listo: false, nota: String::new() }
    }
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
            } else if !self.nota.is_empty() { ui.label(RichText::new(&self.nota).weak()); }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(egui::Button::new(RichText::new("Listo").color(Color32::WHITE)).fill(acento).min_size(egui::vec2(90.0, 30.0)).corner_radius(15)).on_hover_text("Guardar los cambios en la recreación").clicked() { acc = Accion::Listo; }
            });
        });
        acc
    }

    /// El panel de lo elegido: sitio, color y Borrar.
    fn inspector(&mut self, ui: &mut egui::Ui, est: &mut Estudio) {
        let Some(c) = est.caja_sel() else { return };
        ui.label(RichText::new(if est.sel.len() == 1 { match est.sel[0] { Ref::P(_) => "Pieza", Ref::C(_) => "Texto" } } else { "Varias piezas" }).strong());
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
            let r = ui.add(egui::TextEdit::singleline(&mut self.color_txt).desired_width(70.0).id(egui::Id::unique("color_hex")));
            if r.lost_focus() { let t = self.color_txt.trim().to_uppercase(); if t.len() == 7 && t.starts_with('#') && t[1..].chars().all(|c| c.is_ascii_hexdigit()) && t != fill.to_uppercase() { est.color(&t); } }
        });
        if let Ref::C(i) = est.sel[0] { let e = &est.sc.cajas[i];
            // con escala horizontal (la fuente estrechada o ensanchada, como en Photoshop), también su anchura
            let ancho = if e.esc > 0.0 && (e.esc - 1.0).abs() > 0.005 { format!(" · ancho {} %", (e.esc * 1000.0).round() / 10.0) } else { String::new() };
            ui.label(RichText::new(format!("{} {} · {} px{}", e.font, e.wt, (e.size * 10.0).round() / 10.0, ancho)).weak()); }
        if ui.button("Borrar").on_hover_text("Supr").clicked() { est.borrar(); }
    }

    /// El Estudio entero. Devuelve Listo o Cancelar cuando se pulsan.
    pub fn ui(&mut self, ui: &mut egui::Ui, est: &mut Estudio) -> Accion {
        let ctx = ui.ctx().clone();
        let acento = if ui.visuals().dark_mode { Color32::from_rgb(0x4F, 0x86, 0xF7) } else { Color32::from_rgb(0x25, 0x63, 0xEB) };
        let mut acc = Accion::Nada;
        egui::Panel::top("estudio_barra").frame(egui::Frame::new().fill(ui.visuals().panel_fill).inner_margin(egui::Margin::symmetric(12, 8))).show(ui, |ui| { acc = self.barra(ui, est, acento); });
        if !est.sel.is_empty() && est.tx.is_none() {
            egui::Panel::right("estudio_inspector").resizable(false).default_size(220.0).frame(egui::Frame::new().fill(ui.visuals().window_fill).inner_margin(egui::Margin::symmetric(12, 10))).show(ui, |ui| self.inspector(ui, est));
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
            let cursor = if self.espacio || matches!(self.arrastre, Some(Arrastre::Vista { .. })) { egui::CursorIcon::Grab } else if self.herramienta == Herramienta::Texto { egui::CursorIcon::Text } else { egui::CursorIcon::Default };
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
                else if self.herramienta == Herramienta::Elegir {
                    let pe = self.a_escena(p0);
                    // escribiendo: un clic fuera del texto termina
                    if est.tx.is_some() { est.terminar_texto(); }
                    let e = est.elegir_en(pe);
                    if let Some(r) = e { if !est.sel.contains(&r) { if mayus { est.sel.push(r); } else { est.sel = vec![r]; } } let ini = est.empezar_mover(); self.arrastre = Some(Arrastre::Mover { desde: pe, ini, movido: false }); }
                    else if !mayus { est.sel.clear(); }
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
            }
        }
        let suelto = resp.drag_stopped() || medio_suelto || (self.arrastre.is_some() && !ui.input(|i| i.pointer.any_down()));
        if suelto {
            if let Some(Arrastre::Mover { movido, .. }) = self.arrastre.take() { est.soltar(movido); self.repintar(est, "soltar"); } else { self.arrastre = None; }
        }
        // clic: elegir, o con la herramienta de texto, un texto nuevo
        if resp.clicked() {
            if let Some(p) = resp.interact_pointer_pos() {
                let pe = self.a_escena(p);
                match self.herramienta {
                    Herramienta::Elegir => { est.clic(pe, mayus); self.repintar(est, "clic"); }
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
