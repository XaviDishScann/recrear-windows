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
                    if esc != 1.0 {
                        assert!(referencia != *original, "el ancho debe cambiar la imagen");
                    }
                    let d = e.lienzo.px.chunks_exact(4).zip(referencia.chunks_exact(4)).filter(|(a, b)| a != b).count();
                    casos += 1;
                    exactos += (d == 0) as usize;
                    px += referencia.len() / 4;
                    distintos += d;
                    if d != 0 {
                        println!("{} giro {giro} tracking {tr} ancho {esc}: {d} px distintos", f.nombre);
                    }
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

/// Simula clics en el origen que ocupa cada glifo al dibujar. El valor esperado
/// procede del orden de los caracteres de entrada. No se usa cursor_texto para
/// generar las coordenadas y así tampoco se comparte el cálculo del cursor.
#[test]
fn clic_en_texto_espaciado_y_girado() {
    let cat = comun::fuentes();
    let (mut n, mut aciertos) = (0, 0);
    for f in &cat.familias {
        for giro in [-12.0, 0.0, 9.0] {
            for tr in [0.0, 65.0] {
                for ws in [0.0, 13.0] {
                    let mut sc = comun::vacia();
                    let mut c = Caja::nueva(208., 58., &f.nombre, 400, 24., "#203080", tr, "AV 18 ñ 2026\n2025 00-9");
                    c.anchor = "center";
                    c.esc = 0.85;
                    c.ws = ws;
                    c.t = Some(Giro { dx: 1.25, dy: -0.5, rot: giro });
                    let m = ed::maquetar(&c, &cat);
                    c.bb = m.caja;
                    let (px, py) = (c.bb[0] + c.bb[2] / 2., c.bb[1] + c.bb[3] / 2.);
                    let (s, cos) = giro.to_radians().sin_cos();
                    let cara = ed::cara_caja(&cat, &c).unwrap();
                    sc.cajas.push(c);
                    let e = Estudio::nuevo(sc, Arc::new(vec![255; 420 * 144 * 4]), Some(cat.clone()));
                    let mut indice = 0;
                    for l in m.lines {
                        let r = &l.runs[0];
                        for j in 0..r.n {
                            let (_, x, _) = cara.trazo_sin(&r.t, r.size, r.tr, r.ws, j).unwrap();
                            let u = r.x + x - px;
                            for frac in [0.35, 0.5, 0.65] {
                                let v = l.y - l.asc + frac * (l.asc + l.desc) - py;
                                let p = (px + 1.25 + u * cos - v * s, py - 0.5 + u * s + v * cos);
                                n += 1;
                                aciertos += (e.letra_en(0, p) == Some(indice)) as usize;
                            }
                            indice += 1;
                        }
                        indice += 1; // salto de línea
                    }
                }
            }
        }
    }
    println!("Clics sobre el origen de glifos: {aciertos}/{n} índices correctos");
    assert_eq!(n, 2268);
    assert_eq!(aciertos, n);
}
