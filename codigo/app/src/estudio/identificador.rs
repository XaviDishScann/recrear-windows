//! El recorte se hace sobre la imagen original. El PNG que se muestra es el mismo
//! que se guarda o se envía, únicamente tras pulsar el botón de consulta.
mod local;
use super::{Estudio, Ref, Vista};
use crate::{
    identificar::{self, Candidata},
    trabajo,
};
use eframe::egui::{self, Color32, ColorImage, Pos2, Rect, RichText, TextureHandle};
use std::sync::mpsc::{self, Receiver, TryRecvError};

const VARIABLE: &str = "RECREAR_WHATFONTIS_KEY";
const WEB: &str = "https://www.whatfontis.com";
const ALTERNATIVA: &str = "https://www.myfonts.com/pages/whatthefont";
type Caja = [usize; 4]; // X, Y, ancho, alto en píxeles del original.
type Respuesta = Result<Vec<Candidata>, String>;

struct Recorte {
    png: Vec<u8>,
    imagen: ColorImage,
    textura: TextureHandle,
}

pub(super) struct Identificador {
    local: local::Local,
    original: Option<TextureHandle>,
    inicio: Option<Pos2>,
    caja: Option<Caja>,
    muestra_inicial: Option<(Caja, usize, usize)>,
    recorte: Option<Recorte>,
    clave: String,
    espera_pegado: Option<std::time::Instant>,
    pendiente: Option<Receiver<Respuesta>>,
    respuesta: Option<Respuesta>,
    consultar: fn(&str, &[u8]) -> Respuesta,
    sin_red: bool,
    aviso: String,
}

fn limitar(w: usize, h: usize, a: [f64; 2], b: [f64; 2]) -> Option<Caja> {
    if !a.into_iter().chain(b).all(f64::is_finite) {
        return None;
    }
    let eje = |x: f64, y: f64, max: usize| {
        let ini = (x.min(y).floor() as usize).min(max);
        let fin = (x.max(y).ceil() as usize).min(max);
        (ini, fin.saturating_sub(ini))
    };
    let (x, ancho) = eje(a[0], b[0], w);
    let (y, alto) = eje(a[1], b[1], h);
    (ancho > 0 && alto > 0).then_some([x, y, ancho, alto])
}

/// Si la caja se ha movido en el Estudio, la tinta original sigue en el lugar donde se leyó.
fn seleccion(est: &Estudio) -> Option<Caja> {
    let [mut x, mut y, mut w, mut h] = est.caja_sel()?;
    if let [Ref::C(i)] = est.sel.as_slice() {
        let c = &est.sc.cajas[*i];
        if !c.doc_geo.is_empty() {
            let mut limites = [
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ];
            for linea in &c.doc_geo {
                let [cx, cy, ancho, alto, angulo] = linea.p;
                let (s, c) = angulo.sin_cos();
                let dx = (ancho * c.abs() + alto * s.abs()) / 2.0;
                let dy = (alto * c.abs() + ancho * s.abs()) / 2.0;
                limites[0] = limites[0].min(cx - dx);
                limites[1] = limites[1].min(cy - dy);
                limites[2] = limites[2].max(cx + dx);
                limites[3] = limites[3].max(cy + dy);
            }
            [x, y, w, h] = [
                limites[0],
                limites[1],
                limites[2] - limites[0],
                limites[3] - limites[1],
            ];
        }
    }
    let margen = (h * 0.10).clamp(2.0, 12.0);
    limitar(
        est.lienzo.w,
        est.lienzo.h,
        [x - margen, y - margen],
        [x + w + margen, y + h + margen],
    )
}

/// Solo para la vista previa. No crear una segunda textura de la página entera a alta resolución.
fn textura(ctx: &egui::Context, w: usize, h: usize, px: &[u8]) -> TextureHandle {
    let max = ctx.input(|i| i.max_texture_side).min(1600).max(1);
    let escala = (w.max(h) as f64 / max as f64).max(1.0);
    let ancho = (w as f64 / escala).round().max(1.0) as usize;
    let alto = (h as f64 / escala).round().max(1.0) as usize;
    let mut imagen = ColorImage::filled([ancho, alto], Color32::WHITE);
    for j in 0..alto {
        for i in 0..ancho {
            let k = 4 * ((j * h / alto) * w + i * w / ancho);
            imagen.pixels_mut()[j * ancho + i] =
                Color32::from_rgba_unmultiplied(px[k], px[k + 1], px[k + 2], px[k + 3]);
        }
    }
    ctx.load_texture("fuente_original", imagen, egui::TextureOptions::LINEAR)
}

impl Vista {
    /// El cuadro tiene su propio teclado. No procesar atajos del documento o del lienzo mientras esté abierto.
    pub fn identificando(&self) -> bool {
        self.identificador.is_some()
    }
    pub(crate) fn cerrar_identificador(&mut self) {
        self.identificador = None;
    }

    #[cfg(test)]
    pub(crate) fn sustituir_consulta(
        &mut self,
        sin_red: bool,
        consultar: fn(&str, &[u8]) -> Respuesta,
    ) {
        let f = self.identificador.as_mut().unwrap();
        f.consultar = consultar;
        f.sin_red = sin_red;
    }

    pub(super) fn boton_fuente(&mut self, ui: &mut egui::Ui, est: &mut Estudio) {
        if ui
            .button("Identificar fuente")
            .on_hover_text("Recortar letras del original y buscar familias comerciales o gratuitas")
            .clicked()
        {
            est.terminar_texto();
            self.buscar = None;
            self.espacio = false;
            let caja = seleccion(est);
            let muestra_inicial = caja.and_then(|caja| {
                let [Ref::C(i)] = est.sel.as_slice() else {
                    return None;
                };
                let c = &est.sc.cajas[*i];
                if c.doc_text.is_empty() {
                    return None;
                }
                let texto = c.doc_text.join(" ");
                let letras = texto
                    .chars()
                    .filter(|c| c.is_alphabetic())
                    .collect::<std::collections::HashSet<_>>();
                let cifras = texto.chars().filter(|c| c.is_numeric()).count();
                Some((caja, letras.len(), cifras))
            });
            let mut local = local::Local::default();
            if let [Ref::C(i)] = est.sel.as_slice() {
                if let [linea] = est.sc.cajas[*i].doc_text.as_slice() {
                    local.texto = linea.clone();
                }
            }
            let mut f = Identificador {
                local,
                original: None,
                inicio: None,
                caja,
                muestra_inicial,
                recorte: None,
                clave: String::new(),
                espera_pegado: None,
                pendiente: None,
                respuesta: None,
                consultar: identificar::consultar,
                sin_red: identificar::sin_red(),
                aviso: String::new(),
            };
            if f.caja.is_some() {
                f.preparar(ui.ctx(), est);
            }
            self.identificador = Some(f);
        }
    }

    pub(super) fn ventana_fuente(&mut self, ctx: &egui::Context, est: &mut Estudio) {
        let Some(f) = &mut self.identificador else {
            return;
        };
        f.recibir();
        let modal = egui::Modal::new(egui::Id::unique("fuente_externa")).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 66.0).clamp(245.0, 570.0));
            ui.set_height((ctx.content_rect().height() - 64.0).clamp(160.0, 626.0));
            ui.spacing_mut().button_padding = egui::vec2(8.0, 5.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Identificar fuente").strong().size(18.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Cerrar").on_hover_text("Esc").clicked() {
                        ui.close();
                    }
                });
            });
            ui.separator();
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if !self.fuentes_pdf.is_empty() {
                        ui.collapsing(format!("Fuentes declaradas en esta página ({})", self.fuentes_pdf.len()), |ui| {
                            ui.label("El PDF declara estos nombres para la página. Pueden corresponder a otros textos.");
                            for nombre in &self.fuentes_pdf { ui.label(nombre); }
                        });
                    }
                    if f.recorte.is_none() {
                        f.elegir(ui, est);
                    } else {
                        f.consulta(ui,est);
                    }
                    if !f.aviso.is_empty() {
                        ui.label(&f.aviso);
                    }
                });
        });
        if modal.should_close() {
            self.cerrar_identificador();
        }
    }
}

impl Identificador {
    fn preparar(&mut self, ctx: &egui::Context, est: &Estudio) {
        let Some(caja @ [_, _, w, h]) = self.caja else {
            return;
        };
        let l = &est.lienzo;
        self.aviso.clear();
        let recorte = (|| -> Result<Recorte, String> {
            let png = identificar::recortar(l.original(), l.w, l.h, caja)?;
            let rgba = image::load_from_memory_with_format(&png, image::ImageFormat::Png)
                .map_err(|_| "No se pudo comprobar el PNG del recorte.")?
                .into_rgba8();
            let imagen = ColorImage::from_rgba_unmultiplied([w, h], &rgba);
            let textura = textura(ctx, w, h, &rgba);
            Ok(Recorte {
                png,
                imagen,
                textura,
            })
        })();
        match recorte {
            Ok(recorte) => {
                self.recorte = Some(recorte);
                self.original = None;
            }
            Err(e) => self.aviso = e,
        }
    }

    fn elegir(&mut self, ui: &mut egui::Ui, est: &Estudio) {
        let l = &est.lienzo;
        ui.label("Arrastra un rectángulo sobre una línea del original. Incluye varias letras y evita datos privados.");
        let tex = self
            .original
            .get_or_insert_with(|| textura(ui.ctx(), l.w, l.h, l.original()));
        let k = (ui.available_width() / l.w as f32)
            .min((ui.ctx().content_rect().height() * 0.50) / l.h as f32);
        let tam = egui::vec2(l.w as f32, l.h as f32) * k;
        let r = ui
            .vertical_centered(|ui| {
                ui.add(egui::Image::new((tex.id(), tam)).sense(egui::Sense::drag()))
                    .accessible_name("Original para recortar")
                    .on_hover_cursor(egui::CursorIcon::Crosshair)
            })
            .inner;
        if r.drag_started() {
            self.inicio = ui
                .input(|i| i.pointer.press_origin())
                .or(r.interact_pointer_pos());
        }
        if let (Some(a), Some(b)) = (self.inicio, r.interact_pointer_pos()) {
            let original = |p: Pos2| {
                [
                    ((p.x - r.rect.left()) / r.rect.width()) as f64 * l.w as f64,
                    ((p.y - r.rect.top()) / r.rect.height()) as f64 * l.h as f64,
                ]
            };
            self.caja = limitar(l.w, l.h, original(a), original(b));
            self.aviso.clear();
        }
        if r.drag_stopped() {
            self.inicio = None;
        }
        if let Some([x, y, w, h]) = self.caja {
            let punto = |x: usize, y: usize| {
                r.rect.min
                    + egui::vec2(
                        x as f32 / l.w as f32 * r.rect.width(),
                        y as f32 / l.h as f32 * r.rect.height(),
                    )
            };
            let marco = Rect::from_min_max(punto(x, y), punto(x + w, y + h));
            let p = ui.painter();
            p.rect_stroke(marco, 0, (3.0, Color32::WHITE), egui::StrokeKind::Middle);
            p.rect_stroke(
                marco,
                0,
                (1.5, Color32::from_rgb(37, 99, 235)),
                egui::StrokeKind::Middle,
            );
        }
        let mut caja = self.caja.unwrap_or([0, 0, l.w, l.h]);
        ui.horizontal_wrapped(|ui| {
            for (i, nombre) in ["X", "Y", "Ancho", "Alto"].into_iter().enumerate() {
                let max = if i % 2 == 0 { l.w } else { l.h };
                let rango = if i < 2 {
                    0..=max - 1
                } else {
                    1..=max - caja[i - 2]
                };
                ui.label(nombre);
                ui.add(egui::DragValue::new(&mut caja[i]).range(rango))
                    .accessible_name(format!("{nombre} del recorte"));
            }
        });
        if caja != self.caja.unwrap_or([0, 0, l.w, l.h]) {
            self.caja = Some(caja);
            self.aviso.clear();
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(self.caja.is_some(), egui::Button::new("Ver recorte"))
                .clicked()
            {
                self.preparar(ui.ctx(), est);
            }
            ui.weak("Todavía no se envía nada.");
        });
    }

    fn recibir(&mut self) {
        let Some(rx) = &self.pendiente else { return };
        self.respuesta = Some(match rx.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("La consulta se interrumpió.".into()),
        });
        self.pendiente = None;
    }

    fn consulta(&mut self, ui: &mut egui::Ui, est: &mut Estudio) {
        let Some(recorte) = &self.recorte else { return };
        let [w, h] = recorte.imagen.resolution();
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("Recorte original · {w} × {h} px"));
            ui.weak(format!("PNG · {} kB", recorte.png.len().div_ceil(1000)));
        });
        let k = (ui.available_width() / w as f32)
            .min(138.0 / h as f32)
            .min(4.0);
        ui.vertical_centered(|ui| {
            ui.image((recorte.textura.id(), egui::vec2(w as f32, h as f32) * k))
                .accessible_name("Vista previa del recorte original");
        });
        let mut ajustar = false;
        ui.horizontal_wrapped(|ui| {
            ajustar = ui
                .add_enabled(
                    self.pendiente.is_none(),
                    egui::Button::new("Ajustar recorte"),
                )
                .clicked();
            if ui.button("Copiar imagen").clicked() {
                ui.ctx().copy_image(recorte.imagen.clone());
                self.aviso = "Recorte copiado al portapapeles.".into();
            }
            if ui.button("Guardar PNG").clicked() {
                if let Some(p) = rfd::FileDialog::new()
                    .set_file_name("recorte-fuente.png")
                    .add_filter("PNG", &["png"])
                    .save_file()
                {
                    self.aviso = trabajo::guardar(&p, &recorte.png)
                        .map_or_else(|e| e, |_| "Recorte guardado.".into());
                }
            }
        });
        if let Some(caja) = self.caja {
            ajustar |= self
                .local
                .mostrar(ui, est, caja, &recorte.png, self.pendiente.is_none());
        }
        if ajustar {
            self.local.limpiar();
            self.recorte = None;
            self.respuesta = None;
            self.aviso.clear();
            return;
        }
        if let Some((caja, letras, cifras)) = self.muestra_inicial {
            if self.caja == Some(caja) {
                ui.strong(format!(
                    "Lectura original · {letras} letras distintas · {cifras} cifras"
                ));
            }
        }
        ui.label("Varias familias pueden verse iguales. El parecido no confirma la identidad de la fuente.");
        if ui
            .link("Ampliar la muestra con más letras del mismo estilo")
            .clicked()
            && self.pendiente.is_none()
        {
            self.local.limpiar();
            self.recorte = None;
            self.respuesta = None;
            self.aviso.clear();
            return;
        }
        if self.sin_red {
            ui.separator();
            ui.strong("Modo local");
            ui.label("RECREAR_SIN_RED está activo. Puedes copiar o guardar el recorte. Los enlaces y las consultas externas están desactivados.");
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("Búsqueda manual sin clave");
            ui.hyperlink_to("WhatFontIs", WEB);
            ui.hyperlink_to("WhatTheFont", ALTERNATIVA);
            ui.hyperlink_to("Adobe Fonts", "https://fonts.adobe.com/");
            ui.hyperlink_to("Matcherator", "https://www.fontsquirrel.com/matcherator");
        });
        ui.separator();
        ui.strong("Consulta opcional a WhatFontIs");
        ui.label("Al enviar, WhatFontIs recibirá el PNG que ves y tu clave de API. Puede consumir cuota. Revisa que el recorte no contenga datos personales.");
        let entorno = std::env::var(VARIABLE)
            .ok()
            .filter(|s| !s.trim().is_empty());
        let pista = if entorno.is_some() {
            "Se usará la clave de RECREAR_WHATFONTIS_KEY"
        } else {
            "Clave de API de WhatFontIs"
        };
        let id = egui::Id::unique("whatfontis_api");
        let activo = self.pendiente.is_none();
        let sin_texto = "No se recibió texto. Copia la clave y vuelve a pegarla.";
        if activo && ui.memory(|m| m.has_focus(id)) {
            ui.input_mut(|i| {
                for evento in &mut i.events {
                    if let egui::Event::Paste(texto) = evento {
                        self.espera_pegado = None;
                        *texto = texto.trim().to_owned();
                        if texto.is_empty() || texto.contains(['\r', '\n']) {
                            texto.clear();
                            self.aviso = "Pega una sola línea de texto con la clave.".into();
                        } else {
                            self.aviso.clear();
                        }
                    } else if matches!(evento, egui::Event::PasteImage(_)) {
                        self.espera_pegado = None;
                        self.aviso = sin_texto.into();
                    }
                }
            });
        }
        if self.espera_pegado.is_some_and(|t| t.elapsed().as_millis() >= 500) {
            self.espera_pegado = None;
            self.aviso = sin_texto.into();
        }
        let r = ui.horizontal(|ui| {
            let ancho = (ui.available_width() - 80.0).max(80.0);
            let r = ui.add_enabled(activo, egui::TextEdit::singleline(&mut self.clave)
                .id(id).password(true).hint_text(pista).desired_width(ancho)).accessible_name("Clave de API de WhatFontIs")
                .on_hover_text("La clave que escribas solo se usa en esta consulta. También puedes definir RECREAR_WHATFONTIS_KEY.");
            let pegar = ui.add_enabled(activo, egui::Button::new("Pegar")).clicked();
            let mut menu = false;
            r.context_menu(|ui| {
                if ui.button("Pegar").clicked() {
                    menu = true;
                    ui.close();
                }
            });
            if activo && (pegar || menu) {
                r.request_focus();
                self.espera_pegado = Some(std::time::Instant::now());
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::RequestPaste);
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(510));
            }
            r
        }).inner;
        // egui conserva un historial por campo incluso si está enmascarado. No retener la clave allí.
        if let Some(mut estado) = egui::TextEdit::load_state(ui.ctx(), r.id) {
            estado.clear_undoer();
            estado.store(ui.ctx(), r.id);
        }
        if self.pendiente.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Buscando sugerencias…");
            });
        } else if ui
            .add_enabled(
                !self.clave.trim().is_empty() || entorno.is_some(),
                egui::Button::new("Enviar recorte a WhatFontIs"),
            )
            .clicked()
        {
            let clave = std::mem::take(&mut self.clave);
            let clave = if clave.trim().is_empty() {
                entorno.unwrap_or_default()
            } else {
                clave
            };
            let png = recorte.png.clone();
            let (tx, rx) = mpsc::channel();
            let ctx = ui.ctx().clone();
            self.aviso.clear();
            self.respuesta = None;
            self.pendiente = Some(rx);
            let consultar = self.consultar;
            std::thread::spawn(move || {
                let _ = tx.send(consultar(clave.trim(), &png));
                ctx.request_repaint();
            });
        }
        match &self.respuesta {
            Some(Ok(lista)) if lista.is_empty() => {
                ui.label("Sin sugerencias. Prueba con otra línea más nítida.");
            }
            Some(Ok(lista)) => {
                ui.separator();
                ui.strong("Sugerencias de WhatFontIs");
                ui.label("Compara las formas y comprueba la licencia en cada sitio antes de usar una fuente.");
                for c in lista {
                    ui.horizontal_wrapped(|ui| {
                        if c.url.is_empty() {
                            ui.strong(&c.nombre);
                        } else {
                            ui.hyperlink_to(&c.nombre, &c.url);
                        }
                        ui.weak(format!("{} · {}", c.sitio, c.licencia));
                        if ui.small_button("Copiar nombre").clicked() {ui.ctx().copy_text(c.nombre.clone());}
                    });
                }
            }
            Some(Err(e)) => {
                ui.colored_label(ui.visuals().error_fg_color, e);
            }
            None => {}
        }
    }
}
