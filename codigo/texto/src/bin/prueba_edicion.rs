//! Edición de texto con el fondo reconstruido, por el mismo camino que la app (la sesión de «Editar texto»): fase 1 de
//! benchmarks. prueba_edicion FUENTES TESSDATA DIR SALIDA [DESDE HASTA]
//! DIR/muestra.json: [{image_id, archivo, parte, y una de dos:
//!   - cajas: [[x0, y0, x1, y1], …]: borrar las líneas que caen sobre esas cajas (OTR, el texto superpuesto);
//!   - a, b: cambiar el texto `a` por `b` donde se lea (TextEdit)}]
//! Para cada caso hace lo que haría el usuario: recrear (formas + corrección exacta: la recreación es la imagen tal
//! cual), «Editar texto» (lee las líneas con los dos lectores y elige su fuente) y borrar o cambiar las líneas, con lo de
//! detrás de las letras viejas reconstruido. Guarda ID_app.png (el resultado) e ID.json (líneas leídas, las tocadas, cómo
//! cupo el texto nuevo y la zona tocada). Las medidas las hacen los scripts de pruebas/benchmarks-texto/fase1.
use recrear_texto::sesion::{LineaTexto, Recursos, Sesion};
use serde_json::{json, Value};
use std::path::Path;

fn guardar_png(p: &Path, w: usize, h: usize, rgba: &[u8]) {
    let img = skia_safe::images::raster_from_data(&skia_safe::ImageInfo::new((w as i32, h as i32), skia_safe::ColorType::RGBA8888, skia_safe::AlphaType::Unpremul, None), skia_safe::Data::new_copy(rgba), w * 4).unwrap();
    std::fs::write(p, img.encode(None, skia_safe::EncodedImageFormat::PNG, None).unwrap().as_bytes()).unwrap();
}

/// Área de la intersección de dos cajas [x0, y0, x1, y1].
fn inter(a: [f64; 4], b: [f64; 4]) -> f64 { ((a[2].min(b[2]) - a[0].max(b[0])).max(0.0)) * ((a[3].min(b[3]) - a[1].max(b[1])).max(0.0)) }
fn area(a: [f64; 4]) -> f64 { (a[2] - a[0]).max(0.0) * (a[3] - a[1]).max(0.0) }
fn union(v: &[[f64; 4]]) -> Option<[f64; 4]> {
    v.iter().copied().reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])
}

/// Las letras y cifras de `s` en minúscula (sin espacios ni signos) y, de cada una, dónde está en `s` (bytes).
fn letras(s: &str) -> (Vec<char>, Vec<(usize, usize)>) {
    let (mut v, mut pos) = (Vec::new(), Vec::new());
    for (i, c) in s.char_indices() { if c.is_alphanumeric() { for l in c.to_lowercase() { v.push(l); pos.push((i, i + c.len_utf8())); } } }
    (v, pos)
}

/// Dónde está `p` dentro de `t` con menos cambios de letras: (cambios, desde, hasta), en posiciones de `t`. A igual
/// número de cambios, el trozo de largo más parecido al de `p`.
fn buscar(p: &[char], t: &[char]) -> Option<(usize, usize, usize)> {
    let (m, n) = (p.len(), t.len());
    if m == 0 || n == 0 { return None; }
    // (coste, inicio): alinear p[..i] terminando en t[..j], empezando donde sea de t
    let mut prev: Vec<(usize, usize)> = (0..=n).map(|j| (0, j)).collect();
    for i in 1..=m {
        let mut cur = vec![(i, 0usize); n + 1];
        for j in 1..=n {
            let sub = (prev[j - 1].0 + (p[i - 1] != t[j - 1]) as usize, prev[j - 1].1);
            let falta = (prev[j].0 + 1, prev[j].1);
            let sobra = (cur[j - 1].0 + 1, cur[j - 1].1);
            cur[j] = *[sub, falta, sobra].iter().min_by_key(|x| x.0).unwrap();
        }
        prev = cur;
    }
    (1..=n).map(|j| (prev[j].0, prev[j].1, j)).filter(|&(_, s, e)| e > s)
        .min_by_key(|&(c, s, e)| (c, ((e - s) as isize - m as isize).unsigned_abs()))
}

/// El cambio de un texto por otro en las líneas leídas: qué líneas y con qué texto nuevo cada una. Busca el texto viejo
/// (sus letras, sin mirar espacios, signos ni mayúsculas, con algún error de lectura según su largo) en cada línea y en
/// grupos de 2 o 3 líneas seguidas (una frase repartida); el texto nuevo va donde empezaba el viejo.
fn plan_cambio(lineas: &[LineaTexto], viejo: &str, nuevo: &str) -> Option<(usize, Vec<(usize, String)>)> {
    let (pv, _) = letras(viejo);
    if pv.is_empty() { return None; }
    let tope = (pv.len().saturating_sub(1)) / 3; // errores admitidos: 0 hasta 3 letras, 1 hasta 6, 2 hasta 9…
    // orden de lectura: de arriba abajo y de izquierda a derecha
    let mut ord: Vec<usize> = (0..lineas.len()).collect();
    ord.sort_by(|&i, &j| { let (a, b) = (lineas[i].caja, lineas[j].caja); (a[1] + a[3]).partial_cmp(&(b[1] + b[3])).unwrap().then(a[0].partial_cmp(&b[0]).unwrap()) });
    let lt: Vec<(Vec<char>, Vec<(usize, usize)>)> = lineas.iter().map(|l| letras(&l.texto)).collect();
    // (coste, nº de líneas, sobra de letras, cambios)
    let mut mejor: Option<(usize, usize, usize, Vec<(usize, String)>)> = None;
    for n in 1..=3usize {
        for w in ord.windows(n) {
            // las líneas de un grupo tienen que ir una debajo de otra (sin más de 1,5 altos de línea de hueco)
            if n > 1 && w.windows(2).any(|p| { let (a, b) = (lineas[p[0]].caja, lineas[p[1]].caja); b[1] - a[3] > 1.5 * (a[3] - a[1]).max(b[3] - b[1]) }) { continue; }
            let mut t = Vec::new(); let mut de = Vec::new(); // letra → (línea, posición en sus letras)
            for &k in w { for (q, c) in lt[k].0.iter().enumerate() { t.push(*c); de.push((k, q)); } }
            let Some((coste, s, e)) = buscar(&pv, &t) else { continue };
            if coste > tope { continue; }
            let toca: Vec<usize> = { let mut v: Vec<usize> = de[s..e].iter().map(|d| d.0).collect(); v.dedup(); v };
            if toca.len() < n { continue; } // el trozo cae en menos líneas: ya lo cuenta un grupo más pequeño
            let sobra = t.len() - (e - s);
            let mut cambios = Vec::new();
            for (i, &k) in toca.iter().enumerate() {
                let (q0, q1) = (de[s..e].iter().find(|d| d.0 == k).unwrap().1, de[s..e].iter().rev().find(|d| d.0 == k).unwrap().1);
                let (pos, txt) = (&lt[k].1, &lineas[k].texto);
                let (b0, b1) = (pos[q0].0, pos[q1].1);
                let nt = format!("{}{}{}", &txt[..b0], if i == 0 { nuevo } else { "" }, &txt[b1..]);
                cambios.push((k, nt.split_whitespace().collect::<Vec<_>>().join(" ")));
            }
            let clave = (coste, n, sobra);
            if mejor.as_ref().map_or(true, |m| clave < (m.0, m.1, m.2)) { mejor = Some((coste, n, sobra, cambios)); }
        }
    }
    mejor.map(|m| (m.0, m.3))
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (fdir, tess, dir, out) = (Path::new(&a[1]), Path::new(&a[2]), Path::new(&a[3]), Path::new(&a[4]));
    let rs = Recursos::cargar(fdir, tess).expect("recursos");
    let m: Vec<Value> = serde_json::from_str(&std::fs::read_to_string(dir.join("muestra.json")).unwrap()).unwrap();
    let (d0, d1) = (a.get(5).and_then(|s| s.parse().ok()).unwrap_or(0usize), a.get(6).and_then(|s| s.parse().ok()).unwrap_or(m.len()));
    std::fs::create_dir_all(out).unwrap();
    for x in &m[d0.min(m.len())..d1.min(m.len())] {
        let id = x["image_id"].as_str().map(|s| s.to_string()).unwrap_or_else(|| x["image_id"].to_string());
        let hecho = out.join(format!("{id}.json"));
        let t0 = std::time::Instant::now();
        let archivo = x["archivo"].as_str().unwrap();
        let cajas: Vec<[f64; 4]> = x["cajas"].as_array().map(|v| v.iter().filter_map(|c| { let c = c.as_array()?; Some([c.first()?.as_f64()?, c.get(1)?.as_f64()?, c.get(2)?.as_f64()?, c.get(3)?.as_f64()?]) }).collect()).unwrap_or_default();
        let cambio = x["a"].as_str().map(|v| (v.to_string(), x["b"].as_str().unwrap_or("").to_string()));
        // con RECREAR_VARIANTES, la misma recreación se edita varias veces, cada una con sus variables apagadas: p. ej.
        // «sin=RECREAR_SIN_DETECTOR_NN+RECREAR_SIN_RELLENO_NN;parches=RECREAR_SIN_RELLENO_NN;=» deja cada variante en
        // SALIDA/sin, SALIDA/parches y SALIDA (la recreación de una foto es lo que más tarda y no depende de ellas)
        let variantes: Vec<(String, Vec<String>)> = std::env::var("RECREAR_VARIANTES").ok().map(|v| v.split(';').filter(|t| !t.trim().is_empty()).map(|t| {
            let (n, vs) = t.split_once('=').unwrap_or((t, "")); (n.trim().to_string(), vs.split('+').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()) }).collect())
            .unwrap_or_else(|| vec![(String::new(), vec![])]);
        let comparar = variantes.len() > 1;
        let todas: Vec<String> = { let mut t: Vec<String> = variantes.iter().flat_map(|v| v.1.clone()).collect(); t.sort(); t.dedup(); t };
        // lo ya hecho no se repite (se puede parar y seguir): solo las variantes que faltan
        let variantes: Vec<(String, Vec<String>)> = variantes.into_iter().filter(|(sub, _)| !(if sub.is_empty() { out.to_path_buf() } else { out.join(sub) }).join(format!("{id}.json")).exists()).collect();
        if variantes.is_empty() { continue; }
        let r = recrear_nucleo::entrada::atrapar(|| -> Result<Vec<(std::path::PathBuf, Value)>, String> {
            let im = recrear_nucleo::entrada::abrir_archivo(&dir.join(archivo))?;
            let rec = recrear_nucleo::entrada::recrear(archivo, &im, &recrear_nucleo::nucleo::Opts { jpeg: im.jpeg, tol_poli: 0.02, nb: 8, planas: false })?;
            // la corrección exacta, como el botón «Recrear» de la app: sin cambios, la recreación es la imagen tal cual
            let mut pe = recrear_nucleo::precision::Escena::de(&rec);
            let base = recrear_nucleo::precision::pintar(&pe, false);
            pe.exacta = recrear_nucleo::precision::exacta_robusta(&base, &im.rgba, pe.w, pe.h);
            let t_rec = t0.elapsed().as_millis();
            let mut salidas = Vec::new();
            // la lectura (Sesion::abrir) solo depende del detector y de su filtro: se hace una vez por cada combinación
            // de esas dos variables y cada variante edita una copia (las demás variables solo cambian el borrado)
            const DE_LECTURA: [&str; 2] = ["RECREAR_SIN_DETECTOR_NN", "RECREAR_SIN_FILTRO_DETECTOR"];
            let mut leidas: Vec<(Vec<bool>, Sesion, u128)> = Vec::new();
            for (sub, apagar) in &variantes {
            let od = if sub.is_empty() { out.to_path_buf() } else { out.join(sub) };
            std::fs::create_dir_all(&od).map_err(|e| e.to_string())?;
            // SAFETY: entre dos ediciones no hay ningún otro hilo trabajando
            if comparar { for v in &todas { unsafe { if apagar.contains(v) { std::env::set_var(v, "1") } else { std::env::remove_var(v) } } } }
            let t1 = std::time::Instant::now();
            let clave: Vec<bool> = DE_LECTURA.iter().map(|v| apagar.iter().any(|a| a == v)).collect();
            let (mut ses, t_leer) = match leidas.iter().find(|l| l.0 == clave) {
                Some(l) => (l.1.clone(), l.2),
                None => { let s0 = Sesion::abrir(&rec, Some(&pe), &im.rgba, im.w, im.h, &rs)?; let t = t1.elapsed().as_millis(); leidas.push((clave, s0.clone(), t)); (s0, t) }
            };
            let lineas = ses.lineas(&rs);
            // lo que se cambia: (línea, texto nuevo)
            let (plan, coste): (Vec<(usize, String)>, Option<usize>) = match &cambio {
                Some((viejo, nuevo)) => match plan_cambio(&lineas, viejo, nuevo) { Some((c, p)) => (p, Some(c)), None => (vec![], None) },
                None => (lineas.iter().enumerate().filter(|(_, l)| cajas.iter().map(|c| inter(l.caja, *c)).sum::<f64>() / area(l.caja).max(1.0) >= 0.3)
                    .map(|(i, _)| (i, String::new())).collect(), None),
            };
            let mut tocadas = Vec::new(); let mut fallos = 0;
            for (k, nt) in &plan {
                let l = &lineas[*k];
                // si el texto nuevo no cabe ni con menos espaciado, se deja bajar el cuerpo (lo que haría quien edita)
                let mut como = ses.cambiar(&l.uid, nt, &rs);
                if como.is_err() && !nt.is_empty() { ses.permitir_reducir(&l.uid, 0.6); como = ses.cambiar(&l.uid, nt, &rs).map(|c| if c == "tal cual" { "con cuerpo menor" } else { c }); }
                if como.is_err() { fallos += 1; }
                tocadas.push(json!({"antes": l.texto, "despues": nt, "caja": l.caja, "fuente": l.fuente, "como": match &como { Ok(c) => c.to_string(), Err(e) => e.clone() }, "ok": como.is_ok()}));
            }
            let (w, h, px) = ses.pintar(&rs);
            guardar_png(&od.join(format!("{id}_app.png")), w, h, &px);
            // la zona tocada: las cajas viejas y, si el texto nuevo ocupa más, también sus cajas nuevas
            let nuevas = ses.lineas(&rs);
            let zona: Vec<[f64; 4]> = plan.iter().flat_map(|(k, _)| { let l = &lineas[*k]; std::iter::once(l.caja).chain(nuevas.iter().filter(|n| n.uid == l.uid).map(|n| n.caja)) }).collect();
            let mut v = json!({"id": id, "parte": x["parte"], "modo": if cambio.is_some() { "cambiar" } else { "borrar" }, "lineas": lineas.len(),
                "hallada": !plan.is_empty(), "coste": coste, "tocadas": tocadas, "fallos": fallos, "zona": union(&zona),
                "leidas": lineas.iter().map(|l| json!({"texto": l.texto, "caja": l.caja, "fuente": l.fuente})).collect::<Vec<_>>(),
                "ms_recrear": t_rec, "ms_leer": t_leer, "ms": t_rec + t1.elapsed().as_millis()});
            if cambio.is_none() {
                // qué parte de las cajas del texto superpuesto cubren las líneas borradas
                let total: f64 = cajas.iter().map(|c| area(*c)).sum();
                let cubierta: f64 = cajas.iter().map(|c| zona.iter().map(|b| inter(*c, *b)).sum::<f64>().min(area(*c))).sum();
                v["cubierta"] = json!(if total > 0.0 { cubierta / total } else { 0.0 });
            }
            salidas.push((od.join(format!("{id}.json")), v));
            }
            Ok(salidas)
        });
        let error = |e: String| { let v = json!({"id": id, "error": e}); for (sub, _) in &variantes { if sub.is_empty() { continue; } let _ = std::fs::create_dir_all(out.join(sub)); let _ = std::fs::write(out.join(sub).join(format!("{id}.json")), v.to_string()); } std::fs::write(&hecho, v.to_string()).unwrap(); };
        match r {
            Ok(Ok(salidas)) => for (p, v) in salidas { std::fs::write(p, v.to_string()).unwrap(); },
            Ok(Err(e)) => error(e),
            Err(e) => error(format!("pánico: {}", recrear_nucleo::entrada::texto_panico(&*e))),
        }
        eprintln!("{id}: {} ms", t0.elapsed().as_millis());
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn l(t: &str, y: f64) -> LineaTexto { LineaTexto { uid: t.into(), texto: t.into(), fuente: String::new(), grosor: 400, cursiva: false, instalada: false, caja: [0.0, y, 100.0, y + 20.0] } }
    #[test]
    fn busca_sin_espacios_y_con_errores() {
        let ls = [l("JOIN THE AIR SERVICE", 0.0), l("LEARN-EARN", 30.0)];
        assert_eq!(plan_cambio(&ls, "AIRSERVICE", "FLYINGCORPS").unwrap().1, vec![(0, "JOIN THE FLYINGCORPS".to_string())]);
        let ls = [l("Tuesdav, 12 May", 0.0)];
        assert_eq!(plan_cambio(&ls, "Tuesday", "Wednesday").unwrap(), (1, vec![(0, "Wednesday, 12 May".to_string())]));
        // dos letras: sin errores
        assert!(plan_cambio(&[l("rx", 0.0)], "rs", "vote").is_none());
    }
    #[test]
    fn frase_en_dos_lineas() {
        let ls = [l("GAME OF", 0.0), l("THRONES 2026", 22.0)];
        assert_eq!(plan_cambio(&ls, "GAMEOFTHRONES", "WINTER").unwrap().1, vec![(0, "WINTER".to_string()), (1, "2026".to_string())]);
    }
}
