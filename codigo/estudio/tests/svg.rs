//! El SVG del Estudio: sin cambios es byte a byte el de la edición de texto; una pieza movida sale en un grupo con la
//! transformación de elSVG (pivote en el centro de su caja, números con dos decimales como String(Math.round(v*100)/100));
//! una borrada no sale; deshacer devuelve el SVG de antes.
use recrear_estudio::{Capa, Estudio, Orden, Ref};
use recrear_nucleo::{entrada, nucleo, precision};
use recrear_texto::editable::EscenaDoc;
use std::sync::Arc;

#[test]
fn svg_con_cambios() {
    let ruta = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../prueba/imagenes/openmoji_castillo.png");
    let im = entrada::abrir_archivo(&ruta).unwrap();
    let r = entrada::recrear("openmoji_castillo.png", &im, &nucleo::Opts { jpeg: im.jpeg, tol_poli: 0.02, nb: 8, planas: false }).unwrap();
    let mut pe = precision::Escena::de(&r); let base = precision::pintar(&pe, false); pe.exacta = precision::exacta_robusta(&base, &im.rgba, pe.w, pe.h);
    let mut sc = EscenaDoc::de(&r); sc.poner_exacta(&pe);
    let referencia = recrear_texto::svg_editable::svg(&sc, &recrear_texto::fuentes::Catalogo { familias: vec![] });
    let mut e = Estudio::nuevo(sc, Arc::new(im.rgba.clone()), None);
    let s0 = recrear_estudio::svg::svg(&e);
    assert_eq!(s0, referencia, "sin cambios, el SVG no es el de la edición de texto");
    // ocultar y bloquear en el panel de capas solo cambia lo que se ve: el SVG es byte a byte el mismo y no hay cambios
    e.ocultar(&Capa::Recreacion, true); e.bloquear(&Capa::Recreacion, true); e.repintar();
    assert!(e.lienzo.n_malo > 0, "ocultar la recreación no cambió lo que se ve");
    assert_eq!(recrear_estudio::svg::svg(&e), s0, "ocultar una capa cambió el SVG");
    assert!(!e.hay_cambios() && e.hist.is_empty(), "ocultar una capa cuenta como cambio");
    e.mostrar_todo(); e.repintar(); assert_eq!(e.lienzo.n_malo, 0, "enseñarlo todo no vuelve a la recreación 1:1");
    // al frente y deshacer: el SVG de antes, byte a byte
    let k = (0..e.sc.piezas.len()).find(|&i| !e.sc.piezas[i].exacta && e.sc.piezas[i].bb[2] > 10.0).unwrap();
    e.sel = vec![Ref::P(k)]; assert!(e.ordenar(Orden::AlFrente));
    let sf = recrear_estudio::svg::svg(&e); assert_ne!(sf, s0, "al frente no cambió el orden del SVG");
    let id = e.sc.piezas[k].id.clone(); let ultima = sf.lines().filter(|l| l.starts_with("<path id=")).last().unwrap();
    assert!(ultima.starts_with(&format!("<path id=\"{id}\"")), "la pieza al frente no es la última del SVG");
    e.deshacer(); assert_eq!(recrear_estudio::svg::svg(&e), s0, "deshacer el orden no devuelve el SVG de antes");
    e.rehacer(); assert_eq!(recrear_estudio::svg::svg(&e), sf); e.deshacer(); e.sel.clear();
    // mover la pieza 5 (no es de la corrección exacta) 12,5 × 3 px
    let i = (0..e.sc.piezas.len()).find(|&i| !e.sc.piezas[i].exacta && e.sc.piezas[i].bb[2] > 10.0).unwrap();
    e.sel = vec![Ref::P(i)]; let ini = e.empezar_mover(); e.mover(&ini, 12.5, 3.0); e.soltar(true);
    let s1 = recrear_estudio::svg::svg(&e); let id = e.sc.piezas[i].id.clone(); let bb = e.sc.piezas[i].bb;
    let (px, py) = (bb[0] + bb[2] / 2.0, bb[1] + bb[3] / 2.0);
    let n2 = recrear_nucleo::svg::n2;
    let esperado = format!("<g id=\"{id}\" transform=\"translate({} {}) translate({} {})\"><path fill-rule=\"evenodd\"", n2(px + 12.5), n2(py + 3.0), n2(-px), n2(-py));
    println!("{}", s1.lines().find(|l| l.contains(&format!("id=\"{id}\""))).unwrap().chars().take(160).collect::<String>());
    assert!(s1.contains(&esperado), "falta {esperado}");
    assert_eq!(s1.lines().count(), s0.lines().count());
    e.sel = vec![Ref::P(i)]; e.borrar();
    let s2 = recrear_estudio::svg::svg(&e); assert!(!s2.contains(&format!("id=\"{id}\"")), "la pieza borrada sigue en el SVG");
    e.deshacer(); assert_eq!(recrear_estudio::svg::svg(&e), s1);
    e.deshacer(); assert_eq!(recrear_estudio::svg::svg(&e), s0, "deshacer no devuelve el SVG de antes");
    // borrar una zona: su relleno (tramos de píxeles) sale en el SVG como trazados, también movido, y deshacer lo quita
    let (w, h) = (e.lienzo.w as f64, e.lienzo.h as f64);
    let n = e.borrar_zona([w * 0.3, h * 0.3, w * 0.6, h * 0.55]);
    let ids: Vec<String> = e.sel.iter().filter_map(|r| if let Ref::P(k) = r { Some(e.sc.piezas[*k].id.clone()) } else { None }).collect();
    let s3 = recrear_estudio::svg::svg(&e);
    println!("zona borrada: {n} piezas; en el SVG: {}", ids.iter().filter(|id| s3.contains(&format!("<path id=\"{id}\""))).count());
    assert!(n > 0 && n == ids.len() && ids.iter().all(|id| s3.contains(&format!("<path id=\"{id}\""))), "el relleno de la zona borrada no sale en el SVG");
    // el relleno es una fila del panel; ocultarlo no cambia el SVG
    let zona = e.capa_de(e.sel[0]); assert!(matches!(zona, Capa::Zona(_)) && e.capas().iter().any(|f| f.capa == zona && f.n == n));
    e.ocultar(&zona, true); assert_eq!(recrear_estudio::svg::svg(&e), s3, "ocultar el relleno cambió el SVG"); e.ocultar(&zona, false);
    e.sel = ids.iter().map(|id| Ref::P(e.sc.piezas.iter().position(|p| &p.id == id).unwrap())).collect();
    let ini = e.empezar_mover(); e.mover(&ini, 5.0, 0.0); e.soltar(true);
    let s4 = recrear_estudio::svg::svg(&e);
    assert!(ids.iter().all(|id| s4.contains(&format!("<g id=\"{id}\" transform="))), "el relleno movido no sale con su transformación");
    e.deshacer(); e.deshacer(); assert_eq!(recrear_estudio::svg::svg(&e), s0, "deshacer el borrado no devuelve el SVG de antes");
}
