//! Afinado al subpíxel de cada línea leída (nativo; la app web no lo tiene): con la fuente ya elegida, se buscan el
//! origen (x, y de la línea base), el cuerpo, el espaciado entre letras y el giro que hacen que la línea dibujada caiga
//! exactamente sobre su tinta en el Original. La medida es la suma de los cuadrados de la diferencia entre la tinta
//! (el color de cada píxel proyectado entre el fondo y el color del texto medidos) y la opacidad de la línea dibujada
//! con su contorno exacto y suavizado; la búsqueda es por patrones (Hooke–Jeeves) con pasos que se van partiendo
//! hasta la centésima de píxel. Si no mejora de verdad la coincidencia, la línea se queda como estaba.
use crate::fuentes::Cara;
use crate::lienzo::{Img, Tinta};
use skia_safe::Matrix;

fn rgb(h: &str) -> [f64; 3] { if h.len() < 7 { return [0.0; 3]; } [1, 3, 5].map(|i| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(0) as f64) }

/// Lo afinado de una línea: origen, cuerpo, espaciado y giro, y cuánto bajó la diferencia (0..1).
#[derive(Clone, Debug)]
pub struct Afinado { pub x: f64, pub y: f64, pub size: f64, pub sp: f64, pub ang: f64, pub ganancia: f64 }

/// Afina una línea escrita con `cara` (texto, cuerpo, espaciado, origen y giro) sobre el Original `src`, con su color
/// de texto `fg` y de fondo `bg` (#RRGGBB). None si la línea es demasiado pequeña o el contraste no da.
pub fn linea(src: &Img, cara: &Cara, text: &str, size: f64, sp: f64, x: f64, y: f64, ang: f64, fg: &str, bg: &str) -> Option<Afinado> {
    if text.trim().is_empty() || size < 6.0 { return None; }
    let (fgc, bgc) = (rgb(fg), rgb(bg)); let v = [fgc[0] - bgc[0], fgc[1] - bgc[1], fgc[2] - bgc[2]]; let vv = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    if vv.sqrt() < 40.0 { return None; }
    let w0 = cara.ancho(text, size, sp);
    // el recorte: la línea con su ascendente, su descendente y medio cuerpo de margen, girada
    let (c, s) = (ang.cos(), ang.sin());
    let pts: Vec<(f64, f64)> = [(-0.4 * size, -1.15 * size), (w0 + 0.4 * size, -1.15 * size), (-0.4 * size, 0.45 * size), (w0 + 0.4 * size, 0.45 * size)].iter().map(|&(u, q)| (x + c * u - s * q, y + s * u + c * q)).collect();
    let x0 = pts.iter().map(|p| p.0).fold(f64::MAX, f64::min).floor().max(0.0) as usize; let y0 = pts.iter().map(|p| p.1).fold(f64::MAX, f64::min).floor().max(0.0) as usize;
    let x1 = (pts.iter().map(|p| p.0).fold(f64::MIN, f64::max).ceil() as usize).min(src.w); let y1 = (pts.iter().map(|p| p.1).fold(f64::MIN, f64::max).ceil() as usize).min(src.h);
    if x1 <= x0 + 4 || y1 <= y0 + 4 { return None; }
    let (w, h) = (x1 - x0, y1 - y0);
    // la tinta del Original: cada píxel entre el fondo (0) y el color del texto (1)
    let mut ink = vec![0f32; w * h];
    for yy in 0..h { for xx in 0..w { let j = ((y0 + yy) * src.w + x0 + xx) * 4; let p = &src.rgba[j..j + 3];
        let t = (((p[0] as f64 - bgc[0]) * v[0] + (p[1] as f64 - bgc[1]) * v[1] + (p[2] as f64 - bgc[2]) * v[2]) / vv).clamp(0.0, 1.0); ink[yy * w + xx] = t as f32; } }
    let mut tin = Tinta::nueva(w, h);
    // el cuerpo y el espaciado se compensan (más cuerpo y menos espaciado dan casi el mismo ancho): se busca con el ancho
    // de la línea fijo al mover el cuerpo, y el espaciado sale de ese ancho. Así la forma de las letras decide el cuerpo
    let n = text.chars().count();
    let sp_de = |size: f64, wl: f64| if n > 1 { (wl - cara.ancho(text, size, 0.0)) / (n - 1) as f64 } else { 0.0 };
    let wl0 = cara.ancho(text, size, 0.0) + sp * n.saturating_sub(1) as f64;
    let mut cache: Option<(f64, f64, skia_safe::Path)> = None;
    let mut coste = |p: &[f64; 5], tin: &mut Tinta| -> f64 {
        let (px, py, ps, pw, pa) = (p[0], p[1], p[2], p[3], p[4]); let psp = sp_de(ps, pw);
        let path = match &cache { Some((a, b, pp)) if *a == ps && *b == psp => pp.clone(), _ => { let pp = cara.trazo(text, ps, psp, 0.0, 0.0); cache = Some((ps, psp, pp.clone())); pp } };
        let mut m = Matrix::new_identity(); m.pre_translate(((px - x0 as f64) as f32, (py - y0 as f64) as f32)); if pa != 0.0 { m.pre_rotate((pa * 180.0 / std::f64::consts::PI) as f32, None); }
        let a = tin.pintar(&path.with_transform(&m));
        let mut e = 0f64; for i in 0..ink.len() { let d = ink[i] as f64 - a[i] as f64 / 255.0; e += d * d; } e
    };
    let mut p = [x, y, size, wl0, ang];
    let e0 = coste(&p, &mut tin); let mut e = e0;
    let mut paso = [0.5, 0.5, 0.01 * size, 0.5, 0.002];
    let minimo = [0.005, 0.005, 0.0002 * size, 0.005, 0.00005];
    let mut vueltas = 0;
    while vueltas < 500 {
        let mut mejor = false;
        for k in 0..5 {
            for sg in [1.0, -1.0] {
                let mut q = p; q[k] += sg * paso[k];
                let eq = coste(&q, &mut tin); vueltas += 1;
                if eq < e { e = eq; p = q; mejor = true;
                    loop { let mut r = p; r[k] += sg * paso[k]; let er = coste(&r, &mut tin); vueltas += 1; if er < e && vueltas < 500 { e = er; p = r; } else { break; } }
                    break; }
            }
        }
        if !mejor { let mut todos = true; for k in 0..5 { paso[k] *= 0.5; if paso[k] > minimo[k] { todos = false; } } if todos { break; } }
    }
    let p = [p[0], p[1], p[2], sp_de(p[2], p[3]), p[4]];
    // no se mueve más de lo razonable: una línea bien leída no está a más de un cuarto de cuerpo de su sitio
    if (p[0] - x).abs() > 0.25 * size || (p[1] - y).abs() > 0.25 * size || (p[2] / size - 1.0).abs() > 0.08 || (p[4] - ang).abs() > 0.03 { return None; }
    let ganancia = if e0 > 0.0 { 1.0 - e / e0 } else { 0.0 };
    Some(Afinado { x: p[0], y: p[1], size: p[2], sp: p[3], ang: p[4], ganancia })
}
