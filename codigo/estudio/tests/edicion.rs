//! Ejercicios de edición con geometría conocida. El oráculo de la posición son
//! coordenadas de la escena, no el porcentaje de píxeles del fondo.
mod comun;

use recrear_estudio::{Alinear as A, Estudio, Ref, svg};
use recrear_texto::editable::{self as ed, Caja, Giro, Pieza};
use std::sync::Arc;

fn rect(i: usize, [x, y, w, h]: [i32; 4]) -> Pieza {
    Pieza {
        id: format!("e{i}"),
        uid: format!("u{i}"),
        z: i as f64,
        fill: "#193182".into(),
        paths: vec![],
        bb: [x as f64, y as f64, w as f64, h as f64],
        layer: ed::CAPA_REC,
        doc_of: None,
        del: false,
        runs: Some((y..y + h).flat_map(|fila| [x, fila, w]).collect()),
        fondo: None,
        doc_cover: None,
        doc_layer: None,
        by: "mano",
        exacta: false,
    }
}

fn formas() -> Estudio {
    // Las dos primeras piezas son partes de un solo objeto de 20 × 10.
    let mut sc = comun::vacia();
    sc.piezas =
        vec![rect(1, [10, 5, 5, 10]), rect(2, [15, 5, 15, 10]), rect(3, [48, 30, 14, 18]), rect(4, [200, 96, 60, 24])];
    for p in &mut sc.piezas[..2] {
        p.fondo = Some("zona:1".into());
    }
    let mut e = Estudio::nuevo(sc, Arc::new(vec![255; 420 * 144 * 4]), None);
    e.sel = e.elegir_zona([300.0, 140.0, 0.0, 0.0]);
    assert_eq!(e.sel.len(), 4);
    assert_eq!(e.unidades_seleccionadas(), 3);
    e
}

fn comprobar(e: &mut Estudio) {
    let (d, a, b) = e.comprobar();
    assert_eq!(d, 0, "repintado parcial y completo");
    assert_eq!(a, b, "recuento de píxeles distintos");
}

fn ciclo(e: &mut Estudio, inicio: &[u8], svg0: &str) {
    comprobar(e);
    let final_px = e.lienzo.px.clone();
    let final_svg = svg::svg(e);
    assert!(final_px != inicio);
    assert!(final_svg != svg0);
    assert_eq!(e.hist.len(), 1);
    assert!(e.deshacer());
    comprobar(e);
    assert!(e.lienzo.px == inicio);
    assert_eq!(svg::svg(e), svg0);
    assert!(!e.hay_cambios());
    assert!(e.rehacer());
    comprobar(e);
    assert!(e.lienzo.px == final_px);
    assert_eq!(svg::svg(e), final_svg);
}

#[test]
fn anclar_al_lienzo_mantiene_las_distancias_y_el_relleno() {
    for (accion, x, y) in [
        (A::Izquierda, 0., 5.),
        (A::CentroH, 85., 5.),
        (A::Derecha, 170., 5.),
        (A::Arriba, 10., 0.),
        (A::CentroV, 10., 14.5),
        (A::Abajo, 10., 29.),
    ] {
        let mut e = formas();
        let (inicio, svg0) = (e.lienzo.px.clone(), svg::svg(&e));
        assert!(e.alinear_lienzo(accion));
        assert_eq!(e.caja_sel().unwrap(), [x, y, 250., 115.]);
        for i in 0..4 {
            let t = e.t_de(i).unwrap();
            assert_eq!((t.dx, t.dy), (x - 10., y - 5.));
        }
        assert!(!e.alinear_lienzo(accion));
        ciclo(&mut e, &inicio, &svg0);
    }
}

#[test]
fn distancias_por_hueco_o_por_centro_sin_mover_extremos() {
    for (accion, dx, dy) in [
        // Entre las aristas 30 y 200, el rectángulo de 14 deja dos huecos de 78.
        (A::RepartirH, 60., 0.),
        (A::CentrosH, 70., 0.),
        (A::RepartirV, 0., 16.5),
        (A::CentrosV, 0., 20.),
    ] {
        let mut e = formas();
        e.sel.reverse();
        let (inicio, svg0) = (e.lienzo.px.clone(), svg::svg(&e));
        assert!(e.alinear(accion));
        let t = e.t_de(2).unwrap();
        assert_eq!((t.dx, t.dy), (dx, dy));
        for i in [0, 1, 3] {
            assert!(e.t_de(i).is_none());
        }
        assert!(!e.alinear(accion));
        ciclo(&mut e, &inicio, &svg0);
    }
}

#[test]
fn repartir_con_solape_no_desplaza_la_ultima_pieza() {
    let mut sc = comun::vacia();
    // La pieza interior [0, 160] rebasa a ambos extremos por sus bordes.
    sc.piezas = vec![rect(1, [10, 5, 20, 10]), rect(2, [0, 30, 160, 10]), rect(3, [140, 80, 10, 10])];
    let mut e = Estudio::nuevo(sc, Arc::new(vec![255; 420 * 144 * 4]), None);
    e.sel = vec![Ref::P(2), Ref::P(1), Ref::P(0)];
    assert!(e.alinear(A::RepartirH));
    assert_eq!(e.t_de(1).unwrap().dx, 5.);
    assert!(e.t_de(0).is_none() && e.t_de(2).is_none());
    comprobar(&mut e);
}

#[test]
fn las_copias_de_un_relleno_son_independientes_aun_sin_catalogo() {
    let mut e = formas();
    e.sel = e.grupo(Ref::P(0));
    assert!(e.unidades_seleccionadas() == 1 && !e.alinear(A::Arriba));
    assert_eq!(e.duplicar(), 2);
    let copia = e.sel.clone();
    assert_eq!(e.grupo(copia[0]), copia);
    assert_eq!(e.unidades_seleccionadas(), 1);
    assert_eq!(e.pegar(), 2);
    assert_eq!(e.grupo(copia[0]), copia);
    assert_eq!(e.grupo(e.sel[0]), e.sel);
    e.sel.extend(copia);
    assert_eq!(e.unidades_seleccionadas(), 2);
    assert!(!e.alinear(A::CentrosH));
    assert!(e.alinear(A::Izquierda));
    assert!(e.t_de(0).is_none() && e.t_de(1).is_none());
    comprobar(&mut e);
    for _ in 0..3 {
        assert!(e.deshacer());
    }
    comprobar(&mut e);
    assert!(!e.hay_cambios());
}

#[test]
fn cancelar_restaura_el_ultimo_listo_incluido_su_svg() {
    let mut e = formas();
    e.alinear(A::Izquierda);
    e.confirmar();
    comprobar(&mut e);
    let (px, s) = (e.lienzo.px.clone(), svg::svg(&e));
    e.borrar();
    comprobar(&mut e);
    assert!(e.lienzo.px != px);
    e.cancelar();
    comprobar(&mut e);
    assert!(e.hay_cambios());
    assert!(e.lienzo.px == px);
    assert_eq!(svg::svg(&e), s);
}

#[test]
fn arrastre_nulo_conserva_rehacer_y_el_historial() {
    let mut e = formas();
    e.alinear(A::Arriba);
    e.deshacer();
    let _ = e.empezar_mover();
    e.soltar(false);
    let ini = e.empezar_mover();
    e.mover(&ini, 8., 2.);
    comprobar(&mut e);
    e.mover(&ini, 0., 0.);
    e.soltar(true);
    comprobar(&mut e);
    assert!(!e.hay_cambios() && e.hist.is_empty() && e.rehacer());
}

#[test]
fn borrar_texto_del_documento_quita_las_letras_originales() {
    let mut sc = comun::vacia();
    let mut c = Caja::nueva(10., 20., "Ninguna", 400, 20., "#193182", 0., "I");
    c.uid = "linea".into();
    c.is_doc = true;
    c.doc_clean = true;
    c.bb = [10., 5., 5., 15.];
    let mut letra = rect(1, [10, 5, 5, 15]);
    letra.doc_of = Some(c.uid.clone());
    sc.piezas.push(letra);
    sc.cajas.push(c);
    let mut e = Estudio::nuevo(sc, Arc::new(vec![255; 420 * 144 * 4]), None);
    assert_eq!(e.lienzo.n_malo, 75);
    e.sel = vec![Ref::C(0)];
    e.borrar();
    comprobar(&mut e);
    assert_eq!(e.lienzo.n_malo, 0);
    assert!(e.deshacer());
    comprobar(&mut e);
    assert_eq!(e.lienzo.n_malo, 75);
    assert!(!e.hay_cambios());
}

#[test]
fn cursor_y_clic_coinciden_con_espaciado_ligaduras_giro_y_lineas_vacias() {
    let cat = comun::fuentes();
    let mut sc = comun::vacia();
    for (giro, tr) in [(0., 0.), (-19., 40.), (90., 80.)] {
        let mut c = Caja::nueva(115., 42., &cat.familias[0].nombre, 400, 19., "#193182", tr, "");
        c.segs = vec!["AV ".into(), "fi ñ\n\na b\n".into()];
        c.t = Some(Giro { dx: 3.5, dy: -2.5, rot: giro });
        c.esc = 0.825;
        c.ws = 13.;
        c.anchor = "center";
        c.bb = ed::maquetar(&c, &cat).caja;
        sc.cajas.push(c);
    }
    let mut e = Estudio::nuevo(sc, Arc::new(vec![255; 420 * 144 * 4]), Some(cat));
    for i in 0..3 {
        for k in 0..=e.sc.cajas[i].plain().chars().count() {
            e.editar_texto(i, Some(k));
            let [x, y, u, v] = e.cursor_texto().unwrap();
            assert_eq!(e.letra_en(i, ((x + u) / 2., (y + v) / 2.)), Some(k), "caja {i}, letra {k}");
            if i == 2 {
                assert!((y - v).abs() < 1e-9 && (x - u).abs() > 10.);
            }
        }
        e.terminar_texto();
        assert!(e.cursor_texto().is_none() && e.hist.is_empty());
    }
}

#[test]
fn centrar_composicion_mixta_con_texto_girado_conserva_los_subpixeles() {
    let cat = comun::fuentes();
    let mut sc = comun::vacia();
    let mut c = Caja::nueva(135.295, 76.51, &cat.familias[1].nombre, 400, 21., "#102030", 25., "18 €");
    c.esc = 0.75;
    c.t = Some(Giro { dx: 0.25, dy: -1., rot: 27. });
    c.bb = ed::maquetar(&c, &cat).caja;
    sc.piezas.push(rect(1, [42, 23, 11, 7]));
    sc.cajas.push(c);
    let mut e = Estudio::nuevo(sc, Arc::new(vec![255; 420 * 144 * 4]), Some(cat));
    let texto = e.caja_de(Ref::C(0)).unwrap();
    e.sel = vec![Ref::C(0), Ref::P(0)];
    let (inicio, svg0) = (e.lienzo.px.clone(), svg::svg(&e));
    assert!(e.alinear_lienzo(A::CentroH));
    let [x, _, w, _] = e.caja_sel().unwrap();
    let despues = e.caja_de(Ref::C(0)).unwrap();
    assert!((x + w / 2. - 210.).abs() < 1e-9);
    assert!((despues[0] - texto[0] - e.t_de(0).unwrap().dx).abs() < 1e-9);
    assert!((despues[1] - texto[1]).abs() < 1e-9);
    assert!(!e.alinear_lienzo(A::CentroH));
    ciclo(&mut e, &inicio, &svg0);
}

#[test]
fn el_inspector_agrupa_un_arrastre_y_separa_objetos_distintos() {
    let mut e = formas();
    e.sel = vec![Ref::P(2)];
    for x in [48., 50., 52., 55.25] {
        e.poner_xy(Some(x), None);
    }
    assert_eq!(e.hist.len(), 1);
    e.sel = vec![Ref::P(3)];
    e.poner_xy(Some(250.), None);
    assert_eq!(e.hist.len(), 2);
    assert!(e.deshacer());
    assert!(e.t_de(3).is_none());
    assert_eq!(e.t_de(2).unwrap().dx, 7.25);
    assert!(e.deshacer());
    comprobar(&mut e);
    assert!(!e.hay_cambios());
}
