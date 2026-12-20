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
pub struct Afinado { pub x: f64, pub y: f64, pub size: f64, pub sp: f64, pub ang: f64, pub ganancia: f64, pub err: f64,
    /// espacio de más entre palabras (px; texto justificado)
    pub ws: f64 }

/// Afina una línea escrita con `cara` (texto, cuerpo, espaciado, origen y giro) sobre el Original `src`, con su color
/// de texto `fg` y de fondo `bg` (#RRGGBB). None si la línea es demasiado pequeña o el contraste no da.
pub fn linea(src: &Img, cara: &Cara, text: &str, size: f64, sp: f64, ws: f64, x: f64, y: f64, ang: f64, fg: &str, bg: &str) -> Option<Afinado> {
    linea_lim(src, cara, text, size, sp, ws, x, y, ang, fg, bg, 0.25, 0.08, 500)
}
/// linea con sus límites: cuánto puede moverse el origen (en cuerpos) y cambiar el cuerpo (en tanto por uno).
pub fn linea_lim(src: &Img, cara: &Cara, text: &str, size: f64, sp: f64, ws: f64, x: f64, y: f64, ang: f64, fg: &str, bg: &str, lim_mov: f64, lim_cuerpo: f64, max_vueltas: usize) -> Option<Afinado> {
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
    tinta_local(src, x0, y0, w, h, fgc, bgc, size, &mut ink);
    let mut tin = Tinta::nueva(w, h);
    // el cuerpo y el espaciado se compensan (más cuerpo y menos espaciado dan casi el mismo ancho): se busca con el ancho
    // de la línea fijo al mover el cuerpo, y el espaciado sale de ese ancho. Así la forma de las letras decide el cuerpo
    let n = text.chars().count();
    // nativo: con dos espacios o más, el espacio entre palabras es un parámetro más (texto justificado); el ancho de la
    // línea sigue fijo y lo que no ponen los espacios lo pone el espaciado entre letras
    let ns = text.trim().chars().filter(|c| *c == ' ').count(); let con_ws = ns >= 2 && std::env::var_os("RECREAR_SIN_WS").is_none();
    let sp_de = |size: f64, wl: f64, ws: f64| if n > 1 { (wl - cara.ancho(text, size, 0.0) - ws * ns as f64) / (n - 1) as f64 } else { 0.0 };
    let ws0 = if con_ws { ws } else { 0.0 };
    let wl0 = cara.ancho(text, size, 0.0) + sp * n.saturating_sub(1) as f64 + ws0 * ns as f64;
    let mut cache: Option<(f64, f64, f64, skia_safe::Path)> = None;
    let mut coste = |p: &[f64; 6], tin: &mut Tinta| -> f64 {
        let (px, py, ps, pw, pa, pws) = (p[0], p[1], p[2], p[3], p[4], p[5]); let psp = sp_de(ps, pw, pws);
        let path = match &cache { Some((a, b, cw, pp)) if *a == ps && *b == psp && *cw == pws => pp.clone(), _ => { let pp = cara.trazo_ws(text, ps, psp, pws, 0.0, 0.0); cache = Some((ps, psp, pws, pp.clone())); pp } };
        let mut m = Matrix::new_identity(); m.pre_translate(((px - x0 as f64) as f32, (py - y0 as f64) as f32)); if pa != 0.0 { m.pre_rotate((pa * 180.0 / std::f64::consts::PI) as f32, None); }
        let a = tin.pintar(&path.with_transform(&m));
        let mut e = 0f64; for i in 0..ink.len() { let d = ink[i] as f64 - a[i] as f64 / 255.0; e += d * d; } e
    };
    let mut p = [x, y, size, wl0, ang, ws0];
    let e0 = coste(&p, &mut tin); let mut e = e0;
    let mut paso = [0.5, 0.5, 0.01 * size, 0.5, 0.002, if con_ws { 0.05 * size } else { 0.0 }];
    let minimo = [0.005, 0.005, 0.0002 * size, 0.005, 0.00005, 0.005];
    let nk = if con_ws { 6 } else { 5 };
    let mut vueltas = 0;
    while vueltas < max_vueltas {
        let mut mejor = false;
        for k in 0..nk {
            for sg in [1.0, -1.0] {
                let mut q = p; q[k] += sg * paso[k];
                let eq = coste(&q, &mut tin); vueltas += 1;
                if eq < e { e = eq; p = q; mejor = true;
                    loop { let mut r = p; r[k] += sg * paso[k]; let er = coste(&r, &mut tin); vueltas += 1; if er < e && vueltas < max_vueltas { e = er; p = r; } else { break; } }
                    break; }
            }
        }
        if !mejor { let mut todos = true; for k in 0..nk { paso[k] *= 0.5; if paso[k] > minimo[k] { todos = false; } } if todos { break; } }
    }
    let wsf = p[5];
    let p = [p[0], p[1], p[2], sp_de(p[2], p[3], wsf), p[4]];
    // no se mueve más de lo razonable: una línea bien leída no está a más de un cuarto de cuerpo de su sitio
    if (p[0] - x).abs() > lim_mov * size || (p[1] - y).abs() > lim_mov * size || (p[2] / size - 1.0).abs() > lim_cuerpo || (p[4] - ang).abs() > 0.03 { return None; }
    let ganancia = if e0 > 0.0 { 1.0 - e / e0 } else { 0.0 };
    Some(Afinado { x: p[0], y: p[1], size: p[2], sp: p[3], ang: p[4], ganancia, err: e, ws: wsf })
}

/// Una cara candidata con su colocación de partida: familia, grosor, cursiva, cuerpo, espaciado, origen (x, y) y su nota de
/// la criba (la diferencia con la tinta, menor es mejor; 0 si no viene de la criba).
/// La tinta del Original en un recorte: cada píxel entre su fondo (0) y el color del texto (1). Nativo: el fondo es el de
/// cada píxel (un cierre, si el texto es oscuro, o una apertura, si es claro, con una ventana algo mayor que el trazo borra
/// las letras y deja el fondo local: degradados, una hoja, una foto), y un píxel lejos de la recta fondo→texto no es tinta.
/// RECREAR_SIN_FONDO_LOCAL y RECREAR_SIN_CLAVE vuelven al fondo único y a la proyección simple.
/// Devuelve si el fondo del recorte es limpio (papel, un color liso): entonces no hace falta nada de eso, y la limpieza
/// recortaría el antialiasado de un JPEG; la tinta es la proyección simple sobre el fondo único.
pub fn tinta_local(src: &Img, x0: usize, y0: usize, w: usize, h: usize, fgc: [f64; 3], bgc: [f64; 3], size: f64, ink: &mut [f32]) -> bool {
    let limpio = fondo_limpio(src, x0, y0, w, h, fgc, bgc);
    let clave = !limpio && std::env::var_os("RECREAR_SIN_CLAVE").is_none();
    let local = !limpio && std::env::var_os("RECREAR_SIN_FONDO_LOCAL").is_none() && size >= 8.0;
    let fl: Option<[Vec<f32>; 3]> = if local {
        let oscuro = 0.299 * fgc[0] + 0.587 * fgc[1] + 0.114 * fgc[2] < 0.299 * bgc[0] + 0.587 * bgc[1] + 0.114 * bgc[2];
        let r = (0.15 * size).ceil().max(2.0) as usize;
        let mut chs: [Vec<f32>; 3] = std::array::from_fn(|k| { let mut v = vec![0f32; w * h]; for yy in 0..h { for xx in 0..w { v[yy * w + xx] = src.rgba[((y0 + yy) * src.w + x0 + xx) * 4 + k] as f32; } } v });
        for ch in chs.iter_mut() { filtro(ch, w, h, r, oscuro); filtro(ch, w, h, r, !oscuro); }
        Some(chs)
    } else { None };
    for yy in 0..h { for xx in 0..w { let j = ((y0 + yy) * src.w + x0 + xx) * 4; let p = &src.rgba[j..j + 3]; let i = yy * w + xx;
        let b = match &fl { Some(c) => [c[0][i] as f64, c[1][i] as f64, c[2][i] as f64], None => bgc };
        let vl = [fgc[0] - b[0], fgc[1] - b[1], fgc[2] - b[2]]; let vvl = vl[0] * vl[0] + vl[1] * vl[1] + vl[2] * vl[2];
        if vvl < 900.0 { ink[i] = 0.0; continue; }
        let lvl = vvl.sqrt(); let (o0, o1) = (0.15 * lvl + 8.0, 0.3 * lvl + 16.0);
        let d = [p[0] as f64 - b[0], p[1] as f64 - b[1], p[2] as f64 - b[2]]; let t = (d[0] * vl[0] + d[1] * vl[1] + d[2] * vl[2]) / vvl;
        let mut a = t.clamp(0.0, 1.0);
        if clave && a > 0.0 { let r = [d[0] - t * vl[0], d[1] - t * vl[1], d[2] - t * vl[2]]; let off = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt();
            if off >= o1 { a = 0.0; } else if off > o0 { a *= (o1 - off) / (o1 - o0); } }
        ink[i] = a as f32; } }
    limpio
}
/// Fondo limpio (papel, un color liso, aunque la foto lo ilumine algo desigual): casi ningún píxel del recorte queda lejos
/// de la recta fondo→texto, y lo que no es tinta en el borde está cerca del color de fondo. RECREAR_SIEMPRE_LIMPIA lo da
/// siempre por sucio (limpieza siempre, como antes).
pub fn fondo_limpio(src: &Img, x0: usize, y0: usize, w: usize, h: usize, fgc: [f64; 3], bgc: [f64; 3]) -> bool {
    if std::env::var_os("RECREAR_SIEMPRE_LIMPIA").is_some() || w < 2 || h < 2 { return false; }
    let v = [fgc[0] - bgc[0], fgc[1] - bgc[1], fgc[2] - bgc[2]]; let vv = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).max(1.0); let o1 = 0.3 * vv.sqrt() + 16.0;
    let mide = |xx: usize, yy: usize| -> (f64, f64, f64) { let j = ((y0 + yy) * src.w + x0 + xx) * 4; let p = &src.rgba[j..j + 3];
        let d = [p[0] as f64 - bgc[0], p[1] as f64 - bgc[1], p[2] as f64 - bgc[2]]; let t = (d[0] * v[0] + d[1] * v[1] + d[2] * v[2]) / vv;
        let r = [d[0] - t * v[0], d[1] - t * v[1], d[2] - t * v[2]]; ((r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt(), t, (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()) };
    // fuera: lejos de la recta; croma: algo apartado de ella (una hoja verde clara junto a un texto gris queda cerca en
    // luz pero no en color), que en papel o en un color liso casi no aparece
    let oc = 24f64.max(0.06 * vv.sqrt()); let (mut fuera, mut croma) = (0usize, 0usize);
    for yy in 0..h { for xx in 0..w { let o = mide(xx, yy).0; if o >= o1 { fuera += 1; } if o >= oc { croma += 1; } } }
    let fcroma = croma as f64 / (w * h) as f64;
    let dep = std::env::var_os("RECREAR_DEPURA_LIMPIO").is_some();
    if fuera as f64 > 0.02 * (w * h) as f64 { if dep { eprintln!("  fuera={:.3}", fuera as f64 / (w * h) as f64); } return false; }
    // el borde recorrido en orden; de lo que no es tinta, cuánto se aleja del fondo y cuánto cambia de un píxel al
    // siguiente: un degradado de luz cambia despacio (limpio), una foto o una textura salta (sucio)
    let mut camino: Vec<(usize, usize)> = vec![];
    for xx in 0..w { camino.push((xx, 0)); } for yy in 1..h { camino.push((w - 1, yy)); }
    for xx in (0..w - 1).rev() { camino.push((xx, h - 1)); } for yy in (1..h - 1).rev() { camino.push((0, yy)); }
    let px = |xx: usize, yy: usize| { let j = ((y0 + yy) * src.w + x0 + xx) * 4; [src.rgba[j] as f64, src.rgba[j + 1] as f64, src.rgba[j + 2] as f64] };
    let (mut ds, mut dd): (Vec<f64>, Vec<f64>) = (vec![], vec![]); let mut prev: Option<[f64; 3]> = None;
    // rugosidad: lo que el fondo se aparta de su media móvil a lo largo del borde (tramos seguidos sin tinta); un
    // degradado casi no se aparta, una textura sí
    let (mut tramo, mut rug): (Vec<f64>, Vec<f64>) = (vec![], vec![]);
    let cierra = |tr: &mut Vec<f64>, rug: &mut Vec<f64>| { let k = 4usize; if tr.len() > 2 * k + 1 { for i in k..tr.len() - k { let m = tr[i - k..=i + k].iter().sum::<f64>() / (2 * k + 1) as f64; rug.push((tr[i] - m).abs()); } } tr.clear(); };
    for &(xx, yy) in &camino { let (_, t, d) = mide(xx, yy);
        if t < 0.12 { ds.push(d); let p = px(xx, yy); tramo.push(0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2]); if let Some(q) = prev { dd.push(((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2)).sqrt()); } prev = Some(p); } else { prev = None; cierra(&mut tramo, &mut rug); } }
    cierra(&mut tramo, &mut rug); rug.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let rug90 = if rug.is_empty() { 0.0 } else { rug[(rug.len() * 9 / 10).min(rug.len() - 1)] };
    let rug50 = if rug.is_empty() { 0.0 } else { rug[rug.len() / 2] };
    if ds.len() < 8 || dd.len() < 8 { return false; }
    ds.sort_by(|a, b| a.partial_cmp(b).unwrap()); dd.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let q = |v: &Vec<f64>, f: f64| v[((v.len() as f64 * f) as usize).min(v.len() - 1)];
    // textura: rugosa y lejos del fondo medido (el papel de un JPEG también es algo rugoso, pero cerca de su fondo)
    let textura = rug50 > 0.8 && q(&ds, 0.5) >= 7.0;
    let ok = q(&dd, 0.8) <= 8.0 && q(&ds, 0.9) <= 0.25 * vv.sqrt() && fcroma <= 0.005 && !textura;
    if dep { eprintln!("  rug50={rug50:.1} rug90={rug90:.1} croma={fcroma:.4} fuera={:.3} n={} d50={:.0} d90={:.0} salto50={:.0} salto80={:.0} salto90={:.0} |v|={:.0}", fuera as f64 / (w * h) as f64, ds.len(), q(&ds, 0.5), q(&ds, 0.9), q(&dd, 0.5), q(&dd, 0.8), q(&dd, 0.9), vv.sqrt()); }
    ok
}
/// Máximo (max=true) o mínimo de una ventana cuadrada de radio r, separable (filas y luego columnas). Cada pasada es
/// el algoritmo de van Herk y Gil-Werman: tres comparaciones por píxel sea cual sea el radio (antes, 2r + 1; con letras
/// de 335 px el afinado de una línea tardaba minutos). Da exactamente lo mismo que mirar toda la ventana.
fn filtro(v: &mut [f32], w: usize, h: usize, r: usize, max: bool) {
    if w == 0 || h == 0 { return; }
    let (mut g, mut hb) = (Vec::new(), Vec::new());
    let mut ent = vec![0f32; w.max(h)]; let mut sal = vec![0f32; w.max(h)];
    for y in 0..h { filtro_1d(&v[y * w..y * w + w], &mut sal[..w], r, max, &mut g, &mut hb); v[y * w..y * w + w].copy_from_slice(&sal[..w]); }
    for x in 0..w {
        for y in 0..h { ent[y] = v[y * w + x]; }
        filtro_1d(&ent[..h], &mut sal[..h], r, max, &mut g, &mut hb);
        for y in 0..h { v[y * w + x] = sal[y]; }
    }
}
/// Una pasada de `filtro`: sal[x] = máximo (o mínimo) de ent[x − r ..= x + r] (lo que cae dentro del vector).
fn filtro_1d(ent: &[f32], sal: &mut [f32], r: usize, max: bool, g: &mut Vec<f32>, hb: &mut Vec<f32>) {
    let n = ent.len(); let k = 2 * r + 1;
    let id = if max { f32::NEG_INFINITY } else { f32::INFINITY };
    let op = |a: f32, b: f32| if max { a.max(b) } else { a.min(b) };
    // el vector con r neutros a cada lado, en bloques de k: g, lo acumulado desde el principio del bloque; hb, hasta su final
    let m = (n + 2 * r).div_ceil(k) * k;
    g.clear(); g.resize(m, id); hb.clear(); hb.resize(m, id);
    let p = |i: usize| if i >= r && i < n + r { ent[i - r] } else { id };
    for b in (0..m).step_by(k) {
        let mut acc = id; for i in b..b + k { acc = op(acc, p(i)); g[i] = acc; }
        let mut acc = id; for i in (b..b + k).rev() { acc = op(acc, p(i)); hb[i] = acc; }
    }
    for x in 0..n { sal[x] = op(hb[x], g[x + 2 * r]); }
}
pub type Cand = (std::sync::Arc<crate::fuentes::Familia>, u16, bool, f64, f64, f64, f64, f64, f64);

/// La criba de todas las caras del catálogo (nativo; la web compara solo unas pocas): cada cara se dibuja con el texto
/// leído, con el alto y el ancho de la tinta de la línea (cuerpo y espaciado salen de ahí) y su esquina sobre la de la
/// tinta, y se mide cuánto difiere de la tinta. Devuelve las `k` que menos difieren, cada una con su colocación.
pub fn cribar(src: &Img, f: &crate::ocr::Fuente, todas: &[crate::tipografia::Fam], k: usize, caja: Option<[f64; 5]>) -> Vec<Cand> {
    use std::sync::Arc;
    let text = f.text.as_str(); let n = text.chars().count(); let size = f.size; let ns = text.trim().chars().filter(|c| *c == ' ').count();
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
    // tinta con clave de color: un píxel lejos de la recta fondo→texto (una hoja verde junto a un texto negro) no es tinta
    let clave = std::env::var_os("RECREAR_SIN_CLAVE").is_none(); let lv = vv.sqrt(); let (o0, o1) = (0.15 * lv + 8.0, 0.3 * lv + 16.0);
    let limpia = tinta_local(src, x0, y0, w, h, fgc, bgc, size, &mut ink); let _ = (lv, o0, o1, clave);
    if std::env::var_os("RECREAR_DEPURA_LIMPIO").is_some() { eprintln!("limpio={limpia} {text}"); }
    // nativo: la banda de la línea. En el recorte puede haber otras cosas del color del texto (una foto debajo, una línea
    // vecina): se queda la banda de filas con tinta que contiene la línea base leída y, en ella, el tramo seguido de columnas
    // (con huecos de palabra) con más tinta; lo de fuera no cuenta.
    // la caja leída de la línea (centro, ancho, alto, giro), si se sabe: lo que queda lejos de ella no es de esta línea
    if let Some(q) = caja.filter(|q| !limpia && q[2] > 2.0 && q[3] > 2.0 && std::env::var_os("RECREAR_SIN_CAJA").is_none()) {
        let (uc, vc) = (c * (q[0] - x0 as f64) + s * (q[1] - y0 as f64), -s * (q[0] - x0 as f64) + c * (q[1] - y0 as f64));
        let (mu, mv) = (q[2] / 2.0 + 0.3 * q[3], q[3] / 2.0 + 0.15 * q[3] + 2.0);
        for yy in 0..h { for xx in 0..w { let (uu, vv2) = (c * xx as f64 + s * yy as f64, -s * xx as f64 + c * yy as f64); if (uu - uc).abs() > mu || (vv2 - vc).abs() > mv { ink[yy * w + xx] = 0.0; } } }
    }
    if !limpia && std::env::var_os("RECREAR_SIN_BANDA").is_none() {
        let vs = |xx: usize, yy: usize| -s * xx as f64 + c * yy as f64; let us = |xx: usize, yy: usize| c * xx as f64 + s * yy as f64;
        let (vmin, vmax) = { let a = [vs(0, 0), vs(w, 0), vs(0, h), vs(w, h)]; (a.iter().cloned().fold(f64::MAX, f64::min).floor(), a.iter().cloned().fold(f64::MIN, f64::max).ceil()) };
        let nv = (vmax - vmin) as usize + 1; let mut pv = vec![0f64; nv];
        for yy in 0..h { for xx in 0..w { let a = ink[yy * w + xx]; if a >= 0.5 { pv[((vs(xx, yy) - vmin) as usize).min(nv - 1)] += 1.0; } } }
        let vb = vs((x - x0 as f64).max(0.0) as usize, (y - y0 as f64 - 0.3 * size).max(0.0) as usize) - vmin;
        let mx = pv.iter().cloned().fold(0.0, f64::max);
        if mx > 0.0 {
            let lleno = |i: usize| pv[i] > 1.0f64.max(0.002 * mx);
            let mut k0 = (vb.max(0.0) as usize).min(nv - 1);
            if !lleno(k0) { let mut best = None; for d in 0..(0.5 * size) as usize { if k0 + d < nv && lleno(k0 + d) { best = Some(k0 + d); break; } if k0 >= d && lleno(k0 - d) { best = Some(k0 - d); break; } } if let Some(b) = best { k0 = b; } }
            if lleno(k0) {
                let gap = 2usize.max((0.25 * size) as usize);
                let (mut a, mut b) = (k0, k0);
                loop { let mut moved = false; for g in 1..=gap { if a >= g && lleno(a - g) { a -= g; moved = true; break; } } if !moved { break; } }
                loop { let mut moved = false; for g in 1..=gap { if b + g < nv && lleno(b + g) { b += g; moved = true; break; } } if !moved { break; } }
                let (va, vb2) = (vmin + a as f64 - 1.0, vmin + b as f64 + 2.0);
                // columnas dentro de la banda
                let (umin, umax) = { let q = [us(0, 0), us(w, 0), us(0, h), us(w, h)]; (q.iter().cloned().fold(f64::MAX, f64::min).floor(), q.iter().cloned().fold(f64::MIN, f64::max).ceil()) };
                let nu = (umax - umin) as usize + 1; let mut pu = vec![0f64; nu];
                for yy in 0..h { for xx in 0..w { let a = ink[yy * w + xx]; let vv2 = vs(xx, yy); if a >= 0.5 && vv2 >= va && vv2 <= vb2 { pu[((us(xx, yy) - umin) as usize).min(nu - 1)] += a as f64; } } }
                let hb = (vb2 - va).max(4.0); let gu = (2.0 * hb) as usize + 2;
                let mut tramos: Vec<(usize, usize, f64)> = vec![]; let mut i = 0;
                while i < nu { if pu[i] <= 0.0 { i += 1; continue; } let st = i; let mut en = i; let mut m = 0.0; let mut j = i;
                    while j < nu && j <= en + gu { if pu[j] > 0.0 { en = j; m += pu[j]; } j += 1; }
                    tramos.push((st, en, m)); i = en + 1; }
                if let Some(&(ua, ub, _)) = tramos.iter().max_by(|p, q| p.2.partial_cmp(&q.2).unwrap()) {
                    let (ua, ub) = (umin + ua as f64 - 1.0, umin + ub as f64 + 2.0);
                    for yy in 0..h { for xx in 0..w { let (uu, vv2) = (us(xx, yy), vs(xx, yy)); if uu < ua || uu > ub || vv2 < va - 0.15 * hb || vv2 > vb2 + 0.15 * hb { ink[yy * w + xx] = 0.0; } } }
                }
            }
        }
    }
    if let Ok(dp) = std::env::var("RECREAR_DEPURA_TINTA") { let mut b = format!("P5 {w} {h} 255\n").into_bytes(); b.extend(ink.iter().map(|&a| 255 - (a * 255.0) as u8)); let _ = std::fs::write(format!("{dp}_{x0}_{y0}.pgm"), b); }
    // la caja de la tinta en el marco de la línea (sin su giro): u a lo largo, v hacia abajo
    let (mut u0, mut v0, mut u1, mut v1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for yy in 0..h { for xx in 0..w { if ink[yy * w + xx] >= 0.5 { for (dx, dy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
        let (px, py) = (xx as f64 + dx, yy as f64 + dy); let (u, v) = (c * px + s * py, -s * px + c * py);
        u0 = u0.min(u); u1 = u1.max(u); v0 = v0.min(v); v1 = v1.max(v); } } } }
    if u0 == f64::MAX || u1 <= u0 + 2.0 || v1 <= v0 + 2.0 { return vec![]; }
    // (prueba, solo con RECREAR_PERFIL: recorta rabos y puntos reales y empeora FontAtlas) los bordes de la tinta por perfiles (filas y columnas con algo de masa), no por el píxel más lejano: unas
    // motas sueltas de una hoja o una foto encima no estiran la caja. Arriba pide más masa que abajo (un rabo de «y» basta).
    if std::env::var_os("RECREAR_PERFIL").is_some() {
        let (nu, nv) = ((u1 - u0).ceil() as usize + 1, (v1 - v0).ceil() as usize + 1); let (mut pu, mut pv) = (vec![0f64; nu], vec![0f64; nv]);
        for yy in 0..h { for xx in 0..w { if ink[yy * w + xx] >= 0.5 { let (u, v) = (c * (xx as f64 + 0.5) + s * (yy as f64 + 0.5), -s * (xx as f64 + 0.5) + c * (yy as f64 + 0.5));
            pu[((u - u0) as usize).min(nu - 1)] += 1.0; pv[((v - v0) as usize).min(nv - 1)] += 1.0; } } }
        let (mu, mv) = (pu.iter().cloned().fold(0.0, f64::max), pv.iter().cloned().fold(0.0, f64::max));
        let primero = |p: &[f64], t: f64| p.iter().position(|&x| x >= t); let ultimo = |p: &[f64], t: f64| p.iter().rposition(|&x| x >= t);
        if let (Some(a), Some(b), Some(cc), Some(d)) = (primero(&pu, 0.015 * mu), ultimo(&pu, 0.015 * mu), primero(&pv, 0.025 * mv), ultimo(&pv, 0.01 * mv)) {
            if b > a + 2 && d > cc + 2 { let (nu0, nv0) = (u0 + a as f64, v0 + cc as f64); u1 = u0 + b as f64 + 1.0; v1 = v0 + d as f64 + 1.0; u0 = nu0; v0 = nv0; }
        }
    }
    let (wi, hi) = (u1 - u0, v1 - v0);
    // nativo: la criba solo ordena las caras; con letras grandes basta compararlas a menor resolución (alto de la tinta
    // ~36 px): mismo orden, una fracción del coste. La colocación sigue en píxeles de la imagen.
    let q = if hi > 40.0 && std::env::var_os("RECREAR_CRIBA_ENTERA").is_none() { 36.0 / hi } else { 1.0 };
    let (wq, hq) = if q < 1.0 { ((((w as f64) * q).ceil() as usize).max(1), (((h as f64) * q).ceil() as usize).max(1)) } else { (w, h) };
    let ink: Vec<f32> = if q < 1.0 {
        let mut acc = vec![0f32; wq * hq]; let mut cnt = vec![0f32; wq * hq];
        for yy in 0..h { let yq = ((yy as f64 * q) as usize).min(hq - 1); for xx in 0..w { let xq = ((xx as f64 * q) as usize).min(wq - 1); acc[yq * wq + xq] += ink[yy * w + xx]; cnt[yq * wq + xq] += 1.0; } }
        acc.iter().zip(cnt.iter()).map(|(a, c)| if *c > 0.0 { a / c } else { 0.0 }).collect()
    } else { ink };
    let suma_ink: f64 = ink.iter().map(|&a| a as f64).sum();
    // el cuerpo de la medida de partida limita la criba (0,6 a 1,6): con margen amplio pasan familias de proporciones muy
    // distintas (una Sacramento a medio cuerpo en un «€120,00» de 14 px). Solo si esa medida encaja mal y su cuerpo no
    // casa con el alto de la caja leída (una hoja encima de la W hizo medir 100 px), el margen se abre a 0,3 a 2,5.
    let cuerpo_raro = caja.map_or(false, |q| q[3] > 2.0 && (f.size > 2.2 * q[3] || f.size < 0.5 * q[3]));
    let (lo_sz, hi_sz) = if f.sc < 0.4 && (cuerpo_raro || std::env::var_os("RECREAR_CRIBA_TAM_ANCHO").is_some()) { (0.3, 2.5) } else { (0.6, 1.6) };
    // las caras, en paralelo (cada hilo con su lienzo)
    let mut caras: Vec<(Arc<crate::fuentes::Familia>, u16, bool)> = vec![];
    for fm in todas { for &wt in &fm.f.pesos { caras.push((fm.f.clone(), wt, false)); } for &wt in &fm.f.pesos_it { caras.push((fm.f.clone(), wt, true)); } }
    use rayon::prelude::*;
    let mut res: Vec<Cand> = caras.par_iter().map_init(|| Tinta::nueva(wq, hq), |tin, (fm, wt, it)| -> Option<Cand> {
        let cara = fm.cara_estilo(*wt, *it)?;
        if !text.chars().all(|ch| ch.is_whitespace() || cara.tiene(ch as u32)) { return None; }
        let p100 = cara.trazo(text, 100.0, 0.0, 0.0, 0.0); let b = p100.bounds();
        if b.height() <= 0.0 || b.width() <= 0.0 { return None; }
        let sz = hi / (b.height() as f64 / 100.0); if !(sz.is_finite() && sz > 3.0 && sz > lo_sz * size && sz < hi_sz * size) { return None; }
        let extra = wi - b.width() as f64 * sz / 100.0;
        // dos maneras de llenar el ancho de la tinta: espaciado entre letras, o (texto justificado, líneas largas con
        // espacios) espacio de más entre palabras; gana la que dibuja mejor
        let mut modos: Vec<(f64, f64)> = vec![];
        let sp = if n > 1 { extra / (n - 1) as f64 } else { 0.0 };
        if sp.abs() <= 0.5 * sz { modos.push((sp, 0.0)); }
        if ns >= 2 && n >= 12 && std::env::var_os("RECREAR_SIN_WS").is_none() { let ws = extra / ns as f64; if ws > 0.02 * sz && ws < 1.5 * sz { modos.push((0.0, ws)); } }
        let mut mejor: Option<Cand> = None;
        for (sp, ws) in modos {
            let pth = cara.trazo_ws(text, sz, sp, ws, 0.0, 0.0);
            // su esquina sobre la de la tinta en el marco de la línea, y luego el giro de la línea
            let bb = pth.bounds(); let (du, dv) = (u0 - bb.left as f64, v0 - bb.top as f64);
            let mut m = Matrix::new_identity(); if q < 1.0 { m.pre_scale((q as f32, q as f32), None); } if f.ang != 0.0 { m.pre_rotate((f.ang * 180.0 / std::f64::consts::PI) as f32, None); } m.pre_translate((du as f32, dv as f32));
            let (tx, ty) = (c * du - s * dv, s * du + c * dv);
            let a = tin.pintar(&pth.with_transform(&m));
            let (mut e, mut sa) = (0f64, 0f64); for i in 0..ink.len() { let al = a[i] as f64 / 255.0; let d = ink[i] as f64 - al; e += d * d; sa += al; }
            let nota = e / (suma_ink + sa).max(1.0);
            // el espacio entre palabras solo gana si dibuja claramente mejor (un texto mal leído no lo necesita)
            let umbral = if ws > 0.0 { 0.92 } else { 1.0 };
            if mejor.as_ref().map_or(true, |q| nota < umbral * q.7) { mejor = Some((fm.clone(), *wt, *it, sz, sp, x0 as f64 + tx, y0 as f64 + ty, nota, ws)); }
        }
        mejor
    }).flatten().collect();
    res.sort_by(|a, b| a.7.partial_cmp(&b.7).unwrap());
    if let Ok(fam) = std::env::var("RECREAR_DEPURA_CRIBA") { eprintln!("  criba «{}» size {:.1} tinta u {:.0}..{:.0} v {:.0}..{:.0} en ({x0},{y0}) {w}x{h}", text, size, u0, u1, v0, v1); for (i, r) in res.iter().enumerate() { if r.0.nombre == fam { eprintln!("  criba-fam {} {} {} puesto {} nota {:.4} size {:.2}", r.0.nombre, r.1, r.2, i, r.7, r.3); } } eprintln!("  criba caras {}", res.len()); }
    res.truncate(k); res
}

/// La fuente de la línea, decidida con su dibujo afinado: la elegida y, con ella, sus grosores vecinos y las otras familias
/// que casi empataron; cada una se afina (mismo ancho de línea) y se queda la que menos difiere de la tinta. Otra fuente
/// solo gana si baja la diferencia un 3 % o más (un empate no cambia lo elegido).
pub fn elegir(src: &Img, f: &crate::ocr::Fuente, todas: &[crate::tipografia::Fam]) -> Option<(std::sync::Arc<crate::fuentes::Familia>, u16, bool, Afinado)> { elegir_en(src, f, todas, None) }
/// elegir, sabiendo la caja leída de la línea (centro, ancho, alto, giro).
pub fn elegir_en(src: &Img, f: &crate::ocr::Fuente, todas: &[crate::tipografia::Fam], caja: Option<[f64; 5]>) -> Option<(std::sync::Arc<crate::fuentes::Familia>, u16, bool, Afinado)> {
    use std::sync::Arc;
    let cara0 = f.fam.cara_cerca(f.wt, f.it)?; let n = f.text.chars().count();
    let ns = f.text.trim().chars().filter(|c| *c == ' ').count();
    let ancho = cara0.ancho(&f.text, f.size, 0.0) + f.sp * n.saturating_sub(1) as f64 + f.ws * ns as f64;
    let prueba = |fm: &Arc<crate::fuentes::Familia>, w: u16, it: bool| -> Option<Afinado> {
        let c = fm.cara_estilo(w, it)?;
        let sp = if n > 1 { (ancho - c.ancho(&f.text, f.size, 0.0) - f.ws * ns as f64) / (n - 1) as f64 } else { 0.0 };
        linea(src, &c, &f.text, f.size, sp, f.ws, f.x, f.y, f.ang, &f.fill, &f.bg)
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
        let cr: Vec<Cand> = cribar(src, f, todas, 30, caja).into_iter().filter(|c| !res.iter().any(|r| Arc::ptr_eq(&r.0, &c.0) && r.1 == c.1 && r.2 == c.2)).collect();
        let mut corto: Vec<(Cand, Afinado)> = cr.into_par_iter().filter_map(|c| { let cara = c.0.cara_estilo(c.1, c.2)?; let a = linea_lim(src, &cara, &f.text, c.3, c.4, c.8, c.5, c.6, f.ang, &f.fill, &f.bg, 0.5, 0.2, 80)?; Some((c, a)) }).collect();
        corto.sort_by(|a, b| a.1.err.partial_cmp(&b.1.err).unwrap());
        for (c, a0) in corto.into_iter().take(6) {
            if std::env::var_os("RECREAR_DEPURA_ELEGIR").is_some() { eprintln!("  criba {} {} {} nota {:.4} corto {:.2}", c.0.nombre, c.1, c.2, c.7, a0.err); }
            let Some(cara) = c.0.cara_estilo(c.1, c.2) else { continue };
            if let Some(a) = linea_lim(src, &cara, &f.text, a0.size, a0.sp, a0.ws, a0.x, a0.y, a0.ang, &f.fill, &f.bg, 0.5, 0.2, 500) { res.push((c.0, c.1, c.2, a)); }
        }
    }
    if std::env::var_os("RECREAR_DEPURA_ELEGIR").is_some() { for r in &res { eprintln!("  elegir {} {} {} err {:.2} size {:.2}", r.0.nombre, r.1, r.2, r.3.err, r.3.size); } }
    if res.is_empty() { return None; }
    let i0 = res.iter().position(|r| Arc::ptr_eq(&r.0, &f.fam) && r.1 == w0);
    let ib = (0..res.len()).min_by(|&a, &b| res[a].3.err.partial_cmp(&res[b].3.err).unwrap()).unwrap();
    let mut pick = match i0 { Some(i0) if res[ib].3.err > 0.97 * res[i0].3.err => i0, _ => ib };
    // nativo: dos fuentes que dibujan igual (Liberation Serif y Tinos tienen las mismas letras): gana la instalada en el
    // sistema, que es la que el documento nombra y la que el usuario tiene
    if res[pick].0.src != 's' { if let Some(k) = (0..res.len()).filter(|&k| res[k].0.src == 's' && res[k].2 == res[pick].2 && res[k].3.err <= 1.003 * res[pick].3.err).min_by(|&a, &b| res[a].3.err.partial_cmp(&res[b].3.err).unwrap()) { pick = k; } }
    Some(res.swap_remove(pick))
}

/// El color del texto medido dentro de sus letras (nativo): con la línea ya afinada se dibuja su opacidad exacta y se
/// toma la mediana del Original en los píxeles que quedan del todo dentro de una letra (opacidad plena en él y en sus
/// cuatro vecinos). Así no entra el borde suavizado ni se extrapola. None si hay menos de 12 píxeles así (letra fina o
/// muy pequeña): entonces se queda el color de la lectura.
pub fn color_dentro(src: &Img, cara: &Cara, text: &str, size: f64, sp: f64, ws: f64, x: f64, y: f64, ang: f64) -> Option<String> {
    if text.trim().is_empty() || size < 4.0 { return None; }
    let w0 = cara.ancho(text, size, sp) + ws * text.trim().chars().filter(|c| *c == ' ').count() as f64; let (c, s) = (ang.cos(), ang.sin());
    let pts: Vec<(f64, f64)> = [(-0.4 * size, -1.2 * size), (w0 + 0.4 * size, -1.2 * size), (-0.4 * size, 0.5 * size), (w0 + 0.4 * size, 0.5 * size)].iter().map(|&(u, q)| (x + c * u - s * q, y + s * u + c * q)).collect();
    let x0 = pts.iter().map(|p| p.0).fold(f64::MAX, f64::min).floor().max(0.0) as usize; let y0 = pts.iter().map(|p| p.1).fold(f64::MAX, f64::min).floor().max(0.0) as usize;
    let x1 = (pts.iter().map(|p| p.0).fold(f64::MIN, f64::max).ceil() as usize).min(src.w); let y1 = (pts.iter().map(|p| p.1).fold(f64::MIN, f64::max).ceil() as usize).min(src.h);
    if x1 <= x0 + 2 || y1 <= y0 + 2 { return None; }
    let (w, h) = (x1 - x0, y1 - y0);
    let mut tin = Tinta::nueva(w, h);
    let mut m = Matrix::new_identity(); m.pre_translate(((x - x0 as f64) as f32, (y - y0 as f64) as f32)); if ang != 0.0 { m.pre_rotate((ang * 180.0 / std::f64::consts::PI) as f32, None); }
    let a = tin.pintar(&cara.trazo_ws(text, size, sp, ws, 0.0, 0.0).with_transform(&m)).to_vec();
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
    let c = color_dentro(src, cara, &f.text, f.size, f.sp, f.ws, f.x, f.y, f.ang)?;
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
    let pa = ca.trazo_ws(&a.text, a.size, a.sp, a.ws, 0.0, 0.0); let pb = cb.trazo_ws(&b.text, b.size, b.sp, b.ws, 0.0, 0.0);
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
    const GRUPOS: [&str; 19] = ["=-", "xX", "kK", "cC", "sS", "oO0", "vV", "wW", "zZ", "uU", "pP", "lI1|", "g9", "yY", "°*oº", "jJ", "mM", "nN", "eE"];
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
        // solo cambios que pueden ser: una cifra dentro de una palabra de letras (o una letra dentro de un número) no, y
        // tampoco una mayúscula suelta en medio de una palabra en minúsculas (ni al revés)
        let cs: Vec<char> = cur.text.chars().collect();
        let (mut a0, mut a1) = (i, i + 1); while a0 > 0 && !cs[a0 - 1].is_whitespace() { a0 -= 1; } while a1 < cs.len() && !cs[a1].is_whitespace() { a1 += 1; }
        let palabra: Vec<char> = cs[a0..a1].to_vec(); let j = i - a0;
        let vecinos: Vec<char> = palabra.iter().enumerate().filter(|(k, _)| *k != j).map(|(_, c)| *c).collect();
        let letras = vecinos.iter().filter(|c| c.is_alphabetic()).count(); let cifras = vecinos.iter().filter(|c| c.is_ascii_digit()).count();
        let puede = |o: char| -> bool {
            if o.is_ascii_digit() && c.is_alphabetic() && letras > 0 && cifras == 0 { return false; }
            if !o.is_alphanumeric() && c.is_alphanumeric() && letras + cifras > 0 { return false; }
            if o.is_alphabetic() && c.is_ascii_digit() && cifras > 0 && letras == 0 { return false; }
            if o.is_alphabetic() && c.is_alphabetic() && o.to_lowercase().eq(c.to_lowercase()) {
                let otras: Vec<char> = vecinos.iter().copied().filter(|c| c.is_alphabetic()).collect();
                if otras.is_empty() { return true; }
                let todas_may = otras.iter().all(|c| c.is_uppercase()); let todas_min = otras.iter().all(|c| c.is_lowercase());
                if o.is_uppercase() { return todas_may || (j == 0 && todas_min); } else { return j > 0 && todas_min; }
            }
            true
        };
        for o in gr.chars().filter(|&o| o != c && cara.tiene(o as u32) && puede(o)) {
            let t: String = cur.text.chars().enumerate().map(|(k, x)| if k == i { o } else { x }).collect();
            let mut g = cur.clone(); g.text = t.clone();
            // nativo: en un número con una letra suelta («E14369887» leído «El4369887»), la cifra gana si dibuja igual de bien
            // (hasta un 1 % peor): las letras l, I, O se confunden con 1 y 0 y dentro de un número lo probable es la cifra.
            // RECREAR_SIN_PRIOR_CIFRA lo quita.
            let prior = o.is_ascii_digit() && c.is_alphabetic() && cifras >= 3 && cifras >= 2 * letras && std::env::var_os("RECREAR_SIN_PRIOR_CIFRA").is_none();
            if let Some((ea, eb)) = errores(src, &g, &cur) { if (mejora(ea, eb) || (prior && ea <= 1.01 * eb)) && mejor.as_ref().map_or(true, |m| ea < m.0) { mejor = Some((ea, t)); } }
        }
        if let Some((_, t)) = mejor { cur.text = t; cambio = true; }
    }
    if cambio && cur.text != f.text { Some(cur.text) } else { None }
}

/// Segunda lectura (nativo; lector_nn): PP-OCRv5 lee la línea de su caja; si dice otra cosa que Tesseract, se elige la
/// fuente para esa lectura (elegir_en, con la criba de todo el catálogo) y se queda la lectura cuyo dibujo cae mejor sobre
/// la tinta. Así el texto lo decide la imagen, no uno de los dos lectores. Devuelve la diferencia de la línea nueva si
/// cambió el texto (y con él, quizá, la fuente y su colocación). RECREAR_SIN_LECTOR_NN lo apaga.
pub fn otra_lectura(src: &Img, f: &mut crate::ocr::Fuente, todas: &[crate::tipografia::Fam], caja: [f64; 5]) -> Option<f64> {
    let nn = crate::lector_nn::global()?;
    let (alt, conf) = nn.leer_caja(&src.rgba, src.w, src.h, caja)?;
    if alt == f.text || alt.trim().is_empty() { return None; }
    let mut g = f.clone(); g.text = alt;
    let (fam, wt, it, a) = elegir_en(src, &g, todas, Some(caja))?;
    g.fam = fam; g.wt = wt; g.it = it; g.x = a.x; g.y = a.y; g.size = a.size; g.sp = a.sp; g.ang = a.ang; g.ws = a.ws;
    let (eg, ef) = errores(src, &g, f)?;
    if std::env::var_os("RECREAR_DEPURA_LECTOR").is_some() { eprintln!("  lector: «{}» ({:.2}) dibuja {:.1}; Tesseract «{}» {:.1}", g.text, conf, eg, f.text, ef); }
    if !mejora(eg, ef) { return None; }
    *f = g;
    Some(a.err)
}

/// Una lectura dibuja mejor la tinta si baja la diferencia de verdad: lo que cambia es una letra, así que basta con que
/// baje más de 1,5 (un píxel y medio entero) y un 0,5 % de la línea.
fn mejora(ea: f64, eb: f64) -> bool { ea + 1.5 < eb && ea < 0.995 * eb }

#[cfg(test)]
mod pruebas_filtro {
    #[test]
    fn filtro_igual_que_mirar_toda_la_ventana() {
        let (w, h) = (37usize, 23usize);
        let mut semilla = 12345u32;
        let datos: Vec<f32> = (0..w * h).map(|_| { semilla = semilla.wrapping_mul(1664525).wrapping_add(1013904223); (semilla >> 8) as f32 / 65536.0 }).collect();
        for r in [0usize, 1, 2, 5, 11, 40] { for max in [false, true] {
            let mut a = datos.clone(); super::filtro(&mut a, w, h, r, max);
            // la de antes: toda la ventana, filas y luego columnas
            let op = |x: f32, y: f32| if max { x.max(y) } else { x.min(y) };
            let mut b = datos.clone(); let mut t = vec![0f32; w.max(h)];
            for y in 0..h { for x in 0..w { let (lo, hi) = (x.saturating_sub(r), (x + r).min(w - 1)); let mut m = b[y * w + lo]; for q in lo + 1..=hi { m = op(m, b[y * w + q]); } t[x] = m; } b[y * w..y * w + w].copy_from_slice(&t[..w]); }
            for x in 0..w { for y in 0..h { let (lo, hi) = (y.saturating_sub(r), (y + r).min(h - 1)); let mut m = b[lo * w + x]; for q in lo + 1..=hi { m = op(m, b[q * w + x]); } t[y] = m; } for y in 0..h { b[y * w + x] = t[y]; } }
            assert_eq!(a, b, "r={r} max={max}");
        } }
    }
}
