use super::geometria::Geometria;
use super::*;
use egui::{Pos2, Rect, Sense, Stroke, pos2, vec2};

const ACENTO: Color32 = Color32::from_rgb(86, 70, 205);

/// Estado transitorio de los gestos. Nunca modifica la escena al navegar.
#[derive(Default)]
pub(super) struct EstadoLienzo {
    desfase: f32,
    parte_inicial: f32,
    redimension: Option<Redimension>,
    escala_en_curso: f32,
    escala_mostrada: f32,
}

struct Redimension {
    indice: usize,
    base: Geometria,
    ancla: Pos2,
    eje: Vec2,
    origen: Pos2,
}

impl Redimension {
    /// Proyección sobre la diagonal en coordenadas de escena. Mantiene fija
    /// la esquina opuesta incluso con rotación, perspectiva y zoom.
    fn aplicar(&self, cursor: Pos2) -> Geometria {
        let mut g = self.base.clone();
        let ratio = 1. + (cursor - self.origen).dot(self.eje) / self.eje.length_sq().max(1e-9);
        g.escala = (self.base.escala * ratio).clamp(0.001, 100.);
        let centro = self.ancla + (pos2(g.x, g.y) - self.ancla) * (g.escala / self.base.escala);
        g.x = centro.x;
        g.y = centro.y;
        g
    }
}

fn extremos(g: &Geometria) -> [Pos2; 4] {
    [[0., 0.], [g.ancho, 0.], [g.ancho, g.alto], [0., g.alto]].map(|p| {
        let [x, y] = g.proyectar(p);
        pos2(x, y)
    })
}

/// La prueba de puntero se hace en el plano del objeto y descarta huecos
/// transparentes. Solo rasterizamos los vectores candidatos durante el clic.
fn cubre(c: &Capa, punto: Pos2, escala: f32) -> bool {
    if !c.visible || c.fija || c.fx.opacidad <= 0. {
        return false;
    }
    let g = &c.geo;
    let Some([x, y]) = g.inversa([punto.x, punto.y]) else {
        return false;
    };
    if !(0.0..g.ancho).contains(&x) || !(0.0..g.alto).contains(&y) {
        return false;
    }
    let z = escala.min(1536.0 / (g.ancho.max(g.alto) * g.escala));
    let Ok(im) = c.fuente(z) else { return false };
    let u = ((x / g.ancho * im.w as f32) as usize).min(im.w.saturating_sub(1));
    let v = ((y / g.alto * im.h as f32) as usize).min(im.h.saturating_sub(1));
    im.rgba.get(4 * (v * im.w + u) + 3).is_some_and(|a| *a > 0)
}

fn marca(p: &egui::Painter, centro: Pos2, alto: Rect, activo: bool) {
    let linea = [pos2(centro.x, alto.top()), pos2(centro.x, alto.bottom())];
    p.line_segment(linea, Stroke::new(3., Color32::from_black_alpha(80)));
    p.line_segment(linea, Stroke::new(1.5, Color32::WHITE));
    p.circle(
        centro,
        15.,
        if activo { ACENTO } else { Color32::WHITE },
        Stroke::new(1., Color32::from_black_alpha(50)),
    );
    let tinta = if activo {
        Color32::WHITE
    } else {
        Color32::from_rgb(36, 36, 41)
    };
    for signo in [-1., 1.] {
        let medio = centro + vec2(7. * signo, 0.);
        for dy in [-4., 4.] {
            p.line_segment(
                [medio, centro + vec2(3. * signo, dy)],
                Stroke::new(1.6, tinta),
            );
        }
    }
    for (texto, x, margen) in [
        ("Original", alto.left() + 40., centro.x - alto.left()),
        ("Edición", alto.right() - 40., alto.right() - centro.x),
    ] {
        if margen > 84. && alto.height() > 72. {
            let c = pos2(x, alto.top() + 19.);
            p.rect_filled(
                Rect::from_center_size(c, vec2(66., 22.)),
                5.,
                Color32::from_black_alpha(188),
            );
            p.text(
                c,
                egui::Align2::CENTER_CENTER,
                texto,
                egui::FontId::proportional(12.),
                Color32::WHITE,
            );
        }
    }
}

impl Taller {
    fn dibujar_obra(&mut self, ctx: &egui::Context, escala: f32) {
        if let Some(rx) = &self.proceso {
            match rx.try_recv() {
                Ok((n, r)) => {
                    self.proceso = None;
                    self.dibujada = n;
                    match r {
                        Ok(f) => {
                            self.interaccion.escala_mostrada = self.interaccion.escala_en_curso;
                            let im = egui::ColorImage::from_rgba_unmultiplied([f.w, f.h], &f.rgba);
                            if let Some(t) = &mut self.vista {
                                t.set(im, egui::TextureOptions::LINEAR);
                            } else {
                                self.vista = Some(ctx.load_texture(
                                    "taller-creativo",
                                    im,
                                    egui::TextureOptions::LINEAR,
                                ));
                            }
                        }
                        Err(e) => self.nota = e,
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.proceso = None;
                    self.dibujada = self.revision;
                    self.nota = "No se pudo generar la vista previa".into();
                }
                _ => {}
            }
        }
        // Solo una tarea en vuelo. Si hay cambios intermedios, encolar el último.
        let (w, h) = (self.obra.w as f32, self.obra.h as f32);
        let max = ctx.input(|i| i.max_texture_side).clamp(1, 8192) as f32;
        // A 100 % es prioritario alinear los píxeles reales. No reutilizar la
        // miniatura anterior solo porque el salto desde 97 % fue pequeño.
        let fisica = escala * ctx.pixels_per_point();
        let nativa = (fisica - 1.).abs() < 0.00001 && w.max(h) <= max;
        let limite = (4_500_000. / (w * h))
            .sqrt()
            .max(if fisica >= 1. { 1. } else { 0. })
            .min(max / w.max(h));
        let escala = if nativa {
            1.
        } else {
            fisica.clamp(0.00001, 12.).min(limite)
        };
        if (self.ultima_escala - escala).abs() > 0.07 * escala
            || self.ultima_escala == 0.
            || (escala == 1. && self.ultima_escala != 1.)
        {
            self.ultima_escala = escala;
            self.revision += 1;
        }
        if self.proceso.is_none() && self.dibujada != self.revision {
            let (tx, rx) = mpsc::channel();
            self.interaccion.escala_en_curso = escala;
            self.proceso = Some(rx);
            let mut obra = self.obra.clone();
            let n = self.revision;
            let ctx = ctx.clone();
            if self.sin_efectos
                && let Some(c) = obra.capas.get_mut(self.indice)
            {
                c.fx = efectos::Efectos::default();
                c.pincel = Default::default();
            }
            std::thread::spawn(move || {
                let _ = tx.send((n, obra.render(escala)));
                ctx.request_repaint();
            });
        }
        if self.proceso.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
    /// Compara con el mismo paso de muestreo que la vista cargada, también
    /// mientras llega una nueva resolución en segundo plano.
    fn preparar_original(&mut self, ctx: &egui::Context) {
        let (Some(original), Some(vista)) = (&self.original, &self.vista) else {
            return;
        };
        let [w, h] = vista.resolution();
        if self
            .tex_original
            .as_ref()
            .is_some_and(|t| t.resolution() == [w, h])
        {
            return;
        }
        let escala = self.interaccion.escala_mostrada;
        let (an, al) = (self.obra.w as f32, self.obra.h as f32);
        let imagen = if [original.w, original.h] == [w, h] && escala == 1. {
            egui::ColorImage::from_rgba_unmultiplied([w, h], &original.rgba)
        } else {
            let mut pix = vec![0; w * h * 4];
            Geometria::nueva(an * 0.5, al * 0.5, an, al).pintar(
                &original.rgba,
                original.w,
                original.h,
                &mut pix,
                w,
                h,
                escala,
            );
            egui::ColorImage::from_rgba_unmultiplied([w, h], &pix)
        };
        self.tex_original =
            Some(ctx.load_texture("referencia-creativa", imagen, egui::TextureOptions::LINEAR));
    }
    pub(super) fn lienzo(&mut self, ui: &mut Ui) {
        let area = ui.available_rect_before_wrap();
        if !area.is_positive() {
            return;
        }
        let respuesta = ui.allocate_rect(area, Sense::click_and_drag());
        let p = ui.painter_at(area);
        let dim = vec2(self.obra.w as f32, self.obra.h as f32);
        let fit = ((area.width() - 64.) / dim.x)
            .min((area.height() - 64.) / dim.y)
            .max(0.0001);
        if (respuesta.hovered() || respuesta.dragged())
            && let Some(raton) = ui
                .input(|i| i.pointer.hover_pos())
                .filter(|r| area.contains(*r))
        {
            let factor = ui.input(|i| {
                if i.zoom_delta() != 1. {
                    i.zoom_delta()
                } else {
                    (i.smooth_scroll_delta.y * 0.0035).exp()
                }
            });
            if factor != 1. {
                let z = (self.zoom * factor)
                    .clamp(0.00001_f32.max(self.zoom.min(0.08)), 128_f32.max(self.zoom));
                let a = raton - area.center();
                self.pan = a - (a - self.pan) * (z / self.zoom);
                self.zoom = z;
            }
        }
        let k = fit * self.zoom;
        self.escala_fisica = k * ui.ctx().pixels_per_point();
        self.dibujar_obra(ui.ctx(), k);
        if self.comparar {
            self.preparar_original(ui.ctx());
        }
        let margen = (area.size() + dim * k) * 0.5 - vec2(24., 24.);
        self.pan.x = self.pan.x.clamp(-margen.x.max(0.), margen.x.max(0.));
        self.pan.y = self.pan.y.clamp(-margen.y.max(0.), margen.y.max(0.));
        let mut marco = Rect::from_center_size(area.center() + self.pan, dim * k);
        if (self.escala_fisica - 1.).abs() < 0.00001 {
            let densidad = ui.ctx().pixels_per_point();
            let inicio = pos2(
                (marco.min.x * densidad).round() / densidad,
                (marco.min.y * densidad).round() / densidad,
            );
            marco = Rect::from_min_size(inicio, marco.size());
        }
        self.marco = marco;
        let visible = marco.intersect(area);
        let (pos, inicio, mov, down, alt) = ui.input(|i| {
            (
                i.pointer.interact_pos(),
                i.pointer.primary_pressed()
                    || i.pointer.button_pressed(egui::PointerButton::Middle),
                i.pointer.delta(),
                i.pointer.primary_down() || i.pointer.middle_down(),
                i.modifiers.alt,
            )
        });
        let mano =
            self.mano || ui.input(|i| i.key_down(egui::Key::Space) || i.pointer.middle_down());
        // Las flechas actúan en píxeles del documento y respetan los campos
        // de edición. Los modificadores de la pluma y el pincel siguen libres.
        if !down && !inicio && !mano && ui.is_enabled() && !ui.ctx().egui_wants_keyboard_input() {
            self.mover_teclado(ui);
        }
        if inicio || !down {
            self.agarre = None;
            if inicio {
                self.interaccion.redimension = None;
            }
        }
        let dividido = self.comparar
            && visible.is_positive()
            && self.tex_original.is_some()
            && self.original.is_some();
        let eje = |parte: f32| pos2(visible.left() + visible.width() * parte, visible.center().y);
        let sobre = dividido
            && respuesta.hovered()
            && pos.is_some_and(|r| {
                let d = r - eje(self.divisor);
                d.length() <= 17. || (d.x.abs() < 4. && d.y.abs() < visible.height() / 2.)
            });
        if !dividido {
            self.dividiendo = false
        }
        if inicio
            && sobre
            && !mano
            && let Some(r) = pos
        {
            self.dividiendo = true;
            self.interaccion.desfase = r.x - eje(self.divisor).x;
            self.interaccion.parte_inicial = self.divisor;
            self.agarre = None;
            self.interaccion.redimension = None;
        }
        let corta = self.dividiendo;
        if corta {
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                self.divisor = self.interaccion.parte_inicial;
                self.dividiendo = false;
            } else if respuesta.double_clicked() {
                self.divisor = 0.5;
            } else if let Some(r) = pos {
                self.divisor = ((r.x - self.interaccion.desfase - visible.left())
                    / visible.width())
                .clamp(0., 1.);
            }
            if !down {
                self.dividiendo = false
            }
        }
        let corte = eje(self.divisor);
        p.rect_filled(
            marco.translate(vec2(3., 5.)),
            1.,
            Color32::from_black_alpha(40),
        );
        p.rect_filled(marco, 0., Color32::WHITE);
        if self.obra.transparente {
            let r = marco.intersect(area);
            if r.is_positive() {
                let fondo = ui.painter_at(r);
                for y in 0..=(r.height() / 13.) as i32 {
                    for x in (y % 2..=(r.width() / 13.) as i32).step_by(2) {
                        fondo.rect_filled(
                            Rect::from_min_size(
                                r.min + vec2(x as f32, y as f32) * 13.,
                                vec2(13., 13.),
                            ),
                            0.,
                            Color32::from_gray(228),
                        );
                    }
                }
            }
        }
        let p = if dividido {
            if let Some(t) = &self.tex_original {
                let izquierda = Rect::from_min_max(area.min, pos2(corte.x, area.bottom()));
                p.with_clip_rect(izquierda).image(
                    t.id(),
                    marco,
                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                    Color32::WHITE,
                );
            }
            p.with_clip_rect(Rect::from_min_max(pos2(corte.x, area.top()), area.max))
        } else {
            p
        };
        if let Some(t) = &self.vista {
            p.image(
                t.id(),
                marco,
                Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                Color32::WHITE,
            );
        } else if self.proceso.is_some() {
            p.text(
                area.center(),
                egui::Align2::CENTER_CENTER,
                "Preparando lienzo…",
                egui::FontId::proportional(15.),
                Color32::DARK_GRAY,
            );
        }
        if dividido {
            marca(&ui.painter_at(area), corte, visible, corta || sobre);
        }
        if corta || (sobre && !mano && !down && self.interaccion.redimension.is_none()) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            return;
        }
        let referencia = dividido && pos.is_some_and(|r| r.x < corte.x);
        if respuesta.hovered() {
            ui.ctx().set_cursor_icon(if mano || referencia {
                egui::CursorIcon::Grab
            } else if self.pluma || self.retocar {
                egui::CursorIcon::Crosshair
            } else {
                egui::CursorIcon::Move
            });
        }
        if inicio && respuesta.hovered() && (mano || referencia) {
            self.agarre = Some(Agarre::Pan);
        }
        if matches!(self.agarre, Some(Agarre::Pan)) {
            if !inicio {
                self.pan += mov;
                ui.ctx().request_repaint();
            }
            return;
        }
        let a_escena = |r: Pos2| ((r - marco.min) / k).to_pos2();
        if !self.pluma
            && !self.retocar
            && !mano
            && !referencia
            && respuesta.hovered()
            && let Some(r) = pos
        {
            let mut tirador = false;
            if self.ver_guias
                && !self.solo
                && let Some(c) = self
                    .obra
                    .capas
                    .get(self.indice)
                    .filter(|c| c.visible && !c.fija)
            {
                let puntos = extremos(&c.geo);
                if let Some((i, &v)) = puntos
                    .iter()
                    .enumerate()
                    .find(|(_, v)| (marco.min + v.to_vec2() * k).distance(r) < 7.)
                {
                    ui.ctx().set_cursor_icon(if i % 2 == 0 {
                        egui::CursorIcon::ResizeNwSe
                    } else {
                        egui::CursorIcon::ResizeNeSw
                    });
                    tirador = true;
                    if inicio {
                        let ancla = puntos[(i + 2) % 4];
                        self.interaccion.redimension = Some(Redimension {
                            indice: self.indice,
                            base: c.geo.clone(),
                            ancla,
                            eje: v - ancla,
                            origen: a_escena(r),
                        });
                    }
                }
            }
            if inicio && !tirador {
                if !marco.contains(r) {
                    return;
                }
                let Some(i) = self
                    .obra
                    .capas
                    .iter()
                    .rposition(|c| cubre(c, a_escena(r), self.escala_fisica))
                else {
                    return;
                };
                self.seleccionar(i);
                self.pluma = false;
            }
        }
        let escalando = self.interaccion.redimension.is_some();
        if let Some(redim) = &self.interaccion.redimension
            && let Some(c) = self.obra.capas.get_mut(redim.indice).filter(|c| !c.fija)
            && let Some(r) = pos
        {
            let nueva = redim.aplicar(a_escena(r));
            if nueva.validar() {
                c.geo = nueva
            }
        }
        if !down {
            self.interaccion.redimension = None;
        }
        let Some(c) = self.obra.capas.get_mut(self.indice) else {
            return;
        };
        if !c.visible {
            return;
        }
        let g = c.geo.clone();
        let pantalla = |a: [f32; 2]| {
            let v = g.proyectar(a);
            marco.min + vec2(v[0], v[1]) * k
        };
        let local = |r: Pos2| {
            let t = (r - marco.min) / k;
            g.inversa([t.x, t.y])
        };
        let azul = ACENTO;
        let dentro =
            |v: [f32; 2]| (0.0..=g.ancho).contains(&v[0]) && (0.0..=g.alto).contains(&v[1]);
        if self.retocar
            && !c.fija
            && let Some(r) = pos
            && let Some([x, y]) = local(r)
            && dentro([x, y])
        {
            if respuesta.hovered() && !mano {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
                let radio = c.pincel.radio();
                let borde: Vec<_> = (0..40)
                    .map(|i| {
                        let (a, b) = (std::f32::consts::TAU * i as f32 / 40.).sin_cos();
                        pantalla([x + a * radio, y + b * radio])
                    })
                    .collect();
                p.add(egui::Shape::closed_line(
                    borde.clone(),
                    Stroke::new(3., Color32::from_black_alpha(150)),
                ));
                p.add(egui::Shape::closed_line(
                    borde,
                    Stroke::new(1., Color32::WHITE),
                ));
            }
        }
        if inicio
            && respuesta.hovered()
            && !mano
            && !escalando
            && !c.fija
            && let Some(r) = pos
        {
            if self.retocar && matches!(c.arte, Contenido::Foto(_)) {
                if let Some(v) = local(r)
                    && dentro(v)
                {
                    c.pincel.comenzar(v);
                    self.agarre = Some(Agarre::Pincel);
                }
            } else if self.pluma
                && let Contenido::Pluma(t) = &mut c.arte
            {
                let mut cerca = None;
                let mut dist = 10.;
                for (i, n) in t.nodos.iter().enumerate() {
                    for (parte, q) in [n.p, n.entra, n.sale].into_iter().enumerate() {
                        if parte != 0 && Some(i) != self.punto {
                            continue;
                        }
                        let d = pantalla(q).distance(r);
                        if d < dist {
                            dist = d;
                            cerca = Some((i, parte));
                        }
                    }
                }
                if let Some((i, parte)) = cerca {
                    self.punto = Some(i);
                    self.agarre = Some(Agarre::Nodo(i, parte));
                } else if marco.contains(r)
                    && let Some(v) = local(r)
                    && t.nodos.len() < 6000
                    && dentro(v)
                {
                    let i = t.nodos.len();
                    t.agregar(v);
                    self.punto = Some(i);
                    self.agarre = Some(Agarre::Nodo(i, 2));
                }
            } else if let Some([x, y]) = local(r)
                && (0.0..=g.ancho).contains(&x)
                && (0.0..=g.alto).contains(&y)
            {
                self.agarre = Some(Agarre::Mover);
            }
        }
        if !inicio
            && !c.fija
            && mov != Vec2::ZERO
            && let Some(r) = pos
        {
            match self.agarre {
                Some(Agarre::Pincel) => {
                    if let Some(v) = local(r)
                        && dentro(v)
                    {
                        c.pincel.continuar(v);
                    }
                }
                Some(Agarre::Nodo(i, parte))
                    if let Contenido::Pluma(t) = &mut c.arte
                        && let Some(l) = local(r)
                        && l.iter().all(|n| n.abs() < 100000.) =>
                {
                    if alt
                        && parte != 0
                        && let Some(n) = t.nodos.get_mut(i)
                    {
                        n.unido = false
                    }
                    let q = if parte == 0 {
                        [l[0].clamp(0., g.ancho), l[1].clamp(0., g.alto)]
                    } else {
                        l
                    };
                    t.mover(i, parte, q);
                }
                Some(Agarre::Mover) => {
                    c.geo.x += mov.x / k;
                    c.geo.y += mov.y / k;
                }
                _ => {}
            }
        }
        if self.pluma
            && !self.solo
            && let Contenido::Pluma(t) = &c.arte
        {
            for (i, n) in t.nodos.iter().enumerate() {
                let a = pantalla(n.p);
                if self.punto == Some(i) {
                    for b in [n.entra, n.sale].map(pantalla) {
                        p.line_segment([a, b], Stroke::new(1.2, azul));
                        p.circle(b, 4., Color32::WHITE, Stroke::new(1.5, azul));
                    }
                }
                let color = if self.punto == Some(i) {
                    azul
                } else {
                    Color32::WHITE
                };
                p.circle(a, 4.5, color, Stroke::new(1.3, azul));
            }
        } else if self.ver_guias && !self.solo && !c.fija && !mano && !self.retocar {
            let esquinas = [[0., 0.], [g.ancho, 0.], [g.ancho, g.alto], [0., g.alto]].map(pantalla);
            for i in 0..4 {
                p.line_segment([esquinas[i], esquinas[(i + 1) % 4]], Stroke::new(1., azul));
                let asa = Rect::from_center_size(esquinas[i], vec2(8., 8.));
                p.rect_filled(asa, 1., Color32::WHITE);
                p.rect_stroke(asa, 1., Stroke::new(1.25, azul), egui::StrokeKind::Inside);
            }
        }
    }
    fn mover_teclado(&mut self, ui: &mut Ui) {
        let Some(c) = self
            .obra
            .capas
            .get_mut(self.indice)
            .filter(|c| c.visible && !c.fija)
        else {
            return;
        };
        let paso = ui.input_mut(|i| {
            let m = i.modifiers;
            if m.ctrl || m.command || m.mac_cmd {
                return Vec2::ZERO;
            }
            let unidad = if m.alt {
                0.1
            } else if m.shift {
                10.
            } else {
                1.
            };
            let mut delta = Vec2::ZERO;
            for (key, eje) in [
                (egui::Key::ArrowLeft, vec2(-1., 0.)),
                (egui::Key::ArrowRight, vec2(1., 0.)),
                (egui::Key::ArrowUp, vec2(0., -1.)),
                (egui::Key::ArrowDown, vec2(0., 1.)),
            ] {
                if i.consume_key(m, key) {
                    delta += eje * unidad
                }
            }
            delta
        });
        if paso == Vec2::ZERO {
            return;
        }
        if self.pluma
            && let Contenido::Pluma(trazo) = &mut c.arte
            && let Some(i) = self.punto
            && let Some(n) = trazo.nodos.get(i)
        {
            let [x, y] = c.geo.proyectar(n.p);
            if let Some([u, v]) = c.geo.inversa([x + paso.x, y + paso.y]) {
                trazo.mover(i, 0, [u.clamp(0., c.geo.ancho), v.clamp(0., c.geo.alto)]);
            }
        } else {
            c.geo.x += paso.x;
            c.geo.y += paso.y;
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use egui::{Event, PointerButton, RawInput};
    use std::sync::Arc;

    fn pulso(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        }
    }

    fn paso(t: &mut Taller, ctx: &egui::Context, eventos: Vec<Event>) {
        let mods = eventos
            .iter()
            .find_map(|e| match e {
                Event::Key { modifiers, .. } | Event::PointerButton { modifiers, .. } => {
                    Some(*modifiers)
                }
                _ => None,
            })
            .unwrap_or_default();
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(384., 384.))),
            events: std::iter::once(Event::ModifiersChanged(mods))
                .chain(eventos)
                .collect(),
            ..Default::default()
        };
        let out = ctx.run_ui(raw, |ui| t.lienzo(ui));
        assert!(!out.shapes.is_empty());
    }

    fn editor() -> (Taller, egui::Context) {
        let ctx = egui::Context::default();
        let mut t = Taller::abrir(None).unwrap();
        let f = Arc::new(Foto {
            w: 64,
            h: 64,
            rgba: vec![255; 64 * 64 * 4],
        });
        t.reemplazar(
            Escena::desde(Capa::nueva(
                "Origen",
                Contenido::Foto(f.clone()),
                64.,
                64.,
                64,
                64,
            )),
            None,
        );
        t.original = Some(f);
        t.comparar = true;
        paso(&mut t, &ctx, vec![]);
        // Esperar la señal del render, en lugar de depender del tiempo de ejecución.
        if let Some(rx) = t.proceso.take() {
            let r = rx.recv_timeout(std::time::Duration::from_secs(10)).unwrap();
            let (tx, rx) = mpsc::channel();
            tx.send(r).unwrap();
            t.proceso = Some(rx);
        }
        paso(&mut t, &ctx, vec![]);
        assert!(t.tex_original.is_some());
        (t, ctx)
    }

    #[test]
    fn pasos_de_teclado_y_pincel_con_modificadores() {
        let (mut t, ctx) = editor();
        for (modifiers, meta) in [
            (egui::Modifiers::NONE, 33.),
            (egui::Modifiers::SHIFT, 43.),
            (egui::Modifiers::ALT, 43.1),
        ] {
            let key = |pressed| Event::Key {
                key: egui::Key::ArrowRight,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            };
            paso(&mut t, &ctx, vec![key(true), key(false)]);
            assert!((t.obra.capas[0].geo.x - meta).abs() < 1e-4);
        }
        let inicial = t.obra.capas[0].pincel.clone();
        let p = pos2(245., 170.);
        t.retocar = true;
        paso(
            &mut t,
            &ctx,
            vec![
                Event::PointerMoved(p),
                Event::PointerButton {
                    pos: p,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::ALT,
                },
            ],
        );
        paso(&mut t, &ctx, vec![pulso(p, false)]);
        assert_ne!(inicial, t.obra.capas[0].pincel);
    }

    #[test]
    fn divisor_arrastrable_con_zoom_no_modifica_las_capas() {
        let (mut t, ctx) = editor();
        let inicial = t.obra.clone();
        let p = pos2(192., 192.);
        paso(&mut t, &ctx, vec![Event::PointerMoved(p), pulso(p, true)]);
        assert!(t.dividiendo);
        let fin = p + vec2(60., 0.);
        paso(
            &mut t,
            &ctx,
            vec![Event::PointerMoved(fin), Event::Zoom(1.5)],
        );
        assert!(t.zoom > 1. && t.divisor > 0.60 && t.divisor < 0.75);
        paso(&mut t, &ctx, vec![pulso(fin, false)]);
        assert!(!t.dividiendo);
        assert_eq!(inicial, t.obra);
        assert_eq!(t.escala_fisica, t.zoom * 5.);
    }

    #[test]
    fn mover_respeta_el_alfa_y_el_original() {
        let (mut t, ctx) = editor();
        let v = Arc::new(Foto {
            w: 4,
            h: 4,
            rgba: vec![0; 64],
        });
        t.agregar(Capa::nueva(
            "Transparente",
            Contenido::Foto(v),
            64.,
            64.,
            64,
            64,
        ));
        let p = pos2(258., 170.);
        let fin = p + vec2(20., -10.);
        paso(&mut t, &ctx, vec![Event::PointerMoved(p), pulso(p, true)]);
        assert_eq!(t.indice, 0);
        paso(&mut t, &ctx, vec![Event::PointerMoved(fin)]);
        paso(&mut t, &ctx, vec![pulso(fin, false)]);
        assert_eq!(t.obra.capas[0].geo.x, 36.);
        assert_eq!(t.obra.capas[1].geo.x, 32.);
        let editada = t.obra.clone();
        let p = pos2(100., 100.);
        paso(&mut t, &ctx, vec![Event::PointerMoved(p), pulso(p, true)]);
        paso(&mut t, &ctx, vec![Event::PointerMoved(p + vec2(8., 4.))]);
        assert_eq!(t.obra, editada);
        assert_eq!(t.pan, vec2(8., 4.));
    }

    #[test]
    fn escalar_con_perspectiva_deja_fija_la_esquina_opuesta() {
        let mut g = Geometria::nueva(109., 98., 175., 65.);
        g.giro = 37.;
        g.perspectiva_y = 0.3;
        g.perspectiva_x = -0.2;
        let puntos = extremos(&g);
        for i in 0..4 {
            let ancla = puntos[(i + 2) % 4];
            let origen = puntos[i];
            let eje = origen - ancla;
            let ajuste = Redimension {
                indice: 0,
                base: g.clone(),
                ancla,
                eje,
                origen,
            };
            let resultado = ajuste.aplicar(origen + eje * 0.35);
            let transformado = extremos(&resultado);
            assert!((resultado.escala - 1.35).abs() < 1e-5);
            assert!(transformado[(i + 2) % 4].distance(ancla) < 1e-4);
            assert!(transformado[i].distance(origen + eje * 0.35) < 1e-4);
        }
    }
}
