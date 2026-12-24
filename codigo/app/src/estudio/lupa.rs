//! Muestras sin interpolar del original y del resultado en las mismas coordenadas.
//! El mapa marca los cambios de cualquier magnitud y las cuatro cifras dan la diferencia absoluta.
use super::{Estudio, Vista};
use eframe::egui::{self, Color32, ColorImage, Pos2, Rect, RichText, StrokeKind, TextureHandle};

type Rgba = [u8; 4];
const IGUAL: Color32 = Color32::from_rgb(24, 33, 46);
const CAMBIO: Color32 = Color32::from_rgb(255, 132, 46);

#[derive(serde::Serialize,serde::Deserialize)]
#[serde(default)]
pub(super) struct Lupa {
    pub(super) activa: bool,
    fijada: bool,
    punto: Option<[usize; 2]>,
    escala: usize,
    #[serde(skip)]
    textura: Option<(TextureHandle, ColorImage)>,
}

impl Default for Lupa {
    fn default() -> Self {
        Self {
            activa: false,
            fijada: false,
            punto: None,
            escala: 8,
            textura: None,
        }
    }
}

fn muestra(original: &[u8], actual: &[u8], i: usize) -> [Rgba; 3] {
    let p = i * 4;
    let a: Rgba = original[p..p + 4].try_into().unwrap();
    let b: Rgba = actual[p..p + 4].try_into().unwrap();
    [a, b, std::array::from_fn(|k| a[k].abs_diff(b[k]))]
}

/// Una sola textura con tres ventanas. Los bordes que caen fuera del documento no tienen datos.
fn ventanas(est: &Estudio, [cx, cy]: [usize; 2], [w, h]: [usize; 2]) -> ColorImage {
    let l = &est.lienzo;
    let mut im = ColorImage::filled([3 * w, h], Color32::TRANSPARENT);
    for j in 0..h {
        let Some(y) = (cy + j).checked_sub(h / 2).filter(|&y| y < l.h) else {
            continue;
        };
        for i in 0..w {
            let Some(x) = (cx + i).checked_sub(w / 2).filter(|&x| x < l.w) else {
                continue;
            };
            let [a, b, delta] = muestra(l.original(), &l.px, y * l.w + x);
            let k = j * w * 3 + i;
            for (n, [r, g, b, a]) in [a, b].into_iter().enumerate() {
                im.pixels_mut()[k + n * w] = Color32::from_rgba_unmultiplied(r, g, b, a);
            }
            im.pixels_mut()[k + 2 * w] = if delta == [0; 4] { IGUAL } else { CAMBIO };
        }
    }
    im
}

impl Vista {
    pub(super) fn lupa(&mut self, ui: &mut egui::Ui, est: &Estudio) {
        if !self.lupa.activa {
            return;
        }
        let l = &est.lienzo;
        if !self.lupa.fijada && ui.is_enabled() && !egui::Popup::is_any_open(ui.ctx()) {
            if let Some(p) = ui
                .input(|i| i.pointer.hover_pos())
                .filter(|p| self.lienzo.contains(*p))
            {
                let (x, y) = self.a_escena(p);
                if x >= 0.0 && y >= 0.0 && x < l.w as f64 && y < l.h as f64 {
                    self.lupa.punto = Some([x.floor() as usize, y.floor() as usize]);
                }
            }
        }
        let lupa = &mut self.lupa;
        let p = lupa.punto.get_or_insert([l.w / 2, l.h / 2]);
        let [x, y] = *p;
        if x >= l.w || y >= l.h {
            lupa.punto = None;
            lupa.fijada = false;
            return;
        }
        let rgba = muestra(l.original(), &l.px, y * l.w + x);
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("X {x}   Y {y}"));
            let fijar = if lupa.fijada { "Seguir cursor" } else { "Fijar punto" };
            if ui.selectable_label(lupa.fijada, fijar).on_hover_text("F para fijar o volver a seguir el cursor. El punto fijado se actualiza al editar.").clicked() {
                lupa.fijada = !lupa.fijada;
            }
            ui.separator();
            for zoom in [4, 8, 16] {
                ui.selectable_value(&mut lupa.escala, zoom, format!("{zoom}×"));
            }
            ui.label(RichText::new("Naranja = píxeles distintos").size(12.5).weak()).on_hover_text("Compara R, G, B y alfa. Un solo nivel de diferencia se marca en naranja.");
        });
        ui.columns(3, |columnas| {
            let z = lupa.escala as f32;
            let impar = |pixeles: f32| ((pixeles / z) as usize).saturating_sub(1) | 1;
            let w = impar(columnas[0].available_width().min(520.0));
            let alto = if columnas[0].ctx().content_rect().height() >= 740.0 {
                112.0
            } else {
                80.0
            };
            let h = impar(alto);
            let imagen = ventanas(est, [x, y], [w, h]);
            let opciones = egui::TextureOptions::NEAREST;
            let (tex, anterior) = lupa.textura.get_or_insert_with(|| {
                (
                    columnas[0]
                        .ctx()
                        .load_texture("lupa", imagen.clone(), opciones),
                    imagen.clone(),
                )
            });
            if *anterior != imagen {
                tex.set(imagen.clone(), opciones);
                *anterior = imagen;
            }
            for (n, (ui, titulo)) in columnas
                .iter_mut()
                .zip(["Original", "Edición", "Diferencia absoluta"])
                .enumerate()
            {
                ui.vertical_centered(|ui| {
                    let [r, g, b, a] = rgba[n];
                    ui.strong(titulo);
                    let uv = Rect::from_min_max(
                        Pos2::new(n as f32 / 3.0, 0.0),
                        Pos2::new((n + 1) as f32 / 3.0, 1.0),
                    );
                    let tam = egui::vec2(w as f32 * z, h as f32 * z);
                    // La ampliación de las muestras no debe desplazar el documento.
                    let margen = (alto - tam.y) * 0.5;
                    ui.add_space(margen);
                    let rect = ui
                        .add(
                            egui::Image::new((tex.id(), tam))
                                .uv(uv)
                                .bg_fill(ui.visuals().faint_bg_color),
                        )
                        .accessible_name(format!("Lupa · {titulo}"))
                        .rect;
                    let centro = Rect::from_center_size(rect.center(), egui::Vec2::splat(z));
                    let pintar = ui.painter();
                    pintar.rect_stroke(
                        rect,
                        0,
                        (1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
                        StrokeKind::Outside,
                    );
                    pintar.rect_stroke(
                        centro.expand(1.0),
                        0,
                        (1.0, Color32::BLACK),
                        StrokeKind::Outside,
                    );
                    pintar.rect_stroke(centro, 0, (1.0, Color32::WHITE), StrokeKind::Outside);
                    ui.add_space(margen);
                    ui.label(
                        RichText::new(format!("RGBA  {r}  {g}  {b}  {a}"))
                            .monospace()
                            .size(12.0),
                    );
                });
            }
        });
    }

    pub(super) fn fijar_lupa(&mut self) {
        self.lupa.fijada = !self.lupa.fijada;
    }

    pub(super) fn punto_fijo(&self) -> Option<[usize; 2]> {
        self.lupa
            .punto
            .filter(|_| self.lupa.activa && self.lupa.fijada)
    }
}

impl Vista {
    pub(super) fn validar_lupa(&self,w:usize,h:usize)->Result<(),String>{
        if self.lupa.punto.is_some_and(|[x,y]|x>=w||y>=h) || !(1..=128).contains(&self.lupa.escala) {
            return Err("La posición de la lupa es inválida.".into());
        }
        Ok(())
    }
}
