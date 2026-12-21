//! tests/coherencia.js en nativo: tras cada gesto (elegir, arrastrar, soltar, deshacer y rehacer, flechas, borrar y deshacerlo,
//! un texto nuevo, uno vacío que se descarta), lo pintado por zonas debe ser igual que pintarlo todo de nuevo y el % medido por
//! zonas igual que medirlo todo; deshacer y rehacer deben dejar la escena exactamente como la copia guardada.
//!
//! Imágenes: RECREAR_COH_IMGS (rutas separadas por «:»); por defecto las 14 de prueba/imagenes. Con RECREAR_FUENTES
//! (carpeta de fuentes de prueba/preparar_texto.py) también el texto nuevo. Escribe el resumen en RECREAR_COH_SALIDA (json) si se da.
use recrear_estudio::{Capa, Estudio, Orden, Ref};
use recrear_nucleo::{entrada, nucleo, precision};
use recrear_texto::editable::EscenaDoc;
use std::sync::Arc;

fn imagenes() -> Vec<std::path::PathBuf> {
    if let Ok(v) = std::env::var("RECREAR_COH_IMGS") { return v.split(':').filter(|s| !s.is_empty()).map(Into::into).collect(); }
    let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../prueba/imagenes");
    let mut v: Vec<_> = std::fs::read_dir(d).unwrap().map(|e| e.unwrap().path()).collect(); v.sort(); v
}

/// La escena del Estudio como la abre la app: la recreación fiel con su capa «Corrección exacta» (0 píxeles distintos).
pub fn abrir(ruta: &std::path::Path, cat: Option<Arc<dyn recrear_estudio::escena::Fuentes>>) -> Option<Estudio> {
    let im = entrada::abrir_archivo(ruta).ok()?;
    let nombre = ruta.file_name().unwrap().to_string_lossy().into_owned();
    let o = nucleo::Opts { jpeg: im.jpeg, tol_poli: 0.02, nb: 8, planas: false };
    let r = entrada::recrear(&nombre, &im, &o).ok()?;
    let mut pe = precision::Escena::de(&r);
    let base = precision::pintar(&pe, false);
    pe.exacta = precision::exacta_robusta(&base, &im.rgba, pe.w, pe.h);
    let mut sc = EscenaDoc::de(&r); sc.poner_exacta(&pe);
    Some(Estudio::nuevo(sc, Arc::new(im.rgba), cat))
}

struct Azar(u64);
impl Azar { fn f(&mut self) -> f64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 >> 11) as f64 / (1u64 << 53) as f64 } }

#[test]
fn coherencia() {
    let cat = std::env::var("RECREAR_FUENTES").ok().map(|f| Arc::new(recrear_texto::fuentes::Catalogo::cargar(std::path::Path::new(&f))) as Arc<dyn recrear_estudio::escena::Fuentes>);
    let mut fallos = vec![]; let mut resumen = vec![];
    for ruta in imagenes() {
        let nombre = ruta.file_name().unwrap().to_string_lossy().into_owned();
        let t0 = std::time::Instant::now();
        let Some(mut e) = abrir(&ruta, cat.clone()) else { println!("{nombre}: no se pudo recrear, se salta"); continue };
        let abrir_ms = t0.elapsed().as_millis();
        let (w, h) = (e.lienzo.w as f64, e.lienzo.h as f64);
        let mut pasos: Vec<(String, usize, usize, usize, u128)> = vec![];
        let mut paso = |e: &mut Estudio, n: &str, t: std::time::Instant| {
            e.repintar(); let ms = t.elapsed().as_millis();
            let (d, a, b) = e.comprobar();
            println!("  {nombre} {n:<16} distintos zona/todo: {d:>6}  px malos por zonas {a:>7} | todo de nuevo {b:>7}  ({ms} ms)");
            pasos.push((n.into(), d, a, b, ms));
        };
        println!("{nombre}: {} × {} px, {} piezas, abierto en {abrir_ms} ms", w, h, e.sc.piezas.len());
        paso(&mut e, "inicio", std::time::Instant::now());
        let inicio_malos = e.lienzo.n_malo;
        // una pieza que no sea texto ni la corrección exacta, de tamaño medio, cerca del centro
        let mut az = Azar(0x9E3779B97F4A7C15 ^ (w as u64 * 31 + h as u64));
        let mut mejor: Option<(Ref, f64, f64, f64)> = None;
        for _ in 0..3000 {
            let (x, y) = (w * (0.25 + 0.5 * az.f()), h * (0.25 + 0.5 * az.f()));
            let Some(r) = e.elegir_en((x, y)) else { continue };
            let Ref::P(i) = r else { continue };
            let p = &e.sc.piezas[i]; if p.runs.is_some() { continue; }
            let a = p.bb[2] * p.bb[3]; if a < 200.0 || a > 0.05 * w * h { continue; }
            if mejor.map_or(true, |m| (a / 3000.0).ln().abs() < (m.3 / 3000.0).ln().abs()) { mejor = Some((r, x, y, a)); }
        }
        let (dx, dy) = ((w * 0.1).round().max(4.0), (h * 0.025).round().max(1.0));
        if let Some((r, x, y, _)) = mejor {
            let t = std::time::Instant::now(); e.clic((x, y), false); paso(&mut e, "seleccion", t);
            assert_eq!(e.sel, vec![r]);
            let t = std::time::Instant::now(); let ini = e.empezar_mover();
            for k in 1..=16 { e.mover(&ini, dx * k as f64 / 16.0, dy * k as f64 / 16.0); e.repintar(); }
            e.soltar(true); paso(&mut e, "arrastre", t);
            let t = std::time::Instant::now(); e.sel.clear(); paso(&mut e, "suelta", t);
            let en_sitio = e.elegir_en((x + dx, y + dy)) == Some(r);
            // como en coherencia.js, solo se informa: si otra pieza queda encima en ese punto, se elige esa (es lo correcto)
            let encima = e.elegir_en((x + dx, y + dy)).map(|q| e.sc.piezas.get(match q { Ref::P(i) => i, _ => 0 }).map(|p| p.z).unwrap_or(f64::MAX) > e.sc.piezas[match r { Ref::P(i) => i, _ => 0 }].z).unwrap_or(false);
            println!("  se elige en su sitio nuevo: {en_sitio}{}", if !en_sitio && encima { " (otra pieza queda encima en ese punto)" } else { "" });
            if !en_sitio && !encima { fallos.push(format!("{nombre}: la pieza no se elige en su sitio nuevo y no hay otra encima")); }
            for (cual, rehacer) in [("deshacer", false), ("rehacer", true)] {
                let copia = e.ultima(rehacer).cloned().unwrap();
                let t = std::time::Instant::now(); if rehacer { e.rehacer(); } else { e.deshacer(); }
                let n = e.distintos_de(&copia); println!("  {cual}: piezas distintas de la copia: {n}");
                if n != 0 { fallos.push(format!("{nombre}: {cual} deja {n} piezas distintas de la copia")); }
                paso(&mut e, cual, t);
            }
            let t = std::time::Instant::now(); e.clic((x + dx, y + dy), false); for _ in 0..5 { e.flecha(1.0, 0.0, false, 1.0); } paso(&mut e, "flechas", t);
            let t = std::time::Instant::now(); e.borrar(); paso(&mut e, "borrar", t);
            let copia = e.ultima(false).cloned().unwrap();
            let t = std::time::Instant::now(); e.deshacer();
            let n = e.distintos_de(&copia); println!("  deshacer_borrar: piezas distintas de la copia: {n}");
            if n != 0 { fallos.push(format!("{nombre}: deshacer el borrado deja {n} piezas distintas")); }
            paso(&mut e, "deshacer_borrar", t);
            e.sel.clear();
            // el panel de capas: duplicar la pieza (queda en una fila suya), ocultarla y enseñarla (lo pintado vuelve a ser
            // exactamente lo de antes y lo de después de duplicar, sin tocar el historial), ocultar y enseñar la recreación
            // entera, bloquear (no se elige), al frente, al fondo, deshacer y rehacer el orden (la escena, igual a su copia)
            let antes_dup = e.pintar_todo(); let malos0 = e.lienzo.n_malo;
            e.sel = vec![r]; let t = std::time::Instant::now(); e.duplicar(); paso(&mut e, "duplicar", t);
            let q = e.sel[0]; let cq = e.capa_de(q);
            let pq = (x + dx + 5.0 + 10.0, y + dy + 10.0);
            if !matches!(cq, Capa::Pieza(_)) || !e.capas().iter().any(|f| f.capa == cq) { fallos.push(format!("{nombre}: la copia no tiene su fila en el panel ({cq:?})")); }
            let elegida_q = e.elegir_en(pq) == Some(q);
            let con_dup = e.pintar_todo(); let h0 = e.hist.len();
            let t = std::time::Instant::now(); e.ocultar(&cq, true); paso(&mut e, "ocultar", t);
            let (igual, malos, se_elige) = (e.lienzo.px == antes_dup, e.lienzo.n_malo, e.elegir_en(pq) == Some(q));
            println!("  ocultar la copia: lo pintado es lo de antes de duplicar: {igual}; px malos {malos} (antes {malos0}); se elige: {se_elige} (antes {elegida_q}); historia {h0} → {}", e.hist.len());
            if !igual || malos != malos0 || se_elige || e.hist.len() != h0 || !e.sel.is_empty() || !e.capa_oculta(&cq) { fallos.push(format!("{nombre}: ocultar la copia no deja lo de antes sin tocar el historial")); }
            let t = std::time::Instant::now(); e.ocultar(&cq, false); paso(&mut e, "mostrar", t);
            if e.lienzo.px != con_dup || e.capa_oculta(&cq) || e.elegir_en(pq) != Some(q) && elegida_q { fallos.push(format!("{nombre}: enseñar la copia no la devuelve")); }
            let t = std::time::Instant::now(); e.ocultar(&Capa::Recreacion, true); paso(&mut e, "ocultar_rec", t);
            let sin_rec = e.lienzo.n_malo; let elige_rec = e.elegir_en((x + dx + 5.0, y + dy));
            println!("  sin la recreación: {sin_rec} px distintos del Original; en la pieza se elige {elige_rec:?}");
            if sin_rec == 0 || matches!(elige_rec, Some(Ref::P(k)) if e.capa_de(Ref::P(k)) == Capa::Recreacion) { fallos.push(format!("{nombre}: ocultar la recreación no la quita")); }
            let t = std::time::Instant::now(); e.ocultar(&Capa::Recreacion, false); paso(&mut e, "mostrar_rec", t);
            if e.lienzo.px != con_dup { fallos.push(format!("{nombre}: enseñar la recreación no la devuelve igual")); }
            e.bloquear(&cq, true);
            if e.elegir_en(pq) == Some(q) || e.elegir_capa(&cq, false) { fallos.push(format!("{nombre}: la copia bloqueada se elige")); }
            e.bloquear(&cq, false);
            if e.hay_cambios() != true || e.hist.len() != h0 { fallos.push(format!("{nombre}: ocultar o bloquear tocó el historial")); }
            let z_max = |e: &Estudio, k: usize| { let l = e.sc.piezas[k].layer; e.sc.piezas.iter().filter(|p| !p.del && p.layer == l).map(|p| p.z).fold(f64::NEG_INFINITY, f64::max) };
            let z_min = |e: &Estudio, k: usize| { let l = e.sc.piezas[k].layer; e.sc.piezas.iter().filter(|p| !p.del && p.layer == l).map(|p| p.z).fold(f64::INFINITY, f64::min) };
            let Ref::P(ri) = r else { unreachable!() };
            e.sel = vec![r]; let t = std::time::Instant::now(); let hecho = e.ordenar(Orden::AlFrente); paso(&mut e, "al_frente", t);
            if !hecho || e.sc.piezas[ri].z != z_max(&e, ri) { fallos.push(format!("{nombre}: al frente no la deja delante de todo (z {} de {})", e.sc.piezas[ri].z, z_max(&e, ri))); }
            for (cual, rehacer) in [("deshacer_orden", false), ("rehacer_orden", true)] {
                let copia = e.ultima(rehacer).cloned().unwrap();
                let t = std::time::Instant::now(); if rehacer { e.rehacer(); } else { e.deshacer(); }
                let n = e.distintos_de(&copia); if n != 0 { fallos.push(format!("{nombre}: {cual} deja {n} piezas distintas de la copia")); }
                paso(&mut e, cual, t);
            }
            e.sel = vec![r]; let t = std::time::Instant::now(); let hecho = e.ordenar(Orden::AlFondo); paso(&mut e, "al_fondo", t);
            if !hecho || e.sc.piezas[ri].z != z_min(&e, ri) { fallos.push(format!("{nombre}: al fondo no la deja detrás de todo")); }
            // otra vez al fondo: no cambia nada y no guarda copia
            let h1 = e.hist.len(); if e.ordenar(Orden::AlFondo) || e.hist.len() != h1 { fallos.push(format!("{nombre}: al fondo dos veces guardó otra copia")); }
            for cual in ["deshacer_fondo", "deshacer_frente", "deshacer_duplicar"] {
                let copia = e.ultima(false).cloned().unwrap();
                let t = std::time::Instant::now(); e.deshacer();
                let n = e.distintos_de(&copia); if n != 0 { fallos.push(format!("{nombre}: {cual} deja {n} piezas distintas de la copia")); }
                paso(&mut e, cual, t);
            }
            if e.lienzo.px != antes_dup || e.lienzo.n_malo != malos0 { fallos.push(format!("{nombre}: deshacerlo todo no deja lo de antes de duplicar")); }
            e.sel.clear();
        } else { println!("  sin pieza de tamaño medio cerca del centro"); }
        // un texto nuevo en una zona vacía (o lo menos llena), y otra caja vacía que se descarta
        if e.cat.is_some() {
            let mut sitio = None;
            for _ in 0..400 { let (x, y) = (w * (0.1 + 0.6 * az.f()), h * (0.1 + 0.7 * az.f())); if e.elegir_en((x, y)).is_none() && e.elegir_en((x + 40.0, y)).is_none() { sitio = Some((x, y)); break; } }
            let (x, y) = sitio.unwrap_or((w * 0.2, h * 0.2));
            let t = std::time::Instant::now(); e.texto_nuevo(x, y); for c in ["H", "o", "l", "a", " ", "m", "u", "n", "d", "o"] { e.escribir(c); e.repintar(); } paso(&mut e, "texto_nuevo", t);
            let t = std::time::Instant::now(); e.terminar_texto(); paso(&mut e, "texto_fin", t);
            let n0 = e.sc.cajas.len(); let h0 = e.hist.len();
            let t = std::time::Instant::now(); e.texto_nuevo(x, y + 60.0); e.terminar_texto(); paso(&mut e, "texto_vacio", t);
            let fantasma = e.elegir_en((x + 2.0, y + 62.0)).filter(|r| matches!(r, Ref::C(i) if *i >= n0));
            println!("  caja vacía descartada: {} (cajas {} → {}, historia {} → {})", fantasma.is_none() && e.sc.cajas.len() == n0, n0, e.sc.cajas.len(), h0, e.hist.len());
            if fantasma.is_some() || e.sc.cajas.len() != n0 || e.hist.len() != h0 { fallos.push(format!("{nombre}: la caja vacía no se descartó")); }
        }
        for (n, d, a, b, _) in &pasos {
            if *d != 0 { fallos.push(format!("{nombre} {n}: {d} píxeles distintos entre lo pintado por zonas y pintarlo todo")); }
            if a != b { fallos.push(format!("{nombre} {n}: el % por zonas ({a} malos) no es el de medirlo todo ({b})")); }
        }
        if inicio_malos != 0 { fallos.push(format!("{nombre}: al abrir hay {inicio_malos} píxeles distintos del Original (la recreación es 1:1)")); }
        resumen.push(format!("{{\"imagen\":\"{nombre}\",\"w\":{w},\"h\":{h},\"piezas\":{},\"abrir_ms\":{abrir_ms},\"pasos\":[{}]}}", e.sc.piezas.len(),
            pasos.iter().map(|(n, d, a, b, ms)| format!("{{\"paso\":\"{n}\",\"zona_vs_todo\":{d},\"malos_zonas\":{a},\"malos_todo\":{b},\"ms\":{ms}}}")).collect::<Vec<_>>().join(",")));
    }
    if let Ok(s) = std::env::var("RECREAR_COH_SALIDA") { std::fs::write(s, format!("{{\"imagenes\":[\n{}\n],\"fallos\":{}}}\n", resumen.join(",\n"), fallos.len())).unwrap(); }
    for f in &fallos { println!("FALLO {f}"); }
    assert!(fallos.is_empty(), "{} fallos", fallos.len());
}

/// Un texto del documento (el final de coherencia.js): doble clic en la línea más grande, escribir « xyz» al final, salir (el fondo
/// se reconstruye) y deshacerlo (vuelven sus letras). Necesita RECREAR_FUENTES y RECREAR_TESSDATA; documento: RECREAR_COH_DOC
/// (por defecto carta_0_001.png del corpus de la web, en RECREAR_WEB/tests/corpus/documentos).
#[test]
fn coherencia_documento() {
    let (Ok(f), Ok(t)) = (std::env::var("RECREAR_FUENTES"), std::env::var("RECREAR_TESSDATA")) else { println!("sin RECREAR_FUENTES y RECREAR_TESSDATA: se salta"); return };
    let docs: Vec<std::path::PathBuf> = match std::env::var("RECREAR_COH_DOC") { Ok(v) => v.split(':').map(Into::into).collect(), Err(_) => match std::env::var("RECREAR_WEB") {
        Ok(w) => vec![std::path::Path::new(&w).join("tests/corpus/documentos/carta_0_001.png")], Err(_) => { println!("sin RECREAR_COH_DOC ni RECREAR_WEB: se salta"); return } } };
    let rs = Arc::new(recrear_texto::sesion::Recursos::cargar(std::path::Path::new(&f), std::path::Path::new(&t)).expect("recursos"));
    let mut fallos = vec![];
    for doc in docs {
        let nombre = doc.file_name().unwrap().to_string_lossy().into_owned();
        let im = entrada::abrir_archivo(&doc).unwrap();
        let o = nucleo::Opts { jpeg: im.jpeg, tol_poli: 0.02, nb: 8, planas: false };
        let r = entrada::recrear(&nombre, &im, &o).unwrap();
        let mut pe = precision::Escena::de(&r); let base = precision::pintar(&pe, false); pe.exacta = precision::exacta_robusta(&base, &im.rgba, pe.w, pe.h);
        let t0 = std::time::Instant::now();
        let ses = recrear_texto::sesion::Sesion::abrir(&r, Some(&pe), &im.rgba, im.w, im.h, &rs).expect("leer el texto");
        println!("{nombre}: texto leído en {} ms, {} cajas", t0.elapsed().as_millis(), ses.sc.cajas.len());
        let mut e = Estudio::nuevo(ses.sc, Arc::new(im.rgba.clone()), Some(rs.clone() as Arc<dyn recrear_estudio::escena::Fuentes>));
        let fp = std::cell::RefCell::new(vec![]);
        let paso = |e: &mut Estudio, n: &str| { e.repintar(); let (d, a, b) = e.comprobar(); println!("  {nombre} {n:<20} zona/todo: {d}  malos zonas {a} | todo {b}"); if d != 0 || a != b { fp.borrow_mut().push(format!("{nombre} {n}: {d} px distintos, malos {a} vs {b}")); } };
        paso(&mut e, "inicio");
        if e.lienzo.n_malo != 0 { fallos.push(format!("{nombre}: al abrir con el texto hay {} px distintos del Original", e.lienzo.n_malo)); }
        let Some(i) = (0..e.sc.cajas.len()).filter(|&i| { let c = &e.sc.cajas[i]; c.is_doc && c.doc_clean && !c.del }).max_by(|&a, &b| { let (p, q) = (&e.sc.cajas[a].bb, &e.sc.cajas[b].bb); (p[2] * p[3]).partial_cmp(&(q[2] * q[3])).unwrap() }) else { fallos.push(format!("{nombre}: sin texto del documento")); continue };
        let bb = e.sc.cajas[i].bb; let pt = (bb[0] + bb[2] * 0.9, bb[1] + bb[3] / 2.0);
        let elegido = e.elegir_en(pt); println!("  doble clic en {pt:?}: {elegido:?} (la caja es C({i}))");
        if elegido != Some(Ref::C(i)) { fallos.push(format!("{nombre}: el doble clic no elige la línea")); }
        let antes = e.sc.cajas[i].plain();
        e.editar_texto(i, None); e.cursor(0, Some(true));
        for c in [" ", "x", "y", "z"] { e.escribir(c); e.repintar(); }
        e.fondo(); paso(&mut e, "texto_doc");
        e.terminar_texto(); paso(&mut e, "texto_doc_fin");
        let ahora = e.sc.cajas[i].plain(); println!("  «{antes}» → «{ahora}»");
        if ahora != format!("{antes} xyz") { fallos.push(format!("{nombre}: el texto quedó «{ahora}»")); }
        e.sel.clear(); e.deshacer(); paso(&mut e, "texto_doc_deshacer");
        let vuelven = e.sc.cajas.iter().filter(|c| c.is_doc && !c.del && !c.doc_clean).count() == 0;
        println!("  tras deshacer, el texto muestra sus letras: {vuelven}; px distintos del Original: {}", e.lienzo.n_malo);
        if !vuelven || e.lienzo.n_malo != 0 { fallos.push(format!("{nombre}: deshacer no devuelve las letras ({} px distintos)", e.lienzo.n_malo)); }
        // el inspector: el color de una línea del documento se ve (antes cambiaba en la caja, que no se pinta)
        e.sel = vec![Ref::C(i)]; e.color("#D01060"); paso(&mut e, "color_doc");
        let n_color = e.lienzo.n_malo; println!("  color #D01060: {n_color} px distintos del Original");
        if n_color == 0 || e.sc.cajas[i].doc_clean { fallos.push(format!("{nombre}: el color nuevo de la línea no se ve")); }
        e.deshacer(); paso(&mut e, "color_doc_deshacer");
        if e.lienzo.n_malo != 0 { fallos.push(format!("{nombre}: deshacer el color deja {} px distintos", e.lienzo.n_malo)); }
        // el estilo: tres cambios seguidos de tamaño (arrastrar el número) se deshacen de una vez
        e.sel = vec![Ref::C(i)]; let (h0, s0) = (e.hist.len(), e.sc.cajas[i].size);
        for k in 1..=3 { e.estilo(&recrear_estudio::Estilo { size: Some(s0 + k as f64), ..Default::default() }); }
        e.estilo(&recrear_estudio::Estilo { wt: Some(700), ..Default::default() }); paso(&mut e, "estilo_doc");
        println!("  tamaño {s0} → {} y grosor 700: {} copias para deshacer (3 de tamaño seguidas + 1 de grosor = 2)", e.sc.cajas[i].size, e.hist.len() - h0);
        if e.hist.len() - h0 != 2 || (e.sc.cajas[i].size - (s0 + 3.0)).abs() > 1e-6 || e.sc.cajas[i].wt != 700 { fallos.push(format!("{nombre}: el estilo quedó mal o con {} copias", e.hist.len() - h0)); }
        e.deshacer(); e.deshacer(); paso(&mut e, "estilo_doc_deshacer");
        if e.lienzo.n_malo != 0 || (e.sc.cajas[i].size - s0).abs() > 1e-6 { fallos.push(format!("{nombre}: deshacer el estilo deja {} px distintos y tamaño {}", e.lienzo.n_malo, e.sc.cajas[i].size)); }
        // duplicar una línea: un texto suelto 10 px abajo a la derecha, con su estilo; el original no cambia
        e.sel = vec![Ref::C(i)]; let n = e.duplicar(); paso(&mut e, "duplicar_doc");
        let Some(Ref::C(j)) = e.sel.first().copied() else { fallos.push(format!("{nombre}: duplicar no dejó elegida la copia")); continue };
        let (a, b) = (&e.sc.cajas[i], &e.sc.cajas[j]);
        println!("  duplicar: {n} copia(s), «{}» en ({:.1}, {:.1}) desde ({:.1}, {:.1}), del documento: {}", b.plain(), b.x, b.y, a.x, a.y, b.is_doc);
        if n != 1 || b.is_doc || b.plain() != a.plain() || (b.x - a.x - 10.0).abs() > 1e-6 || (b.y - a.y - 10.0).abs() > 1e-6 || b.font != a.font || !a.doc_clean { fallos.push(format!("{nombre}: la copia no es la línea movida 10 px")); }
        // pegar un texto de fuera: un texto nuevo con el estilo del elegido
        let k = e.pegar_texto("Pegado desde fuera", 20.0, 20.0); paso(&mut e, "pegar_texto");
        match k { Some(k) => { let (c, d) = (&e.sc.cajas[k], &e.sc.cajas[j]); if c.plain() != "Pegado desde fuera" || c.font != d.font || c.size != d.size { fallos.push(format!("{nombre}: el texto pegado quedó «{}» en {} {}", c.plain(), c.font, c.size)); } }
            None => fallos.push(format!("{nombre}: no pegó el texto")) }
        e.deshacer(); e.deshacer(); paso(&mut e, "pegar_deshacer");
        if e.lienzo.n_malo != 0 { fallos.push(format!("{nombre}: deshacer lo pegado deja {} px distintos", e.lienzo.n_malo)); }
        // alinear y repartir: la línea y dos copias (cada una 10 px más abajo a la derecha)
        {
            e.sel = vec![Ref::C(i)]; e.duplicar(); let j1 = e.sel[0]; e.duplicar(); let j2 = e.sel[0];
            let trio = vec![Ref::C(i), j1, j2];
            let caja = |e: &mut Estudio, r: Ref| { e.sel = vec![r]; e.caja_sel().unwrap() };
            e.sel = trio.clone(); e.alinear(recrear_estudio::Alinear::Izquierda); paso(&mut e, "alinear_izquierda");
            let xs: Vec<f64> = trio.iter().map(|&r| caja(&mut e, r)[0]).collect();
            e.sel = trio.clone(); e.alinear(recrear_estudio::Alinear::RepartirV); paso(&mut e, "repartir_v");
            let mut cs: Vec<[f64; 4]> = trio.iter().map(|&r| caja(&mut e, r)).collect(); cs.sort_by(|a, b| a[1].partial_cmp(&b[1]).unwrap());
            let huecos: Vec<f64> = cs.windows(2).map(|w| w[1][1] - (w[0][1] + w[0][3])).collect();
            println!("  alinear a la izquierda: x {:?}; repartir en vertical: huecos {:?}", xs.iter().map(|v| (v * 100.0).round() / 100.0).collect::<Vec<_>>(), huecos.iter().map(|v| (v * 100.0).round() / 100.0).collect::<Vec<_>>());
            if xs.iter().any(|x| (x - xs[0]).abs() > 0.01) || (huecos[0] - huecos[1]).abs() > 0.01 { fallos.push(format!("{nombre}: alinear o repartir quedó mal (x {xs:?}, huecos {huecos:?})")); }
            for _ in 0..4 { e.deshacer(); } e.sel.clear(); paso(&mut e, "alinear_deshacer");
            if e.lienzo.n_malo != 0 { fallos.push(format!("{nombre}: deshacer alinear y duplicar deja {} px distintos", e.lienzo.n_malo)); }
        }
        // elegir arrastrando: un recuadro alrededor de la línea la elige (sin sus letras, que irían dos veces)
        { let b = e.sc.cajas[i].bb; let r = e.elegir_zona([b[0] - 20.0, b[1] - 20.0, b[0] + b[2] + 20.0, b[1] + b[3] + 20.0]);
          let letras = r.iter().filter(|q| matches!(q, Ref::P(k) if e.sc.piezas[*k].doc_of.as_deref() == Some(e.sc.cajas[i].uid.as_str()))).count();
          println!("  recuadro alrededor de la línea: {} elegidos (la línea: {}, letras suyas: {letras})", r.len(), r.contains(&Ref::C(i)));
          if !r.contains(&Ref::C(i)) || letras > 0 { fallos.push(format!("{nombre}: el recuadro no elige la línea sola ({} elementos, {letras} letras suyas)", r.len())); } }
        // buscar y reemplazar: la primera palabra de la línea, en todos los textos, de una vez
        if let Some(pal) = e.sc.cajas[i].plain().split_whitespace().find(|w| w.chars().count() >= 3).map(|w| w.to_lowercase()) {
            let hay = e.buscar(&pal, false); let h0 = e.hist.len();
            let n = e.reemplazar(&pal, "Zeta", false, None); paso(&mut e, "reemplazar");
            println!("  buscar «{pal}»: en {} textos; cambiado {n} veces; «{}»", hay.len(), e.sc.cajas[i].plain());
            if hay.is_empty() || n == 0 || !e.sc.cajas[i].plain().contains("Zeta") || e.hist.len() != h0 + 1 { fallos.push(format!("{nombre}: reemplazar «{pal}» no cambió la línea de una vez")); }
            e.deshacer(); paso(&mut e, "reemplazar_deshacer");
            if e.lienzo.n_malo != 0 { fallos.push(format!("{nombre}: deshacer el reemplazo deja {} px distintos", e.lienzo.n_malo)); }
        }
        // borrar zona: la línea, con relleno según el contenido; se elige entera y se deshace
        let bb = e.sc.cajas[i].bb; let z = [bb[0] - 3.0, bb[1] - 3.0, bb[0] + bb[2] + 3.0, bb[1] + bb[3] + 3.0];
        e.sel.clear(); let t0 = std::time::Instant::now(); let n = e.borrar_zona(z); let ms = t0.elapsed().as_millis(); paso(&mut e, "borrar_zona");
        {
            let (w, px) = (e.lienzo.w, &e.lienzo.px);
            let (x0, y0, x1, y1) = (z[0].floor().max(0.0) as usize, z[1].floor().max(0.0) as usize, (z[2].ceil() as usize).min(w), (z[3].ceil() as usize).min(e.lienzo.h));
            let (mut s, mut nr) = ([0f64; 3], 0f64);
            for y in y0.saturating_sub(4)..(y1 + 4).min(e.lienzo.h) { for x in x0.saturating_sub(4)..(x1 + 4).min(w) { if x >= x0 && x < x1 && y >= y0 && y < y1 { continue; } for c in 0..3 { s[c] += px[(y * w + x) * 4 + c] as f64; } nr += 1.0; } }
            let m = s.map(|v| v / nr.max(1.0));
            let mut dmax = 0f64; for y in y0..y1 { for x in x0..x1 { for c in 0..3 { dmax = dmax.max((px[(y * w + x) * 4 + c] as f64 - m[c]).abs()); } } }
            println!("  borrar zona {:?}: {n} piezas en {ms} ms, elegidas {}; dentro, lo más lejos del color de alrededor: {dmax:.0}", z.map(|v| v.round()), e.sel.len());
            if n == 0 || e.sel.len() != n { fallos.push(format!("{nombre}: borrar zona puso {n} piezas y eligió {}", e.sel.len())); }
            // en el cartel, el fondo es liso: lo borrado queda del color del papel
            if nombre == "estudio_texto.png" && dmax > 3.0 { fallos.push(format!("{nombre}: en fondo liso, lo borrado se aparta {dmax:.0} del papel")); }
        }
        e.deshacer(); paso(&mut e, "borrar_zona_deshacer");
        if e.lienzo.n_malo != 0 { fallos.push(format!("{nombre}: deshacer el borrado deja {} px distintos", e.lienzo.n_malo)); }
        // el panel de capas: la línea es una fila (con sus letras); ocultarla quita sus letras del lienzo sin ser un cambio,
        // enseñarla las devuelve (idéntica al Original); al frente la deja encima de los demás textos y se deshace
        let ct = Capa::Texto(i); let h0 = e.hist.len();
        if !e.capas().iter().any(|f| f.capa == ct && f.n > 1) { fallos.push(format!("{nombre}: la línea no tiene su fila con sus letras")); }
        e.ocultar(&ct, true); paso(&mut e, "ocultar_texto");
        let sin = e.lienzo.n_malo; println!("  línea oculta: {sin} px distintos del Original; se elige: {:?}", e.elegir_en(pt));
        if sin == 0 || e.elegir_en(pt) == Some(Ref::C(i)) || e.hist.len() != h0 { fallos.push(format!("{nombre}: ocultar la línea no quita sus letras ({sin} px) o se elige")); }
        e.ocultar(&ct, false); paso(&mut e, "mostrar_texto");
        if e.lienzo.n_malo != 0 { fallos.push(format!("{nombre}: enseñar la línea deja {} px distintos", e.lienzo.n_malo)); }
        e.sel = vec![Ref::C(i)];
        if e.ordenar(Orden::AlFrente) { paso(&mut e, "texto_al_frente"); let z = e.sc.cajas[i].z; if e.sc.cajas.iter().any(|c| !c.del && c.layer == e.sc.cajas[i].layer && c.z > z) { fallos.push(format!("{nombre}: al frente no deja la línea encima de los textos")); }
            let copia = e.ultima(false).cloned().unwrap(); e.deshacer(); paso(&mut e, "texto_al_frente_deshacer");
            if e.distintos_de(&copia) != 0 || e.lienzo.n_malo != 0 { fallos.push(format!("{nombre}: deshacer el orden de la línea no la deja como estaba")); } }
        fallos.extend(fp.into_inner());
    }
    for f in &fallos { println!("FALLO {f}"); }
    assert!(fallos.is_empty(), "{} fallos", fallos.len());
}
