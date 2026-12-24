//! Un juego de contornos para la vista, el PNG y el SVG con texto a curvas.
//! La fuente ya lleva el eje de peso, la compensación geométrica y la escala X.
use super::{Caja, Cara, Run};
use resvg::tiny_skia as ts;
use skia_safe::{AlphaType, Canvas, ColorType, ImageInfo, Matrix, Path, PathVerb, Point};
use std::fmt::Write;

pub fn matriz_caja(e: &Caja) -> Matrix {
    let mut m = Matrix::default();
    if let Some(t) =
        e.t.as_ref()
            .filter(|t| t.dx != 0. || t.dy != 0. || t.rot != 0.)
    {
        let px = e.bb[0] + e.bb[2] / 2.;
        let py = e.bb[1] + e.bb[3] / 2.;
        m.pre_translate(((px + t.dx) as f32, (py + t.dy) as f32));
        m.pre_rotate(t.rot as f32, None);
        m.pre_translate((-(px as f32), -(py as f32)));
    }
    m
}

pub(crate) fn tramo(cara: &Cara, r: &Run, y: f64) -> Path {
    cara.trazo_ws(&r.t, r.size, r.tr, r.ws, r.x, y)
}

/// Las uniones redondeadas al engrosar un glifo estático pueden producir
/// cónicas racionales. SVG y tiny-skia usan las mismas cuadráticas subdivididas.
fn curvas(p: &Path, matriz: &Matrix) -> Option<ts::Path> {
    let transformado;
    let p = if matriz.is_identity() {
        p
    } else {
        transformado = p.with_transform(matriz);
        &transformado
    };
    let mut b = ts::PathBuilder::new();
    for seg in p.iter() {
        let pts = seg.points();
        match seg.verb() {
            PathVerb::Move => b.move_to(pts[0].x, pts[0].y),
            PathVerb::Line => b.line_to(pts[1].x, pts[1].y),
            PathVerb::Quad => b.quad_to(pts[1].x, pts[1].y, pts[2].x, pts[2].y),
            PathVerb::Cubic => {
                b.cubic_to(pts[1].x, pts[1].y, pts[2].x, pts[2].y, pts[3].x, pts[3].y)
            }
            PathVerb::Close => b.close(),
            PathVerb::Conic => {
                let mut quads = [Point::default(); 33];
                let n = Path::convert_conic_to_quads(
                    pts[0],
                    pts[1],
                    pts[2],
                    seg.conic_weight(),
                    &mut quads,
                    4,
                )?;
                for q in quads.get(1..=2 * n)?.chunks_exact(2) {
                    b.quad_to(q[0].x, q[0].y, q[1].x, q[1].y);
                }
            }
        }
    }
    b.finish()
}

/// Se serializa cada f32 sin truncar a dos decimales, incluso tras un giro.
pub(crate) fn datos_svg(p: &Path, m: &Matrix) -> Option<String> {
    use ts::PathSegment::*;
    let forma = curvas(p, m)?;
    let mut d = String::new();
    for seg in forma.segments() {
        match seg {
            MoveTo(a) => write!(d, "M{} {}", a.x, a.y),
            LineTo(a) => write!(d, "L{} {}", a.x, a.y),
            QuadTo(a, b) => write!(d, "Q{} {} {} {}", a.x, a.y, b.x, b.y),
            CubicTo(a, b, c) => write!(d, "C{} {} {} {} {} {}", a.x, a.y, b.x, b.y, c.x, c.y),
            Close => write!(d, "Z"),
        }
        .ok()?;
    }
    Some(d)
}

/// Aplicar la misma cobertura que resvg sobre el fondo real del tramo. No
/// se añaden bitmaps al SVG. La reserva temporal está acotada por el recorte.
pub(super) fn pintar(cv: &Canvas, p: &Path, pa: &skia_safe::Paint) -> Option<()> {
    if !cv.is_clip_rect() || !pa.is_anti_alias() {
        return None;
    }
    let forma = curvas(p, &cv.local_to_device_as_3x3())?;
    let a = forma.bounds();
    let clip = cv.device_clip_bounds()?;
    let x = (a.left().floor() as i32).saturating_sub(2).max(clip.left);
    let y = (a.top().floor() as i32).saturating_sub(2).max(clip.top);
    let x1 = (a.right().ceil() as i32).saturating_add(2).min(clip.right);
    let y1 = (a.bottom().ceil() as i32)
        .saturating_add(2)
        .min(clip.bottom);
    if x1 <= x || y1 <= y {
        return Some(());
    }
    let (w, h) = ((x1 - x) as usize, (y1 - y) as usize);
    if w.checked_mul(h)? > 4_194_304 {
        return None;
    }
    let info = ImageInfo::new(
        (w as i32, h as i32),
        ColorType::RGBA8888,
        AlphaType::Premul,
        None,
    );
    let mut pixels = vec![0u8; w * h * 4];
    if !cv.read_pixels(&info, &mut pixels, w * 4, (x, y)) {
        return None;
    }
    let mut mapa = ts::PixmapMut::from_bytes(&mut pixels, w as u32, h as u32)?;
    let c = pa.color();
    let mut tinta = ts::Paint::default();
    tinta.set_color_rgba8(c.r(), c.g(), c.b(), c.a());
    mapa.fill_path(
        &forma,
        &tinta,
        ts::FillRule::Winding,
        ts::Transform::from_translate(-(x as f32), -(y as f32)),
        None,
    );
    cv.write_pixels(&info, &pixels, w * 4, (x, y)).then_some(())
}
