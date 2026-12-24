//! El ancho depende de las métricas de la fuente, incluido el contador.
use egui::{self, Rect, pos2, vec2};

pub(super) fn mostrar(
    ui: &mut egui::Ui,
    zona: Rect,
    tarea: &str,
    avance: Option<(usize, usize)>,
    segundos: f32,
) {
    if !zona.is_positive() {
        return;
    }
    let maximo = (zona.width() - 16.).max(1.);
    let margen = 16_f32.min(maximo * 0.08);
    let icono = if maximo >= 160. { 30. } else { 0. };
    let ancho = (maximo - 2. * margen - icono).max(1.);
    let fuente = egui::TextStyle::Body.resolve(ui.style());
    let tinta = ui.visuals().strong_text_color();
    let estado = match avance {
        Some((n, total)) => format!("{n} de {total}  ·  {segundos:.0} s"),
        None => format!("{segundos:.0} s"),
    };
    let pintor = ui.painter_at(zona);
    let fila = pintor.layout_no_wrap(format!("{tarea}    {estado}"), fuente.clone(), tinta);
    let texto = if fila.size().x <= ancho {
        fila
    } else {
        pintor.layout(format!("{tarea}\n{estado}"), fuente, tinta, ancho)
    };
    let pista = avance.is_some_and(|(_, total)| total > 0);
    let alto = texto.size().y.max(20.);
    let dim = vec2(
        (texto.size().x + icono + 2. * margen).min(maximo),
        alto + if pista { 39. } else { 28. },
    );
    let caja = Rect::from_center_size(zona.center(), dim);
    pintor.rect_filled(caja, 12, ui.visuals().window_fill);
    pintor.rect_stroke(
        caja,
        12,
        ui.visuals().widgets.noninteractive.bg_stroke,
        egui::StrokeKind::Inside,
    );
    let centro = caja.top() + 14. + alto / 2.;
    if icono > 0. {
        let r = Rect::from_center_size(pos2(caja.left() + margen + 10., centro), vec2(20., 20.));
        ui.put(r, egui::Spinner::new().size(18.));
    }
    let inicio = pos2(caja.left() + margen + icono, centro - texto.size().y / 2.);
    pintor.with_clip_rect(caja).galley(inicio, texto, tinta);
    if let Some((n, total)) = avance.filter(|(_, total)| *total > 0) {
        let barra = Rect::from_min_size(
            pos2(caja.left() + margen, caja.bottom() - 14.),
            vec2(caja.width() - 2. * margen, 3.),
        );
        pintor.rect_filled(barra, 2, ui.visuals().widgets.inactive.bg_fill);
        let ancho = barra.width() * (n.min(total) as f32 / total as f32);
        if ancho > 0. {
            pintor.rect_filled(
                Rect::from_min_size(barra.min, vec2(ancho, 3.)),
                2,
                ui.visuals().selection.bg_fill,
            );
        }
    }
}
