//! Comparación entre dos rutas de pintado, independiente de Estudio::comprobar
//! (que comparte la implementación de las letras entre el repintado parcial y el total).
mod comun;
use recrear_estudio::{Estilo, Estudio, Ref};
use recrear_texto::editable::{self as ed, Caja, Giro};
use std::sync::Arc;

#[test]
fn el_ancho_del_inspector_coincide_con_la_edicion_de_texto() {
    let cat = comun::fuentes();
    let (mut casos, mut exactos, mut px, mut distintos) = (0, 0, 0usize, 0usize);
    for f in &cat.familias {
        for giro in [-12.0, 0.0, 9.0] {
            for tr in [0.0, 65.0] {
                let mut sc = comun::vacia();
                let mut c = Caja::nueva(208.0, 76.0, &f.nombre, 400, 24.0, "#203080", tr, "AV ñ 2026");
                c.anchor = "center";
                c.ws = 4.0;
                c.t = Some(Giro { dx: 1.25, dy: -0.5, rot: giro });
                c.bb = ed::maquetar(&c, &cat).caja;
                sc.cajas.push(c);
                let original = Arc::new(ed::pintar(&sc, &cat, 1.0).2);
                let mut e = Estudio::nuevo(sc, original.clone(), Some(cat.clone()));
                e.sel = vec![Ref::C(0)];
                for esc in [0.625, 0.85, 1.0, 1.125, 1.4] {
                    e.estilo(&Estilo { esc: Some(esc), ..Default::default() });
                    e.repintar();
                    let referencia = ed::pintar(&e.sc, &cat, 1.0).2;
                    assert!(referencia.chunks_exact(4).any(|p| p[0] < 180), "texto ausente");
                    if esc != 1.0 { assert!(referencia != *original, "el ancho debe cambiar la imagen"); }
                    let d = e.lienzo.px.chunks_exact(4).zip(referencia.chunks_exact(4))
                        .filter(|(a,b)| a != b).count();
                    casos += 1;
                    exactos += (d == 0) as usize;
                    px += referencia.len() / 4;
                    distintos += d;
                    if d != 0 { println!("{} giro {giro} tracking {tr} ancho {esc}: {d} px distintos", f.nombre); }
                }
                assert!(e.deshacer());
                e.repintar();
                assert_eq!(e.lienzo.n_malo, 0, "deshacer debe recuperar los píxeles originales");
            }
        }
    }
    println!("Ancho en Estudio: {exactos}/{casos} escenas exactas, {distintos}/{px} píxeles distintos");
    assert_eq!(casos, 90);
    assert_eq!(distintos, 0);
}
