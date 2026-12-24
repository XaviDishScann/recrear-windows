//! Superposiciones del comparador. Las medidas viven en el sistema de
//! coordenadas de la imagen, independientemente de la ampliación o los PPP.
use egui::{Color32, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, pos2, vec2};

const ACENTO: Color32 = Color32::from_rgb(97, 229, 255);
const OSCURO: Color32 = Color32::from_rgb(14, 26, 39);

fn zona(p: &Painter, r: Rect, visible: Rect, dims: [usize; 2]) -> Option<Rect> {
    let recorte = r.intersect(visible).intersect(p.clip_rect());
    (!dims.contains(&0) && r.is_finite() && recorte.is_positive()).then_some(recorte)
}

/// Líneas en los bordes de los píxeles. Solo se recorren índices visibles,
/// conservando la misma fase a ambos lados de la barra de comparación.
pub(super) fn cuadricula(p: &Painter, r: Rect, visible: Rect, dims: [usize; 2]) {
    let Some(z) = zona(p, r, visible, dims) else {
        return;
    };
    let ppp = f64::from(p.pixels_per_point());
    let paso = [
        f64::from(r.width()) / dims[0] as f64,
        f64::from(r.height()) / dims[1] as f64,
    ];
    if ppp * paso[0].min(paso[1]) < 8.0 - 1e-5 {
        return;
    }
    let p = p.with_clip_rect(z);
    let pixel = (1.0 / ppp) as f32;
    for eje in 0..2 {
        let origen = f64::from(r.min[eje]);
        let indice = |v: f32| (f64::from(v) - origen) / paso[eje];
        let inicio = (indice(z.min[eje]).ceil() as usize).max(1);
        let fin = (indice(z.max[eje]).floor() as usize).min(dims[eje] - 1);
        if inicio > fin {
            continue;
        }
        // Cota por eje incluso si el entorno asigna un lienzo virtual enorme.
        let salto = (fin - inicio + 1).div_ceil(2048);
        for i in (inicio..=fin).step_by(salto) {
            let borde = (origen + i as f64 * paso[eje]) * ppp;
            let v = ((borde.floor() + 0.5) / ppp) as f32;
            let linea = |v: f32| {
                if eje == 0 {
                    [pos2(v, z.top()), pos2(v, z.bottom())]
                } else {
                    [pos2(z.left(), v), pos2(z.right(), v)]
                }
            };
            let mayor = i % 10 == 0;
            let color = if mayor {
                Color32::from_rgba_unmultiplied(29, 152, 217, 165)
            } else {
                Color32::from_rgba_unmultiplied(110, 132, 152, 92)
            };
            p.line_segment(linea(v), Stroke::new(pixel, color));
            if paso[eje] * ppp >= 16.0 {
                p.line_segment(
                    linea(v - pixel),
                    Stroke::new(pixel, Color32::from_white_alpha(34)),
                );
            }
        }
    }
}

/// Ángulo desde la horizontal hacia la derecha, positivo hacia abajo.
pub(super) fn lectura(a: [f64; 2], b: [f64; 2]) -> String {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let distancia = dx.hypot(dy);
    if !distancia.is_finite() {
        return "—".into();
    }
    if distancia == 0.0 {
        return "0,00 px  ·  —".into();
    }
    let angulo = dy.atan2(dx).to_degrees();
    let angulo = if angulo.abs() < 0.005 { 0.0 } else { angulo };
    format!("{distancia:.2} px  ·  {angulo:.2}°").replace('.', ",")
}

/// Recorta el segmento y conserva la posición de sus extremos reales. La
/// etiqueta sigue al tramo visible sin simular un punto de medida en el borde.
fn segmento(a: Pos2, b: Pos2, z: Rect) -> Option<[Pos2; 2]> {
    let delta = b - a;
    let (mut inicio, mut fin) = (0_f32, 1_f32);
    for eje in 0..2 {
        if delta[eje] == 0.0 {
            if !(z.min[eje]..=z.max[eje]).contains(&a[eje]) {
                return None;
            }
            continue;
        }
        let s = (z.min[eje] - a[eje]) / delta[eje];
        let t = (z.max[eje] - a[eje]) / delta[eje];
        inicio = inicio.max(s.min(t));
        fin = fin.min(s.max(t));
        if inicio > fin {
            return None;
        }
    }
    Some([a + delta * inicio, a + delta * fin])
}

pub(super) fn regla(
    p: &Painter,
    r: Rect,
    visible: Rect,
    dims: [usize; 2],
    a: [f64; 2],
    b: [f64; 2],
) {
    let Some(z) = zona(p, r, visible, dims) else {
        return;
    };
    let proyectar = |v: [f64; 2]| {
        pos2(
            (f64::from(r.left()) + v[0] * f64::from(r.width()) / dims[0] as f64) as f32,
            (f64::from(r.top()) + v[1] * f64::from(r.height()) / dims[1] as f64) as f32,
        )
    };
    let (u, v) = (proyectar(a), proyectar(b));
    if !u.is_finite() || !v.is_finite() {
        return;
    }
    let Some(tramo) = segmento(u, v, z) else {
        return;
    };
    let p = p.with_clip_rect(z);
    if tramo[0] != tramo[1] {
        p.line_segment(tramo, Stroke::new(3.5, Color32::from_black_alpha(185)));
        p.line_segment(tramo, Stroke::new(1.5, ACENTO));
    }
    for centro in [u, v] {
        if z.contains(centro) {
            p.circle_stroke(centro, 5.0, Stroke::new(4.0, OSCURO));
            p.circle_stroke(centro, 5.0, Stroke::new(1.8, ACENTO));
            p.circle_filled(centro, 1.4, OSCURO);
            p.circle_filled(centro, 0.85, Color32::WHITE);
        }
    }

    let texto = p.layout_no_wrap(lectura(a, b), FontId::monospace(12.0), Color32::WHITE);
    let margen = vec2(9., 5.);
    let tam = texto.size() + 2.0 * margen;
    let interior = z.shrink(4.);
    if tam.x > interior.width() || tam.y > interior.height() {
        return;
    }
    let medio = tramo[0] + (tramo[1] - tramo[0]) * 0.5;
    let linea = tramo[1] - tramo[0];
    let normal = if linea.length_sq() > 0.01 {
        vec2(-linea.y, linea.x).normalized()
    } else {
        vec2(0., 1.)
    };
    let separacion = normal.abs().dot(tam) * 0.5 + 12.;
    let candidatos = [medio - normal * separacion, medio + normal * separacion];
    let centro = candidatos
        .into_iter()
        .map(|c| c.clamp(interior.min + tam * 0.5, interior.max - tam * 0.5))
        .max_by(|a, b| {
            (*a - medio)
                .dot(normal)
                .abs()
                .total_cmp(&(*b - medio).dot(normal).abs())
        })
        .unwrap();
    let caja = Rect::from_center_size(centro, tam);
    p.rect_filled(caja, 6, OSCURO);
    p.rect_stroke(caja, 6, Stroke::new(1., ACENTO), StrokeKind::Inside);
    p.galley(caja.min + margen, texto, Color32::WHITE);
}
