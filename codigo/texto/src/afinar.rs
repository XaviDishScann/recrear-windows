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
pub struct Afinado { pub x: f64, pub y: f64, pub size: f64, pub sp: f64, pub ang: f64, pub ganancia: f64, pub err: f64 }

/// Afina una línea escrita con `cara` (texto, cuerpo, espaciado, origen y giro) sobre el Original `src`, con su color
/// de texto `fg` y de fondo `bg` (#RRGGBB). None si la línea es demasiado pequeña o el contraste no da.
pub fn linea(src: &Img, cara: &Cara, text: &str, size: f64, sp: f64, x: f64, y: f64, ang: f64, fg: &str, bg: &str) -> Option<Afinado> {
    linea_lim(src, cara, text, size, sp, x, y, ang, fg, bg, 0.25, 0.08, 500)
}
/// linea con sus límites: cuánto puede moverse el origen (en cuerpos) y cambiar el cuerpo (en tanto por uno).
pub fn linea_lim(src: &Img, cara: &Cara, text: &str, size: f64, sp: f64, x: f64, y: f64, ang: f64, fg: &str, bg: &str, lim_mov: f64, lim_cuerpo: f64, max_vueltas: usize) -> Option<Afinado> {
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
    while vueltas < max_vueltas {
        let mut mejor = false;
        for k in 0..5 {
            for sg in [1.0, -1.0] {
                let mut q = p; q[k] += sg * paso[k];
                let eq = coste(&q, &mut tin); vueltas += 1;
                if eq < e { e = eq; p = q; mejor = true;
                    loop { let mut r = p; r[k] += sg * paso[k]; let er = coste(&r, &mut tin); vueltas += 1; if er < e && vueltas < max_vueltas { e = er; p = r; } else { break; } }
                    break; }
            }
        }
        if !mejor { let mut todos = true; for k in 0..5 { paso[k] *= 0.5; if paso[k] > minimo[k] { todos = false; } } if todos { break; } }
    }
    let p = [p[0], p[1], p[2], sp_de(p[2], p[3]), p[4]];
    // no se mueve más de lo razonable: una línea bien leída no está a más de un cuarto de cuerpo de su sitio
    if (p[0] - x).abs() > lim_mov * size || (p[1] - y).abs() > lim_mov * size || (p[2] / size - 1.0).abs() > lim_cuerpo || (p[4] - ang).abs() > 0.03 { return None; }
    let ganancia = if e0 > 0.0 { 1.0 - e / e0 } else { 0.0 };
    Some(Afinado { x: p[0], y: p[1], size: p[2], sp: p[3], ang: p[4], ganancia, err: e })
}

/// Una cara candidata con su colocación de partida: familia, grosor, cursiva, cuerpo, espaciado, origen (x, y) y su nota de
/// la criba (la diferencia con la tinta, menor es mejor; 0 si no viene de la criba).
pub type Cand = (std::sync::Arc<crate::fuentes::Familia>, u16, bool, f64, f64, f64, f64, f64);

/// La criba de todas las caras del catálogo (nativo; la web compara solo unas pocas): cada cara se dibuja con el texto
/// leído, con el alto y el ancho de la tinta de la línea (cuerpo y espaciado salen de ahí) y su esquina sobre la de la
/// tinta, y se mide cuánto difiere de la tinta. Devuelve las `k` que menos difieren, cada una con su colocación.
pub fn cribar(src: &Img, f: &crate::ocr::Fuente, todas: &[crate::tipografia::Fam], k: usize) -> Vec<Cand> {
    use std::sync::Arc;
    let text = f.text.as_str(); let n = text.chars().count(); let size = f.size;
    if text.trim().is_empty() || size < 6.0 || n == 0 { return vec![]; }
    let (fgc, bgc) = (rgb(&f.fill), rgb(&f.bg)); let v = [fgc[0] - bgc[0], fgc[1] - bgc[1], fgc[2] - bgc[2]]; let vv = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    if vv.sqrt() < 40.0 { return vec![]; }
    let Some(c0) = f.fam.cara_cerca(f.wt, f.it) else { return vec![] };
    let w0 = c0.ancho(text, size, f.sp);
    let (c, s) = (f.ang.cos(), f.ang.sin()); let (x, y) = (f.x, f.y);
    let pts: Vec<(f64, f64)> = [(-0.6 * size, -1.3 * size), (w0 + 0.6 * size, -1.3 * size), (-0.6 * size, 0.6 * size), (w0 + 0.6 * size, 0.6 * size)].iter().map(|&(u, q)| (x + c * u - s * q, y + s * u + c * q)).collect();
    let x0 = pts.iter().map(|p| p.0).fold(f64::MAX, f64::min).floor().max(0.0) as usize; let y0 = pts.iter().map(|p| p.1).fold(f64::MAX, f64::min).floor().max(0.0) as usize;
    let x1 = (pts.iter().map(|p| p.0).fold(f64::MIN, f64::max).ceil() as usize).min(src.w); let y1 = (pts.iter().map(|p| p.1).fold(f64::MIN, f64::max).ceil() as usize).min(src.h);
    if x1 <= x0 + 4 || y1 <= y0 + 4 { return vec![]; }
    let (w, h) = (x1 - x0, y1 - y0);
    let mut ink = vec![0f32; w * h];
    for yy in 0..h { for xx in 0..w { let j = ((y0 + yy) * src.w + x0 + xx) * 4; let p = &src.rgba[j..j + 3];
        ink[yy * w + xx] = ((((p[0] as f64 - bgc[0]) * v[0] + (p[1] as f64 - bgc[1]) * v[1] + (p[2] as f64 - bgc[2]) * v[2]) / vv).clamp(0.0, 1.0)) as f32; } }
    // la caja de la tinta en el marco de la línea (sin su giro): u a lo largo, v hacia abajo
    let (mut u0, mut v0, mut u1, mut v1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for yy in 0..h { for xx in 0..w { if ink[yy * w + xx] >= 0.5 { for (dx, dy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
        let (px, py) = (xx as f64 + dx, yy as f64 + dy); let (u, v) = (c * px + s * py, -s * px + c * py);
        u0 = u0.min(u); u1 = u1.max(u); v0 = v0.min(v); v1 = v1.max(v); } } } }
    if u0 == f64::MAX || u1 <= u0 + 2.0 || v1 <= v0 + 2.0 { return vec![]; }
    let (wi, hi) = (u1 - u0, v1 - v0);
    let suma_ink: f64 = ink.iter().map(|&a| a as f64).sum();
    // las caras, en paralelo (cada hilo con su lienzo)
    let mut caras: Vec<(Arc<crate::fuentes::Familia>, u16, bool)> = vec![];
    for fm in todas { for &wt in &fm.f.pesos { caras.push((fm.f.clone(), wt, false)); } for &wt in &fm.f.pesos_it { caras.push((fm.f.clone(), wt, true)); } }
    use rayon::prelude::*;
    let mut res: Vec<Cand> = caras.par_iter().map_init(|| Tinta::nueva(w, h), |tin, (fm, wt, it)| -> Option<Cand> {
        let cara = fm.cara_estilo(*wt, *it)?;
        if !text.chars().all(|ch| ch.is_whitespace() || cara.tiene(ch as u32)) { return None; }
        let p100 = cara.trazo(text, 100.0, 0.0, 0.0, 0.0); let b = p100.bounds();
        if b.height() <= 0.0 || b.width() <= 0.0 { return None; }
        let sz = hi / (b.height() as f64 / 100.0); if !(sz.is_finite() && sz > 3.0 && sz > 0.6 * size && sz < 1.6 * size) { return None; }
        let sp = if n > 1 { (wi - b.width() as f64 * sz / 100.0) / (n - 1) as f64 } else { 0.0 };
        if sp.abs() > 0.5 * sz { return None; }
        let pth = cara.trazo(text, sz, sp, 0.0, 0.0);
        // su esquina sobre la de la tinta en el marco de la línea, y luego el giro de la línea
        let bb = pth.bounds(); let (du, dv) = (u0 - bb.left as f64, v0 - bb.top as f64);
        let mut m = Matrix::new_identity(); if f.ang != 0.0 { m.pre_rotate((f.ang * 180.0 / std::f64::consts::PI) as f32, None); } m.pre_translate((du as f32, dv as f32));
        let (tx, ty) = (c * du - s * dv, s * du + c * dv);
        let a = tin.pintar(&pth.with_transform(&m));
        let (mut e, mut sa) = (0f64, 0f64); for i in 0..ink.len() { let al = a[i] as f64 / 255.0; let d = ink[i] as f64 - al; e += d * d; sa += al; }
        Some((fm.clone(), *wt, *it, sz, sp, x0 as f64 + tx, y0 as f64 + ty, e / (suma_ink + sa).max(1.0)))
    }).flatten().collect();
    res.sort_by(|a, b| a.7.partial_cmp(&b.7).unwrap());
    if let Ok(fam) = std::env::var("RECREAR_DEPURA_CRIBA") { for (i, r) in res.iter().enumerate() { if r.0.nombre == fam { eprintln!("  criba-fam {} {} {} puesto {} nota {:.4} size {:.2}", r.0.nombre, r.1, r.2, i, r.7, r.3); } } eprintln!("  criba caras {}", res.len()); }
    res.truncate(k); res
}

/// La fuente de la línea, decidida con su dibujo afinado: la elegida y, con ella, sus grosores vecinos y las otras familias
/// que casi empataron; cada una se afina (mismo ancho de línea) y se queda la que menos difiere de la tinta. Otra fuente
/// solo gana si baja la diferencia un 3 % o más (un empate no cambia lo elegido).
pub fn elegir(src: &Img, f: &crate::ocr::Fuente, todas: &[crate::tipografia::Fam]) -> Option<(std::sync::Arc<crate::fuentes::Familia>, u16, bool, Afinado)> {
    use std::sync::Arc;
    let cara0 = f.fam.cara_cerca(f.wt, f.it)?; let n = f.text.chars().count();
    let ancho = cara0.ancho(&f.text, f.size, 0.0) + f.sp * n.saturating_sub(1) as f64;
    let prueba = |fm: &Arc<crate::fuentes::Familia>, w: u16, it: bool| -> Option<Afinado> {
        let c = fm.cara_estilo(w, it)?;
        let sp = if n > 1 { (ancho - c.ancho(&f.text, f.size, 0.0)) / (n - 1) as f64 } else { 0.0 };
        linea(src, &c, &f.text, f.size, sp, f.x, f.y, f.ang, &f.fill, &f.bg)
    };
    // primero el estilo: recta o cursiva, con la familia y el grosor leídos (la cursiva gana solo si dibuja claramente mejor)
    let mut it = f.it;
    let recta = if f.fam.pesos.contains(&f.wt) { prueba(&f.fam, f.wt, false) } else { None };
    let wi = { let mut p = f.fam.pesos_it.clone(); p.sort_by_key(|w| (*w as i32 - f.wt as i32).abs()); p.first().copied() };
    if let (Some(r), Some(wi)) = (recta.as_ref(), wi) { if let Some(c) = prueba(&f.fam, wi, true) { if c.err < 0.9 * r.err { it = true; } } }
    let pesos = |fm: &crate::fuentes::Familia| if it && !fm.pesos_it.is_empty() { fm.pesos_it.clone() } else { fm.pesos.clone() };
    let it_de = |fm: &crate::fuentes::Familia| it && !fm.pesos_it.is_empty();
    let w0 = { let mut p = pesos(&f.fam); p.sort_by_key(|w| (*w as i32 - f.wt as i32).abs()); p.first().copied().unwrap_or(f.wt) };
    let mut cands: Vec<(Arc<crate::fuentes::Familia>, u16, bool)> = vec![(f.fam.clone(), w0, it_de(&f.fam))];
    for w in pesos(&f.fam) { if w != w0 && (w as i32 - f.wt as i32).abs() <= 200 { cands.push((f.fam.clone(), w, it_de(&f.fam))); } }
    let best = f.cand.first().map(|c| c.2).unwrap_or(f.sc);
    for (nm, wt, sc) in f.cand.iter().filter(|c| c.0 != f.fam.nombre).take(3) {
        if *sc < 0.85 * best { continue; }
        if let Some(fm) = todas.iter().find(|q| &q.f.nombre == nm) { for w in pesos(&fm.f) { if (w as i32 - *wt as i32).abs() <= 100 { cands.push((fm.f.clone(), w, it_de(&fm.f))); } } }
    }
    let mut res: Vec<(Arc<crate::fuentes::Familia>, u16, bool, Afinado)> = vec![];
    for (fm, w, i) in cands { if let Some(a) = prueba(&fm, w, i) { res.push((fm, w, i, a)); } }
    // y las que mejor dibujan la tinta entre todas las del catálogo (la criba), afinadas desde su propia colocación
    if std::env::var_os("RECREAR_SIN_CRIBA").is_none() {
        // dos pasos: las 30 mejores de la criba con un afinado corto (80 pruebas) y las 6 mejores de ellas, afinadas del todo
        use rayon::prelude::*;
        let cr: Vec<Cand> = cribar(src, f, todas, 30).into_iter().filter(|c| !res.iter().any(|r| Arc::ptr_eq(&r.0, &c.0) && r.1 == c.1 && r.2 == c.2)).collect();
        let mut corto: Vec<(Cand, Afinado)> = cr.into_par_iter().filter_map(|c| { let cara = c.0.cara_estilo(c.1, c.2)?; let a = linea_lim(src, &cara, &f.text, c.3, c.4, c.5, c.6, f.ang, &f.fill, &f.bg, 0.5, 0.2, 80)?; Some((c, a)) }).collect();
        corto.sort_by(|a, b| a.1.err.partial_cmp(&b.1.err).unwrap());
        for (c, a0) in corto.into_iter().take(6) {
            if std::env::var_os("RECREAR_DEPURA_ELEGIR").is_some() { eprintln!("  criba {} {} {} nota {:.4} corto {:.2}", c.0.nombre, c.1, c.2, c.7, a0.err); }
            let Some(cara) = c.0.cara_estilo(c.1, c.2) else { continue };
            if let Some(a) = linea_lim(src, &cara, &f.text, a0.size, a0.sp, a0.x, a0.y, a0.ang, &f.fill, &f.bg, 0.5, 0.2, 500) { res.push((c.0, c.1, c.2, a)); }
        }
    }
    if std::env::var_os("RECREAR_DEPURA_ELEGIR").is_some() { for r in &res { eprintln!("  elegir {} {} {} err {:.2} size {:.2}", r.0.nombre, r.1, r.2, r.3.err, r.3.size); } }
    if res.is_empty() { return None; }
    let i0 = res.iter().position(|r| Arc::ptr_eq(&r.0, &f.fam) && r.1 == w0);
    let ib = (0..res.len()).min_by(|&a, &b| res[a].3.err.partial_cmp(&res[b].3.err).unwrap()).unwrap();
    let pick = match i0 { Some(i0) if res[ib].3.err > 0.97 * res[i0].3.err => i0, _ => ib };
    Some(res.swap_remove(pick))
}

/// El color del texto medido dentro de sus letras (nativo): con la línea ya afinada se dibuja su opacidad exacta y se
/// toma la mediana del Original en los píxeles que quedan del todo dentro de una letra (opacidad plena en él y en sus
/// cuatro vecinos). Así no entra el borde suavizado ni se extrapola. None si hay menos de 12 píxeles así (letra fina o
/// muy pequeña): entonces se queda el color de la lectura.
pub fn color_dentro(src: &Img, cara: &Cara, text: &str, size: f64, sp: f64, x: f64, y: f64, ang: f64) -> Option<String> {
    if text.trim().is_empty() || size < 4.0 { return None; }
    let w0 = cara.ancho(text, size, sp); let (c, s) = (ang.cos(), ang.sin());
    let pts: Vec<(f64, f64)> = [(-0.4 * size, -1.2 * size), (w0 + 0.4 * size, -1.2 * size), (-0.4 * size, 0.5 * size), (w0 + 0.4 * size, 0.5 * size)].iter().map(|&(u, q)| (x + c * u - s * q, y + s * u + c * q)).collect();
    let x0 = pts.iter().map(|p| p.0).fold(f64::MAX, f64::min).floor().max(0.0) as usize; let y0 = pts.iter().map(|p| p.1).fold(f64::MAX, f64::min).floor().max(0.0) as usize;
    let x1 = (pts.iter().map(|p| p.0).fold(f64::MIN, f64::max).ceil() as usize).min(src.w); let y1 = (pts.iter().map(|p| p.1).fold(f64::MIN, f64::max).ceil() as usize).min(src.h);
    if x1 <= x0 + 2 || y1 <= y0 + 2 { return None; }
    let (w, h) = (x1 - x0, y1 - y0);
    let mut tin = Tinta::nueva(w, h);
    let mut m = Matrix::new_identity(); m.pre_translate(((x - x0 as f64) as f32, (y - y0 as f64) as f32)); if ang != 0.0 { m.pre_rotate((ang * 180.0 / std::f64::consts::PI) as f32, None); }
    let a = tin.pintar(&cara.trazo(text, size, sp, 0.0, 0.0).with_transform(&m)).to_vec();
    let mut ch: [Vec<u8>; 3] = [vec![], vec![], vec![]];
    for yy in 1..h.saturating_sub(1) { for xx in 1..w.saturating_sub(1) {
        let i = yy * w + xx; if a[i] < 255 || a[i - 1] < 255 || a[i + 1] < 255 || a[i - w] < 255 || a[i + w] < 255 { continue; }
        let j = ((y0 + yy) * src.w + x0 + xx) * 4; for q in 0..3 { ch[q].push(src.rgba[j + q]); }
    } }
    if ch[0].len() < 12 { return None; }
    let med = |v: &mut Vec<u8>| { v.sort_unstable(); v[v.len() / 2] };
    let (r, g, b) = (med(&mut ch[0]), med(&mut ch[1]), med(&mut ch[2]));
    // dentro de las letras el color tiene que ser parejo (si no, la línea no cae sobre su tinta)
    let iqr = ch.iter().map(|v| v[3 * v.len() / 4] as i32 - v[v.len() / 4] as i32).max().unwrap_or(0);
    if iqr > 40 { return None; }
    Some(format!("#{r:02X}{g:02X}{b:02X}"))
}

/// color_dentro, aceptado solo si sigue siendo el color del texto: al menos al 60 % de la distancia al fondo del color leído.
pub fn color_texto(src: &Img, cara: &Cara, f: &crate::ocr::Fuente) -> Option<String> {
    let c = color_dentro(src, cara, &f.text, f.size, f.sp, f.x, f.y, f.ang)?;
    let (n, o, b) = (rgb(&c), rgb(&f.fill), rgb(&f.bg));
    let d = |a: [f64; 3], z: [f64; 3]| ((a[0] - z[0]).powi(2) + (a[1] - z[1]).powi(2) + (a[2] - z[2]).powi(2)).sqrt();
    if d(n, b) < 0.6 * d(o, b) { return None; }
    Some(c)
}

/// ¿Dibuja mejor la tinta la línea `a` o la `b`? (nativo) Las dos, con su fuente y su sitio, sobre el mismo recorte (el
/// que cubre a las dos) y con la tinta medida con el color y el fondo de `a`. true si `a` difiere menos. Sirve para no
/// quitar una primera palabra de verdad («I want…») que el lector tomó por un icono o una marca.
pub fn mejor_texto(src: &Img, a: &crate::ocr::Fuente, b: &crate::ocr::Fuente) -> Option<bool> { errores(src, a, b).map(|(ea, eb)| ea < eb) }
/// Lo que difieren de la tinta las líneas `a` y `b`, dibujadas sobre el mismo recorte (ver mejor_texto).
pub fn errores(src: &Img, a: &crate::ocr::Fuente, b: &crate::ocr::Fuente) -> Option<(f64, f64)> {
    let (fgc, bgc) = (rgb(&a.fill), rgb(&a.bg)); let v = [fgc[0] - bgc[0], fgc[1] - bgc[1], fgc[2] - bgc[2]]; let vv = v[0] * v[0] + v[1] * v[1] + v[2] * v[2];
    if vv.sqrt() < 30.0 { return None; }
    let ca = a.fam.cara_cerca(a.wt, a.it)?; let cb = b.fam.cara_cerca(b.wt, b.it)?;
    let pa = ca.trazo(&a.text, a.size, a.sp, 0.0, 0.0); let pb = cb.trazo(&b.text, b.size, b.sp, 0.0, 0.0);
    let mt = |f: &crate::ocr::Fuente| { let mut m = Matrix::new_identity(); m.pre_translate((f.x as f32, f.y as f32)); if f.ang != 0.0 { m.pre_rotate((f.ang * 180.0 / std::f64::consts::PI) as f32, None); } m };
    let (pa, pb) = (pa.with_transform(&mt(a)), pb.with_transform(&mt(b)));
    let (ba, bb) = (pa.bounds(), pb.bounds()); let m = 0.3 * a.size;
    let x0 = (ba.left.min(bb.left) as f64 - m).floor().max(0.0) as usize; let y0 = (ba.top.min(bb.top) as f64 - m).floor().max(0.0) as usize;
    let x1 = ((ba.right.max(bb.right) as f64 + m).ceil() as usize).min(src.w); let y1 = ((ba.bottom.max(bb.bottom) as f64 + m).ceil() as usize).min(src.h);
    if x1 <= x0 + 2 || y1 <= y0 + 2 { return None; }
    let (w, h) = (x1 - x0, y1 - y0);
    let mut ink = vec![0f32; w * h];
    for yy in 0..h { for xx in 0..w { let j = ((y0 + yy) * src.w + x0 + xx) * 4; let p = &src.rgba[j..j + 3];
        ink[yy * w + xx] = ((((p[0] as f64 - bgc[0]) * v[0] + (p[1] as f64 - bgc[1]) * v[1] + (p[2] as f64 - bgc[2]) * v[2]) / vv).clamp(0.0, 1.0)) as f32; } }
    let mut tin = Tinta::nueva(w, h); let mut m0 = Matrix::new_identity(); m0.pre_translate((-(x0 as f32), -(y0 as f32)));
    let err = |tin: &mut Tinta, p: &skia_safe::Path| { let al = tin.pintar(&p.with_transform(&m0)); let mut e = 0f64; for i in 0..ink.len() { let d = ink[i] as f64 - al[i] as f64 / 255.0; e += d * d; } e };
    let (ea, eb) = (err(&mut tin, &pa), err(&mut tin, &pb));
    Some((ea, eb))
}

/// Letras que Tesseract confunde al empezar una frase («1 want», «l want» por «I want»): con la fuente ya decidida se
/// dibujan las dos lecturas en el mismo sitio y se queda la que mejor cae sobre la tinta. Devuelve el texto corregido.
pub fn primera_letra(src: &Img, f: &crate::ocr::Fuente) -> Option<String> {
    let mut it = f.text.chars(); let c0 = it.next()?; let c1 = it.next()?; let c2 = it.next()?;
    if !(c1 == ' ' && c2.is_lowercase() && (c0 == '1' || c0 == 'l' || c0 == '|')) { return None; }
    let alt = format!("I{}", &f.text[c0.len_utf8()..]);
    let mut g = f.clone(); g.text = alt.clone();
    // el mismo ancho de línea: el espaciado no cambia, el origen tampoco (la I y el 1 ocupan casi lo mismo)
    match mejor_texto(src, &g, f) { Some(true) => Some(alt), _ => None }
}

/// Letras que Tesseract confunde (forma parecida, otro tamaño o un rasgo): cada una se cambia por sus parecidas y se
/// queda el cambio si la línea dibujada cae mejor sobre la tinta (un 2 % menos de diferencia). También el espacio entre
/// una cifra y una letra («488.5cm» / «488.5 cm»). Devuelve el texto corregido si cambió algo.
pub fn confusiones(src: &Img, f: &crate::ocr::Fuente) -> Option<String> {
    const GRUPOS: [&str; 19] = ["=-", "xX", "kK", "cC", "sS", "oO0", "vV", "wW", "zZ", "uU", "pP", "lI1|", "g9", "yY", "°*o", "jJ", "mM", "nN", "eE"];
    let mut cur = f.clone(); let mut cambio = false;
    let chars: Vec<char> = cur.text.chars().collect(); if chars.len() > 80 { return None; }
    // los espacios entre cifra y letra, primero (cambian el sitio de lo que sigue)
    let mut alts: Vec<String> = vec![];
    for i in 1..chars.len() {
        let (a, b) = (chars[i - 1], chars[i]);
        if a.is_ascii_digit() && b.is_alphabetic() || a.is_alphabetic() && b.is_ascii_digit() && false { let mut t: String = chars[..i].iter().collect(); t.push(' '); t.extend(&chars[i..]); alts.push(t); }
        if b == ' ' && i + 1 < chars.len() && a.is_ascii_digit() && chars[i + 1].is_alphabetic() { let mut t: String = chars[..i].iter().collect(); t.extend(&chars[i + 1..]); alts.push(t); }
    }
    for t in alts { let mut g = cur.clone(); g.text = t.clone(); if let Some((ea, eb)) = errores(src, &g, &cur) { if mejora(ea, eb) { cur = g; cambio = true; } } }
    let chars: Vec<char> = cur.text.chars().collect();
    let cara = cur.fam.cara_cerca(cur.wt, cur.it)?;
    for i in 0..chars.len() {
        let c = cur.text.chars().nth(i)?;
        let Some(gr) = GRUPOS.iter().find(|g| g.contains(c)) else { continue };
        let mut mejor: Option<(f64, String)> = None;
        for o in gr.chars().filter(|&o| o != c && cara.tiene(o as u32)) {
            let t: String = cur.text.chars().enumerate().map(|(k, x)| if k == i { o } else { x }).collect();
            let mut g = cur.clone(); g.text = t.clone();
            if let Some((ea, eb)) = errores(src, &g, &cur) { if mejora(ea, eb) && mejor.as_ref().map_or(true, |m| ea < m.0) { mejor = Some((ea, t)); } }
        }
        if let Some((_, t)) = mejor { cur.text = t; cambio = true; }
    }
    if cambio && cur.text != f.text { Some(cur.text) } else { None }
}

/// Una lectura dibuja mejor la tinta si baja la diferencia de verdad: lo que cambia es una letra, así que basta con que
/// baje más de 1,5 (un píxel y medio entero) y un 0,5 % de la línea.
fn mejora(ea: f64, eb: f64) -> bool { ea + 1.5 < eb && ea < 0.995 * eb }
